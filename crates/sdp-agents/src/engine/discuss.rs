//! Discuss stage: score the plan, research each feature, and update the gate.

use std::sync::Arc;

use chrono::Utc;
use sdp_core::{
    EventKind, FeatureBrief, MachineCtx, PlanReview, RUBRIC, RunPurpose, RunStatus, StageAction, StageKind,
    StageStatus, ThreadEntry, apply, discuss_gate, slugify,
};
use serde_json::{Value, json};

use super::{Engine, EngineError, RunInfo, new_run_id};
use crate::{SessionMode, ToolPolicy};

const RESEARCHER: &str = "product-trend-researcher";
const REVIEW_JSON: &str = "plan-review.json";

pub(super) fn score_instructions() -> String {
    let rubric: String =
        RUBRIC.iter().map(|(id, label, weight)| format!("\n- {id}: {label} (weight {weight})")).collect();
    format!("{}\nRubric:{rubric}\n", include_str!("../prompts/discuss_score.md"))
}

fn research_file(feature: &str) -> String {
    let slug = slugify(feature);
    format!("research/{}.md", if slug.is_empty() { "feature" } else { &slug })
}

/// Structured output first; else the reply text, with a Markdown code fence removed.
fn parse_review(text: &str, structured: Option<&Value>) -> Result<PlanReview, String> {
    let review: PlanReview = match structured {
        Some(v) => serde_json::from_value(v.clone()).map_err(|e| e.to_string())?,
        None => {
            let t = text.trim();
            let t = t.strip_prefix("```json").or_else(|| t.strip_prefix("```")).unwrap_or(t);
            serde_json::from_str(t.strip_suffix("```").unwrap_or(t).trim()).map_err(|e| e.to_string())?
        }
    };
    review.validate().map_err(|e| e.to_string())?;
    Ok(review)
}

pub(super) fn after_score(
    engine: &Arc<Engine>,
    info: &RunInfo,
    status: RunStatus,
    text: &str,
    structured: Option<&Value>,
) -> Result<(), EngineError> {
    if status != RunStatus::Done {
        return Ok(());
    }
    let (project, stage) = (info.project.as_str(), info.stage);
    let review = match parse_review(text, structured) {
        Ok(r) => r,
        Err(e) if !info.retry => {
            let retry = RunInfo {
                run_id: new_run_id(),
                session: SessionMode::Resume(info.session.id().to_string()),
                retry: true,
                ..info.clone()
            };
            let message = format!("Your last reply did not match the schema: {e}. Reply again with JSON only.");
            return engine.start_run(
                retry,
                message,
                ToolPolicy::ReadOnly,
                Some(engine.studio.stage_dir(project, stage)),
            );
        }
        Err(e) => {
            let entry = ThreadEntry::System { ts: Utc::now(), text: format!("Plan review failed: {e}") };
            return engine.append(project, stage, entry);
        }
    };
    let pretty = serde_json::to_string_pretty(&review).map_err(|e| sdp_core::StoreError::Json(e.to_string()))?;
    engine.studio.write_artifact(project, stage, REVIEW_JSON, pretty.as_bytes())?;
    engine.studio.write_artifact(project, stage, "plan-review.md", review.to_markdown().as_bytes())?;

    let cfg = engine.studio.read_project(project)?;
    if review.total() >= cfg.score_bar {
        for f in &review.features {
            let done = engine.studio.read_artifact(project, stage, &research_file(&f.name))?.is_some();
            if done || research_live(engine, project, &f.name) {
                continue;
            }
            let run = RunInfo {
                run_id: new_run_id(),
                project: project.to_string(),
                stage,
                agent: RESEARCHER.to_string(),
                purpose: RunPurpose::Research { feature: f.name.clone() },
                session: SessionMode::New(uuid::Uuid::new_v4().to_string()),
                model: engine.model_for(&cfg, stage, RESEARCHER, None),
                retry: false,
            };
            engine.start_run(run, research_message(f, &review.summary), ToolPolicy::Research, None)?;
        }
    }
    update_gate(engine, project, stage, Some(&review))
}

pub(super) fn after_research(
    engine: &Arc<Engine>,
    info: &RunInfo,
    feature: &str,
    status: RunStatus,
    text: &str,
) -> Result<(), EngineError> {
    if status == RunStatus::Done {
        engine.studio.write_artifact(&info.project, info.stage, &research_file(feature), text.as_bytes())?;
    }
    let review = read_review(engine, &info.project, info.stage)?;
    update_gate(engine, &info.project, info.stage, review.as_ref())
}

/// Only the feature and the plan summary, short and without control characters: this text comes
/// from the critic, which read untrusted inputs, and goes to an agent with web access.
fn research_message(f: &FeatureBrief, plan_summary: &str) -> String {
    let clip = |s: &str, max: usize| s.chars().filter(|c| !c.is_control()).take(max).collect::<String>();
    format!(
        "Feature: {}\nSummary: {}\n\nPlan summary: {}",
        clip(&f.name, 80),
        clip(&f.summary, 300),
        clip(plan_summary, 600)
    )
}

fn research_live(engine: &Engine, project: &str, feature: &str) -> bool {
    super::lock(&engine.inner).live.values().any(|r| {
        r.info.project == project && matches!(&r.info.purpose, RunPurpose::Research { feature: f } if f == feature)
    })
}

pub(super) fn read_review(engine: &Engine, project: &str, stage: StageKind) -> Result<Option<PlanReview>, EngineError> {
    Ok(engine.studio.read_artifact(project, stage, REVIEW_JSON)?.and_then(|b| serde_json::from_slice(&b).ok()))
}

/// How many of the review's features have a research file.
pub(super) fn researched(
    engine: &Engine,
    project: &str,
    stage: StageKind,
    review: Option<&PlanReview>,
) -> Result<usize, EngineError> {
    let mut n = 0;
    for f in review.map_or(&[][..], |r| r.features.as_slice()) {
        if engine.studio.read_artifact(project, stage, &research_file(&f.name))?.is_some() {
            n += 1;
        }
    }
    Ok(n)
}

fn update_gate(
    engine: &Arc<Engine>,
    project: &str,
    stage: StageKind,
    review: Option<&PlanReview>,
) -> Result<(), EngineError> {
    let cfg = engine.studio.read_project(project)?;
    let report = discuss_gate(review, researched(engine, project, stage, review)?, cfg.score_bar);
    let before = engine.studio.read_stage(project, stage)?;
    let action = StageAction::GateResult { passed: report.passed, score: review.map(PlanReview::total) };
    // A stage locked or reset meanwhile keeps its state.
    let Ok(after) = apply(&before, action, &MachineCtx { feature_lock_locked: false }) else { return Ok(()) };
    engine.set_stage(project, stage, &after)?;
    if after.status == StageStatus::GatePassed && before.status != StageStatus::GatePassed {
        engine.event(project, stage, None, EventKind::GatePassed, json!({ "score": after.score }));
        engine.event(project, stage, None, EventKind::WaitingOnPerson, json!({ "phase": "start" }));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn research_message_is_capped_and_plain() {
        let f = FeatureBrief { name: format!("Login{}", "\u{7}x".repeat(100)), summary: "s".repeat(1000) };
        let m = research_message(&f, &"p".repeat(5000));
        assert!(m.starts_with("Feature: Login"));
        assert!(!m.contains('\u{7}'));
        assert!(m.chars().count() < 1100, "{}", m.chars().count());
    }
}
