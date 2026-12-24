//! The chats of a stage: their threads, and which conversation an agent continues.

use std::collections::HashSet;
use std::sync::Arc;

use sdp_core::{
    ChatMeta, ChatSource, MAX_CHAT_TITLE, Memory, PlanReview, RowKey, RunPurpose, RunState, RunStatus, RunView,
    StageKind, StageStatus, ThreadEntry, ThreadItem, fold_thread, is_uuid,
};

use super::{Engine, EngineError, EngineUpdate, PersonMessage, RunInfo, SessionKey, lead, lock, new_run_id};
use crate::{SessionMode, ToolPolicy};

const BRIEF_WORDS: usize = 600;
/// A chain of forks in a damaged file can be a circle.
const MAX_FORK_DEPTH: usize = 20;
/// What a brief run reads of each chat: the latest part, about 15,000 tokens.
const SOURCE_CHARS: usize = 60_000;

/// The start of a text, up to `n` words, with its line breaks. A script with no spaces counts by length.
fn first_words(text: &str, n: usize) -> &str {
    let (mut words, mut in_word) = (0, false);
    for (i, c) in text.char_indices() {
        if c.is_whitespace() {
            in_word = false;
        } else if !in_word {
            if words == n || i > n * 16 {
                return text[..i].trim_end();
            }
            (words, in_word) = (words + 1, true);
        }
    }
    text.trim_end()
}

fn last_chars(text: &str, n: usize) -> &str {
    let cut = text.chars().count().saturating_sub(n);
    text.char_indices().nth(cut).map_or("", |(i, _)| &text[i..])
}

/// "Fork of Main", "Fork of Main 2", …: the first one that no chat of the stage has.
fn free_title(chats: &[ChatMeta], base: &str, first: usize) -> String {
    // The store cuts a long title: the number must stay.
    let base: String = base.chars().take(MAX_CHAT_TITLE - 5).collect();
    let taken = |t: &String| chats.iter().any(|c| c.title == *t);
    let title = |n| if n == 1 { base.clone() } else { format!("{base} {n}") };
    (first..).map(title).find(|t| !taken(t)).unwrap_or_default()
}

/// What a run said, for a reader. None: it said nothing that counts.
fn said(run: &RunView) -> Option<String> {
    if run.state != RunState::Ended(RunStatus::Done) || run.purpose == RunPurpose::ChatBrief {
        return None;
    }
    let review = run.structured.clone().and_then(|v| serde_json::from_value::<PlanReview>(v).ok());
    let text = review.map_or_else(|| run.text.clone(), |r| r.to_markdown());
    (!text.trim().is_empty()).then_some(text)
}

/// The chats of a stage with their lines.
type ChatThreads = Vec<(ChatMeta, Vec<ThreadEntry>)>;

impl Engine {
    /// Main first, then the others by age.
    pub fn chats(&self, project: &str, stage: StageKind) -> Result<Vec<ChatMeta>, EngineError> {
        Ok(self.studio.list_chats(project, stage)?)
    }

    /// The lines of a chat as the app shows them. None is Main.
    pub fn chat_items(
        &self,
        project: &str,
        stage: StageKind,
        chat: Option<&str>,
    ) -> Result<Vec<ThreadItem>, EngineError> {
        Ok(fold_thread(&self.studio.read_chat(project, stage, chat)?, &self.live_run_ids()))
    }

    /// A new chat. With `from`, it is separate and a run writes its brief from these 2 chats.
    pub fn new_chat(
        self: &Arc<Self>,
        project: &str,
        stage: StageKind,
        memory: Memory,
        from: Option<(String, String)>,
    ) -> Result<ChatMeta, EngineError> {
        let _io = lock(&self.io);
        let chats = self.chats_to_extend(project, stage)?;
        let Some((a, b)) = from else {
            // Main is chat 1.
            let title = free_title(&chats, "Chat", 2);
            return Ok(self.studio.create_chat(project, stage, &title, memory)?);
        };
        if a == b {
            return Err(EngineError::NotAllowed("Pick 2 different chats.".into()));
        }
        let mut titles = vec![];
        for id in [&a, &b] {
            let title = self.studio.read_chat_meta(project, stage, Some(id))?.title;
            if self.transcript(project, stage, &ChatSource { chat: id.clone(), items: None })?.is_empty() {
                return Err(EngineError::NotAllowed(format!("{title} has no messages yet.")));
            }
            titles.push(title);
        }
        let mut chat = ChatMeta::new(&free_title(&chats, &titles.join(" + "), 1), Memory::Separate);
        chat.from = [a, b].map(|chat| ChatSource { chat, items: None }).into();
        self.make_with_brief(project, stage, chat)
    }

