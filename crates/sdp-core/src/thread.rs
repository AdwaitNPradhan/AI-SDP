use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Level, PlanReview};

/// Why a run was started.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunPurpose {
    Score,
    Research {
        feature: String,
    },
    /// Web research for one question of the critic.
    QuestionResearch {
        question_id: String,
    },
    Chat,
    /// Writes the feature list and the estimate of Feature Lock.
    FeatureList,
    /// Sums up 2 chats into the brief that opens a new chat.
    ChatBrief,
}

impl RunPurpose {
    /// The name of the purpose in settings and in run records.
    pub fn key(&self) -> &'static str {
        match self {
            RunPurpose::Score => "score",
            RunPurpose::Research { .. } => "research",
            RunPurpose::QuestionResearch { .. } => "question_research",
            RunPurpose::Chat => "chat",
            RunPurpose::FeatureList => "feature_list",
            RunPurpose::ChatBrief => "chat_brief",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    Done,
    Failed,
    Cancelled,
    Interrupted,
}

/// One line of `thread.jsonl`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ThreadEntry {
    Person {
        ts: DateTime<Utc>,
        author: String,
        text: String,
        attachments: Vec<String>,
        to_agent: Option<String>,
    },
    RunStarted {
        ts: DateTime<Utc>,
        run_id: String,
        agent: String,
        purpose: RunPurpose,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        level: Option<Level>,
        /// The model that the app asked for.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<String>,
        /// The chat that started the run. None: the main chat.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        chat: Option<String>,
        /// The person's message that the run answers, so that a retry can send it again.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        asked: Option<String>,
    },
    RunEnded {
        ts: DateTime<Utc>,
        run_id: String,
        status: RunStatus,
        text: String,
        structured: Option<Value>,
        /// The model that the CLI reported for the run.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        usage: Option<RunUsage>,
    },
    System {
        ts: DateTime<Utc>,
        text: String,
    },
}

/// What a run used. `tokens` is new input plus output; text read again from the cache is not counted.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunUsage {
    pub tokens: u64,
    pub cost_usd: Option<f64>,
    pub duration_ms: u64,
}

impl ThreadEntry {
    pub fn ts(&self) -> DateTime<Utc> {
        match self {
            ThreadEntry::Person { ts, .. }
            | ThreadEntry::System { ts, .. }
            | ThreadEntry::RunStarted { ts, .. }
            | ThreadEntry::RunEnded { ts, .. } => *ts,
        }
    }

    /// A run start with no level, model or chat recorded.
    pub fn run_started(ts: DateTime<Utc>, run_id: &str, agent: &str, purpose: RunPurpose) -> ThreadEntry {
        let (run_id, agent) = (run_id.to_string(), agent.to_string());
        ThreadEntry::RunStarted { ts, run_id, agent, purpose, level: None, model: None, chat: None, asked: None }
    }

    /// A run end with no model or usage recorded.
    pub fn run_ended(
        ts: DateTime<Utc>,
        run_id: &str,
        status: RunStatus,
        text: &str,
        structured: Option<Value>,
    ) -> ThreadEntry {
        let (run_id, text) = (run_id.to_string(), text.to_string());
        ThreadEntry::RunEnded { ts, run_id, status, text, structured, model: None, usage: None }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunState {
    Running,
    Ended(RunStatus),
}

#[derive(Debug, Clone, PartialEq)]
pub struct RunView {
    pub run_id: String,
    pub agent: String,
    pub purpose: RunPurpose,
    pub state: RunState,
    pub text: String,
    pub structured: Option<Value>,
    pub started: DateTime<Utc>,
    pub ended: Option<DateTime<Utc>>,
    pub level: Option<Level>,
    /// The model that the CLI reported, or else the one that the app asked for.
    pub model: Option<String>,
    pub usage: Option<RunUsage>,
}

impl RunView {
    /// The review of a score run, when it is a valid one.
    pub fn review(&self) -> Option<PlanReview> {
        let review: PlanReview = serde_json::from_value(self.structured.clone()?).ok()?;
        review.validate().ok().map(|_| review)
    }
}

/// The name of 1 row of a thread. It stays right when other rows come in between (a git pull).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RowKey {
    Run(String),
    Line { ts: DateTime<Utc>, text: String },
}

impl ThreadItem {
    pub fn key(&self) -> RowKey {
        match self {
            ThreadItem::Run(r) => RowKey::Run(r.run_id.clone()),
            ThreadItem::Person { ts, text, .. } | ThreadItem::System { ts, text } => {
                RowKey::Line { ts: *ts, text: text.clone() }
            }
        }
    }

