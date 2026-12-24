//! The run limits, the day budget and the git problems of the engine, against the fake CLI: no tokens spent.

mod common;

use std::time::Duration;

use sdp_agents::{EngineProblem, EngineUpdate, PersonMessage, RunLimits};
use sdp_core::{Level, ModelChoice, ProjectConfig, RunDot, RunStatus, StageKind, StageStatus, StepAction, Track};

use common::*;

fn limits() -> RunLimits {
    Harness::config(std::path::Path::new("")).limits
}

/// The value after a flag, for each CLI call. None: the call has no such flag.
fn values(h: &Harness, flag: &str) -> Vec<Option<String>> {
    let start = format!("{flag}=");
    let value = |call: Vec<String>| call.iter().find_map(|a| a.strip_prefix(&start)).map(str::to_string);
    h.calls().into_iter().map(value).collect()
}

fn ask(h: &Harness, text: &str, model: ModelChoice) {
    let msg = PersonMessage { text: text.into(), model: Some(model), ..Default::default() };
    h.engine.send_message(SLUG, StageKind::Discuss, msg).unwrap();
}

/// The state of the only run of an agent.
fn state(h: &Harness, agent: &str) -> Option<RunDot> {
    h.engine.runs(SLUG).unwrap().into_iter().find(|r| r.agent == agent).map(|r| r.state)
}

