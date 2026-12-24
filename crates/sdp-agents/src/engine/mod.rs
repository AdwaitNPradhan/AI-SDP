//! The engine: turns a person's messages into agent runs and keeps the studio repo in step.
//! All file and git work for one action happens under the `io` lock, so writes never interleave.

mod chats;
mod discuss;
mod feature_lock;
mod home;
mod limits;
mod office;
mod private;

pub use home::{HomeData, HomeProject, RecentLine, WorkingRun};
pub use limits::{EngineProblem, RunLimits};
pub use office::{OfficeData, OfficeRoom, RunRecord};

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use chrono::Utc;
use sdp_core::{
    AgentDef, AgentLibrary, AgentRef, ChatMeta, Event, EventKind, EventLog, GateReport, Level, LimitState, LimitStatus,
    MachineCtx, Memory, ModelChoice, PlanReview, ProjectConfig, Refusal, RunBrief, RunDot, RunPurpose, RunState,
    RunStatus, RunUsage, StageAction, StageKind, StageState, StageStatus, Step, StoreError, Studio, Summary,
    ThreadEntry, ThreadItem, active_stage, apply, auto_level, compose_system_prompt, docx_to_markdown, fold_thread,
    hash_file, is_gate_run, sanitize_file_name, stages_to_mark_stale,
};
use serde_json::{Value, json};
use tokio::sync::mpsc::UnboundedSender;

use crate::{
    AgentEvent, Backend, ClaudeBackend, GitError, RunCanceller, RunHandle, RunSpec, SessionMode, Supervisor,
    ToolPolicy, claude_level, git,
};

const PASTE_LIMIT: usize = 2000;

#[derive(Debug, Clone)]
pub struct EngineConfig {
    pub studio_root: PathBuf,
    pub agents_dir: PathBuf,
    pub claude_program: PathBuf,
    /// The first limits; `Engine::set_limits` changes them.
    pub limits: RunLimits,
    pub rt: tokio::runtime::Handle,
}

#[derive(Debug, Clone)]
pub enum EngineUpdate {
    /// `chat`: None is Main.
    Thread {
        project: String,
        stage: StageKind,
        chat: Option<String>,
        entry: ThreadEntry,
    },
    Run {
        project: String,
        stage: StageKind,
        run_id: String,
        event: AgentEvent,
    },
    /// The brief of a new chat is ready. The person sends it, not the app.
    ChatBrief {
        project: String,
        stage: StageKind,
        chat: String,
        text: String,
    },
    Stage {
        project: String,
        stage: StageKind,
        state: StageState,
    },
    /// The app runs the run that just ended again by itself, so that result does not count.
    RunAgain {
        project: String,
        stage: StageKind,
        /// How the run ended.
        status: RunStatus,
    },
    ProjectsChanged,
    Notice(String),
    /// The person must fix it outside the app.
    Problem(EngineProblem),
}

#[derive(Debug, Clone, Default)]
pub struct PersonMessage {
    pub text: String,
    pub attachments: Vec<PathBuf>,
    /// The person's choice for this message only. A gate run does not use it.
    pub model: Option<ModelChoice>,
    /// The chat that the message is sent from. None is Main.
    pub chat: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error(transparent)]
    Refused(#[from] Refusal),
    #[error(transparent)]
    Git(#[from] GitError),
    #[error("no single agent in this stage matches @{0}")]
    UnknownAgent(String),
    #[error("{0}")]
    NotAllowed(String),
    /// `submit_answers` wrote the answers, but the critic did not start.
    #[error("Answers saved. The new score did not start: {0}")]
    AnswersSaved(String),
}

impl EngineError {
    /// macOS, or the permissions of the folder, keeps the app out.
    pub fn refused(&self) -> bool {
        matches!(self, EngineError::Store(e) if e.refused())
    }

    /// The privacy rules of macOS keep the app out, not the rights of the folder.
    pub fn by_macos(&self) -> bool {
        matches!(self, EngineError::Store(e) if e.by_macos())
    }
}

#[derive(Debug, Clone)]
pub struct ProjectSummary {
    pub config: ProjectConfig,
    /// All six stages, in order.
    pub stages: Vec<(StageKind, StageState)>,
}

/// Everything the chat screen shows for one stage.
#[derive(Debug, Clone)]
pub struct StageView {
    pub state: StageState,
    pub gate: GateReport,
    pub thread: Vec<ThreadItem>,
    pub review: Option<PlanReview>,
    /// The feature list; Feature Lock only.
    pub estimate: Option<sdp_core::Estimate>,
    /// Suggested answers from question research, by question id (Discuss only).
    pub web_answers: BTreeMap<String, sdp_core::WebAnswer>,
    /// The question ids that `inputs/answers.md` answers (Discuss only).
    pub answered: BTreeSet<String>,
    pub inputs: Vec<String>,
    pub artifacts: Vec<String>,
    pub next_state: Option<StageState>,
    /// Features of the latest review that have a research file (Discuss only).
    pub researched: usize,
    /// Runs of this stage, in all of its chats, that wait for the usage limit to reset.
    pub held: usize,
}

impl StageView {
    /// The ring, the gate line and the Summary show this number: the total of the latest valid review.
    pub fn score(&self) -> Option<u8> {
        self.review.as_ref().map(PlanReview::total).or(self.state.score)
    }
}

/// Owned copies of what `sdp_core::FlowInput` borrows.
pub(crate) struct FlowData {
    pub cfg: ProjectConfig,
    pub stages: BTreeMap<StageKind, StageState>,
    pub review: Option<PlanReview>,
    pub researched: usize,
    pub estimate: Option<sdp_core::Estimate>,
    pub answered: BTreeSet<String>,
    pub web_answers: BTreeMap<String, sdp_core::WebAnswer>,
    pub runs: Vec<sdp_core::RunBrief>,
    pub limit: Option<sdp_core::LimitStatus>,
    pub paused: (usize, usize),
}

impl FlowData {
    pub fn input(&self) -> sdp_core::FlowInput<'_> {
        sdp_core::FlowInput {
            cfg: &self.cfg,
            stages: &self.stages,
            review: self.review.as_ref(),
            researched: self.researched,
            estimate: self.estimate.as_ref(),
            answered: &self.answered,
            web_answers: &self.web_answers,
            runs: &self.runs,
            limit: self.limit.as_ref(),
            paused: self.paused.0,
            not_started: self.paused.1,
        }
    }
}

const NO_CTX: MachineCtx = MachineCtx { feature_lock_locked: false };

/// What the engine knows about one run while it is live.
#[derive(Debug, Clone)]
struct RunInfo {
    run_id: String,
    project: String,
    stage: StageKind,
    /// The chat that shows this run. None is Main.
    chat: Option<String>,
    /// The separate chat that keeps the session of this run. None is the stage.
    keeper: Option<String>,
    agent: String,
    purpose: RunPurpose,
    session: SessionMode,
    level: Level,
    model: String,
    /// The model that takes over when `model` is busy.
    fallback: Option<String>,
    /// A Score run that already retried once after a reply that did not match the schema.
    retry: bool,
    /// The person's message (text, model) behind this run, so it can be sent again once if the
    /// CLI lost the conversation it was meant to continue.
    person: Option<(String, Option<ModelChoice>)>,
    /// The text of the question that this research run answers.
    question: Option<String>,
    /// The questions that had an answer when this Score run started. The critic knows those answers.
    answered: BTreeSet<String>,
    /// Research that the app started by itself. The day budget can stop it, but not a run that a person started.
    by_app: bool,
}

/// What the CLI prints when `--resume` names a conversation it does not have.
const LOST_SESSION: &str = "No conversation found";

/// The message of a new score that no message of the person asked for.
const RESCORE: &str = "Score the plan again. Read the latest answers and files in inputs/.";

/// How long the app waits for its runs when it closes. A CLI that ignores the stop signal is
/// killed after 2 seconds.
const CLOSE_WAIT: Duration = Duration::from_secs(3);

/// A resumed run that failed because the CLI no longer has that conversation.
fn lost_session(info: &RunInfo, status: RunStatus, text: &str) -> bool {
    matches!(info.session, SessionMode::Resume(_) | SessionMode::Fork { .. })
        && status == RunStatus::Failed
        && text.contains(LOST_SESSION)
}

struct LiveRun {
    info: RunInfo,
    /// The CLI process has started. Before that, the run waits for a free place.
    spawned: bool,
    canceller: RunCanceller,
}

/// What a retry needs to know about an ended run.
struct RunToRetry {
    chat: Option<String>,
    agent: String,
    purpose: RunPurpose,
    asked: Option<String>,
}

struct Queued {
    chat: Option<String>,
    text: String,
    model: Option<ModelChoice>,
}

/// A run that waits for the usage limit to reset.
struct Held {
    info: RunInfo,
    message: String,
    policy: ToolPolicy,
    cwd: Option<PathBuf>,
}

/// What the CLI told about a run while it ran.
#[derive(Default)]
struct RunFacts {
    model: Option<String>,
    session: Option<String>,
    usage: Option<RunUsage>,
    /// For a score: the day budget is used up, with the cost of this run.
    over_budget: bool,
}

/// Names the conversation of an agent: 1 run at a time. The session id is not in the key, because
/// the CLI can lose a session, and the messages that wait for it must still go.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct SessionKey {
    project: String,
    stage: StageKind,
    keeper: Option<String>,
    agent: String,
}

impl RunInfo {
    fn key(&self) -> SessionKey {
        SessionKey {
            project: self.project.clone(),
            stage: self.stage,
            keeper: self.keeper.clone(),
            agent: self.agent.clone(),
        }
    }

    fn in_stage(&self, project: &str, stage: StageKind) -> bool {
        self.project == project && self.stage == stage
    }

    /// Research runs have a session of their own, so nobody waits for them.
    fn talks(&self) -> bool {
        matches!(self.purpose, RunPurpose::Score | RunPurpose::Chat)
    }
}

