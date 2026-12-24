//! Turns the engine read into the input of the office rules. It stores no value.

use chrono::{DateTime, Local};
use sdp_agents::{OfficeData, OfficeRoom, RunRecord};
use sdp_core::office::{AgentFace, Dot, OfficeInput, OfficeRun, RoomInput, WaitKind, WaitNote};
use sdp_core::{AgentDef, RunDot, StageKind, Step, StepAction};

use crate::state::{purpose_label, readout};

pub fn to_input(data: &OfficeData) -> OfficeInput {
    OfficeInput { rooms: data.rooms.iter().map(room).collect(), runs: data.runs.iter().map(run).collect() }
}

fn room(r: &OfficeRoom) -> RoomInput {
    RoomInput {
        stage: r.line.stage,
        status: r.line.status,
        score: r.line.score.map(u32::from),
        needs: r.line.first_missing.clone().unwrap_or_default(),
        agents: r.agents.iter().map(face).collect(),
        wait: r.steps.iter().find(|s| s.action.waits_on_person()).map(wait_note),
    }
}

fn face(a: &AgentDef) -> AgentFace {
    let end = a.description.find(". ").map_or(a.description.len(), |at| at + 1);
    let role = a.description[..end].to_string();
    AgentFace { id: a.id.clone(), name: a.name.clone(), emoji: a.emoji.clone(), color: a.color.clone(), role }
}

fn wait_note(step: &Step) -> WaitNote {
    let kind = match step.action {
        StepAction::AnswerQuestions => WaitKind::Questions,
        StepAction::CheckWebAnswers => WaitKind::WebAnswers,
        StepAction::Lock(_) => WaitKind::Lock,
        StepAction::Pass(_) => WaitKind::Pass,
        StepAction::RetryRun(_) => WaitKind::Retry,
        StepAction::Rescore => WaitKind::Rescore,
        _ => WaitKind::Other,
    };
    WaitNote { kind, text: step.label.clone() }
}

fn run(r: &RunRecord) -> OfficeRun {
    let state = match r.brief.state {
        RunDot::Waiting => Dot::Waiting,
        RunDot::Running => Dot::Running,
        RunDot::Done => Dot::Done,
        RunDot::Failed => Dot::Failed,
        RunDot::Cancelled => Dot::Cancelled,
        RunDot::Interrupted => Dot::Interrupted,
    };
    OfficeRun {
        id: r.brief.run_id.clone(),
        stage: r.brief.stage,
        agent: Some(r.brief.agent.clone()).filter(|id| !id.is_empty()),
        chat: r.brief.chat.clone(),
        label: purpose_label(&r.brief.purpose),
        state,
        held: r.held,
        started_at: r.started.timestamp_millis(),
        ended_at: r.ended.map(|at| at.timestamp_millis()),
        // The words of the run card.
        level: r.level.map(|level| readout(Some(level), None, None)),
        model: r.model.as_deref().map(|model| readout(None, Some(model), None)),
        cost_usd: r.usage.as_ref().and_then(|u| u.cost_usd),
        duration_ms: r.usage.as_ref().map(|u| u.duration_ms),
    }
}

/// The line about the chats that the office leaves out.
pub fn broken_line(broken: &[(StageKind, String)]) -> Option<String> {
    let name = |(stage, name): &(StageKind, String)| format!("{name} ({})", stage.label());
    let names = broken.iter().map(name).collect::<Vec<_>>().join(", ");
    let (chats, runs) = match broken.len() {
        0 => return None,
        1 => (format!("the chat {names}"), "Its runs do"),
        n => (format!("{n} chats: {names}"), "Their runs do"),
    };
    Some(format!("Could not read {chats}. {runs} not show here. Check the studio folder."))
}

/// "10:41" in the time zone of this computer.
pub fn local_clock(ms: i64) -> String {
    let at = DateTime::from_timestamp_millis(ms);
    at.map_or_else(String::new, |at| at.with_timezone(&Local).format("%H:%M").to_string())
}