fn some(text: &str) -> Option<String> {
    Some(text.to_string())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_gate_run_has_no_fallback_model() {
    let mut h = Harness::new(&["low.jsonl", "text.jsonl", "text.jsonl", "text.jsonl", "text.jsonl"], &[]);
    h.engine.set_limits(RunLimits { busy_fallback: true, run_usd: Some(1.5), ..limits() });
    h.send("the plan").unwrap();
    h.until_runs_end(1).await;
    // An exact name stays exact, also when it is the name of a level model.
    for model in [ModelChoice::Auto, ModelChoice::Level(Level::Fast), ModelChoice::Exact("opus".into())] {
        ask(&h, "@product-manager hello", model);
        h.until_runs_end(1).await;
    }
    assert_eq!(values(&h, "--model"), [some("opus"), some("sonnet"), some("haiku"), some("opus")]);
    assert_eq!(values(&h, "--fallback-model"), [None, some("haiku"), None, None]);
    let usd = [None, some("1.5"), some("1.5"), some("1.5")];
    assert_eq!(values(&h, "--max-budget-usd"), usd, "a gate run that stops in the middle fails the round");

    // The CLI refuses a fallback that is the model itself.
    let level_models = ["sonnet", "sonnet", "opus"].map(String::from);
    h.engine.set_limits(RunLimits { busy_fallback: true, level_models, ..limits() });
    h.send("@product-manager again").unwrap();
    h.until_runs_end(1).await;
    assert_eq!(values(&h, "--fallback-model")[4], None);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_level_uses_its_model_from_the_limits() {
    let mut h = Harness::new(&["low.jsonl", "text.jsonl", "init-limit.jsonl", "text.jsonl", "text.jsonl"], &[]);
    let level_models = ["small", "middle", "large"].map(String::from);
    let new = RunLimits { level_models, lower_level_near_limit: false, ..limits() };
    h.engine.set_limits(new.clone());
    for text in ["the plan", "@product-manager 1", "@product-manager 2", "@product-manager 3"] {
        h.send(text).unwrap();
        h.until_runs_end(1).await;
    }
    let models = ["large", "middle", "middle", "middle"].map(some);
    assert_eq!(values(&h, "--model"), models, "the limit is near, and the switch is off");
    h.engine.set_limits(RunLimits { lower_level_near_limit: true, ..new });
    h.send("@product-manager 4").unwrap();
    h.until_runs_end(1).await;
    assert_eq!(values(&h, "--model")[4], some("small"));
}

#[tokio::test(flavor = "multi_thread")]
async fn new_limits_do_not_change_a_live_run() {
    let mut h = Harness::new(&["text.jsonl", "text.jsonl"], &["FAKE_DELAY=0.2"]);
    h.send("@product-manager hello").unwrap();
    eventually(|| state(&h, "product-manager") == Some(RunDot::Running)).await;
    h.engine.set_limits(RunLimits { run_minutes: 0, ..limits() });
    h.until_runs_end(1).await;
    assert_eq!(ended(&h, RunStatus::Done).len(), 1, "the live run keeps its time");
    h.send("@product-manager again").unwrap();
    h.until_runs_end(1).await;
    assert_eq!(ended(&h, RunStatus::Failed).len(), 1, "the next run has the new time");
}

#[tokio::test(flavor = "multi_thread")]
async fn more_places_start_a_waiting_run() {
    let h = Harness::new(&["live-text.jsonl", "live-text.jsonl"], &["FAKE_DELAY=0.3"]);
    h.engine.set_limits(RunLimits { max_parallel: 1, ..limits() });
    h.send("@product-manager hello").unwrap();
    eventually(|| state(&h, "product-manager") == Some(RunDot::Running)).await;
    h.send("@research-synthesist hello").unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(state(&h, "research-synthesist"), Some(RunDot::Waiting));
    h.engine.set_limits(RunLimits { max_parallel: 2, ..limits() });
    eventually(|| state(&h, "research-synthesist") == Some(RunDot::Running)).await;
    assert_eq!(state(&h, "product-manager"), Some(RunDot::Running), "the first run is still live");
}

#[tokio::test(flavor = "multi_thread")]
async fn fewer_places_do_not_stop_live_runs() {
    let mut h = Harness::new(&["text.jsonl", "live-text.jsonl", "text.jsonl"], &["FAKE_DELAY=0.3"]);
    let (short, long, next) = ("product-manager", "research-synthesist", "backend-architect");
    h.engine.set_limits(RunLimits { max_parallel: 2, ..limits() });
    // The second run starts after the first one took its fixture, so the first one is the short one.
    let seq = h.dir.path().join("seq");
    for (agent, fixture) in [(short, "00-text.jsonl.taken"), (long, "01-live-text.jsonl.taken")] {
        h.send(&format!("@{agent} hello")).unwrap();
        eventually(|| seq.join(fixture).exists()).await;
    }
    h.send(&format!("@{next} hello")).unwrap();
    h.engine.set_limits(RunLimits { max_parallel: 1, ..limits() });
    h.until_runs_end(1).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(state(&h, short), Some(RunDot::Done));
    assert_eq!(state(&h, long), Some(RunDot::Running));
    assert_eq!(state(&h, next), Some(RunDot::Waiting), "the place that got free is gone");
    h.until_runs_end(2).await;
    assert_eq!(ended(&h, RunStatus::Done).len(), 3);
}

fn problems(h: &mut Harness) -> Vec<EngineProblem> {
    let mut out = vec![];
    while let Ok(update) = h.rx.try_recv() {
        if let EngineUpdate::Problem(problem) = update {
            out.push(problem);
        }
    }
    out
}

/// Runs itself again with no global git config: only a child process can have an environment of its own.
#[tokio::test(flavor = "multi_thread")]
async fn a_missing_git_identity_is_one_problem() {
    if std::env::var_os("GIT_CONFIG_NOSYSTEM").is_none() {
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["a_missing_git_identity_is_one_problem", "--exact"])
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&child.stdout);
        assert!(child.status.success() && text.contains("1 passed"), "{text}");
        return;
    }
    let mut h = Harness::new(&[], &[]);
    let root = h.root();
    git(&root, &["config", "user.useConfigOnly", "true"]);
    let forget = || {
        git(&root, &["config", "--unset", "user.name"]);
        git(&root, &["config", "--unset", "user.email"]);
    };
    // Each new project is 1 commit.
    let make = |h: &Harness, name: &str| {
        h.engine.create_project(ProjectConfig::new(name, "Client", Track::Fixed)).unwrap();
    };
    forget();
    make(&h, "One");
    make(&h, "Two");
    assert_eq!(problems(&mut h), [EngineProblem::GitIdentity]);
    assert_eq!(h.engine.commit_problem(), Some(EngineProblem::GitIdentity));

    git(&root, &["config", "user.name", "Test Person"]);
    git(&root, &["config", "user.email", "test@example.invalid"]);
    make(&h, "Three");
    assert_eq!((problems(&mut h), h.engine.commit_problem()), (vec![], None));
    forget();
    make(&h, "Four");
    assert_eq!(problems(&mut h), [EngineProblem::GitIdentity], "a commit worked, so it is news again");
}

