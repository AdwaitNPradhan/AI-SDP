//! What the engine tests share: a studio repo in a temp folder and a fake CLI.
#![allow(dead_code)] // Each test file uses its own part of it.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use sdp_agents::{Engine, EngineConfig, EngineError, EngineUpdate, PersonMessage, RunLimits};
use sdp_core::{ProjectConfig, RunPurpose, RunStatus, StageKind, StageStatus, ThreadEntry, Track};
use tokio::sync::mpsc::UnboundedReceiver;

pub const SLUG: &str = "acme-crm";
pub const LEAD: &str = "specialized-master-plan-architect";

pub fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/claude").join(name)
}

pub fn git(root: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(root).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

pub struct Harness {
    pub dir: tempfile::TempDir,
    pub engine: Arc<Engine>,
    pub rx: UnboundedReceiver<EngineUpdate>,
}

impl Harness {
    /// `seq`: fixtures the fake CLI hands out one per run, in order. `env`: extra lines for the wrapper.
    pub fn new(seq: &[&str], env: &[&str]) -> Harness {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("studio");
        std::fs::create_dir_all(&root).unwrap();
        git(&root, &["init", "-q"]);
        git(&root, &["config", "user.name", "Test Person"]);
        git(&root, &["config", "user.email", "test@example.invalid"]);
        git(&root, &["config", "commit.gpgsign", "false"]);

        let agents = dir.path().join("agents");
        std::fs::create_dir_all(&agents).unwrap();
        for id in [
            LEAD,
            "product-trend-researcher",
            "research-synthesist",
            "product-manager",
            "backend-architect",
            "project-manager-senior",
        ] {
            std::fs::write(
                agents.join(format!("{id}.md")),
                format!("---\nname: {id}\ndescription: Test.\n---\nYou are {id}.\n"),
            )
            .unwrap();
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
            "#!/bin/sh\nexport FAKE_SEQ_DIR='{}'\nexport FAKE_ARGS_OUT='{}'\nexport FAKE_STDIN_OUT='{}'\nexport FAKE_CWD_OUT='{}'\n",
            seq_dir.display(),
            dir.path().join("args.txt").display(),
            dir.path().join("stdin.txt").display(),
            dir.path().join("cwd.txt").display()
        );
        for line in env {
            script.push_str(&format!("export {line}\n"));
        }
        script.push_str(&format!("exec '{}' \"$@\"\n", fake.display()));
        std::fs::write(&wrapper, script).unwrap();
        Command::new("chmod").arg("+x").arg(&wrapper).status().unwrap();

        let _ = (root, agents, wrapper);
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        let engine = Engine::new(Harness::config(dir.path()), tx).unwrap();
        engine.create_project(ProjectConfig::new("Acme CRM", "Acme", Track::Fixed)).unwrap();
        Harness { dir, engine, rx }
    }

    pub fn config(dir: &Path) -> EngineConfig {
        EngineConfig {
            studio_root: dir.join("studio"),
            agents_dir: dir.join("agents"),
            claude_program: dir.join("claude"),
            limits: RunLimits { run_minutes: 1, ..Default::default() },
            rt: tokio::runtime::Handle::current(),
        }
    }

    /// A second engine on the same studio: what the app sees after it is closed and opened again.
    pub fn restart(&self) -> Arc<Engine> {
        Engine::new(Harness::config(self.dir.path()), tokio::sync::mpsc::unbounded_channel().0).unwrap()
    }

    pub fn root(&self) -> PathBuf {
        self.dir.path().join("studio")
    }

    pub fn stage_dir(&self) -> PathBuf {
        self.root().join("projects").join(SLUG).join("stages").join(StageKind::Discuss.dir_name())
    }

    /// Score, research both features, and wait until the gate has passed. Leaves inputs/plan.md.
    pub async fn pass_gate(&mut self) {
        let plan = self.dir.path().join("plan.md");
        std::fs::write(&plan, "# Plan\n\nA CRM.").unwrap();
        let msg = PersonMessage { text: "Here is the plan".into(), attachments: vec![plan], ..Default::default() };
        self.engine.send_message(SLUG, StageKind::Discuss, msg).unwrap();
        self.until_runs_end(3).await;
        eventually(|| self.state().status == StageStatus::GatePassed).await;
    }

    pub fn send(&self, text: &str) -> Result<(), EngineError> {
        self.engine.send_message(SLUG, StageKind::Discuss, PersonMessage { text: text.into(), ..Default::default() })
    }

    /// Collects thread entries until `n` runs have ended.
    pub async fn until_runs_end(&mut self, n: usize) -> Vec<ThreadEntry> {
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

    /// How the runs ended that the app started again by itself. Reads the updates until `n` runs have ended.
    pub async fn runs_again(&mut self, n: usize) -> Vec<RunStatus> {
        let (mut again, mut ended) = (vec![], 0);
        while ended < n {
            let up = tokio::time::timeout(Duration::from_secs(20), self.rx.recv()).await.expect("timed out").unwrap();
            match up {
                EngineUpdate::RunAgain { status, .. } => again.push(status),
                EngineUpdate::Thread { entry: ThreadEntry::RunEnded { .. }, .. } => ended += 1,
                _ => {}
            }
        }
        again
    }

    pub fn submit(&self, answers: Vec<sdp_core::Answer>) -> Result<(), EngineError> {
        self.engine.submit_answers(SLUG, StageKind::Discuss, answers)
    }

    pub fn thread(&self) -> Vec<ThreadEntry> {
        let text = std::fs::read_to_string(self.stage_dir().join("thread.jsonl")).unwrap();
        text.lines().map(|l| serde_json::from_str(l).unwrap()).collect()
    }

    pub fn state(&self) -> sdp_core::StageState {
        toml::from_str(&std::fs::read_to_string(self.stage_dir().join("state.toml")).unwrap()).unwrap()
    }

    /// One Vec of args per CLI call, in call order.
    pub fn calls(&self) -> Vec<Vec<String>> {
        let text = std::fs::read_to_string(self.dir.path().join("args.txt")).unwrap_or_default();
        text.split("---\n").filter(|c| !c.is_empty()).map(|c| c.lines().map(str::to_string).collect()).collect()
    }

    /// The working folder of each CLI call, in call order.
    pub fn cwds(&self) -> Vec<String> {
        let text = std::fs::read_to_string(self.dir.path().join("cwd.txt")).unwrap_or_default();
        text.lines().map(str::to_string).collect()
    }

    pub fn stdin(&self) -> String {
        std::fs::read_to_string(self.dir.path().join("stdin.txt")).unwrap_or_default()
    }

    /// The names of the files in `inputs/`, sorted.
    pub fn inputs(&self) -> Vec<String> {
        self.engine.stage_view(SLUG, StageKind::Discuss).unwrap().inputs
    }

    pub fn run_commits(&self) -> usize {
        git(&self.root(), &["log", "--format=%s"]).lines().filter(|l| l.starts_with("Run ")).count()
    }
}

/// Background work (commits, gate updates) finishes after the last update; poll for it.
pub async fn eventually(mut check: impl FnMut() -> bool) {
    for _ in 0..240 {
        if check() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("condition not met in 12 s");
}

pub fn started(entries: &[ThreadEntry]) -> Vec<(String, RunPurpose)> {
    entries
        .iter()
        .filter_map(|e| match e {
            ThreadEntry::RunStarted { agent, purpose, .. } => Some((agent.clone(), purpose.clone())),
            _ => None,
        })
        .collect()
}

/// What each run read, in start order.
pub fn messages(h: &Harness) -> Vec<String> {
    h.stdin().split("\n---\n").filter(|m| !m.is_empty()).map(Into::into).collect()
}

/// The ids of the runs that ended with `status`, in order.
pub fn ended(h: &Harness, status: RunStatus) -> Vec<String> {
    let of = |e: ThreadEntry| match e {
        ThreadEntry::RunEnded { run_id, status: s, .. } if s == status => Some(run_id),
        _ => None,
    };
    h.thread().into_iter().filter_map(of).collect()
}