    /// Saves a new chat and starts the run of its brief. A run that cannot start leaves no chat behind.
    fn make_with_brief(
        self: &Arc<Self>,
        project: &str,
        stage: StageKind,
        chat: ChatMeta,
    ) -> Result<ChatMeta, EngineError> {
        self.studio.write_chat(project, stage, &chat)?;
        if let Err(e) = self.start_brief(project, stage, &chat) {
            self.studio.remove_chat(project, stage, &chat.id)?;
            return Err(e);
        }
        Ok(chat)
    }

    /// The chats of a stage that takes new ones: a locked stage does not.
    fn chats_to_extend(&self, project: &str, stage: StageKind) -> Result<Vec<ChatMeta>, EngineError> {
        if self.studio.read_stage(project, stage)?.status == StageStatus::Locked {
            let text = format!("{} is locked. Reopen it to start a chat.", stage.label());
            return Err(EngineError::NotAllowed(text));
        }
        Ok(self.studio.list_chats(project, stage)?)
    }

    /// A new separate chat that goes on from a row of a chat. With `then_send` (an edit), that text
    /// replaces the row.
    ///
    /// The CLI continues a conversation only from its end. From an earlier point, the chat opens with
    /// a brief of the part before it. Then `from` is not empty, and `then_send` is not sent: the
    /// person sends it together with the brief.
    pub fn fork_chat(
        self: &Arc<Self>,
        project: &str,
        stage: StageKind,
        chat: Option<String>,
        at: &RowKey,
        then_send: Option<PersonMessage>,
    ) -> Result<ChatMeta, EngineError> {
        let fork = self.make_fork(project, stage, chat.as_deref(), at, then_send.as_ref())?;
        if let Some(msg) = then_send.filter(|_| fork.from.is_empty())
            && let Err(e) = self.send_message(project, stage, PersonMessage { chat: Some(fork.id.clone()), ..msg })
        {
            // The text is still in the box of the person.
            let _io = lock(&self.io);
            self.studio.remove_chat(project, stage, &fork.id)?;
            return Err(e);
        }
        Ok(fork)
    }

    fn make_fork(
        self: &Arc<Self>,
        project: &str,
        stage: StageKind,
        chat: Option<&str>,
        at: &RowKey,
        then_send: Option<&PersonMessage>,
    ) -> Result<ChatMeta, EngineError> {
        let _io = lock(&self.io);
        let chats = self.chats_to_extend(project, stage)?;
        let source = self.studio.read_chat_meta(project, stage, chat)?;
        if let Some(msg) = then_send {
            // A text that no agent can get must not leave an empty chat behind.
            let cfg = self.studio.read_project(project)?;
            self.route(&msg.text, &cfg, stage)?;
        }
        let items = self.chat_items(project, stage, source.place())?;
        let row = items.iter().position(|i| i.is(at));
        let Some((row, agent)) = row.and_then(|i| match &items[i] {
            ThreadItem::Person { to_agent, .. } => Some((i, to_agent.clone())),
            ThreadItem::Run(run) => Some((i, Some(run.agent.clone()))),
            ThreadItem::System { .. } => None,
        }) else {
            return Err(EngineError::NotAllowed("The chat changed. Open it again, then try once more.".into()));
        };
        let keep = row + usize::from(then_send.is_none());
        let quiet = |part: &[ThreadItem]| part.iter().all(|i| matches!(i, ThreadItem::System { .. }));
        let mut fork = ChatMeta::new(&free_title(&chats, &format!("Fork of {}", source.title), 1), Memory::Separate);

        // An edit of the first message starts where its chat started.
        if quiet(&items[..keep]) {
            (fork.forks, fork.parent) = (source.forks.clone(), source.parent.clone());
            self.studio.write_chat(project, stage, &fork)?;
            if let Some(parent) = &fork.parent {
                self.note_parent(project, stage, &fork, &parent.chat)?;
            } else if source.keeper().is_none() && !source.is_main() {
                let text = "The agents start fresh here. They do not know the other chats.";
                self.note(project, stage, fork.place(), text.into())?;
            }
            return Ok(fork);
        }
        let part = ChatSource { chat: source.id.clone(), items: Some(keep) };
        // The CLI can copy a conversation only up to its end.
        if quiet(&items[keep..])
            && let Some(agent) = agent
        {
            let mut known = source.forks.clone();
            known.extend(match source.keeper() {
                Some(_) => source.sessions.clone(),
                None => self.studio.read_stage(project, stage)?.sessions,
            });
            known.retain(|_, id| is_uuid(id));
            // A run still writes its conversation: the copy would end in the middle.
            let keeper = source.keeper();
            let busy = |a: &&String| self.agent_busy(project, stage, keeper.as_deref(), a);
            if let Some(name) = known.keys().chain([&agent]).find(busy) {
                return Err(EngineError::NotAllowed(format!("{name} is still working. Try again after that.")));
            }
            if known.contains_key(&agent) {
                (fork.forks, fork.parent) = (known, Some(part));
                self.studio.write_chat(project, stage, &fork)?;
                self.note_parent(project, stage, &fork, &source.id)?;
                return Ok(fork);
            }
        }
        if self.transcript(project, stage, &part)?.is_empty() {
            return Err(EngineError::NotAllowed(format!("{} has no messages yet.", source.title)));
        }
        fork.from = vec![part];
        self.make_with_brief(project, stage, fork)
    }

