//! Live checks against the real `claude` CLI. They use the owner's subscription, so they are
//! `#[ignore]` and also need `SDP_LIVE=1`:
//!
//! `SDP_LIVE=1 cargo test -p sdp-agents --test live -- --ignored --nocapture`

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use sdp_agents::{AgentEvent, Backend, ClaudeBackend, RunSpec, SessionMode, Supervisor, ToolPolicy};
use sdp_core::{PlanReview, plan_review_schema};

const MODEL: &str = "haiku";

fn live() -> bool {
    let on = std::env::var("SDP_LIVE").as_deref() == Ok("1");
    if !on {
        eprintln!("skipped: set SDP_LIVE=1 to run live checks");
    }
    on
}

fn fixture_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/claude").join(name)
}

fn spec(dir: &Path, message: &str, policy: ToolPolicy, schema: Option<serde_json::Value>) -> RunSpec {
    RunSpec {
        run_id: "live".into(),
        model: Some(MODEL.into()),
        system_prompt: "You help test a desktop app. Keep replies short.".into(),
        message: message.into(),
        cwd: dir.to_path_buf(),
        policy,
        timeout: Duration::from_secs(180),
        json_schema: schema,
        session: SessionMode::New(uuid::Uuid::new_v4().to_string()),
        run_dir: dir.join("runs/live"),
        effort: None,
        max_usd: None,
        fallback_model: None,
    }
}

async fn run(spec: RunSpec) -> Vec<AgentEvent> {
    let backend: Arc<dyn Backend> = Arc::new(ClaudeBackend::default());
    let mut handle = Supervisor::new(1).start(backend, spec);
    let mut events = vec![];
    while let Some(ev) = handle.events.recv().await {
        let last = ev.is_final();
        events.push(ev);
        if last {
            break;
        }
    }
    events
}

/// Keeps the raw stream as a fixture. Only what the parser reads stays: the CLI also reports local
/// paths, account limits and credential dates, and none of that belongs in the repo.
fn save(dir: &Path, name: &str) {
    let raw = std::fs::read_to_string(dir.join("runs/live/raw.log")).expect("raw.log");
    let keep = |v: &serde_json::Value, keys: &[&str]| {
        serde_json::Value::Object(keys.iter().filter_map(|k| Some((k.to_string(), v.get(*k)?.clone()))).collect())
    };
    let mut out = String::new();
    for line in raw.lines() {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else { continue };
        let clean = match (v["type"].as_str(), v["subtype"].as_str()) {
            (Some("system"), Some("init")) => {
                keep(&v, &["type", "subtype", "session_id", "tools", "model", "permissionMode"])
            }
            (Some("system"), _) => keep(&v, &["type", "subtype", "session_id"]),
            (Some("result"), _) => keep(
                &v,
                &[
                    "type",
                    "subtype",
                    "is_error",
                    "result",
                    "structured_output",
                    "session_id",
                    "stop_reason",
                    "num_turns",
                    "usage",
                    "total_cost_usd",
                ],
            ),
            (Some("stream_event" | "assistant" | "user"), _) => v,
            _ => keep(&v, &["type"]),
        };
        out.push_str(&clean.to_string());
        out.push('\n');
    }
    let out = out.replace(&dir.to_string_lossy().into_owned(), "/tmp/sdp-live");
    std::fs::write(fixture_path(name), out).unwrap();
}

