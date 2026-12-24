//! Supervisor tests against a fake CLI: no tokens spent.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sdp_agents::{
    AgentEvent, Backend, BackendError, ClaudeBackend, LineParser, RunSpec, SessionMode, Supervisor, ToolPolicy,
};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// The real Claude command, pointed at the fake script, with per-test env vars.
struct Fake {
    program: PathBuf,
    env: Vec<(&'static str, String)>,
}

impl Backend for Fake {
    fn command(&self, spec: &RunSpec) -> Result<tokio::process::Command, BackendError> {
        let mut cmd = ClaudeBackend { program: self.program.clone() }.command(spec)?;
        for (k, v) in &self.env {
            cmd.env(k, v);
        }
        Ok(cmd)
    }
    fn new_parser(&self) -> Box<dyn LineParser> {
        ClaudeBackend::default().new_parser()
    }
}

fn fake(env: &[(&'static str, &str)]) -> Arc<dyn Backend> {
    let mut env: Vec<_> = env.iter().map(|(k, v)| (*k, v.to_string())).collect();
    for (k, v) in env.iter_mut() {
        if *k == "FAKE_FIXTURE" {
            *v = fixtures().join("claude").join(&*v).to_string_lossy().into_owned();
        }
    }
    Arc::new(Fake { program: fixtures().join("fake-claude.sh"), env })
}

fn spec(dir: &Path, id: &str, timeout: Duration) -> RunSpec {
    RunSpec {
        run_id: id.into(),
        model: None,
        system_prompt: "sys".into(),
        message: "hello".into(),
        cwd: dir.to_path_buf(),
        policy: ToolPolicy::ReadOnly,
        timeout,
        json_schema: None,
        session: SessionMode::New("0193f1d2-6c8e-7a00-8000-000000000001".into()),
        run_dir: dir.join("runs").join(id),
        effort: None,
        max_usd: None,
        fallback_model: None,
    }
}

async fn collect(mut h: sdp_agents::RunHandle) -> Vec<AgentEvent> {
    let mut out = Vec::new();
    while let Some(e) = h.events.recv().await {
        out.push(e);
    }
    out
}

fn alive(pid: u32) -> bool {
    unsafe { libc::kill(pid as i32, 0) == 0 }
}

#[tokio::test(flavor = "multi_thread")]
async fn streams_and_ends_with_done() {
    let d = tempfile::tempdir().unwrap();
    let sup = Supervisor::new(4);
    let ev = collect(sup.start(fake(&[("FAKE_FIXTURE", "text.jsonl")]), spec(d.path(), "r1", Duration::from_secs(10))))
        .await;
    assert!(matches!(ev[0], AgentEvent::Spawned { .. }));
    assert!(matches!(ev.last(), Some(AgentEvent::Done { result, .. }) if result == "Hello"));
    assert_eq!(ev.iter().filter(|e| e.is_final()).count(), 1);
    let raw = std::fs::read_to_string(d.path().join("runs/r1/raw.log")).unwrap();
    assert_eq!(raw.lines().count(), 5);
}

#[tokio::test(flavor = "multi_thread")]
async fn missing_binary_yields_error() {
    let d = tempfile::tempdir().unwrap();
    let backend: Arc<dyn Backend> = Arc::new(ClaudeBackend { program: "/nonexistent/claude".into() });
    let ev = collect(Supervisor::new(1).start(backend, spec(d.path(), "r1", Duration::from_secs(5)))).await;
    assert_eq!(ev.len(), 1);
    assert!(
        matches!(&ev[0], AgentEvent::Error(e) if e.starts_with("claude not found at /nonexistent/claude")),
        "{ev:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn error_result_carries_the_stderr_reason() {
    let d = tempfile::tempdir().unwrap();
    let b = fake(&[("FAKE_FIXTURE", "no-session.jsonl")]);
    let ev = collect(Supervisor::new(1).start(b, spec(d.path(), "r1", Duration::from_secs(5)))).await;
    let Some(AgentEvent::Error(e)) = ev.last() else { panic!("{ev:?}") };
    assert!(e.starts_with("error_during_execution") && e.contains("No conversation found with session ID"), "{e}");
}

#[tokio::test(flavor = "multi_thread")]
async fn nonzero_exit_includes_stderr_tail() {
    let d = tempfile::tempdir().unwrap();
    let b = fake(&[("FAKE_FIXTURE", "empty.jsonl"), ("FAKE_EXIT", "1"), ("FAKE_STDERR", "Not logged in")]);
    let ev = collect(Supervisor::new(1).start(b, spec(d.path(), "r1", Duration::from_secs(5)))).await;
    let Some(AgentEvent::Error(e)) = ev.last() else { panic!("{ev:?}") };
    assert!(e.contains("code 1") && e.contains("Not logged in"), "{e}");
}

/// The error text goes to the thread file and so to the team.
#[tokio::test(flavor = "multi_thread")]
async fn an_error_text_has_no_credential() {
    let url = "https://person:MADE-UP@host.test/x.git";
    let d = tempfile::tempdir().unwrap();
    let cases = [
        ("short", format!("fatal: unable to access '{url}': no"), true),
        // Only the last 2048 bytes are kept: this text is so long that the cut is inside the login of the URL.
        ("cut", format!("{url} {}", "a ".repeat(1012)), false),
        ("one-word", format!("{url}/{}", "a".repeat(2025)), false),
    ];
    for (id, stderr, host) in cases {
        for fixture in ["empty.jsonl", "error.jsonl"] {
            let b = fake(&[("FAKE_FIXTURE", fixture), ("FAKE_EXIT", "1"), ("FAKE_STDERR", &stderr)]);
            let run = spec(d.path(), &format!("{id}-{fixture}"), Duration::from_secs(5));
            let ev = collect(Supervisor::new(1).start(b, run)).await;
            let Some(AgentEvent::Error(e)) = ev.last() else { panic!("{ev:?}") };
            assert!(!e.contains("MADE") && !e.contains("UP@") && !e.contains("person"), "{id}: {e}");
            assert_eq!(e.contains("host.test"), host, "{id}: {e}");
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn timeout_kills_process() {
    let d = tempfile::tempdir().unwrap();
    let b = fake(&[("FAKE_FIXTURE", "text.jsonl"), ("FAKE_DELAY", "5")]);
    let start = Instant::now();
    let ev = collect(Supervisor::new(1).start(b, spec(d.path(), "r1", Duration::from_millis(300)))).await;
    assert!(start.elapsed() < Duration::from_secs(4));
    let Some(AgentEvent::Spawned { pid }) = ev.first() else { panic!("{ev:?}") };
    assert!(matches!(ev.last(), Some(AgentEvent::Error(e)) if e == "timed out after 300ms"), "{ev:?}");
    assert!(!alive(*pid));
}

#[tokio::test(flavor = "multi_thread")]
async fn cancel_kills_process() {
    let d = tempfile::tempdir().unwrap();
    let b = fake(&[("FAKE_FIXTURE", "text.jsonl"), ("FAKE_DELAY", "5")]);
    let mut h = Supervisor::new(1).start(b, spec(d.path(), "r1", Duration::from_secs(30)));
    let Some(AgentEvent::Spawned { pid }) = h.events.recv().await else { panic!("no spawn") };
    h.canceller().cancel();
    let rest = collect(h).await;
    assert!(matches!(rest.last(), Some(AgentEvent::Error(e)) if e == "cancelled"), "{rest:?}");
    assert!(!alive(pid));
}

#[tokio::test(flavor = "multi_thread")]
async fn pool_limits_parallel_runs() {
    let d = tempfile::tempdir().unwrap();
    let sup = Supervisor::new(2);
    let log: Arc<Mutex<Vec<(Instant, i32)>>> = Arc::default();
    let mut tasks = Vec::new();
    for i in 0..5 {
        let b = fake(&[("FAKE_FIXTURE", "text.jsonl"), ("FAKE_DELAY", "0.05")]);
        let mut h = sup.start(b, spec(d.path(), &format!("r{i}"), Duration::from_secs(20)));
        let log = log.clone();
        tasks.push(tokio::spawn(async move {
            let mut done = false;
            while let Some(e) = h.events.recv().await {
                match e {
                    AgentEvent::Spawned { .. } => log.lock().unwrap().push((Instant::now(), 1)),
                    e if e.is_final() => {
                        done = matches!(e, AgentEvent::Done { .. });
                        log.lock().unwrap().push((Instant::now(), -1));
                    }
                    _ => {}
                }
            }
            done
        }));
    }
    for t in tasks {
        assert!(t.await.unwrap());
    }
    let mut log = log.lock().unwrap().clone();
    log.sort();
    let (mut live, mut max) = (0, 0);
    for (_, delta) in log {
        live += delta;
        max = max.max(live);
    }
    assert_eq!(max, 2);
}
