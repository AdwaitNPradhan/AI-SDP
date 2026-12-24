//! Pure UI helpers: no GPUI types, so they test without a window.

use chrono::{DateTime, Local, Utc};
use sdp_agents::{AgentEvent, EngineUpdate};
use sdp_core::{Level, LimitState, LimitStatus, RunDot, RunUsage, RunView};
use sdp_core::{PlanReview, RUBRIC, RunPurpose, RunStatus, StageKind, StageState, StageStatus};

/// Text files open in the text editor; passive documents open in their viewer.
const TEXT_EXT: [&str; 6] = ["md", "txt", "json", "jsonl", "csv", "toml"];
const DOC_EXT: [&str; 9] = ["pdf", "png", "jpg", "jpeg", "gif", "webp", "docx", "xlsx", "pptx"];

/// Arguments for macOS `open`. Studio files can come from a teammate through git, without the
/// quarantine flag, so anything that could run (a `.command`, a binary, a symlink) is only shown
/// in Finder, never launched.
const IMAGE_EXT: [&str; 5] = ["png", "jpg", "jpeg", "gif", "webp"];

/// Image types the app shows inline and Claude can read.
pub fn is_image(path: &str) -> bool {
    let ext = std::path::Path::new(path).extension().and_then(|e| e.to_str()).unwrap_or_default();
    IMAGE_EXT.contains(&ext.to_ascii_lowercase().as_str())
}

/// Saves a clipboard image as `dir/pasted-<ms>.<ext>`. None for types Claude cannot read.
pub fn save_pasted_image(
    dir: &std::path::Path,
    format: gpui_kit::ImageFormat,
    bytes: &[u8],
) -> std::io::Result<Option<std::path::PathBuf>> {
    use gpui_kit::ImageFormat as F;
    let ext = match format {
        F::Png => "png",
        F::Jpeg => "jpg",
        F::Gif => "gif",
        F::Webp => "webp",
        _ => return Ok(None),
    };
    std::fs::create_dir_all(dir)?;
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis();
    let mut n = 0;
    loop {
        let path = dir.join(format!("pasted-{ms}{}.{ext}", if n == 0 { String::new() } else { format!("-{n}") }));
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut f) => {
                std::io::Write::write_all(&mut f, bytes)?;
                return Ok(Some(path));
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => n += 1,
            Err(e) => return Err(e),
        }
    }
}

pub fn open_args(path: &std::path::Path) -> Vec<std::ffi::OsString> {
    let regular = std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_file());
    let ext = path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).unwrap_or_default();
    let flag = match () {
        _ if !regular => Some("-R"),
        _ if TEXT_EXT.contains(&ext.as_str()) => Some("-t"),
        _ if DOC_EXT.contains(&ext.as_str()) => None,
        _ => Some("-R"),
    };
    flag.map(Into::into).into_iter().chain([path.as_os_str().to_owned()]).collect()
}

/// 1 chat of 1 stage. What the person does in a chat stays with it. `chat`: None is Main.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Place {
    pub project: String,
    pub stage: StageKind,
    pub chat: Option<String>,
}

/// Which header buttons and inputs are on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeaderActions {
    pub lock: bool,
    pub pass: bool,
    pub composer: bool,
    pub unlock: bool,
}

/// The stages that this build can lock.
pub fn is_complete(stage: StageKind) -> bool {
    matches!(stage, StageKind::Discuss | StageKind::FeatureLock)
}

/// What an empty chat says in a stage that this build cannot lock.
pub const LATER_STAGE: &str = "This stage is not complete in this build. You can chat with agents here, and they can \
    use the files from the stage before. Lock and Next stage come in a later build.";

/// Why Lock and Next stage are off there.
pub const LATER_BUTTON: &str = "This stage is not complete in this build. Lock and Next stage come in a later build.";

pub fn header_actions(state: &StageState, next: Option<&StageState>, live_runs: usize) -> HeaderActions {
    HeaderActions {
        lock: state.status == StageStatus::GatePassed && live_runs == 0,
        pass: state.status == StageStatus::Locked
            && next.is_some_and(|n| matches!(n.status, StageStatus::NotStarted | StageStatus::Stale)),
        composer: state.status != StageStatus::Locked,
        unlock: state.status == StageStatus::Locked && live_runs == 0,
    }
}

