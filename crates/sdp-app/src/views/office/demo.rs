//! A fixed input for the look check and for the page tests. It shows each state 1 time or more.
//! Phases B to D show it. Phase E shows the real data.

use sdp_core::office::{AgentFace, Dot, OfficeInput, OfficeRun, RoomInput, WaitKind, WaitNote};
use sdp_core::{StageKind, StageStatus};

/// 24 December 2026, 10:41 UTC, in milliseconds.
pub const T0: i64 = 1_798_108_860_000;
const MINUTE: i64 = 60_000;

fn face(id: &str, name: &str, emoji: &str, color: &str, role: &str) -> AgentFace {
    AgentFace { id: id.into(), name: name.into(), emoji: emoji.into(), color: color.into(), role: role.into() }
}

fn room(stage: StageKind, status: StageStatus, score: Option<u32>, needs: &str, agents: Vec<AgentFace>) -> RoomInput {
    RoomInput { stage, status, score, needs: needs.into(), agents, wait: None }
}

/// A run that started `minute` minutes after `T0`. A negative number is before `T0`.
fn run(id: &str, stage: StageKind, agent: &str, label: &str, state: Dot, minute: i64) -> OfficeRun {
    OfficeRun {
        id: id.into(),
        stage,
        agent: Some(agent.into()),
        chat: "main".into(),
        label: label.into(),
        state,
        started_at: T0 + minute * MINUTE,
        ended_at: None,
        level: Some("balanced".into()),
        model: Some("sonnet".into()),
        cost_usd: None,
        duration_ms: None,
    }
}

fn ended(mut run: OfficeRun, duration_ms: u64, cost_usd: f64) -> OfficeRun {
    run.ended_at = Some(run.started_at + duration_ms as i64);
    run.duration_ms = Some(duration_ms);
    run.cost_usd = Some(cost_usd);
    run
}

pub fn input() -> OfficeInput {
    use StageKind::{Build, Discuss, FeatureLock, Prototype, PrototypeLock, Ship};
    let pm = || face("product-manager", "Product Manager", "🧭", "blue", "Owns the feature list.");
    let mut rooms = vec![
        room(
            Discuss,
            StageStatus::GatePassed,
            Some(86),
            "",
            vec![
                face("plan-architect", "Master Plan Architect", "🏛️", "purple", "Writes the plan."),
                face("plan-critic", "Plan Critic", "🔍", "#dc2626", "Scores the plan."),
                pm(),
            ],
        ),
        room(
            FeatureLock,
            StageStatus::Active,
            None,
            "answers to 3 questions",
            vec![pm(), face("business-analyst", "Business Analyst", "📊", "teal", "Checks the numbers.")],
        ),
        room(
            Prototype,
            StageStatus::Active,
            None,
            "a prototype",
            vec![
                face("ux-architect", "UX Architect", "📐", "indigo", "Plans the screens."),
                face("ui-designer", "UI Designer", "🎨", "orange", "Designs the screens."),
                face("frontend-developer", "Frontend Developer", "💻", "cyan", "Builds the prototype."),
            ],
        ),
        room(PrototypeLock, StageStatus::NotStarted, None, "", vec![pm()]),
        room(
            Build,
            StageStatus::NotStarted,
            None,
            "",
            vec![face("backend-architect", "Backend Architect", "🧱", "#059669", "Plans the server side.")],
        ),
        room(Ship, StageStatus::NotStarted, None, "", vec![]),
    ];
    // The lead of Discuss is at work, so the label goes to the name plate.
    rooms[0].wait = Some(WaitNote { kind: WaitKind::Lock, text: "Lock Discuss".into() });
    // The lead of Feature Lock has no live run, so it waits at the front.
    rooms[1].wait = Some(WaitNote { kind: WaitKind::Questions, text: "Answer 3 questions".into() });

    let mut runs = vec![
        ended(run("r1", Discuss, "plan-critic", "Plan review", Dot::Failed, -9), 12_000, 0.0),
        ended(run("r2", Discuss, "plan-critic", "Plan review", Dot::Done, -4), 41_000, 0.18),
        run("r3", Discuss, "plan-architect", "Chat", Dot::Running, 1),
        ended(run("r4", FeatureLock, "product-manager", "Feature list", Dot::Done, -2), 65_000, 0.42),
        ended(run("r5", Prototype, "ux-architect", "Research: Login", Dot::Failed, -3), 9_000, 0.0),
        run("r10", Prototype, "ui-designer", "Research: Login", Dot::Running, 2),
        run("r11", Prototype, "ui-designer", "Research: Search", Dot::Running, 2),
        run("r12", Prototype, "ui-designer", "Research: Billing", Dot::Running, 2),
        // A run in a stage that has not started.
        run("r20", Build, "backend-architect", "Research: Billing", Dot::Running, 3),
    ];
    // 6 runs wait for the same agent. The queue has 4 spots, so the door shows "+2".
    // A run that waits has no level and no model yet.
    runs.extend((13..19).map(|n| OfficeRun {
        level: None,
        model: None,
        ..run(&format!("r{n}"), Prototype, "frontend-developer", "Chat", Dot::Waiting, 3)
    }));
    OfficeInput { rooms, runs, open_stage: FeatureLock }
}

/// A small input for the motion tests: Discuss with the agents lead and b. `waits` puts the lead at the front.
/// Each run is a run of b.
pub fn small(waits: bool, runs: &[(&str, Dot)]) -> OfficeInput {
    let agents = vec![face("lead", "Lead", "", "blue", ""), face("b", "B", "", "green", "")];
    let mut discuss = room(StageKind::Discuss, StageStatus::Active, None, "", agents);
    discuss.wait = waits.then(|| WaitNote { kind: WaitKind::Questions, text: "Answer 3 questions".into() });
    let run = |(id, state): &(&str, Dot)| {
        let run = run(id, StageKind::Discuss, "b", "Research", *state, 0);
        if matches!(state, Dot::Waiting | Dot::Running) { run } else { ended(run, 1000, 0.0) }
    };
    OfficeInput { rooms: vec![discuss], runs: runs.iter().map(run).collect(), open_stage: StageKind::Discuss }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sdp_core::office::{Counts, PersonState, Place, map, scene};

    #[test]
    fn the_demo_input_shows_each_state() {
        let s = scene(&input(), map::CAPACITY);
        assert_eq!(s.counts, Counts { working: 5, queued: 6, waiting_stages: 2 });
        for state in
            [PersonState::Idle, PersonState::Queued, PersonState::Working, PersonState::WaitsOnYou, PersonState::Failed]
        {
            assert!(s.people.iter().any(|p| p.state == state), "{state:?}");
        }
        let at = |id: &str| s.people.iter().find(|p| p.id == id).map(|p| p.place);
        assert_eq!(at("01-discuss/plan-architect"), Some(Place::Desk(0)));
        assert_eq!(at("02-feature-lock/product-manager"), Some(Place::Front));
        assert_eq!(at("03-prototype/ui-designer"), Some(Place::Desk(1)));
        assert_eq!(at("03-prototype/run/r12"), Some(Place::Desk(4)));
        assert_eq!(at("03-prototype/frontend-developer"), Some(Place::Queue(0)));
        assert_eq!(at("03-prototype/run/r16"), Some(Place::Queue(3)));
        assert_eq!(at("05-build/run/r20"), Some(Place::Desk(1)));
        assert_eq!(s.rooms[0].plate_note, Some("Ready to lock"));
        assert_eq!(s.rooms[2].more_queued, 2);
        assert_eq!(s.people.len(), 14);
    }
}
