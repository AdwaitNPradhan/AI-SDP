//! App rules with no agent call: what a stage's gate needs, what to do next, and the Summary.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    Estimate, GateCheck, GateReport, Level, LimitState, LimitStatus, PlanReview, ProjectConfig, RunPurpose, StageKind,
    StageState, WebAnswer,
};

/// A gate run writes what a gate reads (the score, the feature list). Its model stays fixed, so
/// the result does not change because of the model.
pub fn is_gate_run(purpose: &RunPurpose) -> bool {
    matches!(purpose, RunPurpose::Score | RunPurpose::FeatureList)
}

/// The level that Auto gives a run. Near the usage limit, every run but a gate run goes 1 level down.
pub fn auto_level(purpose: &RunPurpose, limit: Option<&LimitStatus>) -> Level {
    let level = match purpose {
        RunPurpose::Score | RunPurpose::FeatureList => Level::Deep,
        RunPurpose::Research { .. } | RunPurpose::Chat => Level::Balanced,
        RunPurpose::QuestionResearch { .. } | RunPurpose::ChatBrief => Level::Fast,
    };
    let near_limit = limit.is_some_and(|l| l.status == LimitState::Warning);
    if near_limit && !is_gate_run(purpose) { level.lower() } else { level }
}

/// One run as the header dots and the Summary show it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunDot {
    Waiting,
    Running,
    Done,
    Failed,
    Cancelled,
    Interrupted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunBrief {
    pub run_id: String,
    pub agent: String,
    pub purpose: RunPurpose,
    pub state: RunDot,
}

/// Everything the rules read. The engine fills it from the studio files.
#[derive(Debug, Clone, Copy)]
pub struct FlowInput<'a> {
    pub cfg: &'a ProjectConfig,
    pub stages: &'a BTreeMap<StageKind, StageState>,
    pub review: Option<&'a PlanReview>,
    /// Features of the review that have a research file.
    pub researched: usize,
    pub estimate: Option<&'a Estimate>,
    /// Ids of the review's questions that have an answer.
    pub answered: &'a BTreeSet<String>,
    pub web_answers: &'a BTreeMap<String, WebAnswer>,
    pub runs: &'a [RunBrief],
    pub limit: Option<&'a LimitStatus>,
}

fn check(label: impl Into<String>, ok: bool, needs: impl Into<String>) -> GateCheck {
    GateCheck { label: label.into(), ok, needs: needs.into() }
}

fn discuss_checks(input: &FlowInput) -> Vec<GateCheck> {
    let bar = input.cfg.score_bar;
    let total = input.review.map(PlanReview::total);
    let features = input.review.map_or(0, |r| r.features.len());
    let score_failed = input.stages.get(&StageKind::Discuss).is_some_and(|s| s.score_failed);
    vec![
        check(
            format!("Plan score ≥ {bar}"),
            total.is_some_and(|t| t >= bar),
            total.map_or(format!("score {bar}"), |t| format!("score {bar} (now {t})")),
        ),
        check("Latest score round succeeded", !score_failed, "a new score (the last round failed)"),
        check(
            "Research done for every feature",
            features > 0 && input.researched >= features,
            if features == 0 {
                "research (starts after the score)".to_string()
            } else {
                format!("research {} of {features}", input.researched.min(features))
            },
        ),
    ]
}