    pub fn is(&self, key: &RowKey) -> bool {
        match (self, key) {
            (ThreadItem::Run(r), RowKey::Run(id)) => r.run_id == *id,
            (
                ThreadItem::Person { ts, text, .. } | ThreadItem::System { ts, text },
                RowKey::Line { ts: t, text: x },
            ) => ts == t && text == x,
            _ => false,
        }
    }
}

/// What the thread view draws: entries with each run's start and end merged.
#[derive(Debug, Clone, PartialEq)]
pub enum ThreadItem {
    Person { ts: DateTime<Utc>, author: String, text: String, attachments: Vec<String>, to_agent: Option<String> },
    Run(RunView),
    System { ts: DateTime<Utc>, text: String },
}

/// Merges run start and end entries. A run with no end that is not in `live` was cut off: `Interrupted`.
pub fn fold_thread(entries: &[ThreadEntry], live: &HashSet<String>) -> Vec<ThreadItem> {
    let mut items = Vec::with_capacity(entries.len());
    let mut runs: HashMap<&str, usize> = HashMap::new();
    for e in entries {
        match e {
            ThreadEntry::Person { ts, author, text, attachments, to_agent } => items.push(ThreadItem::Person {
                ts: *ts,
                author: author.clone(),
                text: text.clone(),
                attachments: attachments.clone(),
                to_agent: to_agent.clone(),
            }),
            ThreadEntry::System { ts, text } => items.push(ThreadItem::System { ts: *ts, text: text.clone() }),
            ThreadEntry::RunStarted { ts, run_id, agent, purpose, level, model, .. } => {
                runs.insert(run_id, items.len());
                items.push(ThreadItem::Run(RunView {
                    run_id: run_id.clone(),
                    agent: agent.clone(),
                    purpose: purpose.clone(),
                    state: RunState::Running,
                    text: String::new(),
                    structured: None,
                    started: *ts,
                    ended: None,
                    level: *level,
                    model: model.clone(),
                    usage: None,
                }));
            }
            ThreadEntry::RunEnded { ts, run_id, status, text, structured, model, usage } => {
                if let Some(ThreadItem::Run(r)) = runs.get(run_id.as_str()).and_then(|i| items.get_mut(*i)) {
                    r.state = RunState::Ended(*status);
                    r.ended = Some(*ts);
                    r.text = text.clone();
                    r.structured = structured.clone();
                    r.usage = usage.clone();
                    if model.is_some() {
                        r.model = model.clone();
                    }
                }
            }
        }
    }
    for item in &mut items {
        if let ThreadItem::Run(r) = item
            && r.state == RunState::Running
            && !live.contains(&r.run_id)
        {
            r.state = RunState::Ended(RunStatus::Interrupted);
        }
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use std::collections::HashSet;

    fn entries() -> Vec<ThreadEntry> {
        let ts = Utc::now();
        vec![
            ThreadEntry::Person {
                ts,
                author: "owner".into(),
                text: "plan".into(),
                attachments: vec![],
                to_agent: None,
            },
            ThreadEntry::run_started(ts, "r1", "critic", RunPurpose::Score),
            ThreadEntry::run_started(ts, "r2", "researcher", RunPurpose::Chat),
            ThreadEntry::run_ended(ts, "r1", RunStatus::Done, "done", Some(serde_json::json!({"a": 1}))),
        ]
    }

    /// Threads written before runs recorded their model and usage still load.
    #[test]
    fn old_run_lines_load() {
        let started =
            r#"{"kind":"run_started","ts":"2026-01-01T10:00:00Z","run_id":"r1","agent":"critic","purpose":"score"}"#;
        let ended = r#"{"kind":"run_ended","ts":"2026-01-01T10:00:41Z","run_id":"r1","status":"done","text":"ok","structured":null}"#;
        let entries: Vec<ThreadEntry> = [started, ended].iter().map(|l| serde_json::from_str(l).unwrap()).collect();
        assert!(matches!(&entries[0], ThreadEntry::RunStarted { level: None, model: None, chat: None, .. }));
        assert!(matches!(&entries[1], ThreadEntry::RunEnded { usage: None, model: None, .. }));
        let r = run(&fold_thread(&entries, &HashSet::new()), "r1");
        assert_eq!((r.level, r.model, r.usage), (None, None, None));

        let started = r#"{"kind":"run_started","ts":"2026-01-01T10:00:00Z","run_id":"r2","agent":"pm","purpose":"chat","level":"fast","model":"haiku"}"#;
        let ended = r#"{"kind":"run_ended","ts":"2026-01-01T10:00:41Z","run_id":"r2","status":"done","text":"ok","structured":null,"model":"claude-haiku-4-5","usage":{"tokens":12400,"cost_usd":0.18,"duration_ms":41000}}"#;
        let entries: Vec<ThreadEntry> = [started, ended].iter().map(|l| serde_json::from_str(l).unwrap()).collect();
        let r = run(&fold_thread(&entries, &HashSet::new()), "r2");
        assert_eq!(r.level, Some(Level::Fast));
        assert_eq!(r.model.as_deref(), Some("claude-haiku-4-5"), "the model that the CLI reported wins");
        assert_eq!(r.usage, Some(RunUsage { tokens: 12_400, cost_usd: Some(0.18), duration_ms: 41_000 }));
    }

    fn run(items: &[ThreadItem], id: &str) -> RunView {
        items
            .iter()
            .find_map(|i| match i {
                ThreadItem::Run(r) if r.run_id == id => Some(r.clone()),
                _ => None,
            })
            .unwrap()
    }

    #[test]
    fn fold_marks_unfinished_run_interrupted() {
        let items = fold_thread(&entries(), &HashSet::new());
        assert_eq!(items.len(), 3);
        assert!(matches!(items[0], ThreadItem::Person { .. }));
        let r1 = run(&items, "r1");
        assert_eq!(r1.state, RunState::Ended(RunStatus::Done));
        assert_eq!(r1.text, "done");
        assert!(r1.structured.is_some());
        assert_eq!(run(&items, "r2").state, RunState::Ended(RunStatus::Interrupted));

        let live: HashSet<String> = ["r2".to_string()].into();
        assert_eq!(run(&fold_thread(&entries(), &live), "r2").state, RunState::Running);
    }

    #[test]
    fn runs_keep_their_start_position() {
        let items = fold_thread(&entries(), &HashSet::new());
        assert!(matches!(&items[1], ThreadItem::Run(r) if r.run_id == "r1"));
        assert!(matches!(&items[2], ThreadItem::Run(r) if r.run_id == "r2"));
    }
}
