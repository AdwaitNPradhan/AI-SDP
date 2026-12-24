//! The chats of a stage. Main is `thread.jsonl`; every other chat has its own folder.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

pub const MAIN_CHAT: &str = "main";
pub const MAX_CHAT_TITLE: usize = 60;

/// Whose memory a chat uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Memory {
    /// The agents remember what the person told them in every shared chat of the stage.
    Shared,
    /// The agents know only this chat.
    Separate,
}

/// A chat, or its first part, that another chat comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatSource {
    pub chat: String,
    /// The first items of that chat only. None: all of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub items: Option<usize>,
}

/// `chat.toml` of a chat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMeta {
    pub id: String,
    pub title: String,
    pub memory: Memory,
    pub created: DateTime<Utc>,
    /// The text that the first message starts from, until the person sends it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brief: Option<String>,
    /// The conversations that the agents of a fork continue, by agent. An agent with an entry in
    /// `sessions` has its own copy by now; the entry here is the way back when the CLI lost that copy.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub forks: BTreeMap<String, String>,
    /// The part of the first chat that a fork knows. Its lines are not in the thread of the fork.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<ChatSource>,
    /// The chats that the brief sums up, so that its run can start again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub from: Vec<ChatSource>,
    /// Agent -> session id, for a separate chat. A shared chat uses the map of the stage.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sessions: BTreeMap<String, String>,
}

impl ChatMeta {
    pub fn main() -> ChatMeta {
        ChatMeta {
            id: MAIN_CHAT.into(),
            title: "Main".into(),
            memory: Memory::Shared,
            created: DateTime::UNIX_EPOCH,
            brief: None,
            forks: BTreeMap::new(),
            parent: None,
            from: vec![],
            sessions: BTreeMap::new(),
        }
    }

    pub fn new(title: &str, memory: Memory) -> ChatMeta {
        let title: String =
            title.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(MAX_CHAT_TITLE).collect();
        ChatMeta {
            id: format!("c-{}", uuid::Uuid::now_v7()),
            title: if title.is_empty() { "Chat".into() } else { title },
            memory,
            created: Utc::now(),
            ..ChatMeta::main()
        }
    }

    pub fn is_main(&self) -> bool {
        self.id == MAIN_CHAT
    }

    /// The chat id as the store and the thread lines have it: None is Main.
    pub fn place(&self) -> Option<&str> {
        (!self.is_main()).then_some(self.id.as_str())
    }

    /// The chat that keeps its own sessions. None: the stage keeps them.
    pub fn keeper(&self) -> Option<String> {
        (self.memory == Memory::Separate && !self.is_main()).then(|| self.id.clone())
    }
}

/// `main`, or `c-` and a uuid. Chat ids name folders and come from a shared repo.
pub fn is_chat_id(id: &str) -> bool {
    id == MAIN_CHAT || id.strip_prefix("c-").is_some_and(is_uuid)
}

/// The plain form of a uuid only: 36 characters, lower case.
pub fn is_uuid(s: &str) -> bool {
    uuid::Uuid::try_parse(s).is_ok_and(|u| u.to_string() == s)
}

#[cfg(test)]
mod tests {
    use super::{ChatMeta, Memory, is_chat_id};

    #[test]
    fn only_main_and_uuid_ids_are_chat_ids() {
        assert!(is_chat_id("main") && is_chat_id(&ChatMeta::new("A", Memory::Shared).id));
        for bad in ["", "c-", "c-1", "../x", "Main", "c-../../x", "c-0191E2B0-0000-7000-8000-000000000000"] {
            assert!(!is_chat_id(bad), "{bad}");
        }
    }

    #[test]
    fn titles_are_1_short_line() {
        assert_eq!(ChatMeta::new("  a\n b ", Memory::Separate).title, "a b");
        assert_eq!(ChatMeta::new(" ", Memory::Separate).title, "Chat");
        assert_eq!(ChatMeta::new(&"x".repeat(200), Memory::Shared).title.len(), 60);
    }
}
