//! Engine flow in the Discuss stage, against the fake CLI: no tokens spent.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use sdp_agents::{Engine, EngineConfig, EngineError, EngineUpdate, PersonMessage};
use sdp_core::{ProjectConfig, RunPurpose, StageKind, StageStatus, ThreadEntry, Track};
use tokio::sync::mpsc::UnboundedReceiver;

const SLUG: &str = "acme-crm";
const LEAD: &str = "specialized-master-plan-architect";

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/claude").join(name)
}

fn git(root: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(root).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

struct Harness {
    dir: tempfile::TempDir,
    engine: Arc<Engine>,
    rx: UnboundedReceiver<EngineUpdate>,
}

impl Harness {
    /// `seq`: fixtures the fake CLI hands out one per run, in order. `env`: extra lines for the wrapper.
    fn new(seq: &[&str], env: &[&str]) -> Harness {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("studio");
        std::fs::create_dir_all(&root).unwrap();
        git(&root, &["init", "-q"]);
        git(&root, &["config", "user.name", "Test Person"]);
        git(&root, &["config", "user.email", "test@example.invalid"]);
        git(&root, &["config", "commit.gpgsign", "false"]);

        let agents = dir.path().join("agents");
        std::fs::create_dir_all(&agents).unwrap();
        for id in [LEAD, "product-trend-researcher", "research-synthesist", "product-manager"] {
            std::fs::write(agents.join(format!("{id}.md")), format!("---\nname: {id}\ndescription: Test.\n---\nYou are {id}.\n")).unwrap();
        }

        let seq_dir = dir.path().join("seq");
        std::fs::create_dir_all(&seq_dir).unwrap();
        for (i, f) in seq.iter().enumerate() {
            std::fs::copy(fixture(f), seq_dir.join(format!("{i:02}-{f}"))).unwrap();
        }
        // A per-test wrapper sets the fake's env, so parallel tests never share process env.
        let wrapper = dir.path().join("claude");
        let fake = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
        let mut script = format!(
            "#!/bin/sh\nexport FAKE_SEQ_DIR='{}'\nexport FAKE_ARGS_OUT='{}'\nexport FAKE_STDIN_OUT='{}'\n",
            seq_dir.display(),
            dir.path().join("args.txt").display(),
            dir.path().join("stdin.txt").display()
        );
        for line in env {
            script.push_str(&format!("export {line}\n"));
        }
        script.push_str(&format!("exec '{}' \"$@\"\n", fake.display()));
        std::fs::write(&wrapper, script).unwrap();
        Command::new("chmod").arg("+x").arg(&wrapper).status().unwrap();

        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        let engine = Engine::new(
            EngineConfig {
                studio_root: root,
                agents_dir: agents,
                max_parallel: 4,
                default_model: "opus".into(),
                claude_program: wrapper,
                run_timeout: Duration::from_secs(20),
                rt: tokio::runtime::Handle::current(),
            },
            tx,
        )
        .unwrap();
        engine.create_project(ProjectConfig::new("Acme CRM", "Acme", Track::Fixed)).unwrap();
        Harness { dir, engine, rx }
    }

    fn root(&self) -> PathBuf {
        self.dir.path().join("studio")
    }

    fn stage_dir(&self) -> PathBuf {
        self.root().join("projects").join(SLUG).join("stages").join(StageKind::Discuss.dir_name())
    }

    fn send(&self, text: &str) -> Result<(), EngineError> {
        self.engine.send_message(SLUG, StageKind::Discuss, PersonMessage { text: text.into(), attachments: vec![], model: None })
    }

    /// Collects thread entries until `n` runs have ended.
    async fn until_runs_end(&mut self, n: usize) -> Vec<ThreadEntry> {
        let mut out = Vec::new();
        let mut ended = 0;
        while ended < n {
            let up = tokio::time::timeout(Duration::from_secs(20), self.rx.recv()).await.expect("timed out").unwrap();
            if let EngineUpdate::Thread { entry, .. } = up {
                if matches!(entry, ThreadEntry::RunEnded { .. }) {
                    ended += 1;
                }
                out.push(entry);
            }
        }
        out
    }

    fn thread(&self) -> Vec<ThreadEntry> {
        let text = std::fs::read_to_string(self.stage_dir().join("thread.jsonl")).unwrap();
        text.lines().map(|l| serde_json::from_str(l).unwrap()).collect()
    }

    fn state(&self) -> sdp_core::StageState {
        toml::from_str(&std::fs::read_to_string(self.stage_dir().join("state.toml")).unwrap()).unwrap()
    }

    /// One Vec of args per CLI call, in call order.
    fn calls(&self) -> Vec<Vec<String>> {
        let text = std::fs::read_to_string(self.dir.path().join("args.txt")).unwrap_or_default();
        text.split("---\n").filter(|c| !c.is_empty()).map(|c| c.lines().map(str::to_string).collect()).collect()
    }

    fn run_commits(&self) -> usize {
        git(&self.root(), &["log", "--format=%s"]).lines().filter(|l| l.starts_with("Run ")).count()
    }
}

/// Background work (commits, gate updates) finishes after the last update; poll for it.
async fn eventually(mut check: impl FnMut() -> bool) {
    for _ in 0..100 {
        if check() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("condition not met in 5s");
}

fn started(entries: &[ThreadEntry]) -> Vec<(String, RunPurpose)> {
    entries
        .iter()
        .filter_map(|e| match e {
            ThreadEntry::RunStarted { agent, purpose, .. } => Some((agent.clone(), purpose.clone())),
            _ => None,
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn score_then_research_then_gate_passes() {
    let mut h = Harness::new(&["schema.jsonl", "research.jsonl", "research.jsonl"], &[]);
    h.send("Here is the plan").unwrap();
    let entries = h.until_runs_end(3).await;
    let runs = started(&entries);
    assert_eq!(runs[0], (LEAD.to_string(), RunPurpose::Score));
    assert_eq!(runs.iter().filter(|(a, _)| a == "product-trend-researcher").count(), 2);
    let art = h.stage_dir().join("artifacts");
    eventually(|| h.state().status == StageStatus::GatePassed).await;
    assert!(art.join("plan-review.json").is_file() && art.join("plan-review.md").is_file());
    assert!(std::fs::read_to_string(art.join("research/login.md")).unwrap().contains("Prior art"));
    assert!(art.join("research/billing.md").is_file());
    assert_eq!(h.state().score, Some(86));
    eventually(|| h.run_commits() == 3).await;
    let events = h.root().join("projects").join(SLUG).join("events");
    let session_log = std::fs::read_dir(&events)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.file_name().unwrap().to_string_lossy().starts_with("session-"))
        .unwrap();
    let log = std::fs::read_to_string(session_log).unwrap();
    assert!(log.contains("\"gate_passed\"") && log.contains("\"waiting_on_person\""));
    // Research runs use web tools and never see the inputs folder.
    let calls = h.calls();
    assert!(calls[0].iter().any(|a| a == "--json-schema"));
    assert!(calls[1..].iter().all(|c| c.iter().any(|a| a == "WebSearch,WebFetch")));
}

#[tokio::test(flavor = "multi_thread")]
async fn low_score_starts_no_research() {
    let mut h = Harness::new(&["low.jsonl"], &[]);
    h.send("Here is a thin plan").unwrap();
    h.until_runs_end(1).await;
    eventually(|| h.state().score == Some(60)).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(h.calls().len(), 1);
    assert_eq!(h.state().status, StageStatus::Active);
}

#[tokio::test(flavor = "multi_thread")]
async fn invalid_review_retries_once_then_reports() {
    let mut h = Harness::new(&["bad.jsonl", "bad.jsonl"], &[]);
    h.send("Here is the plan").unwrap();
    h.until_runs_end(2).await;
    eventually(|| matches!(h.thread().last(), Some(ThreadEntry::System { text, .. }) if text.starts_with("Plan review failed"))).await;
    let calls = h.calls();
    assert_eq!(calls.len(), 2);
    let session = calls[0].iter().find_map(|a| a.strip_prefix("--session-id=")).unwrap().to_string();
    assert!(calls[1].contains(&format!("--resume={session}")));
    assert_eq!(h.state().status, StageStatus::Active);
    assert_eq!(h.state().score, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn message_during_live_run_is_queued() {
    let mut h = Harness::new(&["low.jsonl", "low.jsonl"], &["FAKE_DELAY=0.3"]);
    h.send("first").unwrap();
    h.send("second").unwrap();
    let entries = h.until_runs_end(2).await;
    let kinds: Vec<&str> = entries
        .iter()
        .map(|e| match e {
            ThreadEntry::Person { .. } => "person",
            ThreadEntry::RunStarted { .. } => "started",
            ThreadEntry::RunEnded { .. } => "ended",
            ThreadEntry::System { .. } => "system",
        })
        .collect();
    assert_eq!(kinds, ["person", "started", "person", "ended", "started", "ended"]);
    let calls = h.calls();
    let session = calls[0].iter().find_map(|a| a.strip_prefix("--session-id=")).unwrap().to_string();
    assert!(calls[1].contains(&format!("--resume={session}")));
}

#[tokio::test(flavor = "multi_thread")]
async fn at_mention_routes_to_chat_agent() {
    let mut h = Harness::new(&["text.jsonl"], &[]);
    h.send("@product-manager hi").unwrap();
    let entries = h.until_runs_end(1).await;
    assert_eq!(started(&entries), [("product-manager".to_string(), RunPurpose::Chat)]);
    assert!(matches!(&entries[0], ThreadEntry::Person { to_agent: Some(a), .. } if a == "product-manager"));
    assert!(!h.calls()[0].iter().any(|a| a == "--json-schema"));
}

#[tokio::test(flavor = "multi_thread")]
async fn unknown_mention_is_refused() {
    let h = Harness::new(&[], &[]);
    assert!(matches!(h.send("@nobody hi"), Err(EngineError::UnknownAgent(_))));
    // "product" is the start of two agent ids, so it is not one agent.
    assert!(matches!(h.send("@product hi"), Err(EngineError::UnknownAgent(_))));
}

#[tokio::test(flavor = "multi_thread")]
async fn long_text_saved_as_input() {
    let mut h = Harness::new(&["low.jsonl"], &[]);
    h.send(&"x".repeat(2001)).unwrap();
    let entries = h.until_runs_end(1).await;
    assert_eq!(std::fs::read_to_string(h.stage_dir().join("inputs/paste-001.md")).unwrap().len(), 2001);
    assert!(matches!(&entries[0], ThreadEntry::Person { text, .. } if text == "Pasted text saved as inputs/paste-001.md."));
    // The agent gets the file name, not the text, and a list of files to read (it has no search tools).
    let stdin = std::fs::read_to_string(h.dir.path().join("stdin.txt")).unwrap();
    assert!(stdin.contains("- inputs/paste-001.md") && !stdin.contains("xxxxxxxx"), "{stdin}");
}

#[tokio::test(flavor = "multi_thread")]
async fn locked_stage_refuses_messages() {
    let h = Harness::new(&[], &[]);
    let path = h.stage_dir().join("state.toml");
    let mut state = h.state();
    state.status = StageStatus::Locked;
    std::fs::write(path, toml::to_string(&state).unwrap()).unwrap();
    assert!(matches!(h.send("hello"), Err(EngineError::NotAllowed(_))));
}