#[tokio::test(flavor = "multi_thread")]
async fn another_commit_error_has_its_first_line_and_its_details() {
    let mut h = Harness::new(&[], &[]);
    let hook = h.root().join(".git/hooks/pre-commit");
    std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
    std::fs::write(&hook, "#!/bin/sh\necho 'The hook says no.' >&2\necho 'A second line.' >&2\nexit 1\n").unwrap();
    std::fs::set_permissions(&hook, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    git(&h.root(), &["config", "core.hooksPath", ".git/hooks"]);
    h.engine.create_project(ProjectConfig::new("One", "Client", Track::Fixed)).unwrap();
    let found = problems(&mut h);
    let [EngineProblem::Commit { first_line, details }] = found.as_slice() else { panic!("{found:?}") };
    assert_eq!(first_line, "The hook says no.");
    assert!(details.contains("A second line."), "{details}");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_day_budget_holds_research_and_a_click_starts_it() {
    let mut h = Harness::new(&["schema-v2.jsonl", "research.jsonl", "research.jsonl"], &[]);
    // The score costs $0.05: at the limit counts as over it.
    h.engine.set_limits(RunLimits { day_pause_usd: Some(0.05), ..limits() });
    h.send("the plan").unwrap();
    h.until_runs_end(1).await;
    let held = |h: &Harness| {
        let steps = h.engine.next_steps(SLUG, StageKind::Discuss).unwrap();
        steps.into_iter().find(|s| s.action == StepAction::StartHeld).map(|s| s.label)
    };
    eventually(|| held(&h).is_some()).await;
    assert_eq!(held(&h).as_deref(), Some("Start 2 research runs (paused by today's budget)"));
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(h.calls().len(), 1, "nothing starts by itself");

    h.engine.start_held(SLUG).unwrap();
    assert_eq!(held(&h), None);
    h.until_runs_end(2).await;
    eventually(|| h.state().status == StageStatus::GatePassed).await;
    assert_eq!(h.calls().len(), 3);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_score_and_a_run_by_hand_change_what_the_budget_holds() {
    let seq = ["schema-v2.jsonl", "research.jsonl", "schema-v2.jsonl", "low.jsonl"];
    let mut h = Harness::new(&seq, &[]);
    h.engine.set_limits(RunLimits { day_pause_usd: Some(0.01), ..limits() });
    let held = |h: &Harness| {
        let steps = h.engine.next_steps(SLUG, StageKind::Discuss).unwrap();
        steps.into_iter().find(|s| s.action == StepAction::StartHeld).map(|s| s.label)
    };
    let one = Some("Start 1 research run (paused by today's budget)".to_string());
    h.send("the plan").unwrap();
    h.until_runs_end(1).await;
    eventually(|| held(&h).is_some()).await;
    h.engine.research_again(SLUG, StageKind::Discuss, Some("Login")).unwrap();
    assert_eq!(held(&h), one, "a person started the other one");
    h.until_runs_end(1).await;
    eventually(|| h.run_commits() == 2).await;
    h.send("the plan again").unwrap();
    h.until_runs_end(1).await;
    eventually(|| h.run_commits() == 3).await;
    assert_eq!(held(&h), one, "a second score holds nothing 2 times");
    // This score is under the bar, so it asks for no research.
    h.send("the plan, but worse").unwrap();
    h.until_runs_end(1).await;
    eventually(|| h.run_commits() == 4).await;
    assert_eq!(held(&h), None);
}

/// The score meets the usage limit, so the research after it waits for the reset. The score costs $0.05.
async fn with_a_limit_at_the_score(day_pause_usd: f64) -> Harness {
    let mut h = Harness::new(&["schema-v2.jsonl", "research.jsonl", "research.jsonl"], &["FAKE_RESET_IN=4"]);
    let first = h.dir.path().join("seq/00-schema-v2.jsonl");
    let limit = std::fs::read_to_string(fixture("limit-rejected.jsonl")).unwrap().lines().nth(1).unwrap().to_string();
    std::fs::write(&first, limit + "\n" + &std::fs::read_to_string(&first).unwrap()).unwrap();
    h.engine.set_limits(RunLimits { day_pause_usd: Some(day_pause_usd), ..limits() });
    h.send("the plan").unwrap();
    h.until_runs_end(1).await;
    eventually(|| h.run_commits() == 1).await;
    h
}

fn waits_for_the_limit(h: &Harness) -> usize {
    h.engine.stage_view(SLUG, StageKind::Discuss).unwrap().held
}

#[tokio::test(flavor = "multi_thread")]
async fn research_after_the_usage_limit_looks_at_the_day_budget() {
    let mut h = with_a_limit_at_the_score(1.0).await;
    assert_eq!((waits_for_the_limit(&h), holds(&h)), (2, false));
    // Other runs of the day used the budget up in the meantime.
    h.engine.set_limits(RunLimits { day_pause_usd: Some(0.05), ..limits() });
    eventually(|| holds(&h) && waits_for_the_limit(&h) == 0).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(h.calls().len(), 1, "nothing starts by itself");
    let said = |e: &sdp_core::ThreadEntry| matches!(e, sdp_core::ThreadEntry::System { text, .. } if text.contains("today's budget"));
    assert_eq!(h.thread().iter().filter(|e| said(e)).count(), 2);
    h.engine.start_held(SLUG).unwrap();
    h.until_runs_end(2).await;
    assert_eq!(h.calls().len(), 3);
}

#[tokio::test(flavor = "multi_thread")]
async fn research_that_a_person_started_needs_no_second_click() {
    let mut h = with_a_limit_at_the_score(0.05).await;
    assert_eq!((waits_for_the_limit(&h), holds(&h)), (0, true));
    h.engine.start_held(SLUG).unwrap();
    assert_eq!((waits_for_the_limit(&h), holds(&h)), (2, false));
    h.until_runs_end(2).await;
    assert_eq!(h.calls().len(), 3);
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn research_that_cannot_start_stays_in_the_budget_list() {
    use std::os::unix::fs::PermissionsExt as _;
    let mut h = with_held_research().await;
    let thread = h.stage_dir().join("thread.jsonl");
    let mode = |mode| std::fs::set_permissions(&thread, std::fs::Permissions::from_mode(mode)).unwrap();
    mode(0o444);
    h.engine.start_held(SLUG).unwrap_err();
    h.engine.research_again(SLUG, StageKind::Discuss, Some("Login")).unwrap_err();
    mode(0o644);
    let steps = h.engine.next_steps(SLUG, StageKind::Discuss).unwrap();
    let held = steps.into_iter().find(|s| s.action == StepAction::StartHeld).map(|s| s.label);
    // The first failure stops the click, so the budget still holds the other run.
    assert_eq!(held.as_deref(), Some("Start 2 research runs (1 could not start)"));
    h.engine.start_held(SLUG).unwrap();
    h.until_runs_end(2).await;
    assert_eq!((h.calls().len(), holds(&h)), (3, false));
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn research_that_cannot_start_at_the_reset_waits_for_a_click() {
    use std::os::unix::fs::PermissionsExt as _;
    let mut h = with_a_limit_at_the_score(1.0).await;
    let thread = h.stage_dir().join("thread.jsonl");
    let mode = |mode| std::fs::set_permissions(&thread, std::fs::Permissions::from_mode(mode)).unwrap();
    mode(0o444);
    eventually(|| holds(&h) && waits_for_the_limit(&h) == 0).await;
    mode(0o644);
    let home = format!("{:?}", h.engine.home().unwrap().needs);
    assert!(home.contains("Start 2 research runs (2 could not start)"), "{home}");
    h.engine.start_held(SLUG).unwrap();
    h.until_runs_end(2).await;
    assert_eq!((h.calls().len(), holds(&h)), (3, false));
}

/// A sync can bring a broken file. It must not pause the research of the other projects.
#[tokio::test(flavor = "multi_thread")]
async fn a_broken_project_does_not_use_up_the_day_budget() {
    let mut h = Harness::new(&["schema-v2.jsonl", "research.jsonl", "research.jsonl"], &[]);
    h.engine.create_project(ProjectConfig::new("Broken", "Client", Track::Fixed)).unwrap();
    let studio = sdp_core::Studio::open(&h.root()).unwrap();
    std::fs::write(h.root().join("projects/broken/project.toml"), "<<<<<<< HEAD\n").unwrap();
    std::fs::write(studio.stage_dir("broken", StageKind::Discuss).join("thread.jsonl"), "<<<<<<< HEAD\n{}\n").unwrap();
    h.engine.set_limits(RunLimits { day_pause_usd: Some(1.0), ..limits() });
    h.send("the plan").unwrap();
    h.until_runs_end(3).await;
    assert_eq!((h.calls().len(), holds(&h)), (3, false));
}

/// The budget holds the research on 2 features.
async fn with_held_research() -> Harness {
    let mut h = Harness::new(&["schema-v2.jsonl", "research.jsonl", "research.jsonl"], &[]);
    h.engine.set_limits(RunLimits { day_pause_usd: Some(0.01), ..limits() });
    h.send("the plan").unwrap();
    h.until_runs_end(1).await;
    eventually(|| holds(&h) && h.run_commits() == 1).await;
    h
}

fn holds(h: &Harness) -> bool {
    h.engine.next_steps(SLUG, StageKind::Discuss).unwrap().iter().any(|s| s.action == StepAction::StartHeld)
}

fn write_status(h: &Harness, status: StageStatus) {
    let studio = sdp_core::Studio::open(&h.root()).unwrap();
    studio.write_stage(SLUG, StageKind::Discuss, &sdp_core::StageState { status, ..h.state() }).unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_cancel_drops_what_the_budget_holds() {
    let h = with_held_research().await;
    h.engine.cancel_held(SLUG, StageKind::Discuss).unwrap();
    assert!(!holds(&h));
    h.engine.start_held(SLUG).unwrap();
    assert_eq!((h.engine.live_runs(SLUG, StageKind::Discuss), started(&h.thread()).len()), (0, 1));
}

/// The app builds a new engine after a change of a folder or of the program.
#[tokio::test(flavor = "multi_thread")]
async fn a_new_engine_takes_the_research_that_waits_for_a_click() {
    let h = with_held_research().await;
    let label = |engine: &sdp_agents::Engine| {
        let steps = engine.next_steps(SLUG, StageKind::Discuss).unwrap();
        steps.into_iter().find(|s| s.action == StepAction::StartHeld).map(|s| s.label)
    };
    let before = label(&h.engine);
    let new = h.restart();
    assert_eq!(new.take_paused(&h.engine), 0);
    assert_eq!((label(&new), label(&h.engine)), (before, None));
    // Another studio has other projects.
    let other = Harness::new(&[], &[]);
    assert_eq!(other.engine.take_paused(&new), 2);
    assert_eq!(label(&other.engine), None);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_lock_drops_what_the_budget_holds() {
    let h = with_held_research().await;
    // A teammate did the research, and a sync brought it.
    for feature in ["Login", "Billing"] {
        let file = h.stage_dir().join("artifacts").join(sdp_core::research_file(feature));
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, "Found.").unwrap();
    }
    write_status(&h, StageStatus::GatePassed);
    h.engine.lock(SLUG, StageKind::Discuss).unwrap();
    h.engine.reopen(SLUG, StageKind::Discuss, "The client wants a map").unwrap();
    assert!(!holds(&h), "an old list must not come back with the stage");
}

/// The lock of a teammate comes in with a sync, so no lock of this app dropped the list.
#[tokio::test(flavor = "multi_thread")]
async fn a_locked_stage_starts_nothing_that_the_budget_holds() {
    let h = with_held_research().await;
    write_status(&h, StageStatus::Locked);
    let error = h.engine.start_held(SLUG).unwrap_err().to_string();
    assert!(error.contains("Discuss is locked."), "{error}");
    assert_eq!((h.engine.live_runs(SLUG, StageKind::Discuss), started(&h.thread()).len()), (0, 1));
    write_status(&h, StageStatus::Active);
    assert!(!holds(&h));
}

#[tokio::test(flavor = "multi_thread")]
async fn no_web_questions_when_the_number_is_0() {
    let mut h = Harness::new(&["low-v2.jsonl", "question-research.jsonl"], &[]);
    h.engine.set_limits(RunLimits { question_research_max: 0, ..limits() });
    h.send("the plan").unwrap();
    h.until_runs_end(1).await;
    eventually(|| h.run_commits() == 1).await;
    assert_eq!(started(&h.thread()).len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_cost_of_days_counts_all_projects() {
    let mut h = Harness::new(&["init-limit.jsonl"], &[]);
    h.engine.create_project(ProjectConfig::new("Beta", "Client", Track::Fixed)).unwrap();
    h.send("@product-manager hello").unwrap();
    h.until_runs_end(1).await;
    let day = |ago: i64| chrono::Local::now() - chrono::Duration::days(ago);
    let run = |id: &str, ago: i64, usd: f64| {
        let usage = sdp_core::RunUsage { tokens: 1, cost_usd: Some(usd), duration_ms: 1 };
        let mut entry = sdp_core::ThreadEntry::run_ended(day(ago).to_utc(), id, RunStatus::Done, "ok", None);
        if let sdp_core::ThreadEntry::RunEnded { usage: u, .. } = &mut entry {
            *u = Some(usage);
        }
        serde_json::to_string(&entry).unwrap() + "\n"
    };
    let beta = h.root().join("projects/beta/stages").join(StageKind::Discuss.dir_name()).join("thread.jsonl");
    std::fs::write(beta, run("a", 0, 1.0) + &run("b", 1, 2.0) + &run("c", 3, 4.0)).unwrap();
    let date = |ago| day(ago).date_naive();
    assert_eq!(h.engine.cost_of_days(3).unwrap(), [(date(0), 1.18, 2), (date(1), 2.0, 1), (date(2), 0.0, 0)]);
}
