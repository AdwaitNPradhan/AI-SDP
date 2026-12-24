//! Test helpers: an engine on a temp studio with a local git identity.

use std::sync::Arc;

use sdp_agents::{Engine, EngineConfig, EngineUpdate, RunLimits};

/// A folder with mode 000 gives the same kind of error as a folder that macOS refuses. It opens again at the end.
pub struct Closed(std::path::PathBuf);

impl Closed {
    pub fn new(path: &std::path::Path) -> Closed {
        std::fs::set_permissions(path, std::os::unix::fs::PermissionsExt::from_mode(0o000)).unwrap();
        Closed(path.to_path_buf())
    }
}

impl Drop for Closed {
    fn drop(&mut self) {
        let _ = std::fs::set_permissions(&self.0, std::os::unix::fs::PermissionsExt::from_mode(0o755));
    }
}

pub struct TestEngine {
    pub engine: Arc<Engine>,
    pub dir: tempfile::TempDir,
    pub rx: tokio::sync::mpsc::UnboundedReceiver<EngineUpdate>,
    pub _rt: tokio::runtime::Runtime,
}

fn git(root: &std::path::Path, args: &[&str]) {
    assert!(std::process::Command::new("git").arg("-C").arg(root).args(args).status().unwrap().success());
}

/// The CLI does not exist: runs fail fast with "claude not found".
pub fn test_engine() -> TestEngine {
    engine_with("no-such-claude")
}

/// The CLI takes its time: runs stay live until the test ends.
pub fn slow_engine() -> TestEngine {
    script_engine("exec sleep 20")
}

/// The usage limit is reached, and it resets in 2 days: only the first run starts.
pub fn limit_engine() -> TestEngine {
    let at = (chrono::Utc::now() + chrono::Duration::days(2)).timestamp();
    script_engine(&format!(
        r#"echo '{{"type":"rate_limit_event","rate_limit_info":{{"status":"rejected","resetsAt":{at}}}}}'; exit 1"#
    ))
}

/// Each run answers with a score that passes and has 2 features to research.
pub fn score_engine() -> TestEngine {
    let score = concat!(env!("CARGO_MANIFEST_DIR"), "/../sdp-agents/tests/fixtures/claude/schema-v2.jsonl");
    script_engine(&format!("cat > /dev/null; cat '{score}'"))
}

fn script_engine(script: &str) -> TestEngine {
    let te = engine_with("fake-cli");
    let program = te.dir.path().join("fake-cli");
    std::fs::write(&program, format!("#!/bin/sh\n{script}\n")).unwrap();
    std::fs::set_permissions(&program, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    te
}

/// Never the real CLI: `program` is a file in the temp folder of the test.
fn engine_with(program: &str) -> TestEngine {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let studio = dir.path().join("studio");
    let agents = dir.path().join("agents");
    std::fs::create_dir_all(&agents).unwrap();
    let roster = sdp_core::ProjectConfig::new("x", "y", sdp_core::Track::Fixed).agents;
    for a in roster.values().flatten() {
        let id = &a.agent;
        std::fs::write(
            agents.join(format!("{id}.md")),
            format!("---\nname: {id}\ndescription: Test.\n---\nYou are {id}.\n"),
        )
        .unwrap();
    }
    std::fs::create_dir_all(&studio).unwrap();
    git(&studio, &["init", "-q"]);
    git(&studio, &["config", "user.name", "Test Person"]);
    git(&studio, &["config", "user.email", "test@example.invalid"]);
    git(&studio, &["config", "commit.gpgsign", "false"]);
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let cfg = EngineConfig {
        studio_root: studio,
        agents_dir: dir.path().join("agents"),
        claude_program: dir.path().join(program).to_string_lossy().into_owned().into(),
        limits: RunLimits { max_parallel: 1, run_minutes: 1, ..Default::default() },
        rt: rt.handle().clone(),
    };
    TestEngine { engine: Engine::new(cfg, tx).unwrap(), dir, rx, _rt: rt }
}