    fn note_parent(&self, project: &str, stage: StageKind, fork: &ChatMeta, parent: &str) -> Result<(), EngineError> {
        let title = self.studio.read_chat_meta(project, stage, Some(parent)).map(|c| c.title);
        let title = title.unwrap_or_else(|_| "an earlier chat".into());
        self.note(project, stage, fork.place(), format!("Continues from {title}. The agents remember that chat."))
    }

    /// True while a run of this conversation is live or waits for the usage limit. `keeper` is the
    /// separate chat that has its own conversations; None: the ones that the shared chats share.
    pub fn agent_busy(&self, project: &str, stage: StageKind, keeper: Option<&str>, agent: &str) -> bool {
        let (project, agent, keeper) = (project.to_string(), agent.to_string(), keeper.map(str::to_string));
        self.session_busy(&SessionKey { project, stage, keeper, agent })
    }

    /// The first run of an agent in a fork made its own conversation: the next message continues it.
    pub(super) fn keep_fork(&self, info: &RunInfo, id: &str) -> Result<(), EngineError> {
        let mut chat = self.studio.read_chat_meta(&info.project, info.stage, info.keeper.as_deref())?;
        if is_uuid(id) {
            chat.sessions.insert(info.agent.clone(), id.to_string());
            self.studio.write_chat(&info.project, info.stage, &chat)?;
        }
        Ok(())
    }

    /// The messages and the replies of a chat as plain text, the latest part when it is long. A fork
    /// starts with the part of its first chat that it knows.
    fn transcript(&self, project: &str, stage: StageKind, source: &ChatSource) -> Result<String, EngineError> {
        let mut chain = vec![source.clone()];
        while chain.len() < MAX_FORK_DEPTH
            && let Ok(chat) = self.studio.read_chat_meta(project, stage, chain.last().map(|s| s.chat.as_str()))
            && let Some(parent) = chat.parent
        {
            chain.push(parent);
        }
        let mut lines = vec![];
        for (depth, part) in chain.iter().enumerate().rev() {
            let entries = match self.studio.read_chat(project, stage, Some(&part.chat)) {
                Ok(entries) => entries,
                // A first chat that is damaged must not take the rest away.
                Err(_) if depth > 0 => continue,
                Err(e) => return Err(e.into()),
            };
            let items = fold_thread(&entries, &HashSet::new());
            lines.extend(items.iter().take(part.items.unwrap_or(usize::MAX)).filter_map(|item| match item {
                ThreadItem::Person { text, to_agent, .. } => {
                    Some(format!("Person to {}: {text}", to_agent.as_deref().unwrap_or("the agents")))
                }
                ThreadItem::Run(run) => said(run).map(|text| format!("{}: {text}", run.agent)),
                ThreadItem::System { .. } => None,
            }));
        }
        Ok(last_chars(&lines.join("\n\n"), SOURCE_CHARS).to_string())
    }

    /// The run that writes the brief of a chat. Its input is chat text, so it gets no web tools.
    pub(super) fn start_brief(
        self: &Arc<Self>,
        project: &str,
        stage: StageKind,
        chat: &ChatMeta,
    ) -> Result<(), EngineError> {
        let mut message = String::from("Write the brief for a new chat. The earlier chats:");
        // The text of a chat cannot know this mark, so it cannot write an end line of its own.
        let mark = uuid::Uuid::new_v4().simple().to_string();
        for source in &chat.from {
            let title = self.studio.read_chat_meta(project, stage, Some(&source.chat))?.title;
            let text = self.transcript(project, stage, source)?;
            message.push_str(&format!(
                "\n\n=== Start of chat {title:?} ({mark}) ===\n{text}\n=== End of chat {title:?} ({mark}) ==="
            ));
        }
        let cfg = self.studio.read_project(project)?;
        let (agent, purpose) = (lead(&cfg, stage)?, RunPurpose::ChatBrief);
        let (level, model, fallback) = self.model_for(&cfg, stage, &agent, &purpose, None);
        let run = RunInfo {
            run_id: new_run_id(),
            project: project.to_string(),
            stage,
            chat: chat.place().map(str::to_string),
            keeper: chat.keeper(),
            agent,
            purpose,
            session: SessionMode::New(uuid::Uuid::new_v4().to_string()),
            level,
            model,
            fallback,
            retry: false,
            person: None,
            question: None,
            answered: Default::default(),
            by_app: false,
        };
        self.start_run(run, message, ToolPolicy::ReadOnly, None)
    }

