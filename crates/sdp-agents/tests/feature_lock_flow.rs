//! Feature Lock against the fake CLI: the list writes itself after Pass, and the person changes it.

mod common;

use sdp_agents::{EngineError, EngineProblem, EngineUpdate, RunLimits};
use sdp_core::{
    Estimate, EventKind, Level, ModelChoice, RunPurpose, StageKind, StageState, StageStatus, StepAction, ThreadEntry,
};

use common::*;

const FL: StageKind = StageKind::FeatureLock;
const FL_LEAD: &str = "project-manager-senior";

fn fl_state(h: &Harness) -> StageState {
    h.engine.stage_view(SLUG, FL).unwrap().state
}

fn list(h: &Harness) -> Estimate {
    h.engine.stage_view(SLUG, FL).unwrap().estimate.expect("a list")
}

fn versions(h: &Harness) -> Vec<u32> {
    h.engine.estimate_versions(SLUG).unwrap()
}

/// Discuss is passed, and the Feature Lock runs in `then` have ended.
async fn in_feature_lock(then: &[&str]) -> Harness {
    let mut h = Harness::new(&[&["schema.jsonl", "research.jsonl", "research.jsonl"], then].concat(), &[]);
    h.pass_gate().await;
    pass(&h);
    h.until_runs_end(1).await;
    h
}

fn pass(h: &Harness) {
    h.engine.lock(SLUG, StageKind::Discuss).unwrap();
    h.engine.pass_to_next(SLUG, StageKind::Discuss).unwrap();
}

