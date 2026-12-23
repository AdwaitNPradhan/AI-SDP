use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Why a run was started.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunPurpose {
    Score,
    Research { feature: String },
    /// Web research for one question of the critic.
    QuestionResearch { question_id: String },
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
    Person { ts: DateTime<Utc>, author: String, text: String, attachments: Vec<String>, to_agent: Option<String> },
    RunStarted { ts: DateTime<Utc>, run_id: String, agent: String, purpose: RunPurpose },
    RunEnded { ts: DateTime<Utc>, run_id: String, status: RunStatus, text: String, structured: Option<Value> },
    System { ts: DateTime<Utc>, text: String },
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
            ThreadEntry::RunStarted { ts, run_id, agent, purpose } => {
                runs.insert(run_id, items.len());
                items.push(ThreadItem::Run(RunView {
                    run_id: run_id.clone(),
                    agent: agent.clone(),
                    purpose: purpose.clone(),
                    state: RunState::Running,
                    text: String::new(),
                    structured: None,
                    started: *ts,
                }));
            }
            ThreadEntry::RunEnded { run_id, status, text, structured, .. } => {
                if let Some(ThreadItem::Run(r)) = runs.get(run_id.as_str()).and_then(|i| items.get_mut(*i)) {
                    r.state = RunState::Ended(*status);
                    r.text = text.clone();
                    r.structured = structured.clone();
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
            ThreadEntry::RunStarted { ts, run_id: "r1".into(), agent: "critic".into(), purpose: RunPurpose::Score },
            ThreadEntry::RunStarted { ts, run_id: "r2".into(), agent: "researcher".into(), purpose: RunPurpose::Chat },
            ThreadEntry::RunEnded {
                ts,
                run_id: "r1".into(),
                status: RunStatus::Done,
                text: "done".into(),
                structured: Some(serde_json::json!({"a": 1})),
            },
        ]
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