#[derive(Default)]
struct Inner {
    /// Event files that cannot be read. The person hears of each one 1 time.
    closed_files: HashSet<PathBuf>,
    live: HashMap<String, LiveRun>,
    queues: HashMap<SessionKey, VecDeque<Queued>>,
    /// The latest word of the CLI on the usage limit.
    limit: Option<LimitStatus>,
    /// Runs that wait for the limit to reset, in start order. They live in memory only.
    held: VecDeque<Held>,
    /// Research that waits for a click. In memory only, too.
    paused: Vec<limits::Paused>,
    commit_problem: Option<EngineProblem>,
    /// When the held runs start.
    timer: Option<chrono::DateTime<Utc>>,
    /// The app closes: live runs end as interrupted, and no run starts.
    closing: bool,
}

pub struct Engine {
    cfg: EngineConfig,
    studio: Studio,
    library: AgentLibrary,
    supervisor: Supervisor,
    backend: Arc<dyn Backend>,
    session_id: String,
    private: private::PrivatePaths,
    author: String,
    updates: UnboundedSender<EngineUpdate>,
    io: Mutex<()>,
    inner: Mutex<Inner>,
    limits: Mutex<RunLimits>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn new_run_id() -> String {
    uuid::Uuid::now_v7().to_string()
}

impl Engine {
    pub fn new(cfg: EngineConfig, updates: UnboundedSender<EngineUpdate>) -> Result<Arc<Engine>, EngineError> {
        git::ensure_repo(&cfg.studio_root)?;
        let studio = Studio::open(&cfg.studio_root)?;
        let library = AgentLibrary::load(&cfg.agents_dir)?;
        let author = git::user_name(&cfg.studio_root).unwrap_or_else(|| "owner".to_string());
        let engine = Arc::new(Engine {
            private: private::PrivatePaths::new(&cfg.studio_root, std::env::home_dir().as_deref()),
            supervisor: Supervisor::new(cfg.limits.max_parallel),
            backend: Arc::new(ClaudeBackend { program: cfg.claude_program.clone() }),
            session_id: uuid::Uuid::now_v7().to_string(),
            limits: Mutex::new(cfg.limits.clone()),
            cfg,
            studio,
            library,
            author,
            updates,
            io: Mutex::new(()),
            inner: Mutex::new(Inner::default()),
        });
        engine.commit(Path::new(".gitignore"), "Ignore run folders");
        if let Err(e) = engine.mark_unsent() {
            engine.notice(format!("Could not check for messages that were never sent: {e}"));
        }
        Ok(engine)
    }

    /// Queued messages live in memory. A "waiting" note with no "sending" note after it means the
    /// app closed first: say so in the thread, so the person knows to send it again.
    fn mark_unsent(&self) -> Result<(), EngineError> {
        let _io = lock(&self.io);
        for p in self.studio.list_projects()? {
            if let Err(e) = self.mark_unsent_in(&p) {
                self.notice(format!("Could not check {} for messages that were never sent: {e}", p.name));
            }
        }
        Ok(())
    }

    fn mark_unsent_in(&self, p: &ProjectConfig) -> Result<(), EngineError> {
        for stage in StageKind::ALL {
            for chat in self.studio.list_chats(&p.slug, stage)? {
                if let Err(e) = self.studio.read_chat(&p.slug, stage, chat.place()) {
                    self.notice(format!("Could not read the chat {} of {}: {e}", chat.title, p.name));
                }
            }
            for (chat, entries) in self.chat_threads(&p.slug, stage)? {
                let mut waiting: Vec<String> = Vec::new();
                for e in entries {
                    let ThreadEntry::System { text, .. } = e else { continue };
                    if let Some(agent) = notes::waiting_agent(&text) {
                        waiting.push(agent.to_string());
                    } else if let Some(agent) = notes::resolved_agent(&text)
                        && let Some(i) = waiting.iter().position(|a| a == agent)
                    {
                        waiting.remove(i);
                    }
                }
                for agent in waiting {
                    self.note(&p.slug, stage, chat.place(), notes::not_sent(&agent))?;
                }
            }
        }
        Ok(())
    }

    /// A file of a stage: `sub` is "inputs" or "artifacts". None when it does not exist.
    pub fn read_file(
        &self,
        project: &str,
        stage: StageKind,
        sub: &str,
        rel: &str,
    ) -> Result<Option<Vec<u8>>, EngineError> {
        Ok(match sub {
            "inputs" => self.studio.read_input(project, stage, rel)?,
            _ => self.studio.read_artifact(project, stage, rel)?,
        })
    }

    /// The size of a file, without a read of it. None when it does not exist.
    pub fn file_size(&self, project: &str, stage: StageKind, sub: &str, rel: &str) -> Result<Option<u64>, EngineError> {
        Ok(self.studio.file_size(project, stage, sub, rel)?)
    }

    /// A stage input named in the thread, if it is a plain file inside the stage folder.
    pub fn input_path(&self, project: &str, stage: StageKind, rel: &str) -> Option<PathBuf> {
        self.studio.input_path(project, stage, rel).ok()
    }

    /// The agent's display name ("Master Plan Architect"), or its id if it is unknown.
    pub fn agent_name(&self, id: &str) -> String {
        self.library.get(id).map_or_else(|| id.to_string(), |d| d.name.clone())
    }

    pub fn create_project(&self, cfg: ProjectConfig) -> Result<(), EngineError> {
        let _io = lock(&self.io);
        self.studio.create_project(&cfg)?;
        self.event(&cfg.slug, StageKind::Discuss, None, EventKind::StageEntered, json!({}));
        self.commit(&Path::new("projects").join(&cfg.slug), &format!("Create project {}", cfg.slug));
        let _ = self.updates.send(EngineUpdate::ProjectsChanged);
        Ok(())
    }

    /// The person accepted a suggested answer from question research. Only a question that has a
    /// web answer counts.
    pub fn mark_web_checked(&self, project: &str, stage: StageKind, question_id: &str) -> Result<(), EngineError> {
        let review = discuss::read_review(self, project, stage)?;
        if !discuss::web_answers(self, project, stage, review.as_ref())?.contains_key(question_id) {
            return Err(EngineError::NotAllowed(format!("No web answer for question {question_id}.")));
        }
        self.event(project, stage, None, EventKind::WebAnswerChecked, json!({ "question_id": question_id }));
        Ok(())
    }

    /// Saves the answers to `inputs/answers.md`, then asks the critic to score the plan again.
    /// The re-score goes the normal message way, so it waits when the critic is busy.
    pub fn submit_answers(
        self: &Arc<Self>,
        project: &str,
        stage: StageKind,
        answers: Vec<sdp_core::Answer>,
    ) -> Result<(), EngineError> {
        let answers: Vec<_> = answers.into_iter().filter(|a| !a.text.trim().is_empty()).collect();
        if answers.is_empty() {
            return Err(EngineError::NotAllowed("Answer at least 1 question.".to_string()));
        }
        let message = {
            let _io = lock(&self.io);
            if self.studio.read_stage(project, stage)?.status == StageStatus::Locked {
                let text = format!("{} is locked. Reopen it to send answers.", stage.label());
                return Err(EngineError::NotAllowed(text));
            }
            discuss::save_answers(self, project, stage, &answers)?
        };
        self.send(project, stage, PersonMessage { text: message, ..Default::default() }, false)
            .map_err(|e| EngineError::AnswersSaved(e.to_string()))
    }

    /// Asks the critic to score the plan again with the files as they are now.
    pub fn rescore(self: &Arc<Self>, project: &str, stage: StageKind) -> Result<(), EngineError> {
        if stage != StageKind::Discuss {
            return Err(EngineError::NotAllowed(format!("{} has no score.", stage.label())));
        }
        let msg = PersonMessage { text: RESCORE.to_string(), ..Default::default() };
        self.send(project, stage, msg, false)
    }

    pub fn send_message(
        self: &Arc<Self>,
        project: &str,
        stage: StageKind,
        msg: PersonMessage,
    ) -> Result<(), EngineError> {
        self.send(project, stage, msg, true)
    }

    /// `paste`: a long text becomes an input file, and the message only names the file. That is
    /// for text from the person; a message that the app wrote goes to the agent as it is.
    fn send(
        self: &Arc<Self>,
        project: &str,
        stage: StageKind,
        msg: PersonMessage,
        paste: bool,
    ) -> Result<(), EngineError> {
        let _io = lock(&self.io);
        let cfg = self.studio.read_project(project)?;
        if self.studio.read_stage(project, stage)?.status == StageStatus::Locked {
            return Err(EngineError::NotAllowed(format!("{} is locked. Reopen it to send messages.", stage.label())));
        }
        let mut chat = self.studio.read_chat_meta(project, stage, msg.chat.as_deref())?;
        // The critic reads the input files as the plan. The text of a separate chat (a brief, for
        // example) is no part of the plan, so it stays a message.
        let paste = paste && chat.memory == Memory::Shared;
        let (agent, mut agent_text) = self.route(&msg.text, &cfg, stage)?;

        let mut thread_text = msg.text.clone();
        if paste && msg.text.chars().count() > PASTE_LIMIT {
            let name = self.next_paste_name(project, stage);
            self.studio.save_input(project, stage, &name, msg.text.as_bytes())?;
            thread_text = format!("Pasted text saved as inputs/{name}.");
            agent_text = thread_text.clone();
        }

        let mut saved = Vec::new();
        let mut notes = Vec::new();
        for path in &msg.attachments {
            let bytes = std::fs::read(path).map_err(StoreError::from)?;
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let dest = self.studio.save_input(project, stage, &self.attachment_name(project, stage, &name), &bytes)?;
            let dest_name = dest.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            saved.push(format!("inputs/{dest_name}"));
            if dest_name.to_lowercase().ends_with(".docx") {
                match docx_to_markdown(&bytes) {
                    Ok(md) => {
                        let stem = &dest_name[..dest_name.len() - ".docx".len()];
                        let md_name = self.attachment_name(project, stage, &format!("{stem}.md"));
                        let md_path = self.studio.save_input(project, stage, &md_name, md.as_bytes())?;
                        saved.push(format!("inputs/{}", md_path.file_name().unwrap_or_default().to_string_lossy()));
                    }
                    Err(e) => {
                        notes.push(format!("Could not turn {dest_name} into Markdown: {e}. The original file is kept."))
                    }
                }
            }
        }

        let to_agent = Some(agent.clone());
        let person = ThreadEntry::Person {
            ts: Utc::now(),
            author: self.author.clone(),
            text: thread_text,
            attachments: saved,
            to_agent,
        };
        self.append(project, stage, chat.place(), person)?;
        if chat.brief.take().is_some() {
            self.studio.write_chat(project, stage, &chat)?;
        }
        for text in notes {
            self.note(project, stage, chat.place(), text)?;
        }
        if !chat.is_main() && person_purpose(&cfg, stage, &chat, &agent) == RunPurpose::Score {
            self.note(project, stage, chat.place(), "Scoring runs in Main.".to_string())?;
        }

        let key = SessionKey { project: project.to_string(), stage, keeper: chat.keeper(), agent };
        if self.must_wait(&key) {
            let note = notes::waiting(&key.agent);
            let waits = Queued { chat: msg.chat, text: agent_text, model: msg.model };
            lock(&self.inner).queues.entry(key).or_default().push_back(waits);
            return self.note(project, stage, chat.place(), note);
        }
        self.start_person_run(project, stage, msg.chat.as_deref(), &key.agent, agent_text, msg.model)
    }