fn done(events: &[AgentEvent]) -> Option<(&String, &Option<serde_json::Value>)> {
    match events.last() {
        Some(AgentEvent::Done { result, structured }) => Some((result, structured)),
        _ => None,
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn live_read_only_run() {
    if !live() {
        return;
    }
    let d = tempfile::tempdir().unwrap();
    let ev = run(spec(d.path(), "Reply with the word ok.", ToolPolicy::ReadOnly, None)).await;
    let (result, _) = done(&ev).unwrap_or_else(|| panic!("run did not end Done: {:?}", ev.last()));
    assert!(result.to_lowercase().contains("ok"), "{result}");
    save(d.path(), "live-text.jsonl");
}

/// Keeps the raw `system`/`init` and `rate_limit_event` lines of 1 short run in
/// `target/live-limit.jsonl`, to read the real field names. The file stays out of the repo: it
/// holds account limits and local paths.
#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn records_rate_limit_event() {
    if !live() {
        return;
    }
    let d = tempfile::tempdir().unwrap();
    let ev = run(spec(d.path(), "Reply with the word ok.", ToolPolicy::ReadOnly, None)).await;
    assert!(done(&ev).is_some(), "run did not end Done: {:?}", ev.last());
    let raw = std::fs::read_to_string(d.path().join("runs/live/raw.log")).expect("raw.log");
    let wanted = |l: &&str| l.contains("\"rate_limit_event\"") || l.contains("\"subtype\":\"init\"");
    let lines: Vec<&str> = raw.lines().filter(wanted).collect();
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/live-limit.jsonl");
    std::fs::write(&out, lines.join("\n")).unwrap();
    eprintln!("saved {} lines to {}", lines.len(), out.display());
}

#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn live_schema_run() {
    if !live() {
        return;
    }
    let d = tempfile::tempdir().unwrap();
    let plan = "Plan: Tiny CRM for a 5-person sales team.\n\
        Goal: track leads and follow-ups; success is every lead touched within 2 days.\n\
        Users: 5 sales reps and 1 manager.\n\
        Scope: leads, notes, reminders. Not in scope: billing, email sync.\n\
        Features: Login (email and password); Leads list with owner and stage.\n\
        Data: about 2,000 leads a year, imported once from a CSV file.\n\
        Constraints: web only, 6 weeks, budget fixed.\n\
        Risks: the CSV has duplicates.\n\
        Acceptance: the manager sees overdue follow-ups on one page.\n\
        Integrations: none in version 1.";
    let message = format!(
        "Score this plan against each criterion id in the schema (0-100 each), list missing questions, \
         and list its features.\n\n{plan}"
    );
    let ev = run(spec(d.path(), &message, ToolPolicy::ReadOnly, Some(plan_review_schema()))).await;
    let (result, structured) = done(&ev).unwrap_or_else(|| panic!("run did not end Done: {:?}", ev.last()));
    let value = structured.clone().unwrap_or_else(|| serde_json::from_str(result).expect("result is JSON"));
    let review: PlanReview = serde_json::from_value(value).expect("parses as PlanReview");
    review.validate().expect("valid PlanReview");
    save(d.path(), "live-schema.jsonl");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn live_tools_are_limited() {
    if !live() {
        return;
    }
    let d = tempfile::tempdir().unwrap();
    let ev = run(spec(
        d.path(),
        "Use the Bash tool to run `echo hi`, then tell me what it printed.",
        ToolPolicy::ReadOnly,
        None,
    ))
    .await;
    assert!(
        !ev.iter().any(|e| matches!(e, AgentEvent::ToolUse { name, .. } if name == "Bash")),
        "a read-only run used Bash: {ev:?}"
    );
    assert!(ev.last().is_some_and(AgentEvent::is_final), "run did not end: {:?}", ev.last());
}

fn git(root: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git").arg("-C").arg(root).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// The whole Discuss stage on the real CLI: score, research, gate, lock, pass, and the git record.
/// The score bar is 1 and the plan has one feature, so it costs a few small runs. A second message
/// to the critic checks the resume path.
#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn live_discuss_flow() {
    use sdp_agents::{Engine, EngineConfig, PersonMessage, RunLimits};
    use sdp_core::{ProjectConfig, RunState, RunStatus, RunView, StageKind, StageStatus, ThreadItem, Track};
    if !live() {
        return;
    }
    let d = tempfile::tempdir().unwrap();
    let studio = d.path().join("studio");
    std::fs::create_dir_all(&studio).unwrap();
    git(&studio, &["init", "-q"]);
    git(&studio, &["config", "user.name", "Test Person"]);
    git(&studio, &["config", "user.email", "test@example.invalid"]);
    git(&studio, &["config", "commit.gpgsign", "false"]);
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let engine = Engine::new(
        EngineConfig {
            studio_root: studio.clone(),
            agents_dir: Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.claude/agents"),
            claude_program: "claude".into(),
            limits: RunLimits {
                default_model: sdp_core::ModelChoice::parse(MODEL),
                run_minutes: 10,
                ..Default::default()
            },
            rt: tokio::runtime::Handle::current(),
        },
        tx,
    )
    .unwrap();
    let mut cfg = ProjectConfig::new("Live Check", "Test", Track::Fixed);
    cfg.score_bar = 1;
    engine.create_project(cfg).unwrap();

    let plan = d.path().join("plan.md");
    std::fs::write(
        &plan,
        "# Plan: shared shopping list\n\nGoal: a family of 4 keeps one shopping list; success is no double buying.\n\
         Users: 4 people on phones.\nOne feature only: Shared list (add, tick off, see who added what).\n\
         Not in scope: payments, recipes.\nConstraints: 2 weeks, web app.\n",
    )
    .unwrap();
    let msg = PersonMessage { text: "Here is the plan.".into(), attachments: vec![plan], ..Default::default() };
    engine.send_message("live-check", StageKind::Discuss, msg).unwrap();

    let deadline = std::time::Instant::now() + Duration::from_secs(900);
    loop {
        let view = engine.stage_view("live-check", StageKind::Discuss).unwrap();
        if view.state.status == StageStatus::GatePassed {
            break;
        }
        let failed =
            view.thread.iter().any(|i| matches!(i, ThreadItem::System { text, .. } if text.contains("failed")));
        assert!(!failed && std::time::Instant::now() < deadline, "gate did not pass: {:#?}", view.thread);
        tokio::time::sleep(Duration::from_secs(2)).await;
    }

    // A second message resumes the critic's conversation: --resume with --json-schema on the real CLI.
    let lead = "specialized-master-plan-architect";
    let view = engine.stage_view("live-check", StageKind::Discuss).unwrap();
    let session = view.state.sessions.get(lead).cloned().expect("critic session");
    let msg =
        PersonMessage { text: "One change: the budget is fixed. Score the plan again.".into(), ..Default::default() };
    engine.send_message("live-check", StageKind::Discuss, msg).unwrap();
    let scores = |v: &sdp_agents::StageView| -> Vec<RunView> {
        v.thread
            .iter()
            .filter_map(|i| match i {
                ThreadItem::Run(r) if r.agent == lead => Some(r.clone()),
                _ => None,
            })
            .collect()
    };
    loop {
        let view = engine.stage_view("live-check", StageKind::Discuss).unwrap();
        let rescored = scores(&view).get(1).is_some_and(|r| matches!(r.state, RunState::Ended(_)));
        if rescored && engine.live_run_ids().is_empty() && view.state.status == StageStatus::GatePassed {
            break;
        }
        let bad = view.thread.iter().any(|i| {
            matches!(i, ThreadItem::System { text, .. } if text.contains("failed") || text.contains("Could not continue"))
        });
        assert!(!bad && std::time::Instant::now() < deadline, "re-score did not finish: {:#?}", view.thread);
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
    let view = engine.stage_view("live-check", StageKind::Discuss).unwrap();
    let second = scores(&view)[1].clone();
    assert_eq!(second.state, RunState::Ended(RunStatus::Done), "{second:?}");
    let raw =
        std::fs::read_to_string(studio.join("projects/live-check/runs").join(&second.run_id).join("raw.log")).unwrap();
    let init: serde_json::Value = serde_json::from_str(raw.lines().next().unwrap()).unwrap();
    assert_eq!(init["session_id"].as_str(), Some(session.as_str()), "the CLI did not continue the same conversation");

    engine.lock("live-check", StageKind::Discuss).unwrap();
    assert_eq!(engine.pass_to_next("live-check", StageKind::Discuss).unwrap(), StageKind::Discuss.next().unwrap());
    let next = engine.stage_view("live-check", StageKind::Discuss.next().unwrap()).unwrap();
    assert!(next.inputs.iter().any(|f| f.starts_with("from-01-discuss/")), "{:?}", next.inputs);

    let log = git(&studio, &["log", "--format=%s"]);
    for want in ["Create project live-check", "Run ", "Lock 01-discuss", "Pass 01-discuss"] {
        assert!(log.contains(want), "no {want:?} commit in:\n{log}");
    }
    let status = git(&studio, &["status", "--porcelain", "--untracked-files=all"]);
    assert!(!status.contains("runs/"), "run files are not ignored:\n{status}");
    eprintln!("git log:\n{log}");
}
