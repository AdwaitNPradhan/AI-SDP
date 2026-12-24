//! App rules with no agent call: what a stage's gate needs, what to do next, and the Summary.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    Estimate, GateCheck, GateReport, Level, LimitState, LimitStatus, PlanReview, ProjectConfig, RunPurpose, StageKind,
    StageState, StageStatus, WebAnswer,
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
    pub stage: StageKind,
    /// None is Main.
    pub chat: Option<String>,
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
    /// Research runs that wait for a click: today's cost passed the budget, or the start failed.
    pub paused: usize,
    /// Of these, the runs that could not start.
    pub not_started: usize,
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
        StageKind::FeatureLock => crate::feature_lock_checks(input.estimate),
        // The later stages have no checks yet.
        _ => vec![check("Gate comes later", false, "")],
    };
    let passed = checks.iter().all(|c| c.ok);
    checks.sort_by_key(|c| c.ok);
    GateReport { passed, checks }
}

/// What an agent must know about the gate, so that it never says "ready" too early.
pub fn gate_brief(stage: StageKind, report: &GateReport) -> String {
    let missing: Vec<&str> = report
        .checks
        .iter()
        .filter(|c| !c.ok)
        .map(|c| if c.needs.is_empty() { c.label.as_str() } else { c.needs.as_str() })
        .collect();
    format!(
        "Gate for {}: {} of {} checks met. Missing: {}. Never say the stage is ready to lock unless every check is \
         met. Only the person locks.",
        stage.label(),
        report.checks.len() - missing.len(),
        report.checks.len(),
        if missing.is_empty() { "nothing".to_string() } else { missing.join("; ") },
    )
}

/// What a click on a step does. More kinds can come, so a `match` needs a fallback arm.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum StepAction {
    AnswerQuestions,
    CheckWebAnswers,
    Rescore,
    RetryRun(String),
    /// Start the research that waits for a click.
    StartHeld,
    MakeFeatureList,
    /// The list has holes that the person can fill in the table.
    FillFeatures,
    Lock(StageKind),
    Pass(StageKind),
    OpenStage(StageKind),
    None,
}