pub use sdp_core::current_stage;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum CardStatus {
    /// Queued for a pool slot: the process has not started yet.
    #[default]
    Waiting,
    Running,
    Done,
    Failed(String),
    Cancelled,
    Interrupted,
}

impl CardStatus {
    pub fn from_ended(status: RunStatus, text: &str) -> CardStatus {
        match status {
            RunStatus::Done => CardStatus::Done,
            RunStatus::Failed => CardStatus::Failed(text.to_string()),
            RunStatus::Cancelled => CardStatus::Cancelled,
            RunStatus::Interrupted => CardStatus::Interrupted,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            CardStatus::Waiting => "Waiting",
            CardStatus::Running => "Running",
            CardStatus::Done => "Done",
            CardStatus::Failed(_) => "Failed",
            CardStatus::Cancelled => "Cancelled",
            CardStatus::Interrupted => "Interrupted",
        }
    }

    pub fn is_live(&self) -> bool {
        matches!(self, CardStatus::Waiting | CardStatus::Running)
    }
}

/// The circle of a run. It comes from the same status as the run card.
pub fn dot_of(card: &CardStatus) -> RunDot {
    match card {
        CardStatus::Waiting => RunDot::Waiting,
        CardStatus::Running => RunDot::Running,
        CardStatus::Done => RunDot::Done,
        CardStatus::Failed(_) => RunDot::Failed,
        CardStatus::Cancelled => RunDot::Cancelled,
        CardStatus::Interrupted => RunDot::Interrupted,
    }
}

/// When a message was sent, in the time zone of this computer: "Just now", "10:42" or "24 Dec".
pub fn time_label(ts: DateTime<Utc>, now: DateTime<Utc>) -> String {
    let (at, today) = (ts.with_timezone(&Local), now.with_timezone(&Local));
    if (now - ts).num_seconds() < 60 {
        "Just now".to_string()
    } else if at.date_naive() == today.date_naive() {
        at.format("%H:%M").to_string()
    } else {
        at.format("%-d %b").to_string()
    }
}

/// The hover text of a circle: "Trend researcher · Research: Login · Done · fast · haiku · 41 s".
pub fn run_hint(agent: &str, run: &RunView, card: &CardStatus) -> String {
    let mut parts = vec![agent.to_string(), purpose_label(&run.purpose), card.label().to_string()];
    parts.extend(readout_parts(run.level, run.model.as_deref(), run.usage.as_ref()));
    parts.join(" · ")
}

/// What the UI has seen of one run's stream.
#[derive(Debug, Clone, Default)]
pub struct LiveRun {
    pub status: CardStatus,
    pub text: String,
    pub tool_calls: u32,
    pub tool_names: Vec<String>,
}

pub fn apply_run_event(live: &mut LiveRun, ev: &AgentEvent) {
    match ev {
        AgentEvent::Spawned { .. } => live.status = CardStatus::Running,
        AgentEvent::Text(t) => live.text.push_str(t),
        AgentEvent::ToolUse { name, .. } => {
            live.tool_calls += 1;
            live.tool_names.push(name.clone());
        }
        AgentEvent::ToolResult { .. } | AgentEvent::Usage(_) | AgentEvent::Init { .. } | AgentEvent::Limit(_) => {}
        AgentEvent::Done { .. } => live.status = CardStatus::Done,
        AgentEvent::Error(e) if e == "cancelled" => live.status = CardStatus::Cancelled,
        AgentEvent::Error(e) => live.status = CardStatus::Failed(e.clone()),
    }
}

/// (label, weight, score, reason) for each rubric criterion, in rubric order.
pub fn score_rows(review: &PlanReview) -> Vec<(String, u8, u8, String)> {
    RUBRIC
        .iter()
        .map(|(id, label, weight)| {
            let c = review.criteria.iter().find(|c| c.id == *id);
            (label.to_string(), *weight, c.map_or(0, |c| c.score), c.map_or(String::new(), |c| c.reason.clone()))
        })
        .collect()
}