    /// The folder that holds a stage's inputs and artifacts (for opening files).
    pub fn stage_dir(&self, project: &str, stage: StageKind) -> PathBuf {
        self.studio.stage_dir(project, stage)
    }

    fn route(&self, text: &str, cfg: &ProjectConfig, stage: StageKind) -> Result<(String, String), EngineError> {
        route(text, stage_agents(cfg, stage), &lead(cfg, stage)?, &self.library)
    }

    /// Every agent that the person can ask.
    pub fn agents(&self) -> impl Iterator<Item = &AgentDef> {
        self.library.iter()
    }

    /// The agents of a stage, the lead first.
    pub fn stage_agents(&self, project: &str, stage: StageKind) -> Vec<String> {
        let cfg = self.studio.read_project(project);
        cfg.map(|c| stage_agents(&c, stage).iter().map(|a| a.agent.clone()).collect()).unwrap_or_default()
    }

    /// Starts research of the latest review again: 1 feature by its name, or everything that has no
    /// result and no live run.
    pub fn research_again(
        self: &Arc<Self>,
        project: &str,
        stage: StageKind,
        feature: Option<&str>,
    ) -> Result<(), EngineError> {
        let _io = lock(&self.io);
        if self.studio.read_stage(project, stage)?.status == StageStatus::Locked {
            return Err(EngineError::NotAllowed(format!("{} is locked. Reopen it to start runs.", stage.label())));
        }
        discuss::research_again(self, project, stage, feature)
    }

    /// Some when a message with this text starts a gate run: the level of that run, which the
    /// person cannot change.
    pub fn fixed_level(&self, project: &str, stage: StageKind, chat: Option<&str>, text: &str) -> Option<Level> {
        let cfg = self.studio.read_project(project).ok()?;
        let chat = self.studio.read_chat_meta(project, stage, chat).ok()?;
        let (agent, _) = self.route(text, &cfg, stage).ok()?;
        let purpose = person_purpose(&cfg, stage, &chat, &agent);
        is_gate_run(&purpose).then(|| self.model_for(&cfg, stage, &agent, &purpose, None).0)
    }

    /// The latest word of the CLI on the usage limit. None until a run reports it.
    pub fn limit(&self) -> Option<LimitStatus> {
        lock(&self.inner).limit.clone()
    }

    /// The cost of the runs of a project that ended today (local date), over all stages.
    pub fn cost_today(&self, project: &str) -> Result<f64, EngineError> {
        let today = chrono::Local::now().date_naive();
        let mut sum = 0.0;
        for stage in StageKind::ALL {
            for entry in self.chat_threads(project, stage)?.into_iter().flat_map(|(_, entries)| entries) {
                if let ThreadEntry::RunEnded { ts, usage: Some(usage), .. } = entry
                    && ts.with_timezone(&chrono::Local).date_naive() == today
                {
                    sum += usage.cost_usd.unwrap_or(0.0);
                }
            }
        }
        Ok(sum)
    }

    /// The time when the usage limit resets, while the CLI refuses runs.
    fn limit_reset(&self) -> Option<chrono::DateTime<Utc>> {
        let limit = self.limit().filter(|l| l.status == LimitState::Rejected)?;
        limit.resets_at.filter(|at| *at > Utc::now())
    }

    /// Keeps a run until the limit resets. From then on the run counts as sent: a chat that cannot
    /// be written is a notice, because an error would make the person send the message again.
    fn hold_run(self: &Arc<Self>, held: Held, at: chrono::DateTime<Utc>) -> Result<(), EngineError> {
        let RunInfo { project, stage, chat, agent, .. } = held.info.clone();
        lock(&self.inner).held.push_back(held);
        self.set_timer(at);
        let time = sdp_core::reset_text(at, &chrono::Local::now());
        let text = format!("The usage limit is reached. The run of {agent} starts {time}, while the app is open.");
        if let Err(e) = self.note(&project, stage, chat.as_deref(), text) {
            self.notice(format!("Could not write that the run of {agent} waits: {e}"));
        }
        Ok(())
    }

    /// Releases the held runs at this time. Only the newest timer counts: an older one belongs to a
    /// limit that another one replaced.
    fn set_timer(self: &Arc<Self>, at: chrono::DateTime<Utc>) {
        if lock(&self.inner).timer.replace(at) == Some(at) {
            return;
        }
        let engine = self.clone();
        // A small margin: the clocks of this computer and of the service are not the same.
        let wait = (at - Utc::now()).to_std().unwrap_or_default() + Duration::from_millis(300);
        self.cfg.rt.spawn(async move {
            tokio::time::sleep(wait).await;
            let _ = tokio::task::spawn_blocking(move || engine.release_held(at)).await;
        });
    }

    /// Starts the held runs in order. A run that the limit refuses again sets the limit again.
    /// A stage that the person locked meanwhile takes no run: its files are fixed.
    fn release_held(self: &Arc<Self>, at: chrono::DateTime<Utc>) {
        // The cost of today can be higher than when these runs began to wait.
        let over_budget = self.over_day_budget(0.0);
        let _io = lock(&self.io);
        // 1 look at the limit: a live run can bring another one at any time.
        let (later, held): (_, Vec<Held>) = {
            let mut inner = lock(&self.inner);
            if inner.timer.take_if(|t| *t == at).is_none() {
                return;
            }
            // That limit is over. A warning that came after it is still true.
            let now = Utc::now();
            inner.limit.take_if(|l| l.status == LimitState::Rejected && l.resets_at.is_none_or(|at| at <= now));
            // A run that was still live met a limit with a later reset.
            let later = inner.limit.as_ref().filter(|l| l.status == LimitState::Rejected).and_then(|l| l.resets_at);
            (later, if later.is_none() { inner.held.drain(..).collect() } else { vec![] })
        };
        if let Some(later) = later {
            return self.set_timer(later);
        }
        let (mut failed, mut locked) = (vec![], vec![]);
        for h in held {
            let RunInfo { project, stage, chat, agent, .. } = h.info.clone();
            let started = self.studio.read_stage(&project, stage).map_err(EngineError::from).and_then(|s| {
                if s.status == StageStatus::Locked {
                    locked.push((project.clone(), stage));
                    let text = notes::locked(&agent);
                    return self.note(&project, stage, chat.as_deref(), text);
                }
                if h.info.purpose == RunPurpose::FeatureList && !feature_lock::takes_list(s.status) {
                    return self.note(&project, stage, chat.as_deref(), notes::plan_open(&agent));
                }
                if h.info.by_app && over_budget {
                    self.pause_research(&project, stage, &h.info.purpose, Some(limits::Why::Budget));
                    return self.note(&project, stage, chat.as_deref(), notes::over_budget(&agent));
                }
                self.start_run(h.info.clone(), h.message, h.policy, h.cwd)
            });
            if let Err(e) = started {
                if matches!(h.info.purpose, RunPurpose::Research { .. } | RunPurpose::QuestionResearch { .. }) {
                    self.pause_research(&project, stage, &h.info.purpose, Some(limits::Why::NotStarted));
                }
                self.notice(format!("Could not start the waiting run of {agent}: {e}"));
                if let Err(e) = self.second_try_lost(&h.info) {
                    self.notice(format!("Could not write that the score round failed: {e}"));
                }
                failed.push(h.info);
            }
        }
        // No run ends for these, so nothing else would look at the messages behind them.
        for (project, stage) in locked {
            if let Err(e) = self.drop_queued(&project, stage) {
                self.notice(format!("Could not write that a waiting message is not sent: {e}"));
            }
        }
        for info in failed.iter().filter(|i| i.talks()) {
            self.start_waiting(&info.key());
        }
    }

    /// The person does not want the runs of a stage that wait for the usage limit, nor the messages
    /// that wait behind them, nor the research that the day budget paused.
    pub fn cancel_held(&self, project: &str, stage: StageKind) -> Result<(), EngineError> {
        let _io = lock(&self.io);
        self.drop_waiting(project, stage, notes::cancelled)
    }

    /// Drops the held runs of a stage, and each message that waited for one of them: in the same
    /// conversation, or in a fork that wanted to copy it. A message behind a live run stays.
    /// The research that the day budget paused goes too.
    fn drop_waiting(&self, project: &str, stage: StageKind, why: fn(&str) -> String) -> Result<(), EngineError> {
        self.forget_paused(project, stage);
        let result = self.drop_held(|i| i.in_stage(project, stage), |i| why(&i.agent));
        result.and(self.drop_queued(project, stage))
    }

