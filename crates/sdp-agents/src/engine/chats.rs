//! The chats of a stage: their threads, and which conversation an agent continues.

use sdp_core::{ChatMeta, StageKind, ThreadEntry, is_uuid};

use super::{Engine, EngineError, RunInfo};
use crate::SessionMode;

impl Engine {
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
            if chat.sessions.get(&info.agent).is_some_and(|s| s == id) {
                chat.sessions.remove(&info.agent);
                self.studio.write_chat(project, stage, &chat)?;
            }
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