/// A model id of the CLI without the vendor prefix and the date: "claude-opus-5-6-20260301" gives "opus-5-6".
fn short_model(model: &str) -> &str {
    let model = model.strip_prefix("claude-").unwrap_or(model);
    match model.rsplit_once('-') {
        Some((head, date)) if date.len() == 8 && date.bytes().all(|b| b.is_ascii_digit()) => head,
        _ => model,
    }
}

/// The parts of the small line under a run's name: level, model, time, tokens, cost. A part that is
/// not known, or is 0, is left out.
fn readout_parts(level: Option<Level>, model: Option<&str>, usage: Option<&RunUsage>) -> Vec<String> {
    let mut parts: Vec<String> = level.map(|l| l.as_str().to_string()).into_iter().collect();
    parts.extend(model.map(|m| short_model(m).to_string()));
    if let Some(u) = usage {
        let secs = u.duration_ms / 1000;
        parts.push(if secs < 60 { format!("{secs} s") } else { format!("{} min {} s", secs / 60, secs % 60) });
        match u.tokens {
            0 => {}
            n if n < 1000 => parts.push(format!("{n} tok")),
            n if n < 1_000_000 => parts.push(format!("{:.1}k tok", n as f64 / 1000.0)),
            n => parts.push(format!("{:.1}M tok", n as f64 / 1_000_000.0)),
        }
        parts.extend(u.cost_usd.filter(|c| *c > 0.0).map(|c| format!("${c:.2}")));
    }
    parts
}

pub fn readout(level: Option<Level>, model: Option<&str>, usage: Option<&RunUsage>) -> String {
    readout_parts(level, model, usage).join(" · ")
}

/// The usage note of the top bar, and whether it needs attention: the share of the 5-hour limit
/// when the CLI reports it, or else the cost of today's runs. None: nothing to show.
pub fn usage_note(limit: Option<&LimitStatus>, today_cost: f64) -> Option<(String, bool)> {
    match limit {
        Some(l) if l.status == LimitState::Rejected => {
            let reset = l.resets_at.map(|at| format!(", resets {}", sdp_core::reset_text(at, &chrono::Local::now())));
            Some((format!("Limit reached{}", reset.unwrap_or_default()), true))
        }
        Some(LimitStatus { status, used_pct: Some(pct), .. }) => {
            Some((format!("5h {pct}%"), *status == LimitState::Warning))
        }
        _ => (today_cost > 0.0).then(|| (format!("Today ${today_cost:.2}"), false)),
    }
}

pub fn purpose_label(p: &RunPurpose) -> String {
    match p {
        RunPurpose::Score => "Plan review".to_string(),
        RunPurpose::Research { feature } => format!("Research: {feature}"),
        RunPurpose::QuestionResearch { question_id } => format!("Question research: {question_id}"),
        RunPurpose::Chat => "Chat".to_string(),
        RunPurpose::FeatureList => "Feature list".to_string(),
        RunPurpose::ChatBrief => "Chat brief".to_string(),
    }
}

pub fn stage_mark(s: StageStatus) -> &'static str {
    match s {
        StageStatus::NotStarted => "○",
        StageStatus::Active => "◐",
        StageStatus::GatePassed => "✓",
        StageStatus::Locked => "●",
        StageStatus::Stale => "⚠",
    }
}

/// Words for the mark, so the state never depends on the symbol alone.
pub fn status_name(s: StageStatus) -> &'static str {
    match s {
        StageStatus::NotStarted => "Not started",
        StageStatus::Active => "Active",
        StageStatus::GatePassed => "Gate passed",
        StageStatus::Locked => "Locked",
        StageStatus::Stale => "Stale",
    }
}