    /// Drops the messages of a stage that have no run in front of them.
    fn drop_queued(&self, project: &str, stage: StageKind) -> Result<(), EngineError> {
        let mut result = Ok(());
        let mut keys: Vec<SessionKey> = lock(&self.inner).queues.keys().cloned().collect();
        keys.retain(|k| k.project == project && k.stage == stage && !self.must_wait(k));
        for key in keys {
            // Not in the head of the loop: the lock would stay through all writes.
            let queued = lock(&self.inner).queues.remove(&key).unwrap_or_default();
            for q in queued {
                let said = self.note(project, stage, q.chat.as_deref(), notes::cancelled_message(&key.agent));
                result = result.and(said);
            }
        }
        result
    }

    /// Takes held runs out of the list and writes in the chat of each one why it does not start.
    /// An error does not stop the rest: the first one comes back at the end.
    fn drop_held(&self, which: impl Fn(&RunInfo) -> bool, why: impl Fn(&RunInfo) -> String) -> Result<(), EngineError> {
        let dropped: Vec<RunInfo> = {
            let mut inner = lock(&self.inner);
            let (dropped, kept): (Vec<_>, Vec<_>) =
                std::mem::take(&mut inner.held).into_iter().partition(|h| which(&h.info));
            inner.held = kept.into();
            dropped.into_iter().map(|h| h.info).collect()
        };
        let mut result = Ok(());
        for info in &dropped {
            let said = self.note(&info.project, info.stage, info.chat.as_deref(), why(info));
            result = result.and(said).and(self.second_try_lost(info));
        }
        result
    }

    /// This run does not start. When it is the second try of a score, the first reply of the round
    /// was not valid, so nothing stands behind the earlier score.
    fn second_try_lost(&self, info: &RunInfo) -> Result<(), EngineError> {
        if info.purpose == RunPurpose::Score
            && info.retry
            && self.studio.read_stage(&info.project, info.stage)?.status != StageStatus::Locked
        {
            discuss::score_round_failed(self, &info.project, info.stage)?;
        }
        Ok(())
    }

    /// Starts an ended run again: the same purpose, with the same input. A run of the person's
    /// message sends that message again, in the same conversation.
    pub fn retry_run(self: &Arc<Self>, project: &str, stage: StageKind, run_id: &str) -> Result<(), EngineError> {
        let _io = lock(&self.io);
        let run = self.find_run(project, stage, run_id)?;
        if self.studio.read_stage(project, stage)?.status == StageStatus::Locked {
            return Err(EngineError::NotAllowed(format!("{} is locked. Reopen it to start runs.", stage.label())));
        }
        let chat = run.chat.as_deref();
        let from_person = matches!(run.purpose, RunPurpose::Score | RunPurpose::Chat);
        let keeper = self.studio.read_chat_meta(project, stage, chat)?.keeper();
        let key = SessionKey { project: project.to_string(), stage, keeper, agent: run.agent.clone() };
        let busy =
            if from_person { self.must_wait(&key) } else { self.purpose_live(project, stage, chat, &run.purpose) };
        if busy {
            return Err(EngineError::NotAllowed(format!("{} is still working. Try again after that.", run.agent)));
        }
        match run.purpose {
            RunPurpose::Research { .. } | RunPurpose::QuestionResearch { .. } => {
                discuss::retry_research(self, project, stage, run.purpose)
            }
            RunPurpose::Score => {
                let text = run.asked.unwrap_or_else(|| RESCORE.to_string());
                self.start_person_run(project, stage, chat, &run.agent, text, None)
            }
            RunPurpose::Chat => {
                let old = || EngineError::NotAllowed("This run has no saved message. Send the message again.".into());
                self.start_person_run(project, stage, chat, &run.agent, run.asked.ok_or_else(old)?, None)
            }
            RunPurpose::ChatBrief => {
                self.start_brief(project, stage, &self.studio.read_chat_meta(project, stage, chat)?)
            }
            RunPurpose::FeatureList => {
                self.check_list_open(project)?;
                feature_lock::start_feature_list(self, project, run.asked.as_deref().unwrap_or_default())
            }
        }
    }

    /// Reads the start of a run in the chats of 1 stage. An id that stands there twice is refused:
    /// the thread is shared, and the person must get the run that they see.
    fn find_run(&self, project: &str, stage: StageKind, run_id: &str) -> Result<RunToRetry, EngineError> {
        let mut found = vec![];
        let threads = self.chat_threads(project, stage)?;
        for (chat, entries) in &threads {
            // The messages that the person can see. A score in Main answers every shared chat.
            let shows = |c: &ChatMeta| c.id == chat.id || (chat.is_main() && c.memory == Memory::Shared);
            let shown: Vec<(&str, &str)> = threads
                .iter()
                .filter(|(c, _)| shows(c))
                .flat_map(|(_, entries)| entries)
                .filter_map(|e| match e {
                    ThreadEntry::Person { to_agent: Some(to), text, .. } => Some((to.as_str(), message_body(text))),
                    _ => None,
                })
                .collect();
            // The last message to each agent: a second try after a bad reply has none of its own.
            let mut last_asked: HashMap<(&str, &str), &str> = HashMap::new();
            for entry in entries {
                let ThreadEntry::RunStarted { run_id: id, agent, purpose, asked, .. } = entry else { continue };
                if let Some(text) = asked {
                    last_asked.insert((agent, purpose.key()), text);
                }
                if id == run_id {
                    // Only a message that a chat shows to the person, whole and to this agent, is sent again.
                    let asked = last_asked.get(&(agent.as_str(), purpose.key())).copied();
                    let asked = asked.filter(|a| !a.trim().is_empty() && shown.contains(&(agent.as_str(), a)));
                    found.push(RunToRetry {
                        chat: chat.place().map(str::to_string),
                        agent: agent.clone(),
                        purpose: purpose.clone(),
                        asked: asked.map(str::to_string),
                    });
                }
            }
        }
        match (found.pop(), found.is_empty()) {
            (Some(run), true) => Ok(run),
            _ => Err(EngineError::NotAllowed("This run is not in the thread of this stage.".into())),
        }
    }

    /// The app closes. Stops every live run and waits until each one is recorded as interrupted;
    /// the thread then offers to start it again. Call it off the async runtime.
    pub fn cancel_all(&self) {
        {
            // Every start holds `io`, so no run is between its check of `closing` and the live list.
            let _io = lock(&self.io);
            {
                let mut inner = lock(&self.inner);
                inner.closing = true;
                inner.live.values().for_each(|r| r.canceller.cancel());
            }
            // They live in memory only.
            if let Err(e) = self.drop_held(|_| true, notes::closed) {
                self.notice(format!("Could not write that a waiting run did not start: {e}"));
            }
        }
        let until = Instant::now() + CLOSE_WAIT;
        while !lock(&self.inner).live.is_empty() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        // The last run left the list before its record was written; the record holds this lock.
        drop(lock(&self.io));
    }

    pub fn cancel_run(&self, run_id: &str) {
        if let Some(run) = lock(&self.inner).live.get(run_id) {
            run.canceller.cancel();
        }
    }

    /// The runs of all projects that wait for the usage limit. They live in memory only.
    pub fn waiting_runs(&self) -> usize {
        lock(&self.inner).held.len()
    }

    pub fn live_run_ids(&self) -> HashSet<String> {
        lock(&self.inner).live.keys().cloned().collect()
    }

    pub fn list_projects(&self) -> Result<Vec<ProjectSummary>, EngineError> {
        let mut out = Vec::new();
        for config in self.studio.list_projects()? {
            let stages = StageKind::ALL
                .iter()
                .map(|&s| Ok((s, self.studio.read_stage(&config.slug, s)?)))
                .collect::<Result<Vec<_>, StoreError>>();
            match stages {
                Ok(stages) => out.push(ProjectSummary { config, stages }),
                Err(e) if e.refused() => {} // Home names it, and the others stay
                Err(e) => return Err(e.into()),
            }
        }
        Ok(out)
    }

    /// XP, streak and badges over the events of all projects. It reads every event file, so call it
    /// away from the UI thread.
    pub fn progress(&self) -> Result<sdp_core::game::Progress, EngineError> {
        let mut projects = vec![];
        for config in self.studio.list_projects()? {
            let (events, closed) = sdp_core::read_events(&self.studio.project_dir(&config.slug));
            for file in closed {
                if lock(&self.inner).closed_files.insert(file.clone()) {
                    let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
                    self.notice(format!("Could not read {name} of {}. Its events do not count.", config.name));
                }
            }
            projects.push((config.slug, events));
        }
        Ok(sdp_core::game::progress(projects, chrono::Local::now().fixed_offset()))
    }

    /// Reads what the app rules (`sdp_core::flow`) need for one project.
    pub(crate) fn flow_data(&self, project: &str) -> Result<FlowData, EngineError> {
        self.flow_with(project, self.runs(project)?)
    }

    fn flow_with(&self, project: &str, runs: Vec<RunBrief>) -> Result<FlowData, EngineError> {
        let cfg = self.studio.read_project(project)?;
        let mut stages = BTreeMap::new();
        for stage in StageKind::ALL {
            stages.insert(stage, self.studio.read_stage(project, stage)?);
        }
        let review = discuss::read_review(self, project, StageKind::Discuss)?;
        let researched = discuss::researched(self, project, StageKind::Discuss, review.as_ref())?;
        let web_answers = discuss::web_answers(self, project, StageKind::Discuss, review.as_ref())?;
        Ok(FlowData {
            cfg,
            stages,
            review,
            researched,
            estimate: feature_lock::read_estimate(self, project)?,
            answered: discuss::answered(self, project, StageKind::Discuss)?,
            web_answers,
            runs,
            limit: self.limit(),
            paused: self.paused_count(project),
        })
    }

    /// Every run of a project: stage by stage, chat by chat (Main first), each chat in start order.
    /// The held runs come last.
    pub fn runs(&self, project: &str) -> Result<Vec<RunBrief>, EngineError> {
        Ok(self.run_records(project)?.0.into_iter().map(|r| r.brief).collect())
    }

