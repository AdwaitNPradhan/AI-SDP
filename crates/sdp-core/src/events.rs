use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Datelike as _, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::StageKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    StageEntered,
    GatePassed,
    StageLocked,
    /// The person unlocked a stage. Data: `{ "reason": text, "version": n }`.
    StageReopened,
    StageStale,
    RunStarted,
    AgentText,
    ToolUse,
    RunDone,
    RunFailed,
    Usage,
    WaitingOnPerson,
    ChangeRequest,
    /// A score round was saved. Data: `{ "round": n, "total": t }`.
    ScoreRecorded,
    /// Data: `{ "round": n, "count": n, "web_checked": n }`.
    AnswersSubmitted,
    /// The person accepted or edited a web answer. Data: `{ "question_id": id }`.
    WebAnswerChecked,
    /// The feature list was saved, by an agent run or by the person. Data: `{ "version": n }`.
    FeatureListSaved,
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

    /// The studio repo comes from git and may hold symlinks; never write through one.
    pub fn append(&self, e: &Event) -> std::io::Result<()> {
        let is_link = |p: &Path| fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink());
        let file = match &e.run_id {
            Some(run) => format!("{run}.jsonl"),
            None => format!("session-{}.jsonl", self.session_id),
        };
        let path = self.dir.join(file);
        if is_link(&self.dir) || is_link(&path) {
            return Err(std::io::Error::other(format!(
                "refusing to write events through a symlink: {}",
                path.display()
            )));
        }
        fs::create_dir_all(&self.dir)?;
        let mut line = serde_json::to_string(e).map_err(std::io::Error::other)?;
        line.push('\n');
        fs::OpenOptions::new().create(true).append(true).open(path)?.write_all(line.as_bytes())
    }
}

/// The files of the studio repo come from other computers. A time at the end of the calendar panics
/// when it is shown in the local time zone.
pub(crate) fn plausible(ts: DateTime<Utc>) -> bool {
    (2000..2200).contains(&ts.year())
}

/// Every event of a project, in the order of time, and the files that cannot be read. A line that
/// cannot be read is skipped: a sync or a later version of the app wrote it. So is an impossible
/// time. A symlink is never read.
pub fn read_events(project_dir: &Path) -> (Vec<Event>, Vec<PathBuf>) {
    let dir = project_dir.join("events");
    let (mut events, mut closed): (Vec<Event>, Vec<PathBuf>) = Default::default();
    match fs::symlink_metadata(&dir) {
        Ok(meta) if meta.is_dir() => {}
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => return (events, vec![dir]),
        _ => return (events, closed),
    }
    let Ok(entries) = fs::read_dir(&dir) else { return (events, vec![dir]) };
    for entry in entries.flatten() {
        let path = entry.path();
        if !entry.file_type().is_ok_and(|t| t.is_file()) || path.extension().is_none_or(|e| e != "jsonl") {
            continue;
        }
        match fs::read(&path) {
            Ok(bytes) => events.extend(bytes.split(|b| *b == b'\n').filter_map(|l| serde_json::from_slice(l).ok())),
            Err(_) => closed.push(path),
        }
    }
    events.retain(|e| plausible(e.ts));
    events.sort_by_key(|e| e.ts);
    (events, closed)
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

    #[test]
    fn read_events_sorts_and_skips_bad_lines() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(read_events(dir.path()).0, vec![], "a new project has no folder yet");
        let (mut a, b) = (ev(Some("r1"), EventKind::RunStarted), ev(None, EventKind::StageLocked));
        a.ts = b.ts + chrono::Duration::seconds(5);
        let log = EventLog::new(dir.path(), "s1");
        log.append(&a).unwrap();
        log.append(&b).unwrap();
        let events = dir.path().join("events");
        fs::write(events.join("half.jsonl"), b"{\"ts\": \"20\n\xff\xfe\n{\"kind\": \"from_a_later_version\"}\n")
            .unwrap();
        fs::write(events.join("notes.txt"), serde_json::to_string(&a).unwrap()).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(events.join("r1.jsonl"), events.join("link.jsonl")).unwrap();
        assert_eq!(read_events(dir.path()).0, vec![b, a]);
    }

    /// 1 damaged file must not take the achievements of every project away.
    #[cfg(unix)]
    #[test]
    fn a_file_that_cannot_be_read_is_skipped() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = tempfile::tempdir().unwrap();
        let log = EventLog::new(dir.path(), "s1");
        let (a, b) = (ev(Some("r1"), EventKind::RunStarted), ev(None, EventKind::StageLocked));
        log.append(&a).unwrap();
        log.append(&b).unwrap();
        let closed = dir.path().join("events/r1.jsonl");
        fs::set_permissions(&closed, fs::Permissions::from_mode(0o000)).unwrap();
        assert_eq!(read_events(dir.path()), (vec![b], vec![closed]));
    }

    /// The time zone of the person moves a time by some hours. At the ends of the calendar that
    /// panics, and the app would then stop at each start.
    #[test]
    fn events_from_an_impossible_time_are_skipped() {
        let dir = tempfile::tempdir().unwrap();
        let log = EventLog::new(dir.path(), "s1");
        let real = ev(None, EventKind::StageLocked);
        log.append(&real).unwrap();
        for ts in [DateTime::<Utc>::MAX_UTC, DateTime::<Utc>::MIN_UTC] {
            log.append(&Event { ts, ..real.clone() }).unwrap();
        }
        let events = read_events(dir.path()).0;
        for hours in [14, -12] {
            let now = Utc::now().with_timezone(&chrono::FixedOffset::east_opt(hours * 3600).unwrap());
            assert_eq!(crate::game::progress(vec![("p".into(), events.clone())], now).streak, 1);
        }
        assert_eq!(events, [real]);
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_events_folder_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let outside = dir.path().join("outside");
        let project = dir.path().join("project");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::create_dir_all(&project).unwrap();
        std::os::unix::fs::symlink(&outside, project.join("events")).unwrap();
        let log = EventLog::new(&project, "s1");
        assert!(log.append(&ev(Some("r1"), EventKind::RunStarted)).is_err());
        assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 0);
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_event_file_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("target.txt");
        std::fs::write(&target, "keep").unwrap();
        std::fs::create_dir_all(dir.path().join("events")).unwrap();
        std::os::unix::fs::symlink(&target, dir.path().join("events/r1.jsonl")).unwrap();
        let log = EventLog::new(dir.path(), "s1");
        assert!(log.append(&ev(Some("r1"), EventKind::RunStarted)).is_err());
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "keep");
    }
}