/// Merges neighbouring text deltas of one run, so a burst of tokens costs one redraw.
pub fn coalesce(updates: Vec<EngineUpdate>) -> Vec<EngineUpdate> {
    let mut out: Vec<EngineUpdate> = Vec::with_capacity(updates.len());
    for u in updates {
        if let (
            Some(EngineUpdate::Run { run_id: last_id, event: AgentEvent::Text(acc), .. }),
            EngineUpdate::Run { run_id, event: AgentEvent::Text(t), .. },
        ) = (out.last_mut(), &u)
            && *last_id == *run_id
        {
            acc.push_str(t);
            continue;
        }
        out.push(u);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::ImageFormat;
    use sdp_agents::{AgentEvent, EngineUpdate};
    use sdp_core::{StageStatus, web_link};

    #[test]
    fn waiting_until_spawned() {
        let mut live = LiveRun::default();
        assert_eq!(dot_of(&live.status), RunDot::Waiting);
        apply_run_event(&mut live, &AgentEvent::Spawned { pid: 1 });
        assert_eq!(dot_of(&live.status), RunDot::Running);
    }

    /// A thread of milestone 1 has no level, model or usage.
    #[test]
    fn run_hint_works_without_a_readout() {
        let mut run = RunView {
            run_id: "r1".into(),
            agent: "a".into(),
            purpose: RunPurpose::Research { feature: "Login".into() },
            state: sdp_core::RunState::Running,
            text: String::new(),
            structured: None,
            started: chrono::Utc::now(),
            ended: None,
            level: None,
            model: None,
            usage: None,
        };
        assert_eq!(run_hint("Researcher", &run, &CardStatus::Done), "Researcher · Research: Login · Done");
        (run.level, run.model) = (Some(Level::Fast), Some("haiku".into()));
        let hint = run_hint("Researcher", &run, &CardStatus::Running);
        assert_eq!(hint, "Researcher · Research: Login · Running · fast · haiku");
    }

    #[test]
    fn time_labels() {
        use chrono::{Duration, Local, NaiveDate, TimeZone as _, Utc};
        let day = |d: u32, h: u32, m: u32| {
            let naive = NaiveDate::from_ymd_opt(2026, 12, d).unwrap().and_hms_opt(h, m, 0).unwrap();
            Local.from_local_datetime(&naive).earliest().unwrap().with_timezone(&Utc)
        };
        let now = day(24, 12, 0);
        assert_eq!(time_label(now - Duration::seconds(59), now), "Just now");
        assert_eq!(time_label(now - Duration::seconds(60), now), "11:59");
        assert_eq!(time_label(day(24, 0, 0), now), "00:00");
        assert_eq!(time_label(day(23, 23, 59), now), "23 Dec");
        assert_eq!(time_label(day(4, 10, 42), now), "4 Dec");
        // Midnight is no border for a message of a moment ago.
        assert_eq!(time_label(day(23, 23, 59) + Duration::seconds(30), day(24, 0, 0)), "Just now");
        // The clock of a teammate can be ahead.
        assert_eq!(time_label(now + Duration::seconds(90), now), "Just now");
    }

    #[test]
    fn marks_are_distinct() {
        use StageStatus::*;
        let marks: std::collections::HashSet<_> =
            [NotStarted, Active, GatePassed, Locked, Stale].into_iter().map(stage_mark).collect();
        assert_eq!(marks.len(), 5);
        assert_eq!(stage_mark(Active), "◐");
    }

    fn text(run: &str, t: &str) -> EngineUpdate {
        EngineUpdate::Run {
            project: "p".into(),
            stage: StageKind::Discuss,
            run_id: run.into(),
            event: AgentEvent::Text(t.into()),
        }
    }

    #[test]
    fn coalesce_merges_text_runs() {
        let out = coalesce(vec![text("r1", "a"), text("r1", "b"), text("r2", "c"), text("r1", "d")]);
        let got: Vec<(String, String)> = out
            .into_iter()
            .map(|u| match u {
                EngineUpdate::Run { run_id, event: AgentEvent::Text(t), .. } => (run_id, t),
                other => panic!("{other:?}"),
            })
            .collect();
        let want = [("r1", "ab"), ("r2", "c"), ("r1", "d")].map(|(r, t)| (r.to_string(), t.to_string()));
        assert_eq!(got, want);
    }

    #[test]
    fn coalesce_keeps_other_updates_in_order() {
        let out = coalesce(vec![text("r1", "a"), EngineUpdate::ProjectsChanged, text("r1", "b")]);
        assert_eq!(out.len(), 3);
    }

    #[test]
    fn run_event_states() {
        let mut live = LiveRun::default();
        assert_eq!(live.status, CardStatus::Waiting);
        apply_run_event(&mut live, &AgentEvent::Spawned { pid: 7 });
        assert_eq!(live.status, CardStatus::Running);
        apply_run_event(&mut live, &AgentEvent::Text("a".into()));
        apply_run_event(&mut live, &AgentEvent::Text("b".into()));
        assert_eq!(live.text, "ab");
        for _ in 0..2 {
            apply_run_event(&mut live, &AgentEvent::ToolUse { name: "Read".into(), input: serde_json::json!({}) });
        }
        assert_eq!(live.tool_calls, 2);
        apply_run_event(&mut live, &AgentEvent::Error("cancelled".into()));
        assert_eq!(live.status, CardStatus::Cancelled);
        let mut done = LiveRun::default();
        apply_run_event(&mut done, &AgentEvent::Done { result: "ok".into(), structured: None });
        assert_eq!(done.status, CardStatus::Done);
    }

    #[test]
    fn error_shows_reason() {
        let mut live = LiveRun::default();
        apply_run_event(&mut live, &AgentEvent::Error("claude not found at x".into()));
        assert_eq!(live.status, CardStatus::Failed("claude not found at x".into()));
    }

    #[test]
    fn score_rows_in_rubric_order() {
        let review = sdp_core::PlanReview {
            summary: "s".into(),
            // Reversed on purpose: rows must follow the rubric, not the reply.
            criteria: sdp_core::RUBRIC
                .iter()
                .rev()
                .map(|(id, _, _)| sdp_core::CriterionScore {
                    id: id.to_string(),
                    score: 70,
                    reason: format!("{id} why"),
                })
                .collect(),
            questions: vec![],
            features: vec![],
        };
        let rows = score_rows(&review);
        assert_eq!(rows.len(), 8);
        assert_eq!(rows[0], ("Goal and success measure".to_string(), 15, 70, "goal why".to_string()));
        assert_eq!(rows[7].0, "Integrations and data");
    }

    fn st(status: StageStatus) -> sdp_core::StageState {
        sdp_core::StageState { status, ..Default::default() }
    }

    #[test]
    fn usage_note_prefers_the_limit() {
        use sdp_core::{LimitState, LimitStatus};
        let limit = |status, used_pct| LimitStatus { status, resets_at: None, used_pct };
        assert_eq!(usage_note(Some(&limit(LimitState::Ok, Some(38))), 4.2), Some(("5h 38%".to_string(), false)));
        assert_eq!(usage_note(Some(&limit(LimitState::Warning, Some(85))), 0.0), Some(("5h 85%".to_string(), true)));
        // No share from the CLI: the cost of today, and nothing at all when that is 0.
        assert_eq!(usage_note(Some(&limit(LimitState::Ok, None)), 1.5), Some(("Today $1.50".to_string(), false)));
        assert_eq!(usage_note(None, 0.0), None);
        let reset = chrono::Utc::now();
        let rejected = LimitStatus { status: LimitState::Rejected, resets_at: Some(reset), used_pct: Some(100) };
        let time = reset.with_timezone(&chrono::Local).format("%H:%M");
        assert_eq!(usage_note(Some(&rejected), 0.0), Some((format!("Limit reached, resets at {time}"), true)));
        let no_time = limit(LimitState::Rejected, None);
        assert_eq!(usage_note(Some(&no_time), 0.0), Some(("Limit reached".to_string(), true)));
    }

    #[test]
    fn readout_formats() {
        use sdp_core::{Level, RunUsage};
        let usage = RunUsage { tokens: 12_400, cost_usd: Some(0.18), duration_ms: 41_000 };
        assert_eq!(readout(Some(Level::Fast), Some("haiku"), Some(&usage)), "fast · haiku · 41 s · 12.4k tok · $0.18");
        // The CLI's full model id is cut to its family and version.
        assert_eq!(readout(Some(Level::Deep), Some("claude-opus-5-6-20260301"), None), "deep · opus-5-6");
        assert_eq!(readout(None, None, None), "");
        let long = RunUsage { tokens: 950, cost_usd: None, duration_ms: 125_400 };
        assert_eq!(readout(None, Some("sonnet"), Some(&long)), "sonnet · 2 min 5 s · 950 tok");
        let big = RunUsage { tokens: 2_340_000, cost_usd: Some(12.0), duration_ms: 400 };
        assert_eq!(readout(None, None, Some(&big)), "0 s · 2.3M tok · $12.00");
    }

    #[test]
    fn header_actions_table() {
        use StageStatus::*;
        let a = header_actions(&st(GatePassed), Some(&st(NotStarted)), 0);
        assert_eq!((a.lock, a.pass, a.composer), (true, false, true));
        let a = header_actions(&st(GatePassed), Some(&st(NotStarted)), 1);
        assert_eq!((a.lock, a.pass), (false, false));
        let a = header_actions(&st(Locked), Some(&st(NotStarted)), 0);
        assert_eq!((a.lock, a.pass, a.composer, a.unlock), (false, true, false, true));
        assert!(header_actions(&st(Locked), Some(&st(Stale)), 0).pass);
        assert!(!header_actions(&st(Locked), Some(&st(Stale)), 1).unlock);
        assert!(!header_actions(&st(GatePassed), None, 0).unlock);
        assert!(!header_actions(&st(Locked), Some(&st(Active)), 0).pass);
        assert!(!header_actions(&st(Locked), None, 0).pass);
        assert!(header_actions(&st(Active), None, 0).composer);
    }

    #[test]
    fn current_stage_is_the_first_unlocked_one() {
        use StageStatus::*;
        let mk = |a, b| vec![(StageKind::Discuss, st(a)), (StageKind::FeatureLock, st(b))];
        assert_eq!(current_stage(&mk(Locked, Active)), StageKind::FeatureLock);
        assert_eq!(current_stage(&mk(Active, NotStarted)), StageKind::Discuss);
        assert_eq!(current_stage(&mk(Locked, Locked)), StageKind::FeatureLock);
        assert_eq!(current_stage(&[]), StageKind::Discuss);
    }

    #[test]
    fn images_are_known_by_extension() {
        for yes in ["inputs/shot.png", "a.JPG", "b.jpeg", "c.webp", "d.gif"] {
            assert!(is_image(yes), "{yes}");
        }
        for no in ["plan.pdf", "notes.md", "image", "x.svg", "png"] {
            assert!(!is_image(no), "{no}");
        }
    }

    #[test]
    fn pasted_image_is_saved_with_its_type() {
        let d = tempfile::tempdir().unwrap();
        let png = save_pasted_image(d.path(), ImageFormat::Png, b"png-bytes").unwrap().unwrap();
        assert!(png.starts_with(d.path()) && png.extension().unwrap() == "png", "{png:?}");
        assert_eq!(std::fs::read(&png).unwrap(), b"png-bytes");
        let jpg = save_pasted_image(d.path(), ImageFormat::Jpeg, b"j").unwrap().unwrap();
        assert_ne!(png, jpg);
        // Claude reads png, jpeg, gif and webp only.
        assert!(save_pasted_image(d.path(), ImageFormat::Tiff, b"t").unwrap().is_none());
    }

    #[test]
    fn only_web_links_stay_clickable() {
        for ok in ["https://example.com/a?b=1", "http://example.com", "HTTPS://Example.com"] {
            assert!(web_link(ok), "{ok}");
        }
        for bad in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "x-apple.systempreferences:com.apple.preference",
            "vscode://file/tmp/x",
            "smb://host/share",
            "example.com",
            "/tmp/x",
            "https:",
            "",
        ] {
            assert!(!web_link(bad), "{bad}");
        }
    }

    #[test]
    fn only_passive_files_open() {
        let dir = tempfile::tempdir().unwrap();
        let file = |name: &str| {
            let p = dir.path().join(name);
            std::fs::write(&p, "x").unwrap();
            p
        };
        let args =
            |p: &std::path::Path| open_args(p).iter().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>();
        let plan = file("plan.md");
        assert_eq!(args(&plan), ["-t".to_string(), plan.display().to_string()]);
        let pdf = file("brief.PDF");
        assert_eq!(args(&pdf), [pdf.display().to_string()]);
        for bad in ["notes.command", "run.terminal", "tool", "page.html", "brief.pdf.command"] {
            let p = file(bad);
            assert_eq!(args(&p), ["-R".to_string(), p.display().to_string()], "{bad}");
        }
        #[cfg(unix)]
        {
            let link = dir.path().join("link.pdf");
            std::os::unix::fs::symlink(&pdf, &link).unwrap();
            assert_eq!(args(&link)[0], "-R");
        }
    }
}