async fn ready(h: &Harness) {
    eventually(|| fl_state(h).status == StageStatus::GatePassed && h.engine.live_runs(SLUG, FL) == 0).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn pass_starts_feature_list_and_gate_passes() {
    let h = in_feature_lock(&["feature-list.jsonl"]).await;
    ready(&h).await;
    let runs: Vec<_> = h.engine.runs(SLUG).unwrap().into_iter().filter(|r| r.stage == FL).collect();
    assert_eq!(runs.len(), 1);
    assert_eq!((runs[0].agent.as_str(), &runs[0].purpose), (FL_LEAD, &RunPurpose::FeatureList));
    let e = list(&h);
    assert_eq!((e.version, e.features.len(), e.features[1].depends_on.clone()), (1, 2, vec!["f1".to_string()]));
    assert_eq!(versions(&h), [1]);
    assert!(h.engine.stage_view(SLUG, FL).unwrap().gate.passed);

    let call = h.calls().pop().unwrap();
    let arg = |name: &str| call[call.iter().position(|a| a == name).unwrap() + 1].clone();
    assert!(arg("--json-schema").contains("effort_hours"));
    assert!(call.contains(&"--model=opus".to_string()), "a gate run is Deep");
    assert!(!call.join(" ").contains("Web"));
    assert!(h.cwds().pop().unwrap().ends_with("02-feature-lock"));
    let asked = messages(&h).pop().unwrap();
    // The plan and the answers are inputs of Discuss: they come along too.
    for file in ["plan-review.json", "inputs/plan.md"] {
        assert!(asked.contains(&format!("inputs/from-01-discuss/{file}")), "{asked}");
    }
    assert!(!asked.contains("estimate.json"), "{asked}");
    // The person locks it, not the app.
    assert_eq!(h.engine.lock(SLUG, FL).unwrap().status, StageStatus::Locked);
}

#[tokio::test(flavor = "multi_thread")]
async fn bad_reply_retries_once() {
    let mut h = in_feature_lock(&["feature-list-bad.jsonl", "feature-list.jsonl"]).await;
    assert_eq!(h.runs_again(1).await, [sdp_core::RunStatus::Done]);
    ready(&h).await;
    assert!(messages(&h).pop().unwrap().contains("did not match the schema"));
    assert_eq!(versions(&h), [1]);

    let bad = "feature-list-bad.jsonl";
    let mut h = in_feature_lock(&[bad, bad, "feature-list.jsonl"]).await;
    h.until_runs_end(1).await;
    let failed = |h: &Harness| h.engine.next_steps(SLUG, FL).unwrap()[0].clone();
    eventually(|| failed(&h).action == StepAction::MakeFeatureList).await;
    assert_eq!(h.calls().len(), 5, "1 second try, not more");
    assert_eq!(versions(&h), [0; 0]);
    let said = h.engine.chat_items(SLUG, FL, None).unwrap();
    assert!(format!("{said:?}").contains("The feature list failed"), "{said:?}");
    h.engine.rerun_feature_list(SLUG, "").unwrap();
    h.until_runs_end(1).await;
    ready(&h).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn save_bumps_version_and_rechecks_gate() {
    let h = in_feature_lock(&["feature-list.jsonl"]).await;
    ready(&h).await;
    let mut e = list(&h);
    e.features[0].size = None;
    e.version = 40;
    assert_eq!(h.engine.save_estimate(SLUG, e).unwrap(), 2, "the app counts, not the caller");
    let view = h.engine.stage_view(SLUG, FL).unwrap();
    assert_eq!(view.state.status, StageStatus::Active);
    assert_eq!(view.gate.checks[0].needs, "size for 1 of 2 features");
    assert_eq!(view.estimate.unwrap().version, 2);
    let events = std::fs::read_dir(h.root().join("projects").join(SLUG).join("events")).unwrap();
    let text: String = events.map(|f| std::fs::read_to_string(f.unwrap().path()).unwrap()).collect();
    let saved = text.lines().map(|l| serde_json::from_str::<sdp_core::Event>(l).unwrap());
    let mut saved: Vec<_> = saved.filter(|e| e.kind == EventKind::FeatureListSaved).map(|e| e.data).collect();
    saved.sort_by_key(|d| d["version"].as_u64());
    assert_eq!(saved, [serde_json::json!({ "version": 1 }), serde_json::json!({ "version": 2 })]);
}

#[tokio::test(flavor = "multi_thread")]
async fn restore_saves_as_new_version() {
    let h = in_feature_lock(&["feature-list.jsonl"]).await;
    ready(&h).await;
    let first = list(&h);
    h.engine.save_estimate(SLUG, Estimate { features: vec![], ..first.clone() }).unwrap();
    assert_eq!(h.engine.restore_estimate(SLUG, 1).unwrap(), 3);
    assert_eq!((list(&h).features, versions(&h)), (first.features, vec![1, 2, 3]));
    assert!(matches!(h.engine.restore_estimate(SLUG, 9), Err(EngineError::NotAllowed(_))));
    h.engine.lock(SLUG, FL).unwrap();
    for refused in [h.engine.restore_estimate(SLUG, 1), h.engine.save_estimate(SLUG, list(&h))] {
        assert!(refused.unwrap_err().to_string().contains("locked"));
    }
    assert!(h.engine.rerun_feature_list(SLUG, "").is_err());
    assert_eq!(versions(&h), [1, 2, 3]);
}

#[tokio::test(flavor = "multi_thread")]
async fn second_pass_revises() {
    let mut h = in_feature_lock(&["feature-list.jsonl", "feature-list.jsonl"]).await;
    ready(&h).await;
    h.engine.reopen(SLUG, StageKind::Discuss, "Client wants a map").unwrap();
    assert_eq!(fl_state(&h).status, StageStatus::Stale);
    assert!(h.engine.save_estimate(SLUG, list(&h)).is_err(), "the list waits for the new plan");
    pass(&h);
    h.until_runs_end(1).await;
    ready(&h).await;
    let asked = messages(&h).pop().unwrap();
    assert!(asked.contains("artifacts/estimate.json") && asked.contains("Keep the ids"), "{asked}");
    assert_eq!(versions(&h), [1, 2]);
}

#[tokio::test(flavor = "multi_thread")]
async fn rerun_with_note() {
    let mut h = in_feature_lock(&["feature-list.jsonl", "error.jsonl", "feature-list.jsonl"]).await;
    ready(&h).await;
    let note = "Split billing into 2 features";
    h.engine.rerun_feature_list(SLUG, note).unwrap();
    // 2 runs at the same time would write over each other, and so would the person's save.
    assert!(h.engine.rerun_feature_list(SLUG, "again").is_err());
    assert!(h.engine.save_estimate(SLUG, list(&h)).unwrap_err().to_string().contains("being written"));
    h.until_runs_end(1).await;
    assert!(messages(&h).pop().unwrap().contains(note));
    let step = |h: &Harness| h.engine.next_steps(SLUG, FL).unwrap()[0].action.clone();
    eventually(|| h.engine.live_runs(SLUG, FL) == 0 && matches!(step(&h), StepAction::RetryRun(_))).await;
    let StepAction::RetryRun(id) = step(&h) else { panic!() };
    h.engine.retry_run(SLUG, FL, &id).unwrap();
    h.until_runs_end(1).await;
    assert!(messages(&h).pop().unwrap().contains(note), "the second try keeps the note");
    eventually(|| versions(&h) == [1, 2]).await;
}

/// The list of an earlier plan must not come in after the new one.
#[tokio::test(flavor = "multi_thread")]
async fn no_second_pass_while_the_list_is_written() {
    let mut h =
        Harness::new(&["schema.jsonl", "research.jsonl", "research.jsonl", "feature-list.jsonl"], &["FAKE_DELAY=1"]);
    h.pass_gate().await;
    pass(&h);
    h.engine.reopen(SLUG, StageKind::Discuss, "Client wants a map").unwrap();
    h.engine.lock(SLUG, StageKind::Discuss).unwrap();
    let refused = h.engine.pass_to_next(SLUG, StageKind::Discuss).unwrap_err();
    assert!(refused.to_string().contains("still"), "{refused}");
    // The run tells the app about the new files.
    let mut told = false;
    while let Ok(Some(up)) = tokio::time::timeout(std::time::Duration::from_secs(5), h.rx.recv()).await {
        told |= matches!(up, EngineUpdate::Thread { entry: ThreadEntry::RunEnded { .. }, stage: FL, .. });
        if told {
            break;
        }
    }
    assert!(told);
    // Its list answers the earlier plan, so it does not come into the stale stage.
    let said = |h: &Harness| format!("{:?}", h.engine.chat_items(SLUG, FL, None).unwrap());
    eventually(|| said(&h).contains("The new feature list was not saved, because Discuss is open again.")).await;
    assert_eq!(versions(&h), Vec::<u32>::new());
    assert_eq!(fl_state(&h).status, StageStatus::Stale);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_waiting_list_run_does_not_start_when_the_plan_is_open_again() {
    let mut h = in_feature_lock(&["feature-list.jsonl", "limit-rejected.jsonl", "feature-list.jsonl"]).await;
    ready(&h).await;
    h.engine.rerun_feature_list(SLUG, "").unwrap();
    h.until_runs_end(1).await;
    eventually(|| h.engine.live_runs(SLUG, FL) == 0).await;
    h.engine.rerun_feature_list(SLUG, "").unwrap();
    h.engine.reopen(SLUG, StageKind::Discuss, "Client wants a map").unwrap();
    let said = |h: &Harness| format!("{:?}", h.engine.chat_items(SLUG, FL, None).unwrap());
    eventually(|| {
        said(&h).contains("Discuss is open again. The waiting run of project-manager-senior does not start.")
    })
    .await;
    assert_eq!((h.calls().len(), versions(&h)), (5, vec![1]));
}

/// The lock of a teammate comes in with a sync. A run that waited for the usage limit must not write after it.
#[tokio::test(flavor = "multi_thread")]
async fn a_waiting_run_does_not_write_into_a_locked_stage() {
    let mut h = in_feature_lock(&["feature-list.jsonl", "limit-rejected.jsonl", "feature-list.jsonl"]).await;
    ready(&h).await;
    h.engine.rerun_feature_list(SLUG, "").unwrap();
    h.until_runs_end(1).await;
    eventually(|| h.engine.live_runs(SLUG, FL) == 0).await;
    h.engine.rerun_feature_list(SLUG, "").unwrap();
    assert_eq!(h.calls().len(), 5, "the third run waits");
    let file = h.root().join("projects").join(SLUG).join("stages").join(FL.dir_name()).join("state.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    let locked = text.replace("status = \"gate_passed\"", "status = \"locked\"");
    assert_ne!(text, locked);
    std::fs::write(&file, locked).unwrap();
    let said = |h: &Harness| format!("{:?}", h.engine.chat_items(SLUG, FL, None).unwrap());
    eventually(|| said(&h).contains("The waiting run of project-manager-senior does not start.")).await;
    assert_eq!((h.calls().len(), versions(&h)), (5, vec![1]));
    assert_eq!(fl_state(&h).status, StageStatus::Locked);
}

/// An old run must not start again on a list whose plan is open again.
#[tokio::test(flavor = "multi_thread")]
async fn no_retry_while_the_plan_is_open_again() {
    let mut h = in_feature_lock(&["feature-list.jsonl", "error.jsonl"]).await;
    ready(&h).await;
    h.engine.rerun_feature_list(SLUG, "").unwrap();
    h.until_runs_end(1).await;
    eventually(|| h.engine.live_runs(SLUG, FL) == 0).await;
    let StepAction::RetryRun(id) = h.engine.next_steps(SLUG, FL).unwrap()[0].action.clone() else { panic!() };
    h.engine.reopen(SLUG, StageKind::Discuss, "Client wants a map").unwrap();
    assert!(h.engine.retry_run(SLUG, FL, &id).unwrap_err().to_string().contains("pass it on first"));
}

/// The list decides the gate, so no choice in Settings changes its model.
#[tokio::test(flavor = "multi_thread")]
async fn the_list_run_is_a_gate_run() {
    let mut h = Harness::new(&["schema.jsonl", "research.jsonl", "research.jsonl", "feature-list.jsonl"], &[]);
    h.engine.set_limits(RunLimits {
        busy_fallback: true,
        default_model: ModelChoice::Level(Level::Fast),
        purpose_levels: [("feature_list".to_string(), Level::Fast)].into(),
        ..Harness::config(std::path::Path::new("")).limits
    });
    h.pass_gate().await;
    pass(&h);
    h.until_runs_end(1).await;
    let call = h.calls().pop().unwrap();
    assert!(call.contains(&"--model=opus".to_string()), "{call:?}");
    assert!(!call.iter().any(|a| a.starts_with("--fallback-model")), "{call:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_list_that_git_does_not_commit_gives_an_alert() {
    let mut h = in_feature_lock(&["feature-list.jsonl"]).await;
    ready(&h).await;
    eventually(|| h.run_commits() == 4).await;
    let hook = h.root().join(".git/hooks/pre-commit");
    std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
    std::fs::write(&hook, "#!/bin/sh\necho 'The hook says no.' >&2\nexit 1\n").unwrap();
    std::fs::set_permissions(&hook, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    git(&h.root(), &["config", "core.hooksPath", ".git/hooks"]);
    while h.rx.try_recv().is_ok() {}
    h.engine.save_estimate(SLUG, list(&h)).unwrap();
    let updates: Vec<_> = std::iter::from_fn(|| h.rx.try_recv().ok()).collect();
    assert!(!updates.iter().any(|u| matches!(u, EngineUpdate::Notice(_))), "{updates:?}");
    let alert = |u: &EngineUpdate| matches!(u, EngineUpdate::Problem(EngineProblem::Commit { .. }));
    assert_eq!(updates.iter().filter(|u| alert(u)).count(), 1, "{updates:?}");
}
