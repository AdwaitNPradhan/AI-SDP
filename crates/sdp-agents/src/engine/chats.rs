//! The chats of a stage: their threads, and which conversation an agent continues.

use std::collections::HashSet;
use std::sync::Arc;

use sdp_core::{
    ChatMeta, ChatSource, Memory, PlanReview, RunPurpose, RunState, RunStatus, RunView, StageKind, StageStatus,
    ThreadEntry, ThreadItem, fold_thread, is_uuid,
};

use super::{
    Engine, EngineError, EngineUpdate, PersonMessage, RunInfo, SessionKey, lead, lock, new_run_id, route, stage_agents,
};
use crate::{SessionMode, ToolPolicy};

const BRIEF_WORDS: usize = 600;
/// What a brief run reads of each chat: the latest part, about 15,000 tokens.
const SOURCE_CHARS: usize = 60_000;

/// The start of a text, up to `n` words, with its line breaks.
fn first_words(text: &str, n: usize) -> &str {
    let (mut words, mut in_word) = (0, false);
    for (i, c) in text.char_indices() {
        if c.is_whitespace() {
            in_word = false;
        } else if !in_word {
            if words == n {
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
    let taken = |t: &String| chats.iter().any(|c| c.title == *t);
    let title = |n| if n == 1 { base.to_string() } else { format!("{base} {n}") };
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
        self.studio.write_chat(project, stage, &chat)?;
        self.start_brief(project, stage, &chat)?;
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

    /// A new separate chat that goes on from an item of a chat; `at_entry` counts the items that
    /// `chat_items` gives. With `then_send` (an edit), that text replaces the item.
    ///
    /// The CLI continues a conversation only from its end. From an earlier point, the chat opens with
    /// a brief of the part before it. Then `from` is not empty, and `then_send` is not sent: the
    /// person sends it together with the brief.
    pub fn fork_chat(
        self: &Arc<Self>,
        project: &str,
        stage: StageKind,
        chat: Option<String>,
        at_entry: usize,
        then_send: Option<PersonMessage>,
    ) -> Result<ChatMeta, EngineError> {
        let fork = self.make_fork(project, stage, chat.as_deref(), at_entry, then_send.as_ref())?;
        if let Some(msg) = then_send.filter(|_| fork.from.is_empty()) {
            self.send_message(project, stage, PersonMessage { chat: Some(fork.id.clone()), ..msg })?;
        }
        Ok(fork)
    }

    fn make_fork(
        self: &Arc<Self>,
        project: &str,
        stage: StageKind,
        chat: Option<&str>,
        at_entry: usize,
        then_send: Option<&PersonMessage>,
    ) -> Result<ChatMeta, EngineError> {
        let _io = lock(&self.io);
        let chats = self.chats_to_extend(project, stage)?;
        let source = self.studio.read_chat_meta(project, stage, chat)?;
        if let Some(msg) = then_send {
            // A text that no agent can get must not leave an empty chat behind.
            let cfg = self.studio.read_project(project)?;
            route(&msg.text, stage_agents(&cfg, stage), &lead(&cfg, stage)?)?;
        }
        let items = self.chat_items(project, stage, source.place())?;
        let agent = match items.get(at_entry) {
            Some(ThreadItem::Person { to_agent, .. }) => to_agent.clone(),
            Some(ThreadItem::Run(run)) => Some(run.agent.clone()),
            _ => return Err(EngineError::NotAllowed("This message is not in the chat.".into())),
        };
        let keep = at_entry + usize::from(then_send.is_none());
        let mut fork = ChatMeta::new(&free_title(&chats, &format!("Fork of {}", source.title), 1), Memory::Separate);
        if items[keep..].iter().all(|i| matches!(i, ThreadItem::System { .. }))
            && let Some(agent) = agent
        {
            let key = SessionKey { project: project.to_string(), stage, keeper: source.keeper(), agent };
            if self.session_busy(&key) {
                let text = format!("{} is still working. Try again after that.", key.agent);
                return Err(EngineError::NotAllowed(text));
            }
            let mut known = source.forks.clone();
            known.extend(match source.keeper() {
                Some(_) => source.sessions.clone(),
                None => self.studio.read_stage(project, stage)?.sessions,
            });
            known.retain(|_, id| is_uuid(id));
            if known.contains_key(&key.agent) {
                fork.forks = known;
                self.studio.write_chat(project, stage, &fork)?;
                let text = format!("Continues from {}. The agents remember it up to this point.", source.title);
                self.note(project, stage, fork.place(), text)?;
                return Ok(fork);
            }
        }
        let part = ChatSource { chat: source.id.clone(), items: Some(keep) };
        if !self.transcript(project, stage, &part)?.is_empty() {
            fork.from = vec![part];
        } else if then_send.is_none() {
            return Err(EngineError::NotAllowed(format!("{} has no messages yet.", source.title)));
        }
        self.studio.write_chat(project, stage, &fork)?;
        if !fork.from.is_empty() {
            self.start_brief(project, stage, &fork)?;
        }
        Ok(fork)
    }

    /// The first run of an agent in a fork made its own conversation: the next message continues it.
    pub(super) fn keep_fork(&self, info: &RunInfo, id: &str) -> Result<(), EngineError> {
        let mut chat = self.studio.read_chat_meta(&info.project, info.stage, info.keeper.as_deref())?;
        if is_uuid(id) {
            chat.forks.remove(&info.agent);
            chat.sessions.insert(info.agent.clone(), id.to_string());
            self.studio.write_chat(&info.project, info.stage, &chat)?;
        }
        Ok(())
    }

    /// The messages and the replies of a chat as plain text, the latest part when it is long.
    fn transcript(&self, project: &str, stage: StageKind, source: &ChatSource) -> Result<String, EngineError> {
        let entries = self.studio.read_chat(project, stage, Some(&source.chat))?;
        let items = fold_thread(&entries, &HashSet::new());
        let line = |item: &ThreadItem| match item {
            ThreadItem::Person { text, to_agent, .. } => {
                Some(format!("Person to {}: {text}", to_agent.as_deref().unwrap_or("the agents")))
            }
            ThreadItem::Run(run) => said(run).map(|text| format!("{}: {text}", run.agent)),
            ThreadItem::System { .. } => None,
        };
        let lines: Vec<String> = items.iter().take(source.items.unwrap_or(usize::MAX)).filter_map(line).collect();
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
        for source in &chat.from {
            let title = self.studio.read_chat_meta(project, stage, Some(&source.chat))?.title;
            let text = self.transcript(project, stage, source)?;
            message.push_str(&format!("\n\n=== Start of chat {title:?} ===\n{text}\n=== End of chat {title:?} ==="));
        }
        let cfg = self.studio.read_project(project)?;
        let (agent, purpose) = (lead(&cfg, stage)?, RunPurpose::ChatBrief);
        let (level, model) = self.model_for(&cfg, stage, &agent, &purpose, None);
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
            retry: false,
            person: None,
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
    pub(super) fn chat_threads(
        &self,
        project: &str,
        stage: StageKind,
    ) -> Result<Vec<(ChatMeta, Vec<ThreadEntry>)>, EngineError> {
        let mut out = vec![];
        for chat in self.studio.list_chats(project, stage)? {
            match self.studio.read_chat(project, stage, chat.place()) {
                Ok(entries) => out.push((chat, entries)),
                Err(e) if chat.is_main() => return Err(e.into()),
                Err(_) => {}
            }
        }
        Ok(out)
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