    /// `runs`, with the times and the numbers of each run, and the chats that cannot be read.
    fn run_records(&self, project: &str) -> Result<(Vec<RunRecord>, office::BrokenChats), EngineError> {
        let live: HashMap<String, bool> =
            lock(&self.inner).live.iter().map(|(id, r)| (id.clone(), r.spawned)).collect();
        let ids: HashSet<String> = live.keys().cloned().collect();
        let (mut out, mut broken) = (vec![], vec![]);
        for stage in StageKind::ALL {
            let (threads, names) = self.threads_and_broken(project, stage)?;
            broken.extend(names.into_iter().map(|name| (stage, name)));
            let items = threads.into_iter().flat_map(|(chat, entries)| {
                let chat = chat.place().map(str::to_string);
                fold_thread(&entries, &ids).into_iter().map(move |item| (chat.clone(), item))
            });
            for (chat, item) in items {
                let ThreadItem::Run(run) = item else { continue };
                let state = match run.state {
                    RunState::Running if live.get(&run.run_id) == Some(&false) => RunDot::Waiting,
                    RunState::Running => RunDot::Running,
                    RunState::Ended(RunStatus::Done) => RunDot::Done,
                    RunState::Ended(RunStatus::Failed) => RunDot::Failed,
                    RunState::Ended(RunStatus::Cancelled) => RunDot::Cancelled,
                    RunState::Ended(RunStatus::Interrupted) => RunDot::Interrupted,
                };
                let started = office::made_at(&run.run_id).unwrap_or(run.started);
                let (ended, level, model, usage) = (run.ended, run.level, run.model, run.usage);
                let brief = RunBrief {
                    run_id: run.run_id,
                    stage,
                    chat: chat.clone(),
                    agent: run.agent,
                    purpose: run.purpose,
                    state,
                };
                out.push(RunRecord { brief, held: false, started, ended, level, model, usage });
            }
        }
        out.extend(lock(&self.inner).held.iter().filter(|h| h.info.project == project).map(|h| RunRecord {
            brief: RunBrief {
                run_id: h.info.run_id.clone(),
                stage: h.info.stage,
                chat: h.info.chat.clone(),
                agent: h.info.agent.clone(),
                purpose: h.info.purpose.clone(),
                state: RunDot::Waiting,
            },
            held: true,
            started: office::made_at(&h.info.run_id).unwrap_or_else(Utc::now),
            ended: None,
            level: Some(h.info.level),
            model: Some(h.info.model.clone()),
            usage: None,
        }));
        Ok((out, broken))
    }

    /// What to do next in a stage.
    pub fn next_steps(&self, project: &str, stage: StageKind) -> Result<Vec<Step>, EngineError> {
        Ok(sdp_core::next_steps(stage, &self.flow_data(project)?.input()))
    }

    /// Where a project stands: its stages, its live runs, and what waits for the person.
    pub fn summary(&self, project: &str) -> Result<Summary, EngineError> {
        let flow = self.flow_data(project)?;
        Ok(sdp_core::summary(&flow.input(), active_stage(&flow.stages), self.cost_today(project)?))
    }

    pub fn stage_view(&self, project: &str, stage: StageKind) -> Result<StageView, EngineError> {
        let thread = fold_thread(&self.studio.read_thread(project, stage)?, &self.live_run_ids());
        let flow = self.flow_data(project)?;
        let gate = sdp_core::gate(stage, &flow.input());
        let estimate = flow.estimate.clone().filter(|_| stage == StageKind::FeatureLock);
        let (review, web_answers, answered) = if stage == StageKind::Discuss {
            (flow.review, flow.web_answers, flow.answered)
        } else {
            (None, BTreeMap::new(), BTreeSet::new())
        };
        Ok(StageView {
            state: self.studio.read_stage(project, stage)?,
            gate,
            thread,
            review,
            estimate,
            web_answers,
            answered,
            inputs: self.studio.list_files(project, stage, "inputs")?,
            artifacts: self.studio.list_files(project, stage, "artifacts")?,
            next_state: stage.next().map(|n| self.studio.read_stage(project, n)).transpose()?,
            researched: if stage == StageKind::Discuss { flow.researched } else { 0 },
            held: lock(&self.inner).held.iter().filter(|h| h.info.in_stage(project, stage)).count(),
        })
    }

    /// The live runs of a stage, in all of its chats.
    pub fn live_runs(&self, project: &str, stage: StageKind) -> usize {
        lock(&self.inner).live.values().filter(|r| r.info.project == project && r.info.stage == stage).count()
    }

    /// A person locks a stage whose gate passed. The hashes let later stages see what changed.
    pub fn lock(&self, project: &str, stage: StageKind) -> Result<StageState, EngineError> {
        let _io = lock(&self.io);
        if self.live_runs(project, stage) > 0 {
            return Err(EngineError::NotAllowed("runs still live".to_string()));
        }
        let mut input_hashes = std::collections::BTreeMap::new();
        for sub in ["inputs", "artifacts"] {
            for f in self.studio.list_files(project, stage, sub)? {
                let path = self.studio.stage_dir(project, stage).join(sub).join(&f);
                input_hashes.insert(format!("{sub}/{f}"), hash_file(&path).map_err(StoreError::from)?);
            }
        }
        let before = self.studio.read_stage(project, stage)?;
        // The stored status can be older than the files (a sync, a hand edit): check the gate again.
        if before.status == StageStatus::GatePassed {
            let report = sdp_core::gate(stage, &self.flow_data(project)?.input());
            if !report.passed {
                let dropped = StageAction::GateResult { passed: false, score: before.score };
                if let Ok(state) = apply(&before, dropped, &NO_CTX) {
                    self.set_stage(project, stage, &state)?;
                }
                let missing: Vec<&str> = report
                    .checks
                    .iter()
                    .filter(|c| !c.ok)
                    .map(|c| if c.needs.is_empty() { c.label.as_str() } else { c.needs.as_str() })
                    .collect();
                let text = format!("The gate does not pass now. Needs: {}.", missing.join(", "));
                return Err(EngineError::NotAllowed(text));
            }
        }
        let action = StageAction::Lock { by: self.author.clone(), at: Utc::now(), input_hashes };
        let after = apply(&before, action, &NO_CTX)?;
        let mut data = json!({ "version": after.version });
        if stage == StageKind::Discuss {
            // The badges read these facts from the event alone.
            let flow = self.flow_data(project)?;
            let questions: Vec<&str> = flow.review.iter().flat_map(|r| &r.questions).map(|q| q.id.as_str()).collect();
            let known = |id: &&String| questions.contains(&id.as_str()) || flow.answered.contains(*id);
            data["score"] = json!(after.score);
            data["open_questions"] = json!(questions.iter().filter(|id| !flow.answered.contains(**id)).count());
            data["web_answers"] = json!(flow.web_answers.keys().filter(known).collect::<Vec<_>>());
        }
        self.set_stage(project, stage, &after)?;
        // A held run would change the files that the lock keeps.
        // The stage is locked already: an error in a chat must not stop the record of the lock.
        if let Err(e) = self.drop_waiting(project, stage, notes::locked) {
            self.notice(format!("Could not write that a waiting run did not start: {e}"));
        }
        if let Err(e) = self.note(project, stage, None, sdp_core::locked_note(&self.author, after.version)) {
            self.notice(format!("Could not write the lock to the chat: {e}"));
        }
        self.event(project, stage, None, EventKind::StageLocked, data);
        self.event(project, stage, None, EventKind::WaitingOnPerson, json!({ "phase": "end" }));
        let message = format!("Lock {} v{} ({project})", stage.dir_name(), after.version);
        self.commit(&Path::new("projects").join(project), &message);
        Ok(after)
    }

    /// A person unlocks a locked stage and says why. Later stages that have started go Stale.
    pub fn reopen(&self, project: &str, stage: StageKind, reason: &str) -> Result<StageState, EngineError> {
        let reason = reason.trim();
        if reason.is_empty() {
            return Err(EngineError::NotAllowed("Give a reason to unlock.".to_string()));
        }
        let _io = lock(&self.io);
        let before = self.studio.read_stage(project, stage)?;
        let feature_lock_locked =
            self.studio.read_stage(project, StageKind::FeatureLock)?.status == StageStatus::Locked;
        let after =
            apply(&before, StageAction::Reopen { by: self.author.clone() }, &MachineCtx { feature_lock_locked })?;
        self.set_stage(project, stage, &after)?;
        let mut states = std::collections::BTreeMap::new();
        for kind in StageKind::ALL {
            states.insert(kind, self.studio.read_stage(project, kind)?);
        }
        for later in stages_to_mark_stale(stage, &states) {
            let stale = apply(&states[&later], StageAction::MarkStale, &NO_CTX)?;
            self.set_stage(project, later, &stale)?;
            self.event(project, later, None, EventKind::StageStale, json!({ "because": stage.dir_name() }));
        }
        self.note(project, stage, None, sdp_core::unlocked_note(&self.author, reason))?;
        let data = json!({ "reason": reason, "version": after.version });
        self.event(project, stage, None, EventKind::StageReopened, data);
        if stage == StageKind::Discuss {
            // Nothing changed yet, so the old score and research may pass the gate again.
            let review = discuss::read_review(self, project, stage)?;
            discuss::update_gate(self, project, stage, review.as_ref())?;
        }
        let message = format!("Reopen {} v{} ({project})\n\n{reason}", stage.dir_name(), after.version);
        self.commit(&Path::new("projects").join(project), &message);
        Ok(self.studio.read_stage(project, stage)?)
    }