#[cfg(test)]
mod tests {
    use chrono::Offset as _;
    use sdp_agents::PersonMessage;
    use sdp_core::office::{map, scene};
    use sdp_core::{ProjectConfig, RunPurpose, RunStatus, RunUsage, StageState, StageStatus};
    use sdp_core::{Studio, ThreadEntry, ThreadItem, Track};

    use super::super::list::list_rows;
    use super::super::{card, demo};
    use super::*;
    use crate::test_util::{TestEngine, limit_engine, slow_engine, test_engine};

    const SLUG: &str = "acme-crm";

    fn with_project(te: TestEngine) -> TestEngine {
        te.engine.create_project(ProjectConfig::new("Acme CRM", "Acme", Track::Fixed)).unwrap();
        te
    }

    fn studio(te: &TestEngine) -> Studio {
        Studio::open(&te.dir.path().join("studio")).unwrap()
    }

    /// 1 run at work and 1 in the queue: the engine has 1 place.
    fn with_live_runs() -> TestEngine {
        let te = with_project(slow_engine());
        for agent in ["product-manager", "research-synthesist"] {
            let msg = PersonMessage { text: format!("@{agent} hello"), ..Default::default() };
            te.engine.send_message(SLUG, StageKind::Discuss, msg).unwrap();
            for _ in 0..400 {
                if te.engine.runs(SLUG).unwrap()[0].state == RunDot::Running {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
        }
        te
    }

    /// The 3 source tests of the design (9.7).
    #[test]
    fn the_counts_are_the_counts_of_the_summary() {
        let te = with_live_runs();
        let counts = scene(&to_input(&te.engine.office(SLUG).unwrap()), map::CAPACITY).counts;
        let runs = te.engine.summary(SLUG).unwrap().runs;
        let count = |state| runs.iter().filter(|r| r.state == state).count() as u32;
        assert_eq!((counts.working, counts.queued), (count(RunDot::Running), count(RunDot::Waiting)));
        assert_eq!((counts.working, counts.queued), (1, 1));
        te.engine.cancel_all();
    }

    #[test]
    fn a_run_that_the_usage_limit_holds_does_not_say_that_it_is_in_the_queue() {
        let te = with_project(limit_engine());
        let send = |agent: &str| {
            let msg = PersonMessage { text: format!("@{agent} hello"), ..Default::default() };
            te.engine.send_message(SLUG, StageKind::Discuss, msg).unwrap();
        };
        send("product-manager");
        for _ in 0..500 {
            if te.engine.live_run_ids().is_empty() && te.engine.limit().is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        send("research-synthesist");
        let s = scene(&to_input(&te.engine.office(SLUG).unwrap()), map::CAPACITY);
        assert_eq!((s.counts.queued, s.counts.held), (1, 1));
        let row = list_rows(&s, local_clock).into_iter().find(|r| r.id.ends_with("research-synthesist")).unwrap();
        assert!(row.detail.starts_with("Waits for the usage limit · "), "{}", row.detail);
    }

    #[test]
    fn broken_chats_are_named_in_1_line() {
        let broken = [(StageKind::Discuss, "Pricing".to_string()), (StageKind::Build, "API".to_string())];
        assert_eq!(broken_line(&[]), None);
        assert_eq!(
            broken_line(&broken[..1]).unwrap(),
            "Could not read the chat Pricing (Discuss). Its runs do not show here. Check the studio folder."
        );
        assert_eq!(
            broken_line(&broken).unwrap(),
            "Could not read 2 chats: Pricing (Discuss), API (Build). Their runs do not show here. Check the studio folder."
        );
    }

    #[test]
    fn a_room_waits_exactly_when_a_next_step_waits_on_the_person() {
        let te = with_project(test_engine());
        let waits = |te: &TestEngine| {
            let input = to_input(&te.engine.office(SLUG).unwrap());
            for room in &input.rooms {
                let steps = te.engine.next_steps(SLUG, room.stage).unwrap();
                let step = steps.into_iter().find(|s| s.action.waits_on_person());
                assert_eq!(room.wait.as_ref().map(|w| &w.text), step.as_ref().map(|s| &s.label), "{:?}", room.stage);
            }
            input.rooms.into_iter().filter_map(|r| Some((r.stage, r.wait?.kind))).collect::<Vec<_>>()
        };
        assert_eq!(waits(&te), []);
        let locked = StageState { status: StageStatus::Locked, ..Default::default() };
        studio(&te).write_stage(SLUG, StageKind::Discuss, &locked).unwrap();
        assert_eq!(waits(&te), [(StageKind::Discuss, WaitKind::Pass)]);
    }

    #[test]
    fn a_run_has_the_words_and_the_numbers_of_its_run_card() {
        let te = with_project(test_engine());
        let usage = RunUsage { tokens: 0, cost_usd: Some(0.18), duration_ms: 65_000 };
        let at = DateTime::from_timestamp_millis(demo::T0).unwrap();
        let research = RunPurpose::Research { feature: "Billing".into() };
        let mut start = ThreadEntry::run_started(at, "r1", "product-manager", research);
        let mut end = ThreadEntry::run_ended(at + chrono::Duration::seconds(65), "r1", RunStatus::Done, "ok", None);
        if let ThreadEntry::RunStarted { level, .. } = &mut start {
            *level = Some(sdp_core::Level::Balanced);
        }
        if let ThreadEntry::RunEnded { model, usage: u, .. } = &mut end {
            (*model, *u) = (Some("claude-sonnet-5-6-20260301".into()), Some(usage));
        }
        // A run with no agent, in the same chat.
        let nobody = ThreadEntry::run_started(at, "r2", "", RunPurpose::Chat);
        for entry in [&start, &end, &nobody] {
            studio(&te).append_thread(SLUG, StageKind::Discuss, entry).unwrap();
        }
        let input = to_input(&te.engine.office(SLUG).unwrap());
        assert_eq!((input.runs[1].agent.clone(), input.runs[1].state), (None, Dot::Interrupted));

        let view = te.engine.stage_view(SLUG, StageKind::Discuss).unwrap();
        let Some(ThreadItem::Run(shown)) = view.thread.first() else { panic!("no run card") };
        let run = &input.runs[0];
        assert_eq!(run.label, purpose_label(&shown.purpose));
        let how = format!("{} · {}", run.level.clone().unwrap(), run.model.clone().unwrap());
        assert_eq!(how, readout(shown.level, shown.model.as_deref(), None));
        // The hover card of its agent.
        let office = scene(&input, map::CAPACITY);
        let person = office.people.iter().find(|p| p.id == "01-discuss/product-manager").unwrap();
        let text = card::card_text(person, card::utc_clock);
        let last = text.lines.last().unwrap();
        assert!(last.ends_with(&readout(None, None, shown.usage.as_ref())), "{last}");
        assert_eq!(last, "Research: Billing · done at 10:42 · 1 min 5 s · $0.18");
    }

    #[test]
    fn the_role_is_the_first_sentence_of_the_description() {
        let role = |text: &str| face(&AgentDef { description: text.into(), ..Default::default() }).role;
        assert_eq!(role("Designs screens for Next.js apps. Use for UI work."), "Designs screens for Next.js apps.");
        assert_eq!(role("Designs screens"), "Designs screens");
        assert_eq!(role(""), "");
    }

    #[test]
    fn the_clock_is_the_clock_of_this_computer() {
        let at = DateTime::from_timestamp_millis(demo::T0).unwrap().with_timezone(&Local);
        let offset = i64::from(at.offset().fix().local_minus_utc()) * 1000;
        assert_eq!(local_clock(demo::T0), card::utc_clock(demo::T0 + offset));
    }
}
