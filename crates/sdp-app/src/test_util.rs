//! Test helpers: an engine on a temp studio with a local git identity.

use std::sync::Arc;

use sdp_agents::{Engine, EngineConfig, EngineUpdate};

pub struct TestEngine {
    pub engine: Arc<Engine>,
    pub dir: tempfile::TempDir,
    pub _rx: tokio::sync::mpsc::UnboundedReceiver<EngineUpdate>,
    pub _rt: tokio::runtime::Runtime,
}

fn git(root: &std::path::Path, args: &[&str]) {
    assert!(std::process::Command::new("git").arg("-C").arg(root).args(args).status().unwrap().success());
}

pub fn test_engine() -> TestEngine {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let studio = dir.path().join("studio");
    std::fs::create_dir_all(dir.path().join("agents")).unwrap();
    std::fs::create_dir_all(&studio).unwrap();
    git(&studio, &["init", "-q"]);
    git(&studio, &["config", "user.name", "Test Person"]);
    git(&studio, &["config", "user.email", "test@example.invalid"]);
    git(&studio, &["config", "commit.gpgsign", "false"]);
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let cfg = EngineConfig {
        studio_root: studio,
        agents_dir: dir.path().join("agents"),
        max_parallel: 1,
        default_model: "opus".into(),
        claude_program: "claude".into(),
        run_timeout: std::time::Duration::from_secs(5),
        rt: rt.handle().clone(),
    };
    TestEngine { engine: Engine::new(cfg, tx).unwrap(), dir, _rx: rx, _rt: rt }
}