    /// Carries the files of a locked stage into the next stage and starts it. In Feature Lock an
    /// agent then writes the feature list by itself.
    pub fn pass_to_next(self: &Arc<Self>, project: &str, stage: StageKind) -> Result<StageKind, EngineError> {
        let _io = lock(&self.io);
        if self.studio.read_stage(project, stage)?.status != StageStatus::Locked {
            return Err(EngineError::NotAllowed(format!("Lock {} before you pass it on.", stage.label())));
        }
        let next =
            stage.next().ok_or_else(|| EngineError::NotAllowed(format!("{} is the last stage.", stage.label())))?;
        let next_before = self.studio.read_stage(project, next)?;
        if !matches!(next_before.status, StageStatus::NotStarted | StageStatus::Stale) {
            return Err(EngineError::NotAllowed(format!("{} has already started.", next.label())));
        }
        // A run that still reads the earlier inputs would write over the new list.
        if self.purpose_live(project, next, None, &RunPurpose::FeatureList) {
            let text = "The earlier feature list is still being written. Wait for it, or stop the run.";
            return Err(EngineError::NotAllowed(text.to_string()));
        }
        let from = format!("from-{}", stage.dir_name());
        let mut files = self.studio.list_files(project, stage, "artifacts")?;
        // Nobody may have checked a web answer. The checked ones are in inputs/answers.md.
        files.retain(|f| !f.starts_with("answers/"));
        for f in &files {
            let bytes = self.studio.read_artifact(project, stage, f)?.unwrap_or_default();
            self.studio.write_input(project, next, &format!("{from}/{f}"), &bytes)?;
        }
        // The plan and the answers are inputs; the next stage needs them as much as the results.
        let inputs = self.studio.list_files(project, stage, "inputs")?;
        for f in &inputs {
            let bytes = self.studio.read_input(project, stage, f)?.unwrap_or_default();
            self.studio.write_input(project, next, &format!("{from}/inputs/{f}"), &bytes)?;
        }
        let next_after = apply(&next_before, StageAction::Start, &NO_CTX)?;
        self.set_stage(project, next, &next_after)?;
        self.event(project, next, None, EventKind::StageEntered, json!({ "from": stage.dir_name() }));
        let text = format!("Inputs from {} copied: {} files.", stage.label(), files.len() + inputs.len());
        self.note(project, next, None, text)?;
        self.note(project, stage, None, sdp_core::passed_note(next))?;
        let message = format!("Pass {} → {} ({project})", stage.dir_name(), next.dir_name());
        self.commit(&Path::new("projects").join(project), &message);
        if next == StageKind::FeatureLock
            && let Err(e) = feature_lock::start_feature_list(self, project, "")
        {
            // The stage is open all the same; the next step offers to start the run.
            self.note(project, next, None, format!("The feature list could not start: {e}"))?;
        }
        Ok(next)
    }

    // ---- runs ----

    /// A run with this purpose is live, or it waits for the usage limit.
    fn purpose_live(&self, project: &str, stage: StageKind, chat: Option<&str>, purpose: &RunPurpose) -> bool {
        self.any_run(|i| {
            (i.project.as_str(), i.stage, i.chat.as_deref(), &i.purpose) == (project, stage, chat, purpose)
        })
    }

    /// A conversation with a run that is live, or that waits for the usage limit, takes no second run.
    fn session_busy(&self, key: &SessionKey) -> bool {
        self.any_run(|i| i.talks() && i.key() == *key)
    }

    /// The next message of this conversation cannot go now. The first run of a fork copies the
    /// conversation of the first chat, so it waits for that one too.
    fn must_wait(&self, key: &SessionKey) -> bool {
        let writes = |i: &RunInfo, id: &str| !matches!(i.session, SessionMode::Fork { .. }) && i.session.id() == id;
        self.session_busy(key) || self.fork_source(key).is_some_and(|id| self.any_run(|i| i.talks() && writes(i, &id)))
    }

    /// Live, or held for the usage limit.
    fn any_run(&self, which: impl Fn(&RunInfo) -> bool) -> bool {
        let inner = lock(&self.inner);
        inner.live.values().any(|r| which(&r.info)) || inner.held.iter().any(|h| which(&h.info))
    }

    /// The conversation that the next run of this key would copy. None: it has its own, or none.
    fn fork_source(&self, key: &SessionKey) -> Option<String> {
        let keeper = key.keeper.as_deref()?;
        let mut chat = self.studio.read_chat_meta(&key.project, key.stage, Some(keeper)).ok()?;
        chat.forks.remove(&key.agent).filter(|_| !chat.sessions.contains_key(&key.agent))
    }

    /// A run for a person's message: the stage lead scores in Discuss, anyone else chats.
    /// A score shows in Main, whatever chat asked for it.
    fn start_person_run(
        self: &Arc<Self>,
        project: &str,
        stage: StageKind,
        chat: Option<&str>,
        agent: &str,
        text: String,
        model: Option<ModelChoice>,
    ) -> Result<(), EngineError> {
        let cfg = self.studio.read_project(project)?;
        let mut chat = self.studio.read_chat_meta(project, stage, chat)?;
        let session = self.session_for(project, stage, &mut chat, agent)?;
        let purpose = person_purpose(&cfg, stage, &chat, agent);
        let mut message = format!("{text}{}", self.inputs_listing(project, stage)?);
        if purpose == RunPurpose::Score {
            let round = discuss::score_round(self, project, stage)?;
            message.push_str(&format!("\n\nThis is score round {round}. New question ids start with r{round}-q."));
        }
        let (level, run_model, fallback) = self.model_for(&cfg, stage, agent, &purpose, model.clone());
        let info = RunInfo {
            run_id: new_run_id(),
            project: project.to_string(),
            stage,
            chat: chat.place().filter(|_| purpose != RunPurpose::Score).map(str::to_string),
            keeper: chat.keeper(),
            agent: agent.to_string(),
            level,
            model: run_model,
            fallback,
            purpose,
            session,
            retry: false,
            person: Some((text, model)),
            question: None,
            answered: BTreeSet::new(),
            by_app: false,
        };
        self.start_run(info, message, ToolPolicy::ReadOnly, Some(self.studio.stage_dir(project, stage)))
    }

    fn start_run(
        self: &Arc<Self>,
        mut info: RunInfo,
        message: String,
        policy: ToolPolicy,
        cwd: Option<PathBuf>,
    ) -> Result<(), EngineError> {
        if lock(&self.inner).closing {
            return self.second_try_lost(&info);
        }
        if let Some(at) = self.limit_reset() {
            return self.hold_run(Held { info, message, policy, cwd }, at);
        }
        // A second try goes on with what the first one read.
        if info.purpose == RunPurpose::Score && !info.retry {
            info.answered = discuss::answered(self, &info.project, info.stage)?;
        }
        let (cfg, limits) = (self.studio.read_project(&info.project)?, self.limits());
        let def = self.library.get(&info.agent).ok_or_else(|| EngineError::UnknownAgent(info.agent.clone()))?;
        let instructions = match info.purpose {
            RunPurpose::Score => discuss::score_instructions(),
            RunPurpose::Research { .. } => include_str!("../prompts/research.md").to_string(),
            RunPurpose::QuestionResearch { .. } => include_str!("../prompts/question_research.md").to_string(),
            RunPurpose::ChatBrief => include_str!("../prompts/chat_brief.md").to_string(),
            RunPurpose::FeatureList => include_str!("../prompts/feature_list.md").to_string(),
            RunPurpose::Chat => {
                let gate = sdp_core::gate(info.stage, &self.flow_data(&info.project)?.input());
                format!("{}\n{}", include_str!("../prompts/chat.md"), sdp_core::gate_brief(info.stage, &gate))
            }
        };
        let run_dir = self.studio.project_dir(&info.project).join("runs").join(&info.run_id);
        let spec = RunSpec {
            run_id: info.run_id.clone(),
            model: Some(info.model.clone()),
            system_prompt: compose_system_prompt(def, &instructions, &cfg.stack_brief),
            message,
            cwd: cwd.unwrap_or_else(|| run_dir.clone()),
            policy,
            timeout: limits.run_time(),
            json_schema: match info.purpose {
                RunPurpose::Score => Some(sdp_core::plan_review_schema()),
                RunPurpose::QuestionResearch { .. } => Some(sdp_core::web_answer_schema()),
                RunPurpose::FeatureList => Some(sdp_core::estimate_schema()),
                RunPurpose::Research { .. } | RunPurpose::Chat | RunPurpose::ChatBrief => None,
            },
            session: info.session.clone(),
            run_dir,
            effort: None,
            // A gate run that stops in the middle fails the round, so it has a time limit only.
            max_usd: limits.run_usd.filter(|_| !is_gate_run(&info.purpose)),
            fallback_model: info.fallback.clone(),
        };
        let started = ThreadEntry::RunStarted {
            ts: Utc::now(),
            run_id: info.run_id.clone(),
            agent: info.agent.clone(),
            purpose: info.purpose.clone(),
            level: Some(info.level),
            model: Some(info.model.clone()),
            chat: info.chat.clone(),
            asked: info.person.as_ref().map(|(text, _)| text.clone()),
        };
        self.studio.append_chat(&info.project, info.stage, info.chat.as_deref(), &started)?;
        let data = json!({ "agent": info.agent, "purpose": info.purpose });
        self.event(&info.project, info.stage, Some(&info.run_id), EventKind::RunStarted, data);

        let handle = {
            let _rt = self.cfg.rt.enter();
            self.supervisor.start(self.backend.clone(), spec)
        };
        let live = LiveRun { info: info.clone(), spawned: false, canceller: handle.canceller() };
        lock(&self.inner).live.insert(info.run_id.clone(), live);
        // After the live list: who reads the thread on this update must not see an interrupted run.
        self.tell(&info.project, info.stage, info.chat.as_deref(), started);
        let engine = self.clone();
        self.cfg.rt.spawn(async move { engine.pump(info, handle).await });
        Ok(())
    }

