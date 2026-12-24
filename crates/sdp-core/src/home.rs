//! The rules of the Home page: what needs the person, where each project is, and what happened.

use serde_json::Value;

use crate::{Event, EventKind, NeedId, ProjectConfig, StageKind, StageState, Step, StepAction};

/// 1 row of "Needs you".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NeedItem {
    pub project: String,
    pub project_name: String,
    pub stage: StageKind,
    pub text: String,
    pub action: StepAction,
}

impl NeedItem {
    pub fn id(&self) -> NeedId {
        let action = match self.action {
            StepAction::AnswerQuestions => "answer_questions",
            StepAction::CheckWebAnswers => "check_web_answers",
            StepAction::Rescore => "rescore",
            StepAction::RetryRun(_) => "retry_run",
            StepAction::StartHeld => "start_held",
            StepAction::MakeFeatureList => "make_feature_list",
            StepAction::FillFeatures => "fill_features",
            StepAction::Lock(_) => "lock",
            StepAction::Pass(_) => "pass",
            StepAction::OpenStage(_) => "open_stage",
            StepAction::None => "none",
        };
        NeedId { project: self.project.clone(), stage: self.stage, action: action.to_string() }
    }
}

/// The next steps of a stage that a click can do something about.
pub fn needs_you(project: &ProjectConfig, stage: StageKind, steps: &[Step]) -> Vec<NeedItem> {
    steps
        .iter()
        .filter(|s| s.action != StepAction::None)
        .map(|s| NeedItem {
            project: project.slug.clone(),
            project_name: project.name.clone(),
            stage,
            text: match (&s.action, s.gain) {
                (StepAction::Lock(_), _) => "Ready to lock".to_string(),
                (_, Some(gain)) => format!("{} · about +{gain}", s.label),
                _ => s.label.clone(),
            },
            action: s.action.clone(),
        })
        .collect()
}

/// Lock and Pass first, then questions, web answers, the new score, retries and the rest.
pub fn order_needs(items: &mut [NeedItem]) {
    items.sort_by_key(|item| match item.action {
        StepAction::Lock(_) | StepAction::Pass(_) => 0,
        StepAction::AnswerQuestions => 1,
        StepAction::CheckWebAnswers => 2,
        StepAction::Rescore => 3,
        StepAction::RetryRun(_) => 4,
        _ => 5,
    });
}

/// The stage where a project stands. `stages` are in stage order.
pub fn current_stage(stages: &[(StageKind, StageState)]) -> StageKind {
    crate::flow::stage_of_work(stages.iter().map(|(kind, state)| (*kind, state.status)))
}

/// The line of an event in "Recent". None: the event does not show. No message text ever shows.
pub fn activity_line(event: &Event) -> Option<String> {
    let data = &event.data;
    let number = |key: &str| data[key].as_u64();
    let word = |key: &str| data[key].as_str();
    Some(match event.kind {
        EventKind::StageEntered => format!("Started {}", event.stage.label()),
        EventKind::ScoreRecorded => format!("Scored {} (round {})", number("total")?, number("round")?),
        EventKind::AnswersSubmitted => match number("count")? {
            1 => "Sent 1 answer".to_string(),
            n => format!("Sent {n} answers"),
        },
        EventKind::FeatureListSaved => format!("Saved the feature list (version {})", number("version")?),
        EventKind::GatePassed => "Gate passed".to_string(),
        EventKind::StageLocked => format!("Locked (version {})", number("version")?),
        EventKind::StageReopened => format!("Unlocked: {}", word("reason")?.lines().next()?),
        EventKind::StageStale => "Went out of date".to_string(),
        EventKind::RunDone => match &data["purpose"] {
            Value::Object(p) if p.contains_key("research") => match p["research"]["feature"].as_str() {
                Some(feature) => format!("Research done: {feature}"),
                None => "Research done".to_string(),
            },
            Value::Object(p) if p.contains_key("question_research") => "Research done".to_string(),
            _ => return None,
        },
        EventKind::RunFailed if word("status") == Some("failed") => format!("Run failed: {}", word("agent")?),
        _ => return None,
    })
}