    pub(super) fn after_brief(&self, info: &RunInfo, status: RunStatus, text: &str) -> Result<(), EngineError> {
        let (project, stage, chat) = (info.project.as_str(), info.stage, info.chat.as_deref());
        let text = first_words(text.trim(), BRIEF_WORDS);
        if status != RunStatus::Done || text.is_empty() {
            return self.note(project, stage, chat, "The brief did not finish.".into());
        }
        // The person did not wait for the brief: a text that arrives now would open the next message.
        if self.studio.read_chat(project, stage, chat)?.iter().any(|e| matches!(e, ThreadEntry::Person { .. })) {
            return Ok(());
        }
        let mut meta = self.studio.read_chat_meta(project, stage, chat)?;
        meta.brief = Some(text.to_string());
        self.studio.write_chat(project, stage, &meta)?;
        let _ = self.updates.send(EngineUpdate::ChatBrief {
            project: project.to_string(),
            stage,
            chat: meta.id,
            text: text.to_string(),
        });
        Ok(())
    }

    /// Every chat of a stage with its lines, Main first. A chat that cannot be read is left out:
    /// the person sees the error when they open it, and the others keep working.
    pub(super) fn chat_threads(&self, project: &str, stage: StageKind) -> Result<ChatThreads, EngineError> {
        Ok(self.threads_and_broken(project, stage)?.0)
    }

    /// `chat_threads`, and the names of the chats that it leaves out: the title, or the folder when
    /// `chat.toml` is damaged too.
    pub(super) fn threads_and_broken(
        &self,
        project: &str,
        stage: StageKind,
    ) -> Result<(ChatThreads, Vec<String>), EngineError> {
        let (chats, mut broken) = self.studio.read_chats(project, stage)?;
        let mut out = vec![];
        for chat in chats {
            match self.studio.read_chat(project, stage, chat.place()) {
                Ok(entries) => out.push((chat, entries)),
                Err(e) if chat.is_main() => return Err(e.into()),
                Err(_) => broken.push(chat.title),
            }
        }
        Ok((out, broken))
    }

    /// The conversation that an agent continues in a chat. A new one is saved before the run starts,
    /// so the next message finds it.
    pub(super) fn session_for(
        &self,
        project: &str,
        stage: StageKind,
        chat: &mut ChatMeta,
        agent: &str,
    ) -> Result<SessionMode, EngineError> {
        let mut state = self.studio.read_stage(project, stage)?;
        let own = chat.keeper().is_some();
        let sessions = if own { &mut chat.sessions } else { &mut state.sessions };
        // The files are shared, and the id is an argument of the CLI.
        if let Some(id) = sessions.get(agent).filter(|id| is_uuid(id)) {
            return Ok(SessionMode::Resume(id.clone()));
        }
        if let Some(id) = chat.forks.get(agent).filter(|id| is_uuid(id)) {
            return Ok(SessionMode::Fork { from: id.clone() });
        }
        let id = uuid::Uuid::new_v4().to_string();
        sessions.insert(agent.to_string(), id.clone());
        if own {
            self.studio.write_chat(project, stage, chat)?;
        } else {
            self.studio.write_stage(project, stage, &state)?;
        }
        Ok(SessionMode::New(id))
    }

    /// The next message to this agent starts a new conversation.
    pub(super) fn forget_session(&self, info: &RunInfo, id: &str) -> Result<(), EngineError> {
        let (project, stage) = (info.project.as_str(), info.stage);
        if info.keeper.is_some() {
            let mut chat = self.studio.read_chat_meta(project, stage, info.keeper.as_deref())?;
            chat.sessions.retain(|agent, s| !(*agent == info.agent && s == id));
            chat.forks.retain(|agent, s| !(*agent == info.agent && s == id));
            self.studio.write_chat(project, stage, &chat)?;
            return Ok(());
        }
        let mut state = self.studio.read_stage(project, stage)?;
        if state.sessions.get(&info.agent).is_some_and(|s| s == id) {
            state.sessions.remove(&info.agent);
            self.studio.write_stage(project, stage, &state)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{first_words, last_chars};

    #[test]
    fn cuts_keep_lines_and_letters() {
        assert_eq!(first_words("a b\nc  d e", 3), "a b\nc");
        assert_eq!(first_words("a b\n", 3), "a b");
        assert_eq!(first_words("", 3), "");
        assert_eq!(last_chars("héllo", 4), "éllo");
        assert_eq!(last_chars("ab", 4), "ab");
        assert_eq!(last_chars("ab", 0), "");
    }
}