impl StepAction {
    /// Only the person can do it, and the project stands still until then.
    pub fn waits_on_person(&self) -> bool {
        matches!(
            self,
            StepAction::AnswerQuestions
                | StepAction::CheckWebAnswers
                | StepAction::StartHeld
                | StepAction::FillFeatures
                | StepAction::Lock(_)
                | StepAction::Pass(_)
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub label: String,
    /// About how many points it adds to the score.
    pub gain: Option<u32>,
    pub action: StepAction,
}

impl Step {
    fn new(label: impl Into<String>, action: StepAction) -> Step {
        Step { label: label.into(), gain: None, action }
    }
}

fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// The questions that wait for the person: the open ones, and the web answers to check.
fn questions<'a>(input: &FlowInput<'a>) -> (Vec<&'a crate::Question>, Vec<&'a crate::Question>) {
    let in_research = |id: &str| {
        input.runs.iter().any(|r| {
            matches!(r.state, RunDot::Waiting | RunDot::Running)
                && matches!(&r.purpose, RunPurpose::QuestionResearch { question_id } if question_id == id)
        })
    };
    input
        .review
        .iter()
        .flat_map(|r| &r.questions)
        .filter(|q| !input.answered.contains(&q.id) && !in_research(&q.id))
        .partition(|q| !input.web_answers.contains_key(&q.id))
}

fn discuss_steps(input: &FlowInput) -> Vec<Step> {
    // Only the last run of a job counts: a retry replaces the run before it.
    let mut jobs: Vec<&RunBrief> = vec![];
    for r in input.runs.iter().filter(|r| r.stage == StageKind::Discuss) {
        jobs.retain(|j| j.purpose != r.purpose);
        jobs.push(r);
    }
    let live = |r: &RunBrief| matches!(r.state, RunDot::Waiting | RunDot::Running);
    let gain = |qs: &[&crate::Question]| Some(qs.iter().map(|q| u32::from(q.gain)).sum()).filter(|g| *g > 0);
    let mut steps = vec![];

    let (open, web) = questions(input);
    if !open.is_empty() {
        let label = format!("Answer {}", count(open.len(), "question", "questions"));
        steps.push(Step { label, gain: gain(&open), action: StepAction::AnswerQuestions });
    }
    if !web.is_empty() {
        let label = format!("Check {}", count(web.len(), "web answer", "web answers"));
        steps.push(Step { label, gain: gain(&web), action: StepAction::CheckWebAnswers });
    }

    let score_run = jobs.iter().find(|r| r.purpose == RunPurpose::Score);
    let score_comes = score_run.is_some_and(|r| live(r) || r.state == RunDot::Interrupted);
    let new_answers = input.review.iter().flat_map(|r| &r.questions).any(|q| input.answered.contains(&q.id));
    let failed = input.stages.get(&StageKind::Discuss).is_some_and(|s| s.score_failed);
    if (new_answers || failed) && !score_comes {
        steps.push(Step::new("Re-score", StepAction::Rescore));
    }

    if input.paused > 0 {
        let runs = count(input.paused, "research run", "research runs");
        let why = match input.not_started {
            0 => "paused by today's budget".to_string(),
            n => format!("{n} could not start"),
        };
        steps.push(Step::new(format!("Start {runs} ({why})"), StepAction::StartHeld));
    }

    let running = |f: fn(&RunPurpose) -> bool| jobs.iter().filter(|r| live(r) && f(&r.purpose)).count();
    if running(|p| matches!(p, RunPurpose::Research { .. })) > 0 {
        let total = input.review.map_or(0, |r| r.features.len());
        let label = format!("Research is running ({} of {total} done)", input.researched.min(total));
        steps.push(Step::new(label, StepAction::None));
    }
    let web_runs = running(|p| matches!(p, RunPurpose::QuestionResearch { .. }));
    if web_runs > 0 {
        let label = format!("Web research is running ({})", count(web_runs, "question", "questions"));
        steps.push(Step::new(label, StepAction::None));
    }

    // The engine refuses a retry that the latest review does not need any more.
    let in_review = |f: &String| input.review.iter().flat_map(|r| &r.features).any(|x| x.name == *f);
    for r in &jobs {
        let label = match &r.purpose {
            RunPurpose::Research { feature } if in_review(feature) => format!("Retry research: {feature}"),
            RunPurpose::QuestionResearch { question_id } if open.iter().any(|q| q.web && q.id == *question_id) => {
                "Retry the web research".to_string()
            }
            RunPurpose::Score if r.state == RunDot::Interrupted => "Retry the score".to_string(),
            _ => continue,
        };
        if matches!(r.state, RunDot::Failed | RunDot::Interrupted) {
            steps.push(Step::new(label, StepAction::RetryRun(r.run_id.clone())));
        }
    }
    steps
}

fn feature_lock_steps(input: &FlowInput) -> Vec<Step> {
    let stage = StageKind::FeatureLock;
    if !input.stages.get(&stage).is_some_and(|s| matches!(s.status, StageStatus::Active | StageStatus::GatePassed)) {
        return vec![];
    }
    let mut steps = vec![];
    let last = input.runs.iter().rev().find(|r| r.stage == stage && r.purpose == RunPurpose::FeatureList);
    match last {
        Some(r) if matches!(r.state, RunDot::Waiting | RunDot::Running) => {
            return vec![Step::new("Wait for the feature list", StepAction::None)];
        }
        Some(r) if matches!(r.state, RunDot::Failed | RunDot::Interrupted) => {
            steps.push(Step::new("Retry the feature list", StepAction::RetryRun(r.run_id.clone())));
        }
        _ => {}
    }
    if input.estimate.is_some_and(|e| !e.features.is_empty()) {
        // An earlier list stays usable when a new run fails.
        let hole = gate(stage, input).checks.into_iter().find(|c| !c.ok);
        let label = |c: GateCheck| format!("Complete the feature list: {}", c.needs);
        steps.extend(hole.map(|c| Step::new(label(c), StepAction::FillFeatures)));
    } else if steps.is_empty() {
        steps.push(Step::new("Make the feature list", StepAction::MakeFeatureList));
    }
    steps
}

/// What to do next in a stage, the most useful step first.
pub fn next_steps(stage: StageKind, input: &FlowInput) -> Vec<Step> {
    let status = |k: StageKind| input.stages.get(&k).map_or(StageStatus::NotStarted, |s| s.status);
    let mut steps = match stage {
        _ if status(stage) == StageStatus::Locked => vec![],
        StageKind::Discuss => discuss_steps(input),
        StageKind::FeatureLock => feature_lock_steps(input),
        // The later stages have no steps yet.
        _ => return vec![],
    };
    let live = input.runs.iter().any(|r| r.stage == stage && matches!(r.state, RunDot::Waiting | RunDot::Running));
    match (status(stage), stage.next()) {
        (StageStatus::GatePassed, _) if !live && gate(stage, input).passed => {
            steps.push(Step::new(format!("Lock {}", stage.label()), StepAction::Lock(stage)));
        }
        (StageStatus::Locked, Some(next)) => steps.push(match status(next) {
            StageStatus::NotStarted | StageStatus::Stale => {
                Step::new(format!("Pass to {}", next.label()), StepAction::Pass(stage))
            }
            _ => Step::new(format!("Open {}", next.label()), StepAction::OpenStage(next)),
        }),
        _ => {}
    }
    steps
}

/// The stage where the work is: the first started stage that is not locked. When every started
/// stage is locked, it is the last of them, because it still has to be passed on.
pub fn active_stage(stages: &BTreeMap<StageKind, StageState>) -> StageKind {
    stage_of_work(stages.iter().map(|(kind, state)| (*kind, state.status)))
}

/// `active_stage` for stages in any list that is in stage order.
pub(crate) fn stage_of_work(stages: impl DoubleEndedIterator<Item = (StageKind, StageStatus)> + Clone) -> StageKind {
    let mut started = stages.filter(|(_, status)| *status != StageStatus::NotStarted);
    let last = started.clone().next_back();
    started.find(|(_, status)| *status != StageStatus::Locked).or(last).map_or(StageKind::Discuss, |(kind, _)| kind)
}

/// One stage in the Summary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageLine {
    pub stage: StageKind,
    pub status: StageStatus,
    pub score: Option<u8>,
    pub first_missing: Option<String>,
}

