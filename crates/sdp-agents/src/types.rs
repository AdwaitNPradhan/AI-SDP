use std::path::PathBuf;
use std::time::Duration;

use sdp_core::{Effort, LimitStatus};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// What an agent run may touch (spec §9.6). `Check` and `Build` arrive in milestones 4 and 5.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolPolicy {
    /// Plan Critic, estimator, sync delta, chat: read files only. No web, shell or writes.
    ReadOnly,
    /// Web search and page fetch. No run uses it: a run that can fetch a page can send text
    /// to a server that the text names.
    Research,
    /// Feature research and question research: web search only. These runs start with no person in
    /// the loop, on text that the critic wrote from untrusted inputs. With no page fetch, no text
    /// can go to a server that the text names. They never see the raw pasted documents.
    WebSearch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionMode {
    New(String),
    Resume(String),
    /// A copy of a conversation, up to its end. CLI 2.1.357 (`--help`): `--fork-session` works with
    /// `--resume` and makes a new session id, which the init line gives. No flag resumes at an
    /// earlier message, so a fork at such a point opens with a brief instead (`Engine::fork_chat`).
    Fork {
        from: String,
    },
}

impl SessionMode {
    pub fn id(&self) -> &str {
        match self {
            SessionMode::New(id) | SessionMode::Resume(id) | SessionMode::Fork { from: id } => id,
        }
    }
}

#[derive(Debug, Clone)]
pub struct RunSpec {
    pub run_id: String,
    pub model: Option<String>,
    pub system_prompt: String,
    pub message: String,
    pub cwd: PathBuf,
    pub policy: ToolPolicy,
    pub timeout: Duration,
    pub json_schema: Option<Value>,
    pub session: SessionMode,
    /// `<project>/runs/<run_id>/`: holds system.md and raw.log. Git-ignored.
    pub run_dir: PathBuf,
    /// How hard the model thinks. None: the CLI decides.
    pub effort: Option<Effort>,
    /// The CLI stops the run at about this cost.
    pub max_usd: Option<f64>,
    /// The model that takes over when `model` is busy.
    pub fallback_model: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Usage {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_read_tokens: u64,
    pub cost_usd: Option<f64>,
}

/// One thing a run did. A run's stream always ends with exactly one `Done` or `Error`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AgentEvent {
    /// The process started (until then the run only waits for a pool slot).
    Spawned {
        pid: u32,
    },
    /// The CLI named the model that serves the run, and the conversation it is in.
    Init {
        model: String,
        session: Option<String>,
    },
    /// The CLI reported where the subscription stands against its usage limit.
    Limit(LimitStatus),
    Text(String),
    ToolUse {
        name: String,
        input: Value,
    },
    ToolResult {
        ok: bool,
    },
    Usage(Usage),
    Done {
        result: String,
        structured: Option<Value>,
    },
    Error(String),
}

impl AgentEvent {
    pub fn is_final(&self) -> bool {
        matches!(self, AgentEvent::Done { .. } | AgentEvent::Error(_))
    }
}

#[derive(Debug, thiserror::Error)]
pub enum BackendError {
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// Session ids come from state.toml in the shared studio repo, so they are checked.
    #[error("session id is not a UUID: {0:?}")]
    InvalidSession(String),
    #[error("refusing to write through a symlink: {0}")]
    UnsafePath(PathBuf),
}

/// Turns one stdout line of a CLI into events.
pub trait LineParser: Send {
    fn parse(&mut self, line: &str) -> Vec<AgentEvent>;
}

/// One agent CLI: how to start it and how to read it.
pub trait Backend: Send + Sync {
    fn command(&self, spec: &RunSpec) -> Result<tokio::process::Command, BackendError>;
    fn new_parser(&self) -> Box<dyn LineParser>;
}