    /// Forwards a run's events, then finishes it on a blocking thread (file and git work).
    async fn pump(self: Arc<Self>, info: RunInfo, mut handle: RunHandle) {
        let mut last = None;
        let (mut facts, mut began, mut used) = (RunFacts::default(), Instant::now(), None);
        while let Some(ev) = handle.events.recv().await {
            let run = Some(info.run_id.as_str());
            match &ev {
                AgentEvent::Spawned { .. } => {
                    began = Instant::now();
                    if let Some(live) = lock(&self.inner).live.get_mut(&info.run_id) {
                        live.spawned = true;
                    }
                }
                AgentEvent::Init { model, session } => {
                    (facts.model, facts.session) = (Some(model.clone()), session.clone())
                }
                AgentEvent::Limit(limit) => lock(&self.inner).limit = Some(limit.clone()),
                AgentEvent::Text(t) => {
                    self.event(&info.project, info.stage, run, EventKind::AgentText, json!({ "text": t }))
                }
                AgentEvent::ToolUse { name, input } => self.event(
                    &info.project,
                    info.stage,
                    run,
                    EventKind::ToolUse,
                    json!({ "name": name, "input": input }),
                ),
                AgentEvent::Usage(u) => {
                    used = Some((u.input_tokens + u.output_tokens, u.cost_usd));
                    self.event(&info.project, info.stage, run, EventKind::Usage, json!(u))
                }
                _ => {}
            }
            if ev.is_final() {
                last = Some(ev.clone());
            }
            let update = EngineUpdate::Run {
                project: info.project.clone(),
                stage: info.stage,
                run_id: info.run_id.clone(),
                event: ev,
            };
            let _ = self.updates.send(update);
        }
        let (tokens, cost_usd) = used.unwrap_or_default();
        facts.usage = Some(RunUsage { tokens, cost_usd, duration_ms: began.elapsed().as_millis() as u64 });
        let engine = self.clone();
        let _ = tokio::task::spawn_blocking(move || engine.finish_run(info, last, facts)).await;
    }

    fn finish_run(self: &Arc<Self>, info: RunInfo, last: Option<AgentEvent>, mut facts: RunFacts) {
        if info.purpose == RunPurpose::Score && matches!(last, Some(AgentEvent::Done { .. })) {
            let cost = facts.usage.as_ref().and_then(|u| u.cost_usd).unwrap_or(0.0);
            facts.over_budget = self.over_day_budget(cost);
        }
        let _io = lock(&self.io);
        let closing = {
            let mut inner = lock(&self.inner);
            inner.live.remove(&info.run_id);
            inner.closing
        };
        let (status, text, structured) = match last {
            Some(AgentEvent::Done { result, structured }) => (RunStatus::Done, result, structured),
            Some(AgentEvent::Error(e)) if e == "cancelled" && closing => {
                (RunStatus::Interrupted, "The app closed during this run.".to_string(), None)
            }
            Some(AgentEvent::Error(e)) if e == "cancelled" => (RunStatus::Cancelled, e, None),
            Some(AgentEvent::Error(e)) => (RunStatus::Failed, e, None),
            _ => (RunStatus::Failed, "The run ended without a result.".to_string(), None),
        };
        let text = self.private.hide(&text);
        let structured = structured.map(|v| self.private.hide_in(v));
        if let Err(e) = self.finish_inner(&info, status, &text, structured, facts) {
            self.notice(format!("Could not finish run {} of {}: {e}", info.run_id, info.agent));
        }
        if closing {
            return; // The next commit of the project holds this run.
        }
        let word = match status {
            RunStatus::Done => "done",
            RunStatus::Failed => "failed",
            RunStatus::Cancelled => "cancelled",
            RunStatus::Interrupted => "interrupted",
        };
        let path = Path::new("projects").join(&info.project);
        self.commit(&path, &format!("Run {} {word} ({})", info.agent, info.project));
        if lost_session(&info, status, &text)
            && let Some((text, model)) = info.person.clone()
        {
            match self.start_person_run(&info.project, info.stage, info.chat.as_deref(), &info.agent, text, model) {
                Ok(_) => self.tell_again(&info, status),
                Err(e) => self.notice(format!("Could not send the message to {} again: {e}", info.agent)),
            }
        }
        self.start_waiting(&info.key());
    }

    fn finish_inner(
        self: &Arc<Self>,
        info: &RunInfo,
        status: RunStatus,
        text: &str,
        structured: Option<Value>,
        facts: RunFacts,
    ) -> Result<(), EngineError> {
        let structured = structured.or_else(|| discuss::review_in_text(info, status, text));
        let ended = ThreadEntry::RunEnded {
            ts: Utc::now(),
            run_id: info.run_id.clone(),
            status,
            text: text.to_string(),
            structured: structured.clone(),
            model: facts.model,
            usage: facts.usage,
        };
        // First the event: who hears the news below may read the events.
        let kind = if status == RunStatus::Done { EventKind::RunDone } else { EventKind::RunFailed };
        let mut data = json!({ "agent": info.agent, "status": status, "purpose": info.purpose });
        if info.retry {
            data["retry"] = json!(true);
        }
        self.event(&info.project, info.stage, Some(&info.run_id), kind, data);
        self.append(&info.project, info.stage, info.chat.as_deref(), ended)?;

        // A new session that never finished may not exist in the CLI; start fresh next time.
        if let SessionMode::New(id) = &info.session
            && status != RunStatus::Done
        {
            self.forget_session(info, id)?;
        }
        // A failed fork is tried again from the same point.
        if matches!(info.session, SessionMode::Fork { .. })
            && status != RunStatus::Failed
            && let Some(id) = &facts.session
        {
            self.keep_fork(info, id)?;
        }
        // A conversation the CLI no longer has can never be resumed: forget it, so the next run starts fresh.
        if lost_session(info, status, text)
            && let SessionMode::Resume(id) | SessionMode::Fork { from: id } = &info.session
        {
            self.forget_session(info, id)?;
            let next = if info.person.is_some() {
                "Sending the message again in a new conversation."
            } else {
                "The next message starts a new conversation."
            };
            let text = format!("Could not continue the earlier conversation with {}. {next}", info.agent);
            self.note(&info.project, info.stage, info.chat.as_deref(), text)?;
        }
        match &info.purpose {
            RunPurpose::Score => discuss::after_score(self, info, status, text, structured.as_ref(), facts.over_budget),
            RunPurpose::Research { feature } => discuss::after_research(self, info, feature, status, text),
            RunPurpose::QuestionResearch { question_id } => {
                discuss::after_question_research(self, info, question_id, status, text, structured.as_ref())
            }
            RunPurpose::ChatBrief => self.after_brief(info, status, text),
            RunPurpose::FeatureList => feature_lock::after_feature_list(self, info, status, text, structured.as_ref()),
            RunPurpose::Chat => Ok(()),
        }
    }

    /// A conversation is free: its next message goes, then the forks that waited to copy it.
    fn start_waiting(self: &Arc<Self>, key: &SessionKey) {
        self.start_queued(key);
        let others: Vec<SessionKey> = {
            let inner = lock(&self.inner);
            let same = |k: &&SessionKey| {
                (&k.project, k.stage, &k.agent) == (&key.project, key.stage, &key.agent) && k.keeper != key.keeper
            };
            inner.queues.iter().filter(|(_, q)| !q.is_empty()).map(|(k, _)| k).filter(same).cloned().collect()
        };
        for other in &others {
            self.start_queued(other);
        }
    }

    fn start_queued(self: &Arc<Self>, key: &SessionKey) {
        if self.must_wait(key) {
            return;
        }
        loop {
            let next = lock(&self.inner).queues.get_mut(key).and_then(VecDeque::pop_front);
            let Some(q) = next else { return };
            let chat = q.chat.as_deref();
            let started = self
                .note(&key.project, key.stage, chat, notes::sending(&key.agent))
                .and_then(|()| self.start_person_run(&key.project, key.stage, chat, &key.agent, q.text, q.model));
            match started {
                Ok(()) => return,
                // This message must not hold the ones behind it.
                Err(e) => {
                    self.notice(format!("Could not start the next message for {}: {e}", key.agent));
                    if let Err(e) = self.note(&key.project, key.stage, chat, notes::not_started(&key.agent)) {
                        self.notice(format!("Could not write to the chat: {e}"));
                    }
                }
            }
        }
    }

    // ---- helpers ----

    /// The level and the model of a run, and the model that takes over when that one is busy. An exact model
    /// name has none.
    ///
    /// A gate run takes the model of its agent in `project.toml`, or else Deep: no other choice
    /// changes it, so a score does not move because of the model. Every other run takes the first
    /// choice that is not Auto: the person's choice for this message, the agent's model in
    /// `project.toml`, the level of the purpose in Settings, the default in Settings. When all
    /// are Auto, the app decides by purpose.
    pub(crate) fn model_for(
        &self,
        cfg: &ProjectConfig,
        stage: StageKind,
        agent: &str,
        purpose: &RunPurpose,
        asked: Option<ModelChoice>,
    ) -> (Level, String, Option<String>) {
        let limits = self.limits();
        let agent_model = stage_agents(cfg, stage).iter().find(|a| a.agent == agent).and_then(|a| a.model.as_deref());
        let configured = agent_model.map(ModelChoice::parse);
        let choices = if is_gate_run(purpose) {
            vec![configured]
        } else {
            let for_purpose = limits.purpose_levels.get(purpose.key()).map(|l| ModelChoice::Level(*l));
            vec![asked, configured, for_purpose, Some(limits.default_model.clone())]
        };
        let auto = auto_level(purpose, self.limit().filter(|_| limits.lower_level_near_limit).as_ref());
        let level = match choices.into_iter().flatten().find(|c| *c != ModelChoice::Auto) {
            Some(ModelChoice::Level(level)) => level,
            Some(ModelChoice::Exact(name)) => return (claude_level(&name).unwrap_or(auto), name, None),
            _ => auto,
        };
        (level, limits.model(level), limits.fallback(level, purpose))
    }

    /// The agents have no search tools, so the message names every input file.
    fn inputs_listing(&self, project: &str, stage: StageKind) -> Result<String, EngineError> {
        let files = self.studio.list_files(project, stage, "inputs")?;
        if files.is_empty() {
            return Ok("\n\nThere are no files in inputs/ yet.".to_string());
        }
        let list: String = files.iter().map(|f| format!("\n- inputs/{f}")).collect();
        Ok(format!("\n\nFiles in inputs/ (read each one with the Read tool):{list}"))
    }

