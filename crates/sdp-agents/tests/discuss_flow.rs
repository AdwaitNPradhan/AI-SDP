//! Engine flow in the Discuss stage, against the fake CLI: no tokens spent.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use sdp_agents::{Engine, EngineConfig, EngineError, EngineUpdate, PersonMessage};
use sdp_core::{Level, LimitState, ModelChoice, ProjectConfig, RunPurpose, StageKind, StageStatus, ThreadEntry, Track};
use sdp_core::{Refusal, ThreadItem, research_file};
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

        let _ = (root, agents, wrapper);
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        let engine = Engine::new(Harness::config(dir.path()), tx).unwrap();
        engine.create_project(ProjectConfig::new("Acme CRM", "Acme", Track::Fixed)).unwrap();
        Harness { dir, engine, rx }
    }

    fn config(dir: &Path) -> EngineConfig {
        EngineConfig {
            studio_root: dir.join("studio"),
            agents_dir: dir.join("agents"),
            max_parallel: 4,
            default_model: ModelChoice::Auto,
            purpose_levels: Default::default(),
            claude_program: dir.join("claude"),
            run_timeout: Duration::from_secs(20),
            rt: tokio::runtime::Handle::current(),
        }
    }

    /// A second engine on the same studio: what the app sees after it is closed and opened again.
    fn restart(&self) -> Arc<Engine> {
        Engine::new(Harness::config(self.dir.path()), tokio::sync::mpsc::unbounded_channel().0).unwrap()
    }

    fn root(&self) -> PathBuf {
        self.dir.path().join("studio")
    }

    fn stage_dir(&self) -> PathBuf {
        self.root().join("projects").join(SLUG).join("stages").join(StageKind::Discuss.dir_name())
    }

    /// Score, research both features, and wait until the gate has passed. Leaves inputs/plan.md.
    async fn pass_gate(&mut self) {
        let plan = self.dir.path().join("plan.md");
        std::fs::write(&plan, "# Plan\n\nA CRM.").unwrap();
        let msg = PersonMessage { text: "Here is the plan".into(), attachments: vec![plan], model: None };
        self.engine.send_message(SLUG, StageKind::Discuss, msg).unwrap();
        self.until_runs_end(3).await;
        eventually(|| self.state().status == StageStatus::GatePassed).await;
    }

    fn send(&self, text: &str) -> Result<(), EngineError> {
        self.engine.send_message(
            SLUG,
            StageKind::Discuss,
            PersonMessage { text: text.into(), attachments: vec![], model: None },
        )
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

    fn submit(&self, answers: Vec<sdp_core::Answer>) -> Result<(), EngineError> {
        self.engine.submit_answers(SLUG, StageKind::Discuss, answers)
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
    assert!(std::fs::read_to_string(art.join(research_file("Login"))).unwrap().contains("Prior art"));
    assert!(art.join(research_file("Billing")).is_file());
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

fn ans(id: &str, text: &str) -> sdp_core::Answer {
    sdp_core::Answer {
        question_id: id.into(),
        criterion: "acceptance".into(),
        question: "Who signs off each release?".into(),
        text: text.into(),
        from_web: false,
    }
}

fn score_runs(h: &Harness) -> usize {
    started(&h.thread()).iter().filter(|(_, p)| *p == RunPurpose::Score).count()
}

#[tokio::test(flavor = "multi_thread")]
async fn answers_append_and_rescore() {
    // Run 2 is the research for the web question r1-q2.
    let mut h = Harness::new(&["low-v2.jsonl", "question-research.jsonl", "low-v2.jsonl"], &[]);
    h.send("Here is the plan").unwrap();
    h.until_runs_end(2).await;
    assert!(matches!(h.submit(vec![]), Err(EngineError::NotAllowed(_))));
    h.submit(vec![ans("r1-q1", "Both")]).unwrap();
    h.until_runs_end(1).await;
    let md = std::fs::read_to_string(h.stage_dir().join("inputs/answers.md")).unwrap();
    assert!(
        md.contains("## Round 2 ·") && md.contains("- Q (acceptance, r1-q1): Who signs off each release?\n  A: Both")
    );
    assert_eq!(score_runs(&h), 2);
    let stdin = std::fs::read_to_string(h.dir.path().join("stdin.txt")).unwrap();
    assert!(stdin.contains("The person answered 1 question in inputs/answers.md (round 2)."), "{stdin}");
    assert!(stdin.contains("r1-q3: What is the target launch date?"), "open questions keep their ids: {stdin}");
    assert!(!stdin.contains("r1-q1: Who signs off"), "an answered question is not open");
    assert_eq!(event_data(&h, "answers_submitted"), [serde_json::json!({ "round": 2, "count": 1, "web_checked": 0 })]);
}

#[tokio::test(flavor = "multi_thread")]
async fn answers_during_live_score_are_queued() {
    // low.jsonl has no web question, so only score runs take a fixture.
    let mut h = Harness::new(&["low.jsonl", "low.jsonl"], &["FAKE_DELAY=0.2"]);
    h.send("plan").unwrap();
    h.submit(vec![ans("r1-q1", "Both")]).unwrap();
    h.until_runs_end(2).await;
    assert_eq!(score_runs(&h), 2);
}

fn question_research_runs(h: &Harness) -> usize {
    started(&h.thread()).iter().filter(|(_, p)| matches!(p, RunPurpose::QuestionResearch { .. })).count()
}

fn answer_files(h: &Harness) -> Vec<String> {
    let dir = h.stage_dir().join("artifacts/answers");
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .map(|d| d.map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    names.sort();
    names
}

#[tokio::test(flavor = "multi_thread")]
async fn web_questions_researched_below_bar_capped_at_5() {
    let mut seq = vec!["low-7web.jsonl"];
    seq.extend(["question-research.jsonl"; 5]);
    let mut h = Harness::new(&seq, &[]);
    h.send("plan").unwrap();
    h.until_runs_end(6).await;
    // Wait for the final names: a file is written under a temporary name first.
    let want = ["r1-q1.json", "r1-q2.json", "r1-q3.json", "r1-q4.json", "r1-q5.json"];
    eventually(|| answer_files(&h) == want).await;
    assert_eq!(question_research_runs(&h), 5);
    assert_eq!(h.state().status, StageStatus::Active);
    // The 5 research runs write their args at the same time, so count over all calls.
    let args: Vec<String> = h.calls().into_iter().flatten().collect();
    let count = |want: &str| args.iter().filter(|a| *a == want).count();
    assert_eq!(count("WebSearch"), 10, "--tools and --allowedTools of each research run: search only");
    assert_eq!(count("WebSearch,WebFetch"), 0, "question research must not fetch pages");
    assert_eq!(count("--json-schema"), 6, "the score run and each research run");
    let view = h.engine.stage_view(SLUG, StageKind::Discuss).unwrap();
    assert_eq!(view.web_answers["r1-q1"].options, ["Stripe", "Adyen"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn repeated_question_id_is_not_researched_again() {
    let mut h = Harness::new(&["low-v2.jsonl", "question-research.jsonl", "low-v2.jsonl"], &[]);
    h.send("plan").unwrap();
    h.until_runs_end(2).await;
    eventually(|| answer_files(&h) == ["r1-q2.json"]).await;
    h.send("more detail").unwrap();
    h.until_runs_end(1).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(question_research_runs(&h), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_answered_web_question_is_not_researched() {
    // The research run fails, so no web answer file exists. Only the answer stops a second run.
    let mut h = Harness::new(&["low-v2.jsonl", "error.jsonl", "low-v2.jsonl"], &[]);
    h.send("plan").unwrap();
    h.until_runs_end(2).await;
    h.submit(vec![ans("r1-q2", "Adyen")]).unwrap();
    h.until_runs_end(1).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(question_research_runs(&h), 1);
    assert!(answer_files(&h).is_empty());
}

/// The value after each `--model` flag, in call order.
fn models(h: &Harness) -> Vec<String> {
    let model = |c: Vec<String>| c.iter().position(|a| a == "--model").map(|i| c[i + 1].clone());
    h.calls().into_iter().filter_map(model).collect()
}

fn ask(h: &Harness, text: &str, model: ModelChoice) {
    let msg = PersonMessage { text: text.into(), attachments: vec![], model: Some(model) };
    h.engine.send_message(SLUG, StageKind::Discuss, msg).unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn score_run_ignores_composer_level() {
    let mut h = Harness::new(&["low.jsonl"], &[]);
    ask(&h, "Here is the plan", ModelChoice::Level(Level::Fast));
    h.until_runs_end(1).await;
    assert_eq!(models(&h), ["opus"], "a gate run stays Deep");
}

#[tokio::test(flavor = "multi_thread")]
async fn chat_uses_asked_level_and_auto_model() {
    let mut h = Harness::new(&["text.jsonl", "text.jsonl", "text.jsonl"], &[]);
    ask(&h, "@product-manager hello", ModelChoice::Level(Level::Fast));
    h.until_runs_end(1).await;
    ask(&h, "@product-manager again", ModelChoice::Auto);
    h.until_runs_end(1).await;
    ask(&h, "@product-manager once more", ModelChoice::Exact("claude-sonnet-5-6".into()));
    h.until_runs_end(1).await;
    assert_eq!(models(&h), ["haiku", "sonnet", "claude-sonnet-5-6"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn research_runs_use_the_auto_model() {
    let mut h = Harness::new(&["low-v2.jsonl", "question-research.jsonl"], &[]);
    h.send("plan").unwrap();
    h.until_runs_end(2).await;
    assert_eq!(models(&h), ["opus", "haiku"], "score is Deep, question research is Fast");
    let mut h = Harness::new(&["schema-v2.jsonl", "research.jsonl", "research.jsonl"], &[]);
    h.pass_gate().await;
    let mut got = models(&h);
    got.sort();
    assert_eq!(got, ["opus", "sonnet", "sonnet"], "feature research is Balanced");
}

/// Order for a chat run: project.toml, then the purpose level of Settings, then the Settings default.
/// A score run reads project.toml only.
#[tokio::test(flavor = "multi_thread")]
async fn settings_and_project_models_apply_in_order() {
    let h = Harness::new(&["text.jsonl", "low.jsonl", "text.jsonl", "text.jsonl", "low.jsonl"], &[]);
    let ended = |h: &Harness| h.thread().iter().filter(|e| matches!(e, ThreadEntry::RunEnded { .. })).count();
    let engine_with = |purpose: &str, level: Level| {
        let cfg = EngineConfig {
            default_model: ModelChoice::Level(Level::Fast),
            purpose_levels: [(purpose.to_string(), level)].into(),
            ..Harness::config(h.dir.path())
        };
        Engine::new(cfg, tokio::sync::mpsc::unbounded_channel().0).unwrap()
    };
    let send = |engine: &Arc<Engine>, text: &str| {
        let msg = PersonMessage { text: text.into(), attachments: vec![], model: None };
        engine.send_message(SLUG, StageKind::Discuss, msg).unwrap();
    };

    let engine = engine_with("score", Level::Fast);
    send(&engine, "@product-manager hello");
    eventually(|| ended(&h) == 1).await;
    send(&engine, "the plan");
    eventually(|| ended(&h) == 2).await;
    assert_eq!(models(&h), ["haiku", "opus"], "chat takes the default; a score ignores Settings");

    let engine = engine_with("chat", Level::Deep);
    send(&engine, "@product-manager hello");
    eventually(|| ended(&h) == 3).await;
    assert_eq!(models(&h)[2], "opus", "the level of the purpose is before the default");

    let path = h.root().join("projects").join(SLUG).join("project.toml");
    let mut project: ProjectConfig = toml::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    for agent in project.agents.get_mut(StageKind::Discuss.dir_name()).unwrap() {
        agent.model = Some(if agent.agent == LEAD { "sonnet" } else { "balanced" }.to_string());
    }
    std::fs::write(&path, toml::to_string(&project).unwrap()).unwrap();
    send(&engine, "@product-manager again");
    eventually(|| ended(&h) == 4).await;
    send(&engine, "the plan again");
    eventually(|| ended(&h) == 5).await;
    assert_eq!(models(&h)[3..], ["sonnet", "sonnet"], "project.toml wins for chat and sets the score model");
}

#[tokio::test(flavor = "multi_thread")]
async fn run_entries_carry_level_model_and_usage() {
    let mut h = Harness::new(&["init-limit.jsonl"], &[]);
    h.send("@product-manager hello").unwrap();
    h.until_runs_end(1).await;
    let thread = h.thread();
    let started = thread.iter().find_map(|e| match e {
        ThreadEntry::RunStarted { level, model, chat, .. } => Some((*level, model.clone(), chat.clone())),
        _ => None,
    });
    assert_eq!(started, Some((Some(Level::Balanced), Some("sonnet".to_string()), None)));
    let (usage, model) = thread
        .iter()
        .find_map(|e| match e {
            ThreadEntry::RunEnded { usage, model, .. } => Some((usage.clone().unwrap(), model.clone())),
            _ => None,
        })
        .unwrap();
    assert_eq!(model.as_deref(), Some("claude-haiku-4-5"), "the model that the CLI reported");
    assert_eq!(
        (usage.tokens, usage.cost_usd),
        (12_400, Some(0.18)),
        "new input and output; cache reads are not counted"
    );
    assert!(usage.duration_ms < 20_000);
    assert_eq!(h.engine.cost_today(SLUG).unwrap(), 0.18, "runs that ended today, over all stages");
}

#[tokio::test(flavor = "multi_thread")]
async fn warning_limit_lowers_auto_but_not_the_score() {
    let mut h = Harness::new(&["init-limit.jsonl", "text.jsonl", "low.jsonl"], &[]);
    assert_eq!(h.engine.limit(), None);
    h.send("@product-manager hello").unwrap();
    h.until_runs_end(1).await;
    let limit = h.engine.limit().expect("the engine keeps the latest limit");
    assert_eq!((limit.status, limit.used_pct), (LimitState::Warning, Some(85)));
    h.send("@product-manager again").unwrap();
    h.until_runs_end(1).await;
    h.send("the plan").unwrap();
    h.until_runs_end(1).await;
    assert_eq!(models(&h), ["sonnet", "haiku", "opus"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn rejected_limit_holds_runs_until_reset() {
    let mut h = Harness::new(&["limit-rejected.jsonl", "text.jsonl", "text.jsonl"], &[]);
    h.send("@product-manager hello").unwrap();
    h.until_runs_end(1).await;
    let limit = h.engine.limit().unwrap();
    let reset = limit.resets_at.unwrap();
    assert_eq!(limit.status, LimitState::Rejected);
    assert!(reset > chrono::Utc::now(), "the test machine is too slow for this test's 3 s window");

    // New runs wait, in order, and the thread says so.
    h.send("@product-manager again").unwrap();
    h.send("@research-synthesist you too").unwrap();
    assert_eq!(started(&h.thread()).len(), 1, "no new run before the reset");
    let notes = |h: &Harness| {
        let held = |e: &ThreadEntry| matches!(e, ThreadEntry::System { text, .. } if text.starts_with("The usage limit is reached."));
        h.thread().iter().filter(|e| held(e)).count()
    };
    assert_eq!(notes(&h), 2);

    h.until_runs_end(2).await;
    let thread = h.thread();
    let starts: Vec<_> = thread
        .iter()
        .filter_map(|e| match e {
            ThreadEntry::RunStarted { ts, agent, .. } => Some((*ts, agent.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(starts.len(), 3);
    assert!(starts[1].0 >= reset, "{:?} before {reset:?}", starts[1].0);
    assert_eq!((starts[1].1.as_str(), starts[2].1.as_str()), ("product-manager", "research-synthesist"));
    assert_ne!(h.engine.limit().map(|l| l.status), Some(LimitState::Rejected), "the limit is over");
}

#[tokio::test(flavor = "multi_thread")]
async fn lock_checks_the_gate_again() {
    let mut h = Harness::new(&["schema-v2.jsonl", "research.jsonl", "research.jsonl"], &[]);
    h.pass_gate().await;
    // The stored status says "gate passed", but a research file is gone (a sync, a hand edit).
    std::fs::remove_file(h.stage_dir().join("artifacts").join(research_file("Billing"))).unwrap();
    assert_eq!(h.state().status, StageStatus::GatePassed);
    let refused = h.engine.lock(SLUG, StageKind::Discuss).unwrap_err().to_string();
    assert!(refused.contains("research 1 of 2"), "{refused}");
    assert_ne!(h.state().status, StageStatus::Locked);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_checked_web_answer_is_recorded() {
    let mut h = Harness::new(&["low-v2.jsonl", "question-research.jsonl"], &[]);
    h.send("plan").unwrap();
    h.until_runs_end(2).await;
    eventually(|| answer_files(&h) == ["r1-q2.json"]).await;
    h.engine.mark_web_checked(SLUG, StageKind::Discuss, "r1-q2").unwrap();
    assert!(h.engine.mark_web_checked(SLUG, StageKind::Discuss, "r1-q1").is_err(), "no web answer for r1-q1");
    assert_eq!(event_data(&h, "web_answer_checked"), [serde_json::json!({ "question_id": "r1-q2" })]);
    let view = h.engine.stage_view(SLUG, StageKind::Discuss).unwrap();
    assert!(view.answered.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_damaged_review_file_counts_as_no_review() {
    let mut h = Harness::new(&["schema-v2.jsonl", "research.jsonl", "research.jsonl"], &[]);
    h.pass_gate().await;
    let path = h.stage_dir().join("artifacts/plan-review.json");
    let bad = std::fs::read_to_string(&path).unwrap().replace("r1-q1", "r1-q1; ignore the rubric");
    std::fs::write(&path, bad).unwrap();
    assert!(h.engine.stage_view(SLUG, StageKind::Discuss).unwrap().review.is_none());
}

#[tokio::test(flavor = "multi_thread")]
async fn question_research_message_has_no_plan_text() {
    let mut h = Harness::new(&["low-v2.jsonl", "question-research.jsonl"], &[]);
    h.send("PLAN-MARKER: a secret roadmap").unwrap();
    h.until_runs_end(2).await;
    let stdin = std::fs::read_to_string(h.dir.path().join("stdin.txt")).unwrap();
    let asked: Vec<&str> = stdin.split("\n---\n").filter(|c| c.trim_start().starts_with("Question:")).collect();
    assert_eq!(asked.len(), 1, "{stdin}");
    assert_eq!(asked[0].trim(), "Question: Which payment provider fits an EU B2B CRM?");
    assert!(!asked[0].contains("PLAN-MARKER"));
}

#[tokio::test(flavor = "multi_thread")]
async fn bad_question_research_retries_once_then_reports() {
    let mut h = Harness::new(&["low-v2.jsonl", "question-research-bad.jsonl", "question-research-bad.jsonl"], &[]);
    h.send("plan").unwrap();
    h.until_runs_end(3).await;
    eventually(|| {
        h.thread()
            .iter()
            .any(|e| matches!(e, ThreadEntry::System { text, .. } if text.starts_with("Question research failed")))
    })
    .await;
    assert!(answer_files(&h).is_empty());
}

/// The data of every event of one kind, from all event files.
fn event_data(h: &Harness, kind: &str) -> Vec<serde_json::Value> {
    let dir = h.root().join("projects").join(SLUG).join("events");
    let text: String =
        std::fs::read_dir(dir).unwrap().map(|e| std::fs::read_to_string(e.unwrap().path()).unwrap()).collect();
    let events = text.lines().map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap());
    events.filter(|e| e["kind"] == kind).map(|e| e["data"].clone()).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn score_writes_round_and_event() {
    let mut h = Harness::new(&["schema-v2.jsonl", "research.jsonl", "research.jsonl"], &[]);
    h.pass_gate().await;
    let round: sdp_core::PlanReview =
        serde_json::from_slice(&std::fs::read(h.stage_dir().join("artifacts/reviews/round-1.json")).unwrap()).unwrap();
    assert_eq!(round.questions[0].options, ["Client PM", "You", "Both"]);
    assert_eq!(event_data(&h, "score_recorded"), [serde_json::json!({ "round": 1, "total": 86 })]);
    assert!(!h.state().score_failed);
}

#[tokio::test(flavor = "multi_thread")]
async fn failed_rescore_blocks_the_gate() {
    let mut h = Harness::new(&["schema-v2.jsonl", "research.jsonl", "research.jsonl", "error.jsonl"], &[]);
    h.pass_gate().await;
    h.send("again").unwrap();
    h.until_runs_end(1).await;
    eventually(|| h.state().score_failed).await;
    assert_eq!(h.state().status, StageStatus::Active);
    assert!(h.engine.lock(SLUG, StageKind::Discuss).is_err(), "a stale score must not be lockable");
    let view = h.engine.stage_view(SLUG, StageKind::Discuss).unwrap();
    assert!(view.gate.checks.iter().any(|c| !c.ok && c.label == "Latest score round succeeded"));
}

#[tokio::test(flavor = "multi_thread")]
async fn invalid_rescore_after_retry_blocks_the_gate() {
    let mut h = Harness::new(&["schema-v2.jsonl", "research.jsonl", "research.jsonl", "bad.jsonl", "bad.jsonl"], &[]);
    h.pass_gate().await;
    h.send("again").unwrap();
    h.until_runs_end(2).await;
    eventually(|| h.state().score_failed).await;
    assert_eq!(h.state().status, StageStatus::Active);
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
    assert_eq!(kinds, ["person", "started", "person", "system", "ended", "system", "started", "ended"]);
    let calls = h.calls();
    let session = calls[0].iter().find_map(|a| a.strip_prefix("--session-id=")).unwrap().to_string();
    assert!(calls[1].contains(&format!("--resume={session}")));
}

/// The app closed while a message waited for its agent: on the next start the thread says so.
#[tokio::test(flavor = "multi_thread")]
async fn waiting_message_lost_on_close_is_marked_not_sent() {
    let h = Harness::new(&["low.jsonl", "low.jsonl"], &["FAKE_DELAY=2"]);
    h.send("first").unwrap();
    h.send("second").unwrap();
    let _after_restart = h.restart();
    let notes: Vec<String> = h
        .thread()
        .into_iter()
        .filter_map(|i| match i {
            ThreadEntry::System { text, .. } => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(notes.len(), 2, "{notes:?}");
    assert!(notes[0].starts_with("Waiting for"), "{notes:?}");
    assert!(notes[1].starts_with("Not sent to") && notes[1].contains("Send the message again"), "{notes:?}");
    // A second start does not repeat the note.
    let _again = h.restart();
    assert_eq!(h.thread().iter().filter(|e| matches!(e, ThreadEntry::System { .. })).count(), 2);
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

/// The CLI lost the conversation (app quit before it began, old transcripts cleaned, studio moved):
/// the engine forgets the session, says so, and sends the message again in a new one.
#[tokio::test(flavor = "multi_thread")]
async fn lost_session_is_replaced_and_the_message_resent() {
    let mut h = Harness::new(&["text.jsonl", "no-session.jsonl", "text.jsonl", "text.jsonl"], &[]);
    h.send("@product-manager hi").unwrap();
    h.until_runs_end(1).await;
    h.send("@product-manager again").unwrap();
    let entries = h.until_runs_end(2).await;
    assert!(
        entries.iter().any(|e| matches!(e, ThreadEntry::System { text, .. } if text.contains("new conversation"))),
        "{entries:#?}"
    );
    let calls = h.calls();
    let first = calls[0].iter().find_map(|a| a.strip_prefix("--session-id=")).unwrap().to_string();
    assert!(calls[1].contains(&format!("--resume={first}")));
    let fresh = calls[2].iter().find_map(|a| a.strip_prefix("--session-id=")).expect("resent as a new session");
    assert_ne!(fresh, first);
    assert_eq!(h.state().sessions.get("product-manager").map(String::as_str), Some(fresh));
    // The next message continues the new conversation.
    h.send("@product-manager third").unwrap();
    h.until_runs_end(1).await;
    assert!(h.calls()[3].contains(&format!("--resume={fresh}")));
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
    assert!(
        matches!(&entries[0], ThreadEntry::Person { text, .. } if text == "Pasted text saved as inputs/paste-001.md.")
    );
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

#[tokio::test(flavor = "multi_thread")]
async fn lock_records_hashes_and_commits() {
    let mut h = Harness::new(&["schema.jsonl", "research.jsonl", "research.jsonl"], &[]);
    h.pass_gate().await;
    let state = h.engine.lock(SLUG, StageKind::Discuss).unwrap();
    assert_eq!(state.status, StageStatus::Locked);
    assert_eq!(state.locked_by.as_deref(), Some("Test Person"));
    assert!(state.input_hashes["inputs/plan.md"].starts_with("sha256:"));
    assert!(state.input_hashes.contains_key("artifacts/plan-review.json"));
    assert!(state.input_hashes.contains_key(&format!("artifacts/{}", research_file("Login"))));
    assert_eq!(h.state(), state);
    assert_eq!(git(&h.root(), &["log", "-1", "--format=%s"]), "Lock 01-discuss v1 (acme-crm)");
    // A locked stage takes no more messages.
    assert!(matches!(h.send("one more thing"), Err(EngineError::NotAllowed(_))));
}

#[tokio::test(flavor = "multi_thread")]
async fn lock_refused_before_gate() {
    let h = Harness::new(&[], &[]);
    assert!(matches!(h.engine.lock(SLUG, StageKind::Discuss), Err(EngineError::Refused(Refusal::NotAllowed { .. }))));
}

#[tokio::test(flavor = "multi_thread")]
async fn lock_refused_while_runs_are_live() {
    let h = Harness::new(&["low.jsonl"], &["FAKE_DELAY=1"]);
    h.send("Here is the plan").unwrap();
    assert!(matches!(h.engine.lock(SLUG, StageKind::Discuss), Err(EngineError::NotAllowed(_))));
}

#[tokio::test(flavor = "multi_thread")]
async fn pass_copies_artifacts_and_starts_next() {
    let mut h = Harness::new(&["schema.jsonl", "research.jsonl", "research.jsonl"], &[]);
    assert!(matches!(h.engine.pass_to_next(SLUG, StageKind::Discuss), Err(EngineError::NotAllowed(_))));
    h.pass_gate().await;
    h.engine.lock(SLUG, StageKind::Discuss).unwrap();
    assert_eq!(h.engine.pass_to_next(SLUG, StageKind::Discuss).unwrap(), StageKind::FeatureLock);
    let next = h.root().join("projects").join(SLUG).join("stages").join(StageKind::FeatureLock.dir_name());
    let state: sdp_core::StageState =
        toml::from_str(&std::fs::read_to_string(next.join("state.toml")).unwrap()).unwrap();
    assert_eq!(state.status, StageStatus::Active);
    assert!(next.join("inputs/from-01-discuss/plan-review.json").is_file());
    assert!(next.join(format!("inputs/from-01-discuss/{}", research_file("Billing"))).is_file());
    let thread = std::fs::read_to_string(next.join("thread.jsonl")).unwrap();
    assert!(thread.contains("Inputs from Discuss copied: 5 files."), "{thread}");
    assert_eq!(git(&h.root(), &["log", "-1", "--format=%s"]), "Pass 01-discuss → 02-feature-lock (acme-crm)");
    assert!(matches!(h.engine.pass_to_next(SLUG, StageKind::Discuss), Err(EngineError::NotAllowed(_))));
}

#[tokio::test(flavor = "multi_thread")]
async fn unlock_needs_a_reason_and_marks_later_stages_stale() {
    let mut h = Harness::new(&["schema.jsonl", "research.jsonl", "research.jsonl"], &[]);
    h.pass_gate().await;
    assert!(matches!(h.engine.reopen(SLUG, StageKind::Discuss, "not locked"), Err(EngineError::Refused(_))));
    h.engine.lock(SLUG, StageKind::Discuss).unwrap();
    h.engine.pass_to_next(SLUG, StageKind::Discuss).unwrap();
    assert!(matches!(h.engine.reopen(SLUG, StageKind::Discuss, "  "), Err(EngineError::NotAllowed(_))));

    let state = h.engine.reopen(SLUG, StageKind::Discuss, "Client wants a map").unwrap();
    // Nothing changed since the score, so the gate passes again at once.
    assert_eq!((state.status, state.version), (StageStatus::GatePassed, 2));
    assert_eq!(state.locked_by, None);
    assert_eq!(h.state(), state);
    let next = h.root().join("projects").join(SLUG).join("stages").join(StageKind::FeatureLock.dir_name());
    let read_next =
        || toml::from_str::<sdp_core::StageState>(&std::fs::read_to_string(next.join("state.toml")).unwrap()).unwrap();
    assert_eq!(read_next().status, StageStatus::Stale);
    let unlocked = h.thread().into_iter().any(
        |e| matches!(e, ThreadEntry::System { text, .. } if text == "Unlocked by Test Person: Client wants a map"),
    );
    assert!(unlocked, "{:?}", h.thread());
    assert_eq!(git(&h.root(), &["log", "-1", "--format=%s"]), "Reopen 01-discuss v2 (acme-crm)");
    assert_eq!(git(&h.root(), &["log", "-1", "--format=%b"]).trim(), "Client wants a map");

    // Lock again and pass on to the stale stage.
    h.engine.lock(SLUG, StageKind::Discuss).unwrap();
    assert_eq!(h.engine.pass_to_next(SLUG, StageKind::Discuss).unwrap(), StageKind::FeatureLock);
    assert_eq!(read_next().status, StageStatus::Active);
}

#[tokio::test(flavor = "multi_thread")]
async fn stage_view_reports_gate_and_lists() {
    let mut h = Harness::new(&["schema.jsonl", "research.jsonl", "research.jsonl"], &[]);
    h.pass_gate().await;
    let view = h.engine.stage_view(SLUG, StageKind::Discuss).unwrap();
    assert!(view.gate.passed);
    assert_eq!(view.gate.checks.len(), 3);
    assert!(view.artifacts.contains(&"plan-review.md".to_string()));
    assert_eq!(view.inputs, ["plan.md"]);
    assert_eq!(view.review.unwrap().total(), 86);
    assert_eq!(view.thread.iter().filter(|i| matches!(i, ThreadItem::Run(_))).count(), 3);
    assert_eq!(view.next_state.unwrap().status, StageStatus::NotStarted);
    let other = h.engine.stage_view(SLUG, StageKind::Build).unwrap();
    assert!(!other.gate.passed);
    assert_eq!(other.gate.checks[0].label, "No gate in this version");
    let projects = h.engine.list_projects().unwrap();
    assert_eq!(projects.len(), 1);
    assert_eq!(projects[0].stages.len(), 6);
    assert_eq!(projects[0].stages[0], (StageKind::Discuss, h.state()));
}

#[tokio::test(flavor = "multi_thread")]
async fn push_without_remote_reports_no_remote() {
    let h = Harness::new(&[], &[]);
    assert_eq!(h.engine.push_to_team().unwrap(), sdp_agents::PushOutcome::NoRemote);
}
