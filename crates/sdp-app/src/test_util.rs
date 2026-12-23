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
        max_parallel: 1,
        default_model: sdp_core::ModelChoice::Auto,
        purpose_levels: Default::default(),
        // Never the real CLI: runs fail fast with "claude not found".
        claude_program: dir.path().join("no-such-claude").to_string_lossy().into_owned().into(),
        run_timeout: std::time::Duration::from_secs(5),
        rt: rt.handle().clone(),
    };
    TestEngine { engine: Engine::new(cfg, tx).unwrap(), dir, _rx: rx, _rt: rt }
}
