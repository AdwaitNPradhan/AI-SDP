//! What Settings puts on a run (model, time, money, places), the day budget, and the problems with git that the
//! person must fix.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use chrono::{Days, Local, NaiveDate};
use sdp_core::{Level, ModelChoice, RunPurpose, StageKind, StageStatus, ThreadEntry, is_gate_run};

use super::{Engine, EngineError, EngineUpdate, discuss, lock};
use crate::{CommitOutcome, GitError, PushProblem, claude_model, push_checked, remote};

const PUSH_TIME: Duration = Duration::from_secs(60);

/// The settings of the next runs. A live run keeps the ones that it started with.
#[derive(Debug, Clone, PartialEq)]
pub struct RunLimits {
    pub max_parallel: usize,
    /// What a run gets when nothing else chooses its model. Auto: the app decides by purpose.
    pub default_model: ModelChoice,
    /// A level for one purpose (`RunPurpose::key`), from Settings.
    pub purpose_levels: BTreeMap<String, Level>,
    /// The model names of Fast, Balanced and Deep.
    pub level_models: [String; 3],
    /// A run goes on with the next lower level when its model is busy. Never a gate run.
    pub busy_fallback: bool,
    pub run_minutes: u32,
    pub run_usd: Option<f64>,
    /// At this cost of today, the research that the app starts by itself waits for a click.
    pub day_pause_usd: Option<f64>,
    /// Question research runs that 1 score may start.
    pub question_research_max: u8,
    /// Near the usage limit, Auto goes 1 level down.
    pub lower_level_near_limit: bool,
}

impl Default for RunLimits {
    fn default() -> Self {
        RunLimits {
            max_parallel: 4,
            default_model: ModelChoice::Auto,
            purpose_levels: BTreeMap::new(),
            level_models: Level::ALL.map(|level| claude_model(level).to_string()),
            busy_fallback: false,
            run_minutes: 30,
            run_usd: None,
            day_pause_usd: None,
            question_research_max: 5,
            lower_level_near_limit: true,
        }
    }
}

impl RunLimits {
    pub(super) fn model(&self, level: Level) -> String {
        self.level_models[level as usize].clone()
    }

    /// The model that takes over when the model of this level is busy.
    pub(super) fn fallback(&self, level: Level, purpose: &RunPurpose) -> Option<String> {
        let allowed = self.busy_fallback && !is_gate_run(purpose);
        // The CLI refuses a fallback that is the model itself. So Fast has none.
        allowed.then(|| self.model(level.lower())).filter(|model| *model != self.model(level))
    }

    pub(super) fn run_time(&self) -> Duration {
        Duration::from_secs(u64::from(self.run_minutes) * 60)
    }
}

/// A problem that the person must fix outside the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineProblem {
    /// Git has no name or no email, so it refuses every commit.
    GitIdentity,
    /// Another commit error.
    Commit { first_line: String, details: String },
    /// `studio.toml` cannot be used. The text says why.
    StudioFile(String),
}

/// Why research waits for a click.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Why {
    /// Today's cost passed the budget.
    Budget,
    /// Its start failed.
    NotStarted,
}

/// Research that waits for a click. The click reads the latest review again, so the message of the run is not
/// kept here.
#[derive(Debug)]
pub(super) struct Paused {
    project: String,
    stage: StageKind,
    purpose: RunPurpose,
    why: Why,
}

impl Engine {
    /// What the next runs get.
    pub fn limits(&self) -> RunLimits {
        lock(&self.limits).clone()
    }

    /// For the next runs. A live run keeps its model, its time and its dollar limit.
    pub fn set_limits(&self, limits: RunLimits) {
        self.supervisor.set_max_parallel(limits.max_parallel);
        *lock(&self.limits) = limits;
    }

    pub fn studio_root(&self) -> &Path {
        &self.cfg.studio_root
    }

    /// Blocking (network): call it off the UI thread. Runs outside the io lock so agent runs keep going.
    pub fn push_to_team(&self) -> Result<(), PushProblem> {
        push_checked(&self.cfg.studio_root, PUSH_TIME)
    }

    /// The cost and the number of the runs that ended on each of the last days (local dates), over all projects.
    /// Today is first, and a day with no run is in the list. A chat that cannot be read counts as no cost: 1 broken
    /// file from a sync must not pause the research of every project.
    /// Reads every thread: call it off the UI thread, and never while the io lock is held.
    pub fn cost_of_days(&self, days: u32) -> Result<Vec<(NaiveDate, f64, usize)>, EngineError> {
        let today = Local::now().date_naive();
        let mut out: Vec<_> = (0..u64::from(days)).map(|ago| (today - Days::new(ago), 0.0, 0)).collect();
        // The runs of a project with a broken `project.toml` still count.
        for (slug, _) in self.studio.each_project()? {
            for stage in StageKind::ALL {
                let threads = self.chat_threads(&slug, stage).unwrap_or_default();
                for entry in threads.into_iter().flat_map(|(_, entries)| entries) {
                    let ThreadEntry::RunEnded { ts, usage, .. } = entry else { continue };
                    let date = ts.with_timezone(&Local).date_naive();
                    if let Some((_, cost, runs)) = out.iter_mut().find(|(day, ..)| *day == date) {
                        *cost += usage.and_then(|u| u.cost_usd).unwrap_or(0.0);
                        *runs += 1;
                    }
                }
            }
        }
        Ok(out)
    }

