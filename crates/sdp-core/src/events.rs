use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::StageKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    StageEntered,
    GatePassed,
    StageLocked,
    StageStale,
    RunStarted,
    AgentText,
    ToolUse,
    RunDone,
    RunFailed,
    Usage,
    WaitingOnPerson,
    ChangeRequest,
}

/// One line of an event file. The visualizer and productivity numbers read only these.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub ts: DateTime<Utc>,
    pub project: String,
    pub stage: StageKind,
    pub run_id: Option<String>,
    pub kind: EventKind,
    pub data: Value,
}

/// Appends events to `<project>/events/`: one file per run and one per app session,
/// so two people never write the same file and git never conflicts.
#[derive(Debug, Clone)]
pub struct EventLog {
    dir: PathBuf,
    session_id: String,
}

impl EventLog {
    pub fn new(project_dir: &Path, session_id: &str) -> EventLog {
        EventLog { dir: project_dir.join("events"), session_id: session_id.to_string() }
    }

    pub fn append(&self, e: &Event) -> std::io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        let file = match &e.run_id {
            Some(run) => format!("{run}.jsonl"),
            None => format!("session-{}.jsonl", self.session_id),
        };
        let mut line = serde_json::to_string(e).map_err(std::io::Error::other)?;
        line.push('\n');
        fs::OpenOptions::new().create(true).append(true).open(self.dir.join(file))?.write_all(line.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::StageKind;
    use chrono::Utc;

    fn ev(run_id: Option<&str>, kind: EventKind) -> Event {
        Event {
            ts: Utc::now(),
            project: "acme-crm".into(),
            stage: StageKind::Discuss,
            run_id: run_id.map(str::to_string),
            kind,
            data: serde_json::json!({"phase": "start"}),
        }
    }

    fn lines(path: &std::path::Path) -> Vec<Event> {
        std::fs::read_to_string(path).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect()
    }

    #[test]
    fn events_split_by_run_and_session() {
        let dir = tempfile::tempdir().unwrap();
        let log = EventLog::new(dir.path(), "s1");
        let a = ev(Some("r1"), EventKind::RunStarted);
        let b = ev(None, EventKind::StageLocked);
        let c = ev(None, EventKind::WaitingOnPerson);
        log.append(&a).unwrap();
        log.append(&b).unwrap();
        log.append(&c).unwrap();
        assert_eq!(lines(&dir.path().join("events/r1.jsonl")), vec![a]);
        assert_eq!(lines(&dir.path().join("events/session-s1.jsonl")), vec![b, c]);
    }

    #[test]
    fn kinds_serialize_snake_case() {
        assert_eq!(serde_json::to_value(EventKind::WaitingOnPerson).unwrap(), "waiting_on_person");
        assert_eq!(serde_json::to_value(EventKind::GatePassed).unwrap(), "gate_passed");
    }
}