/// The cards of the 6 columns of the Board, in stage order.
pub fn board<T>(projects: &[T], stages: impl Fn(&T) -> &[(StageKind, StageState)]) -> [Vec<&T>; 6] {
    let mut columns: [Vec<&T>; 6] = Default::default();
    for project in projects {
        let current = current_stage(stages(project));
        let at = StageKind::ALL.iter().position(|k| *k == current).expect("listed in ALL");
        columns[at].push(project);
    }
    columns
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{StageStatus, Track};
    use serde_json::{Value, json};

    fn line(kind: EventKind, data: Value) -> Option<String> {
        let event = Event {
            ts: chrono::Utc::now(),
            project: "acme".into(),
            stage: StageKind::FeatureLock,
            run_id: None,
            kind,
            data,
        };
        activity_line(&event)
    }

    #[test]
    fn stage_entered() {
        assert_eq!(line(EventKind::StageEntered, json!({})).unwrap(), "Started Feature Lock");
    }

    #[test]
    fn score_recorded() {
        let data = json!({ "round": 2, "total": 72 });
        assert_eq!(line(EventKind::ScoreRecorded, data).unwrap(), "Scored 72 (round 2)");
    }

    #[test]
    fn answers_submitted() {
        assert_eq!(line(EventKind::AnswersSubmitted, json!({ "count": 3 })).unwrap(), "Sent 3 answers");
        assert_eq!(line(EventKind::AnswersSubmitted, json!({ "count": 1 })).unwrap(), "Sent 1 answer");
    }

    #[test]
    fn feature_list_saved() {
        let data = json!({ "version": 3 });
        assert_eq!(line(EventKind::FeatureListSaved, data).unwrap(), "Saved the feature list (version 3)");
        assert_eq!(line(EventKind::FeatureListSaved, json!({})), None);
    }

    #[test]
    fn gate_passed() {
        assert_eq!(line(EventKind::GatePassed, json!({})).unwrap(), "Gate passed");
    }

    #[test]
    fn stage_locked() {
        assert_eq!(line(EventKind::StageLocked, json!({ "version": 1 })).unwrap(), "Locked (version 1)");
    }

    #[test]
    fn stage_reopened_shows_1_line_of_the_reason() {
        let data = json!({ "reason": "A new feature.\nMore text.", "version": 2 });
        assert_eq!(line(EventKind::StageReopened, data).unwrap(), "Unlocked: A new feature.");
    }

    #[test]
    fn stage_stale() {
        assert_eq!(line(EventKind::StageStale, json!({})).unwrap(), "Went out of date");
    }

    #[test]
    fn run_done_of_research_only() {
        let done = |purpose: Value| line(EventKind::RunDone, json!({ "status": "done", "purpose": purpose }));
        assert_eq!(done(json!({ "research": { "feature": "Payments" } })).unwrap(), "Research done: Payments");
        assert_eq!(done(json!({ "question_research": { "question_id": "q1" } })).unwrap(), "Research done");
        assert_eq!(done(json!("chat")), None);
        assert_eq!(done(json!("score")), None);
        assert_eq!(line(EventKind::RunDone, json!({})), None);
    }

    #[test]
    fn run_failed_for_a_real_failure_only() {
        let failed = |status| line(EventKind::RunFailed, json!({ "agent": "Critic", "status": status }));
        assert_eq!(failed("failed").unwrap(), "Run failed: Critic");
        assert_eq!(failed("cancelled"), None);
        assert_eq!(failed("interrupted"), None);
    }

    #[test]
    fn other_kinds_give_no_line() {
        for kind in [
            EventKind::RunStarted,
            EventKind::AgentText,
            EventKind::ToolUse,
            EventKind::Usage,
            EventKind::WaitingOnPerson,
            EventKind::ChangeRequest,
            EventKind::WebAnswerChecked,
        ] {
            assert_eq!(line(kind, json!({ "text": "secret" })), None, "{kind:?}");
        }
    }

    fn needs(steps: &[(&str, Option<u32>, StepAction)]) -> Vec<NeedItem> {
        let steps: Vec<Step> = steps
            .iter()
            .map(|(label, gain, action)| Step { label: label.to_string(), gain: *gain, action: action.clone() })
            .collect();
        needs_you(&ProjectConfig::new("Acme CRM", "Acme", Track::Fixed), StageKind::Discuss, &steps)
    }

    #[test]
    fn each_action_needs_the_person_or_not() {
        for action in [
            StepAction::AnswerQuestions,
            StepAction::CheckWebAnswers,
            StepAction::Rescore,
            StepAction::RetryRun("r1".into()),
            StepAction::StartHeld,
            StepAction::MakeFeatureList,
            StepAction::FillFeatures,
            StepAction::Lock(StageKind::Discuss),
            StepAction::Pass(StageKind::Discuss),
            StepAction::OpenStage(StageKind::FeatureLock),
        ] {
            assert_eq!(needs(&[("x", None, action.clone())]).len(), 1, "{action:?}");
        }
        assert!(needs(&[("Research is running", None, StepAction::None)]).is_empty());
        assert!(needs(&[("Wait for the feature list", None, StepAction::None)]).is_empty());
    }

    #[test]
    fn a_need_has_its_text_and_its_id() {
        let items = needs(&[
            ("Answer 3 questions", Some(9), StepAction::AnswerQuestions),
            ("Lock Discuss", None, StepAction::Lock(StageKind::Discuss)),
        ]);
        assert_eq!(items[0].text, "Answer 3 questions · about +9");
        assert_eq!((items[0].project.as_str(), items[0].project_name.as_str()), ("acme-crm", "Acme CRM"));
        assert_eq!(items[1].text, "Ready to lock");
        assert_ne!(items[0].id(), items[1].id());
        let list = needs(&[("make", None, StepAction::MakeFeatureList), ("fill", None, StepAction::FillFeatures)]);
        assert_ne!(list[0].id(), list[1].id());
        let other_count = needs(&[("Answer 2 questions", None, StepAction::AnswerQuestions)]);
        assert_eq!(other_count[0].id(), items[0].id(), "a changed count is not a new item");
    }

    #[test]
    fn needs_are_in_order() {
        let mut items = needs(&[
            ("start", None, StepAction::StartHeld),
            ("retry", None, StepAction::RetryRun("r1".into())),
            ("rescore", None, StepAction::Rescore),
            ("web", None, StepAction::CheckWebAnswers),
            ("questions", None, StepAction::AnswerQuestions),
            ("pass", None, StepAction::Pass(StageKind::Discuss)),
            ("lock", None, StepAction::Lock(StageKind::Discuss)),
        ]);
        order_needs(&mut items);
        let texts: Vec<_> = items.iter().map(|i| i.text.as_str()).collect();
        assert_eq!(texts, ["pass", "Ready to lock", "questions", "web", "rescore", "retry", "start"]);
    }

    fn stages(statuses: &[StageStatus]) -> Vec<(StageKind, StageState)> {
        StageKind::ALL
            .into_iter()
            .zip(statuses.iter().map(|&status| StageState { status, ..Default::default() }))
            .collect()
    }

    #[test]
    fn current_stage_in_its_3_cases() {
        use StageStatus::*;
        for open in [Active, GatePassed, Stale] {
            assert_eq!(current_stage(&stages(&[Locked, open, Active])), StageKind::FeatureLock);
        }
        assert_eq!(current_stage(&stages(&[Locked, Locked, NotStarted])), StageKind::FeatureLock);
        assert_eq!(current_stage(&stages(&[NotStarted, NotStarted])), StageKind::Discuss);
        assert_eq!(current_stage(&[]), StageKind::Discuss);
    }

    #[test]
    fn board_puts_each_project_in_1_column() {
        use StageStatus::*;
        let projects = [stages(&[Active]), stages(&[Locked, Active]), stages(&[Locked, Locked]), stages(&[Stale])];
        let columns = board(&projects, |p| p);
        let sizes: Vec<_> = columns.iter().map(Vec::len).collect();
        assert_eq!(sizes, [2, 2, 0, 0, 0, 0]);
        assert_eq!(columns[1], [&projects[1], &projects[2]]);
    }
}