    // ---- the day budget ----

    /// Today's cost, with the cost of a run that is not written yet, is at the budget or over it. A studio that
    /// cannot be read counts as over: the person can still start the runs with a click.
    /// Slow: call it before the code takes the io lock.
    pub(super) fn over_day_budget(&self, not_written: f64) -> bool {
        let Some(max) = self.limits().day_pause_usd else { return false };
        !self.cost_of_days(1).is_ok_and(|days| days.iter().all(|(_, cost, _)| *cost + not_written < max))
    }

    /// Puts research on the list that waits for a click, or takes it off (None), because it starts now.
    /// True: it was on the list before.
    pub(super) fn pause_research(
        &self,
        project: &str,
        stage: StageKind,
        purpose: &RunPurpose,
        why: Option<Why>,
    ) -> bool {
        let mut inner = lock(&self.inner);
        let before = inner.paused.len();
        inner.paused.retain(|p| !(p.project == project && p.stage == stage && p.purpose == *purpose));
        let was_there = inner.paused.len() < before;
        if let Some(why) = why {
            inner.paused.push(Paused { project: project.to_string(), stage, purpose: purpose.clone(), why });
        }
        was_there
    }

    /// A new score decides again what research the project needs. A locked stage needs none.
    pub(super) fn forget_paused(&self, project: &str, stage: StageKind) {
        lock(&self.inner).paused.retain(|p| !(p.project == project && p.stage == stage));
    }

    /// For the engine that replaces `old`: the research that waits for a click goes on here. Gives the number of runs
    /// that stay behind, because this engine has another studio folder.
    pub fn take_paused(&self, old: &Engine) -> usize {
        let paused = std::mem::take(&mut lock(&old.inner).paused);
        if self.cfg.studio_root != old.cfg.studio_root {
            return paused.len();
        }
        lock(&self.inner).paused = paused;
        0
    }

    fn paused(&self, project: &str) -> Vec<(StageKind, RunPurpose)> {
        let inner = lock(&self.inner);
        inner.paused.iter().filter(|p| p.project == project).map(|p| (p.stage, p.purpose.clone())).collect()
    }

    /// How many wait for a click, and how many of them could not start.
    pub(super) fn paused_count(&self, project: &str) -> (usize, usize) {
        let inner = lock(&self.inner);
        let mine = || inner.paused.iter().filter(|p| p.project == project);
        (mine().count(), mine().filter(|p| p.why == Why::NotStarted).count())
    }

    /// The person starts the research that waits for a click. It waits for the io lock: call it off the UI thread.
    pub fn start_held(self: &Arc<Self>, project: &str) -> Result<(), EngineError> {
        let _io = lock(&self.io);
        for (stage, purpose) in self.paused(project) {
            // A sync can lock the stage: its files are fixed.
            if self.studio.read_stage(project, stage)?.status == StageStatus::Locked {
                self.forget_paused(project, stage);
                let text = format!("{} is locked. Reopen it to start runs.", stage.label());
                return Err(EngineError::NotAllowed(text));
            }
            match discuss::retry_research(self, project, stage, purpose.clone()) {
                // For example, the person answered the question in the meantime.
                Err(EngineError::NotAllowed(_)) => _ = self.pause_research(project, stage, &purpose, None),
                started => started?,
            }
        }
        Ok(())
    }

    // ---- problems ----

    /// What stops the commits now. None after a commit that worked.
    pub fn commit_problem(&self) -> Option<EngineProblem> {
        lock(&self.inner).commit_problem.clone()
    }

    /// Tells the app about a problem 1 time, until a commit works or the problem is another one.
    pub(super) fn note_commit(&self, result: Result<CommitOutcome, GitError>) {
        let problem = match result {
            Ok(CommitOutcome::NothingToCommit) => return, // git did not need the identity
            Ok(CommitOutcome::Committed) => None,
            Err(e) if e.no_identity() => Some(EngineProblem::GitIdentity),
            Err(e) => Some(commit_error(&e)),
        };
        let before = std::mem::replace(&mut lock(&self.inner).commit_problem, problem.clone());
        if let Some(problem) = problem.filter(|p| before.as_ref() != Some(p)) {
            let _ = self.updates.send(EngineUpdate::Problem(problem));
        }
    }
}

fn commit_error(e: &GitError) -> EngineProblem {
    let details = remote::redact(&e.to_string());
    let first_line = match e {
        GitError::Failed { stderr, .. } if !stderr.is_empty() => remote::first_line(stderr),
        _ => details.clone(),
    };
    EngineProblem::Commit { first_line, details }
}