    /// The name to save an attachment under. `inputs/answers.md` is the app's record of the person's
    /// answers, so a file from outside never takes that name.
    fn attachment_name(&self, project: &str, stage: StageKind, name: &str) -> String {
        // Upper case first: a disk that ignores case also reads the long s ("ſ") as "s".
        let poses = |saved: String| saved.to_uppercase().to_lowercase() == discuss::ANSWERS_MD;
        if !sanitize_file_name(name).is_some_and(poses) {
            return name.to_string();
        }
        let inputs = self.studio.stage_dir(project, stage).join("inputs");
        let nth = |n: u32| if n == 1 { "client-answers.md".to_string() } else { format!("client-answers-{n}.md") };
        (1..).map(nth).find(|name| !inputs.join(name).exists()).expect("unbounded range")
    }

    fn next_paste_name(&self, project: &str, stage: StageKind) -> String {
        let inputs = self.studio.stage_dir(project, stage).join("inputs");
        (1..).map(|n| format!("paste-{n:03}.md")).find(|name| !inputs.join(name).exists()).expect("unbounded range")
    }

    /// Adds 1 line to a chat. None is Main.
    fn append(
        &self,
        project: &str,
        stage: StageKind,
        chat: Option<&str>,
        entry: ThreadEntry,
    ) -> Result<(), EngineError> {
        self.studio.append_chat(project, stage, chat, &entry)?;
        self.tell(project, stage, chat, entry);
        Ok(())
    }

    fn note(&self, project: &str, stage: StageKind, chat: Option<&str>, text: String) -> Result<(), EngineError> {
        // An error text can name a file with its full path.
        let text = self.private.hide(&text);
        self.append(project, stage, chat, ThreadEntry::System { ts: Utc::now(), text })
    }

    fn tell(&self, project: &str, stage: StageKind, chat: Option<&str>, entry: ThreadEntry) {
        let chat = chat.map(str::to_string);
        let _ = self.updates.send(EngineUpdate::Thread { project: project.to_string(), stage, chat, entry });
    }

    /// Say it when the new run has its start or its place in the queue. When that fails, the first result counts.
    fn tell_again(&self, info: &RunInfo, status: RunStatus) {
        let _ = self.updates.send(EngineUpdate::RunAgain { project: info.project.clone(), stage: info.stage, status });
    }

    fn set_stage(&self, project: &str, stage: StageKind, state: &StageState) -> Result<(), EngineError> {
        self.studio.write_stage(project, stage, state)?;
        let _ = self.updates.send(EngineUpdate::Stage { project: project.to_string(), stage, state: state.clone() });
        Ok(())
    }

    /// The event log is a record for the visualizer; a failed write must not stop the work.
    fn event(&self, project: &str, stage: StageKind, run_id: Option<&str>, kind: EventKind, data: Value) {
        let e = Event {
            ts: Utc::now(),
            project: project.to_string(),
            stage,
            run_id: run_id.map(str::to_string),
            kind,
            data: self.private.hide_in(data),
        };
        let _ = EventLog::new(&self.studio.project_dir(project), &self.session_id).append(&e);
    }

    fn commit(&self, path: &Path, message: &str) {
        self.note_commit(git::commit_all(&self.cfg.studio_root, path, message));
    }

    fn notice(&self, text: String) {
        let _ = self.updates.send(EngineUpdate::Notice(text));
    }
}

fn stage_agents(cfg: &ProjectConfig, stage: StageKind) -> &[AgentRef] {
    cfg.agents.get(stage.dir_name()).map_or(&[], Vec::as_slice)
}

/// A message to the Discuss lead asks for a score; every other message is chat.
/// The plan has 1 scoring conversation, so the critic of a separate chat only talks.
fn person_purpose(cfg: &ProjectConfig, stage: StageKind, chat: &ChatMeta, agent: &str) -> RunPurpose {
    let to_lead = stage_agents(cfg, stage).first().is_some_and(|a| a.agent == agent);
    let scores = stage == StageKind::Discuss && to_lead && chat.memory == Memory::Shared;
    if scores { RunPurpose::Score } else { RunPurpose::Chat }
}

fn lead(cfg: &ProjectConfig, stage: StageKind) -> Result<String, EngineError> {
    stage_agents(cfg, stage)
        .first()
        .map(|a| a.agent.clone())
        .ok_or_else(|| EngineError::UnknownAgent("lead".to_string()))
}

/// What the agent reads of a message: the text after "@name ".
fn message_body(text: &str) -> &str {
    match text.strip_prefix('@') {
        Some(rest) => rest.split_once(char::is_whitespace).map_or("", |(_, body)| body.trim_start()),
        None => text,
    }
}

/// `@x rest` goes to the one agent whose id is `x` or, in the stage, starts with `x`; anything else
/// goes to the lead. An agent from outside the stage needs its whole id.
fn route(text: &str, agents: &[AgentRef], lead: &str, library: &AgentLibrary) -> Result<(String, String), EngineError> {
    let Some(rest) = text.strip_prefix('@') else { return Ok((lead.to_string(), text.to_string())) };
    let name = rest.split(char::is_whitespace).next().unwrap_or_default();
    let body = message_body(text).to_string();
    if let Some(a) = agents.iter().find(|a| a.agent == name) {
        return Ok((a.agent.clone(), body));
    }
    if let Some(a) = library.get(name) {
        return Ok((a.id.clone(), body));
    }
    match agents.iter().filter(|a| a.agent.starts_with(name)).collect::<Vec<_>>().as_slice() {
        [a] if !name.is_empty() => Ok((a.agent.clone(), body)),
        _ => Err(EngineError::UnknownAgent(name.to_string())),
    }
}

/// Thread notes for messages that wait for a busy agent. They are the only record of the
/// in-memory queue that survives the app closing, so their wording is parsed back.
mod notes {
    const WAITING: (&str, &str) = ("Waiting for ", " to finish. This message is sent after that.");
    const SENDING: (&str, &str) = ("Sending the waiting message to ", ".");
    const NOT_SENT: (&str, &str) = ("Not sent to ", ": the app closed before it was free. Send the message again.");
    const CANCELLED: (&str, &str) = ("Cancelled: the waiting message to ", " is not sent.");

    pub fn waiting(agent: &str) -> String {
        format!("{}{agent}{}", WAITING.0, WAITING.1)
    }
    pub fn sending(agent: &str) -> String {
        format!("{}{agent}{}", SENDING.0, SENDING.1)
    }
    pub fn not_sent(agent: &str) -> String {
        format!("{}{agent}{}", NOT_SENT.0, NOT_SENT.1)
    }
    /// Comes after a "sending" note, which ended the wait.
    pub fn not_started(agent: &str) -> String {
        format!("Not sent to {agent}: the run could not start. Send the message again.")
    }
    pub fn cancelled(agent: &str) -> String {
        format!("Cancelled: the waiting run of {agent} does not start.")
    }
    pub fn cancelled_message(agent: &str) -> String {
        format!("{}{agent}{}", CANCELLED.0, CANCELLED.1)
    }
    pub fn over_budget(agent: &str) -> String {
        format!("The waiting run of {agent} does not start: today's budget is used up. You can start it with a click.")
    }
    pub fn plan_open(agent: &str) -> String {
        format!("Discuss is open again. The waiting run of {agent} does not start.")
    }
    /// The app closes while this run waits for the usage limit.
    pub fn closed(run: &super::RunInfo) -> String {
        let next = if run.talks() { "Send the message again." } else { "Start it again." };
        format!("The app closed before the usage limit reset. The run of {} did not start. {next}", run.agent)
    }
    pub fn locked(agent: &str) -> String {
        format!("The stage is locked. The waiting run of {agent} does not start.")
    }
    fn agent_in<'a>(text: &'a str, (pre, post): (&str, &str)) -> Option<&'a str> {
        text.strip_prefix(pre)?.strip_suffix(post)
    }
    pub fn waiting_agent(text: &str) -> Option<&str> {
        agent_in(text, WAITING)
    }
    /// The agent of a "sending", "not sent" or "cancelled" note: each ends one wait.
    pub fn resolved_agent(text: &str) -> Option<&str> {
        [SENDING, NOT_SENT, CANCELLED].into_iter().find_map(|note| agent_in(text, note))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bad reply came in just before the app closed: no second try starts, and nothing stands
    /// behind the earlier score.
    #[test]
    fn a_score_retry_at_quit_fails_the_round() {
        let dir = tempfile::tempdir().unwrap();
        let (root, agents) = (dir.path().join("studio"), dir.path().join("agents"));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&agents).unwrap();
        for args in [&["init", "-q"][..], &["config", "commit.gpgsign", "false"]] {
            assert!(std::process::Command::new("git").arg("-C").arg(&root).args(args).status().unwrap().success());
        }
        let rt = tokio::runtime::Runtime::new().unwrap();
        let cfg = EngineConfig {
            studio_root: root,
            agents_dir: agents,
            claude_program: dir.path().join("none"),
            limits: RunLimits::default(),
            rt: rt.handle().clone(),
        };
        let engine = Engine::new(cfg, tokio::sync::mpsc::unbounded_channel().0).unwrap();
        engine.create_project(ProjectConfig::new("Acme", "Acme", sdp_core::Track::Fixed)).unwrap();
        let info = RunInfo {
            run_id: new_run_id(),
            project: "acme".into(),
            stage: StageKind::Discuss,
            chat: None,
            keeper: None,
            agent: "critic".into(),
            purpose: RunPurpose::Score,
            session: SessionMode::New("s".into()),
            level: Level::Deep,
            model: "opus".into(),
            fallback: None,
            retry: true,
            person: None,
            question: None,
            answered: BTreeSet::new(),
            by_app: false,
        };
        lock(&engine.inner).closing = true;
        engine.start_run(info, String::new(), ToolPolicy::ReadOnly, None).unwrap();
        assert!(engine.studio.read_stage("acme", StageKind::Discuss).unwrap().score_failed);
    }
}