/// The gate of a stage: every check, the missing ones first.
pub fn gate(stage: StageKind, input: &FlowInput) -> GateReport {
    let mut checks = match stage {
        StageKind::Discuss => discuss_checks(input),
        // Feature Lock gets its checks with the estimate; the later stages have none yet.
        _ => vec![check("No gate in this version", false, "")],
    };
    let passed = checks.iter().all(|c| c.ok);
    checks.sort_by_key(|c| c.ok);
    GateReport { passed, checks }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CriterionScore, FeatureBrief, RUBRIC, Track};

    pub(crate) fn review(score: u8, features: usize) -> PlanReview {
        PlanReview {
            summary: "A CRM.".into(),
            criteria: RUBRIC
                .iter()
                .map(|(id, _, _)| CriterionScore { id: id.to_string(), score, reason: "r".into() })
                .collect(),
            questions: vec![],
            features: (0..features).map(|i| FeatureBrief { name: format!("F{i}"), summary: "s".into() }).collect(),
        }
    }

    /// Owns what a `FlowInput` borrows.
    pub(crate) struct Fx {
        pub cfg: ProjectConfig,
        pub stages: BTreeMap<StageKind, StageState>,
        pub review: Option<PlanReview>,
        pub researched: usize,
        pub estimate: Option<Estimate>,
        pub answered: BTreeSet<String>,
        pub web_answers: BTreeMap<String, WebAnswer>,
        pub runs: Vec<RunBrief>,
        pub limit: Option<LimitStatus>,
    }

    impl Fx {
        pub fn new(review: Option<PlanReview>, researched: usize, score_failed: bool) -> Fx {
            let mut stages: BTreeMap<_, _> = StageKind::ALL.iter().map(|k| (*k, StageState::default())).collect();
            stages.get_mut(&StageKind::Discuss).unwrap().score_failed = score_failed;
            Fx {
                cfg: ProjectConfig::new("Acme CRM", "Acme", Track::Fixed),
                stages,
                review,
                researched,
                estimate: None,
                answered: BTreeSet::new(),
                web_answers: BTreeMap::new(),
                runs: vec![],
                limit: None,
            }
        }

        pub fn input(&self) -> FlowInput<'_> {
            FlowInput {
                cfg: &self.cfg,
                stages: &self.stages,
                review: self.review.as_ref(),
                researched: self.researched,
                estimate: self.estimate.as_ref(),
                answered: &self.answered,
                web_answers: &self.web_answers,
                runs: &self.runs,
                limit: self.limit.as_ref(),
            }
        }
    }

    #[test]
    fn discuss_lists_missing_first() {
        let r = gate(StageKind::Discuss, &Fx::new(Some(review(72, 5)), 2, false).input());
        assert!(!r.passed);
        assert_eq!(r.checks[0].needs, "score 80 (now 72)");
        assert_eq!(
            r.checks.iter().find(|c| !c.ok && c.label.starts_with("Research")).unwrap().needs,
            "research 2 of 5"
        );
        assert!(r.checks.last().unwrap().ok, "passed checks come last");
    }

    #[test]
    fn discuss_passes_with_score_and_research() {
        let r = gate(StageKind::Discuss, &Fx::new(Some(review(90, 2)), 2, false).input());
        assert!(r.passed);
        assert_eq!(r.checks.len(), 3);
    }

    #[test]
    fn failed_rescore_blocks_gate() {
        let r = gate(StageKind::Discuss, &Fx::new(Some(review(90, 1)), 1, true).input());
        assert!(!r.passed);
        assert!(r.checks.iter().any(|c| !c.ok && c.label == "Latest score round succeeded"));
    }

    #[test]
    fn no_plan_yet_needs_a_score() {
        let r = gate(StageKind::Discuss, &Fx::new(None, 0, false).input());
        assert!(!r.passed);
        assert_eq!(r.checks[0].needs, "score 80");
    }

    #[test]
    fn auto_table() {
        assert_eq!(auto_level(&RunPurpose::Score, None), Level::Deep);
        assert_eq!(auto_level(&RunPurpose::FeatureList, None), Level::Deep);
        assert_eq!(auto_level(&RunPurpose::Research { feature: "x".into() }, None), Level::Balanced);
        assert_eq!(auto_level(&RunPurpose::QuestionResearch { question_id: "q".into() }, None), Level::Fast);
        assert_eq!(auto_level(&RunPurpose::Chat, None), Level::Balanced);
        assert_eq!(auto_level(&RunPurpose::ChatBrief, None), Level::Fast);
    }

    #[test]
    fn warning_lowers_all_but_gate_runs() {
        let w = LimitStatus { status: LimitState::Warning, resets_at: None, used_pct: Some(85) };
        assert_eq!(auto_level(&RunPurpose::Chat, Some(&w)), Level::Fast);
        assert_eq!(auto_level(&RunPurpose::Research { feature: "x".into() }, Some(&w)), Level::Fast);
        assert_eq!(auto_level(&RunPurpose::Score, Some(&w)), Level::Deep);
        assert_eq!(auto_level(&RunPurpose::FeatureList, Some(&w)), Level::Deep);
        let ok = LimitStatus { status: LimitState::Ok, resets_at: None, used_pct: Some(10) };
        assert_eq!(auto_level(&RunPurpose::Chat, Some(&ok)), Level::Balanced);
        assert!(is_gate_run(&RunPurpose::Score) && is_gate_run(&RunPurpose::FeatureList));
        assert!(!is_gate_run(&RunPurpose::Chat));
    }

    #[test]
    fn later_stages_have_no_gate() {
        for s in [StageKind::Prototype, StageKind::PrototypeLock, StageKind::Build, StageKind::Ship] {
            let r = gate(s, &Fx::new(None, 0, false).input());
            assert!(!r.passed);
            assert_eq!(r.checks[0].label, "No gate in this version");
        }
    }

    #[test]
    fn old_stage_state_loads() {
        let s: StageState = toml::from_str("status = \"active\"\nversion = 1\n").unwrap();
        assert!(!s.score_failed);
    }
}