/// Where the project stands. It comes from the studio files only, so it costs no tokens.
#[derive(Debug, Clone, PartialEq)]
pub struct Summary {
    pub stages: Vec<StageLine>,
    /// The stage that `next` is about.
    pub active: StageKind,
    /// The running and waiting runs of every stage.
    pub runs: Vec<RunBrief>,
    /// 1 line for each step in `next` that waits on the person, in the same order.
    pub waiting_on_you: Vec<String>,
    /// The next steps of the active stage.
    pub next: Vec<Step>,
    pub cost_today: f64,
    pub limit: Option<LimitStatus>,
}

impl Summary {
    /// The runs of each agent, the agent with the oldest run first.
    pub fn runs_by_agent(&self) -> Vec<(String, Vec<RunDot>)> {
        let mut out: Vec<(String, Vec<RunDot>)> = vec![];
        for r in &self.runs {
            match out.iter_mut().find(|(agent, _)| *agent == r.agent) {
                Some((_, dots)) => dots.push(r.state),
                None => out.push((r.agent.clone(), vec![r.state])),
            }
        }
        out
    }
}

pub fn summary(input: &FlowInput, active: StageKind, cost_today: f64) -> Summary {
    let stages = input
        .stages
        .iter()
        .map(|(stage, state)| {
            let review = input.review.filter(|_| *stage == StageKind::Discuss);
            let missing = gate(*stage, input).checks.into_iter().find(|c| !c.ok && !c.needs.is_empty());
            StageLine {
                stage: *stage,
                status: state.status,
                score: review.map(PlanReview::total).or(state.score),
                first_missing: missing.filter(|_| state.status != StageStatus::Locked).map(|c| c.needs),
            }
        })
        .collect();
    let next = next_steps(active, input);
    let (open, web) = questions(input);
    let waiting_on_you = next
        .iter()
        .filter(|s| s.action.waits_on_person())
        .map(|s| match &s.action {
            StepAction::AnswerQuestions => count(open.len(), "question", "questions"),
            StepAction::CheckWebAnswers => {
                format!("{} to check", count(web.len(), "web answer", "web answers"))
            }
            StepAction::Lock(stage) => format!("{} is ready to lock", stage.label()),
            StepAction::Pass(stage) => format!("{} is ready to pass", stage.label()),
            _ => s.label.clone(),
        })
        .collect();
    let live = |r: &&RunBrief| matches!(r.state, RunDot::Waiting | RunDot::Running);
    Summary {
        stages,
        active,
        runs: input.runs.iter().filter(live).cloned().collect(),
        waiting_on_you,
        next,
        cost_today,
        limit: input.limit.cloned(),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{CriterionScore, FeatureBrief, Question, RUBRIC, Track};

    #[test]
    fn gate_brief_text() {
        let check = |ok, needs: &str| GateCheck { label: "Label".into(), ok, needs: needs.into() };
        let checks = vec![check(false, "score 80 (now 72)"), check(false, ""), check(true, "old")];
        let b = gate_brief(StageKind::Discuss, &GateReport { passed: false, checks });
        assert!(b.starts_with("Gate for Discuss: 1 of 3 checks met. Missing: score 80 (now 72); Label."), "{b}");
        assert!(b.ends_with("Never say the stage is ready to lock unless every check is met. Only the person locks."));
        let b = gate_brief(StageKind::Discuss, &GateReport { passed: true, checks: vec![check(true, "")] });
        assert!(b.starts_with("Gate for Discuss: 1 of 1 checks met. Missing: nothing."), "{b}");
    }

    #[test]
    fn feature_lock_steps() {
        use crate::estimate::tests::{est, f};
        let stage = StageKind::FeatureLock;
        let mut fx = Fx::new(None, 0, false);
        fx.stages.get_mut(&StageKind::Discuss).unwrap().status = StageStatus::Locked;
        let now = |fx: &mut Fx, status| {
            fx.stages.get_mut(&stage).unwrap().status = status;
            next_steps(stage, &fx.input()).into_iter().map(|s| (s.label, s.action)).collect::<Vec<_>>()
        };
        let run = |state| RunBrief {
            run_id: "r1".into(),
            stage,
            chat: None,
            agent: "a".into(),
            purpose: RunPurpose::FeatureList,
            state,
        };
        let step = |label: &str, action| vec![(label.to_string(), action)];
        // No list and no run, for example a project from an earlier version.
        let steps = now(&mut fx, StageStatus::Active);
        assert_eq!(steps, step("Make the feature list", StepAction::MakeFeatureList));
        assert_eq!(now(&mut fx, StageStatus::NotStarted), []);
        fx.runs = vec![run(RunDot::Running)];
        assert_eq!(now(&mut fx, StageStatus::Active), step("Wait for the feature list", StepAction::None));
        fx.runs = vec![run(RunDot::Failed)];
        let steps = now(&mut fx, StageStatus::Active);
        assert_eq!(steps, step("Retry the feature list", StepAction::RetryRun("r1".into())));
        fx.runs = vec![run(RunDot::Done)];
        fx.estimate = Some(est(&[crate::FeatureEstimate { size: None, ..f("f1", &[]) }]));
        let steps = now(&mut fx, StageStatus::Active);
        assert_eq!(steps, step("Complete the feature list: size for 1 of 1 feature", StepAction::FillFeatures));
        assert!(StepAction::FillFeatures.waits_on_person());
        fx.runs = vec![run(RunDot::Failed)];
        assert_eq!(now(&mut fx, StageStatus::Active).len(), 2, "a failed second run does not hide the list");
        fx.runs = vec![run(RunDot::Done)];
        fx.estimate = Some(est(&[f("f1", &[])]));
        assert_eq!(now(&mut fx, StageStatus::GatePassed), step("Lock Feature Lock", StepAction::Lock(stage)));
        assert_eq!(now(&mut fx, StageStatus::Locked), step("Pass to Prototype", StepAction::Pass(stage)));
        assert!(gate(stage, &fx.input()).passed);
    }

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
        pub paused: usize,
        pub not_started: usize,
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
                paused: 0,
                not_started: 0,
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
                paused: self.paused,
                not_started: self.not_started,
            }
        }
    }

    #[test]
    fn research_that_the_budget_paused_waits_for_a_click() {
        let mut fx = Fx::new(Some(review(90, 3)), 0, false);
        fx.paused = 3;
        let label = "Start 3 research runs (paused by today's budget)";
        let steps = next_steps(StageKind::Discuss, &fx.input());
        assert_eq!(steps, [Step::new(label, StepAction::StartHeld)]);
        assert_eq!(summary(&fx.input(), StageKind::Discuss, 0.0).waiting_on_you, [label]);
        fx.paused = 1;
        let steps = next_steps(StageKind::Discuss, &fx.input());
        assert_eq!(steps[0].label, "Start 1 research run (paused by today's budget)");
        (fx.paused, fx.not_started) = (3, 2);
        let steps = next_steps(StageKind::Discuss, &fx.input());
        assert_eq!(steps[0].label, "Start 3 research runs (2 could not start)");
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
            assert_eq!(r.checks[0].label, "Gate comes later");
        }
    }

    fn question(id: &str, gain: u8, web: bool) -> Question {
        Question { id: id.into(), text: format!("{id}?"), criterion: "goal".into(), gain, options: vec![], web }
    }

    fn run(id: &str, purpose: RunPurpose, state: RunDot) -> RunBrief {
        RunBrief {
            run_id: id.into(),
            stage: StageKind::Discuss,
            chat: None,
            agent: "product-trend-researcher".into(),
            purpose,
            state,
        }
    }

    fn research(feature: &str) -> RunPurpose {
        RunPurpose::Research { feature: feature.into() }
    }

    /// 1 person question (+5), 1 web question with an answer to check (+3), 1 more person question (+4).
    fn asking() -> Fx {
        let mut r = review(72, 0);
        r.questions = vec![question("r1-q1", 5, false), question("r1-q2", 3, true), question("r1-q3", 4, false)];
        let mut fx = Fx::new(Some(r), 0, false);
        fx.web_answers.insert("r1-q2".into(), WebAnswer { answer: "Stripe".into(), ..Default::default() });
        fx
    }

    /// The gate of Discuss passes and the stage has the given state.
    fn passing(status: StageStatus) -> Fx {
        let mut fx = Fx::new(Some(review(90, 2)), 2, false);
        fx.stages.get_mut(&StageKind::Discuss).unwrap().status = status;
        fx
    }

    fn labels(fx: &Fx) -> Vec<String> {
        next_steps(StageKind::Discuss, &fx.input()).into_iter().map(|s| s.label).collect()
    }

    #[test]
    fn discuss_steps_in_order() {
        let fx = asking();
        let s = next_steps(StageKind::Discuss, &fx.input());
        assert_eq!((s[0].label.as_str(), s[0].gain), ("Answer 2 questions", Some(9)));
        assert_eq!(s[0].action, StepAction::AnswerQuestions);
        assert_eq!((s[1].label.as_str(), s[1].gain), ("Check 1 web answer", Some(3)));
        assert_eq!(s[1].action, StepAction::CheckWebAnswers);
        assert_eq!(s.len(), 2);
    }

    #[test]
    fn a_web_question_in_research_is_not_a_person_question() {
        let mut fx = asking();
        fx.web_answers.clear();
        let web = RunPurpose::QuestionResearch { question_id: "r1-q2".into() };
        fx.runs = vec![run("a", web.clone(), RunDot::Running)];
        assert_eq!(labels(&fx), ["Answer 2 questions", "Web research is running (1 question)"]);
        fx.runs = vec![run("a", web, RunDot::Failed)];
        assert_eq!(labels(&fx), ["Answer 3 questions", "Retry the web research"], "the person can answer it too");
    }

    #[test]
    fn rescore_after_answers_that_no_score_run_reads() {
        let mut fx = asking();
        fx.answered.insert("r1-q1".into());
        assert_eq!(labels(&fx), ["Answer 1 question", "Check 1 web answer", "Re-score"]);
        fx.runs = vec![run("s", RunPurpose::Score, RunDot::Running)];
        assert_eq!(labels(&fx), ["Answer 1 question", "Check 1 web answer"], "the score run reads the answers");
        fx.runs = vec![run("s", RunPurpose::Score, RunDot::Interrupted)];
        assert_eq!(labels(&fx), ["Answer 1 question", "Check 1 web answer", "Retry the score"], "not Re-score too");
    }

    #[test]
    fn a_failed_score_round_asks_for_a_rescore() {
        assert_eq!(labels(&Fx::new(Some(review(90, 0)), 0, true)), ["Re-score"]);
    }

    #[test]
    fn running_research_shows_a_count_and_no_action() {
        let mut fx = Fx::new(Some(review(90, 5)), 2, false);
        fx.runs = vec![run("a", research("F2"), RunDot::Running), run("b", research("F3"), RunDot::Waiting)];
        let s = next_steps(StageKind::Discuss, &fx.input());
        assert_eq!((s[0].label.as_str(), &s[0].action), ("Research is running (2 of 5 done)", &StepAction::None));
        assert_eq!(s.len(), 1);
    }

    #[test]
    fn interrupted_run_is_a_retry_step() {
        let mut fx = Fx::new(Some(review(90, 2)), 1, false);
        fx.runs = vec![run("a", research("F0"), RunDot::Done), run("b", research("F1"), RunDot::Interrupted)];
        let s = next_steps(StageKind::Discuss, &fx.input());
        assert_eq!(s.len(), 1);
        assert_eq!((s[0].label.as_str(), &s[0].action), ("Retry research: F1", &StepAction::RetryRun("b".into())));
    }

    /// The engine refuses these retries, so a chip for one would stay forever and hide the lock.
    #[test]
    fn a_research_that_nobody_needs_is_not_a_step() {
        let web = |id: &str| RunPurpose::QuestionResearch { question_id: id.into() };
        let mut fx = Fx::new(Some(review(90, 2)), 1, false);
        fx.runs = vec![run("a", research("Old feature"), RunDot::Failed), run("b", web("r0-q1"), RunDot::Failed)];
        assert_eq!(labels(&fx), Vec::<String>::new(), "not in the latest review");
        fx.review.as_mut().unwrap().questions = vec![question("q1", 5, true)];
        fx.runs = vec![run("c", web("q1"), RunDot::Failed)];
        assert!(labels(&fx).contains(&"Retry the web research".to_string()), "still open");
        fx.answered = ["q1".to_string()].into();
        assert!(!labels(&fx).contains(&"Retry the web research".to_string()), "answered");
        fx.answered.clear();
        fx.web_answers.insert("q1".into(), WebAnswer { answer: "Stripe".into(), ..Default::default() });
        assert!(!labels(&fx).contains(&"Retry the web research".to_string()), "an answer is there");
    }

    #[test]
    fn only_the_last_run_of_a_job_counts() {
        let mut fx = Fx::new(Some(review(90, 2)), 2, false);
        fx.runs = vec![run("a", research("F1"), RunDot::Failed), run("b", research("F1"), RunDot::Done)];
        assert_eq!(labels(&fx), Vec::<String>::new());
        fx.runs = vec![run("c", RunPurpose::Chat, RunDot::Interrupted)];
        assert_eq!(labels(&fx), Vec::<String>::new(), "a chat run is not automatic");
        fx.runs = vec![RunBrief { stage: StageKind::FeatureLock, ..run("d", research("F1"), RunDot::Failed) }];
        assert_eq!(labels(&fx), Vec::<String>::new(), "a run of another stage");
    }

    #[test]
    fn lock_then_pass_then_open() {
        let mut fx = passing(StageStatus::GatePassed);
        let s = next_steps(StageKind::Discuss, &fx.input());
        assert_eq!((s[0].label.as_str(), &s[0].action), ("Lock Discuss", &StepAction::Lock(StageKind::Discuss)));
        assert_eq!(s.len(), 1);
        fx.runs = vec![run("c", RunPurpose::Chat, RunDot::Running)];
        assert_eq!(labels(&fx), Vec::<String>::new(), "a live run blocks the lock");

        let mut fx = passing(StageStatus::Locked);
        fx.review = asking().review;
        let s = next_steps(StageKind::Discuss, &fx.input());
        assert_eq!(s.len(), 1, "a locked stage asks no questions");
        assert_eq!(
            (s[0].label.as_str(), &s[0].action),
            ("Pass to Feature Lock", &StepAction::Pass(StageKind::Discuss))
        );
        fx.stages.get_mut(&StageKind::FeatureLock).unwrap().status = StageStatus::Active;
        let s = next_steps(StageKind::Discuss, &fx.input());
        assert_eq!(
            (s[0].label.as_str(), &s[0].action),
            ("Open Feature Lock", &StepAction::OpenStage(StageKind::FeatureLock))
        );
    }

    #[test]
    fn later_stages_have_no_steps() {
        for s in &StageKind::ALL[2..] {
            assert_eq!(next_steps(*s, &asking().input()), vec![]);
        }
    }

    #[test]
    fn summary_counts_waiting_on_you() {
        let mut fx = asking();
        fx.review.as_mut().unwrap().questions.push(question("r1-q4", 1, false));
        let s = summary(&fx.input(), StageKind::Discuss, 1.84);
        assert_eq!(s.waiting_on_you, vec!["3 questions", "1 web answer to check"]);
        assert_eq!(s.cost_today, 1.84);
        assert_eq!(s.next, next_steps(StageKind::Discuss, &fx.input()));
        let ready = summary(&passing(StageStatus::GatePassed).input(), StageKind::Discuss, 0.0);
        assert_eq!(ready.waiting_on_you, vec!["Discuss is ready to lock"]);
        let locked = summary(&passing(StageStatus::Locked).input(), StageKind::Discuss, 0.0);
        assert_eq!(locked.waiting_on_you, vec!["Discuss is ready to pass"]);
    }

    /// The Summary sheet pairs each line with the step that has its click action.
    #[test]
    fn each_waiting_line_has_a_step() {
        for fx in [asking(), passing(StageStatus::GatePassed), passing(StageStatus::Locked)] {
            let s = summary(&fx.input(), StageKind::Discuss, 0.0);
            assert_eq!(s.waiting_on_you.len(), s.next.iter().filter(|s| s.action.waits_on_person()).count());
        }
    }

    #[test]
    fn summary_lists_stages_and_live_runs() {
        let mut fx = Fx::new(Some(review(72, 2)), 0, false);
        fx.runs = vec![
            run("a", research("F0"), RunDot::Done),
            run("b", research("F1"), RunDot::Running),
            RunBrief { agent: "product-manager".into(), ..run("c", RunPurpose::Chat, RunDot::Running) },
            run("d", research("F0"), RunDot::Waiting),
        ];
        let s = summary(&fx.input(), StageKind::Discuss, 0.0);
        assert_eq!(s.stages.len(), 6);
        assert_eq!((s.stages[0].score, s.stages[0].first_missing.as_deref()), (Some(72), Some("score 80 (now 72)")));
        assert_eq!((s.stages[2].score, s.stages[2].first_missing.as_deref()), (None, None));
        assert_eq!(s.runs.iter().map(|r| r.run_id.as_str()).collect::<Vec<_>>(), ["b", "c", "d"]);
        assert_eq!(
            s.runs_by_agent(),
            [
                ("product-trend-researcher".to_string(), vec![RunDot::Running, RunDot::Waiting]),
                ("product-manager".to_string(), vec![RunDot::Running]),
            ]
        );
    }

    #[test]
    fn a_locked_stage_misses_nothing() {
        let mut fx = Fx::new(Some(review(90, 2)), 0, false);
        fx.stages.get_mut(&StageKind::Discuss).unwrap().status = StageStatus::Locked;
        assert_eq!(summary(&fx.input(), StageKind::Discuss, 0.0).stages[0].first_missing, None);
    }

    #[test]
    fn the_active_stage_is_where_the_work_is() {
        use StageStatus::*;
        let active = |list: &[StageStatus]| {
            let stages = StageKind::ALL.iter().zip(list.iter().chain(std::iter::repeat(&NotStarted)));
            active_stage(&stages.map(|(k, s)| (*k, StageState { status: *s, ..Default::default() })).collect())
        };
        assert_eq!(active(&[NotStarted]), StageKind::Discuss);
        assert_eq!(active(&[Active]), StageKind::Discuss);
        assert_eq!(active(&[Locked]), StageKind::Discuss, "it still has to be passed on");
        assert_eq!(active(&[Locked, Active]), StageKind::FeatureLock);
        assert_eq!(active(&[Active, Stale]), StageKind::Discuss, "a reopened stage comes first");
    }

    #[test]
    fn old_stage_state_loads() {
        let s: StageState = toml::from_str("status = \"active\"\nversion = 1\n").unwrap();
        assert!(!s.score_failed);
    }
}
