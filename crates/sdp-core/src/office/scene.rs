//! The scene rules of the office: one pure function from the project data to rooms, people and counts.

use super::{
    AgentFace, Capacity, Counts, Dot, Hue, OfficeInput, OfficeRun, Open, Person, PersonState, Place, RoomInput,
    RoomView, Scene, hue,
};
use crate::{StageKind, StageStatus};

/// Builds everything that the map and the list show. It reads no clock and no file.
pub fn scene(input: &OfficeInput, cap: Capacity) -> Scene {
    // Runs in the order of their start, then by id: the input order never changes who a person is.
    let mut runs: Vec<&OfficeRun> = input.runs.iter().collect();
    runs.sort_by(|a, b| (a.started_at, &a.id).cmp(&(b.started_at, &b.id)));
    let count = |state: Dot| runs.iter().filter(|r| r.state == state).count() as u32;
    let counts = Counts { working: count(Dot::Running), queued: count(Dot::Waiting), waiting_stages: 0 };
    let mut out = Scene { rooms: Vec::new(), people: Vec::new(), counts };
    for stage in StageKind::ALL {
        let room = input.rooms.iter().find(|r| r.stage == stage);
        let in_stage: Vec<&OfficeRun> = runs.iter().copied().filter(|r| r.stage == stage).collect();
        out.counts.waiting_stages += u32::from(room.is_some_and(|r| r.wait.is_some()));
        let view = room_scene(stage, room, &in_stage, input, cap, &mut out.people);
        out.rooms.push(view);
    }
    out
}

/// The people of 1 room. `runs` holds the runs of this stage in the order of their start.
fn room_scene(
    stage: StageKind,
    room: Option<&RoomInput>,
    runs: &[&OfficeRun],
    input: &OfficeInput,
    cap: Capacity,
    people: &mut Vec<Person>,
) -> RoomView {
    let status = room.map_or(StageStatus::NotStarted, |r| r.status);
    let agents: &[AgentFace] = room.map_or(&[], |r| r.agents.as_slice());
    let started = status != StageStatus::NotStarted;
    let mut view = RoomView {
        stage,
        status,
        score: room.and_then(|r| r.score),
        needs: room.map_or(String::new(), |r| r.needs.clone()),
        plate_note: None,
        more_working: 0,
        more_queued: 0,
    };
    // The first `desks` agents have a desk. The desks after them, and then the extra spots, are the seats
    // of the runs that have a character of their own.
    let desks = agents.len().min(cap.desks);
    let free_desks = cap.desks - desks;
    let seats = free_desks.saturating_add(cap.extra);

    // Which run belongs to whom, in the order of the run starts.
    let mut own: Vec<Vec<&OfficeRun>> = vec![Vec::new(); desks];
    let mut solo: Vec<(&OfficeRun, Option<usize>)> = Vec::new();
    let mut held: Vec<(usize, &OfficeRun)> = Vec::new();
    for &run in runs {
        let desk =
            run.agent.as_deref().filter(|_| started).and_then(|id| agents[..desks].iter().position(|a| a.id == id));
        if let Some(i) = desk
            && own[i].last().is_none_or(|before| !live_at(before, run.started_at))
        {
            own[i].push(run);
            continue;
        }
        // The run reserves the lowest free seat at its start and keeps it until it ends.
        held.retain(|(_, holder)| live_at(holder, run.started_at));
        let seat = (0..seats).find(|n| held.iter().all(|(taken, _)| taken != n));
        if let Some(n) = seat {
            held.push((n, run));
        }
        if is_live(run.state) {
            solo.push((run, seat));
        }
    }

    // The place in the queue is the order of the run starts.
    let waiting: Vec<&str> = runs.iter().filter(|r| r.state == Dot::Waiting).map(|r| r.id.as_str()).collect();
    let queue_place =
        |run: &OfficeRun| waiting.iter().position(|id| *id == run.id).filter(|k| *k < cap.queue).map(Place::Queue);

    for (i, face) in agents[..desks].iter().enumerate().filter(|_| started) {
        let live = own[i].last().copied().filter(|r| is_live(r.state));
        let theirs: Vec<&OfficeRun> =
            runs.iter().copied().filter(|r| r.agent.as_deref() == Some(face.id.as_str())).collect();
        let last =
            theirs.iter().copied().filter(|r| !is_live(r.state)).max_by_key(|r| r.ended_at.unwrap_or(r.started_at));
        let (state, place) = match live {
            Some(r) if r.state == Dot::Running => (PersonState::Working, Place::Desk(i)),
            Some(r) => match queue_place(r) {
                Some(place) => (PersonState::Queued, place),
                None => {
                    view.more_queued += 1;
                    continue;
                }
            },
            None if last.is_some_and(|r| r.state == Dot::Failed) => (PersonState::Failed, Place::Desk(i)),
            None => (PersonState::Idle, Place::Desk(i)),
        };
        people.push(Person {
            id: format!("{}/{}", stage.dir_name(), face.id),
            stage,
            own_run: false,
            name: face.name.clone(),
            emoji: face.emoji.clone(),
            role: face.role.clone(),
            hue: hue(&face.color, &face.id),
            place,
            state,
            note: None,
            wait_text: None,
            dots: Vec::new(),
            live: None,
            last: None,
            open: Open::Stage(stage),
        });
    }

    for (run, seat) in solo {
        let place = match run.state {
            Dot::Running => {
                seat.map(|n| if n < free_desks { Place::Desk(desks + n) } else { Place::Extra(n - free_desks) })
            }
            _ => queue_place(run),
        };
        let Some(place) = place else {
            if run.state == Dot::Running {
                view.more_working += 1;
            } else {
                view.more_queued += 1;
            }
            continue;
        };
        // The look of its agent: from this room first, then from another room.
        let face = run
            .agent
            .as_deref()
            .and_then(|id| agents.iter().chain(input.rooms.iter().flat_map(|r| r.agents.iter())).find(|a| a.id == id));
        let (name, emoji, role, tint) = match (face, run.agent.as_deref()) {
            (Some(f), _) => (f.name.clone(), f.emoji.clone(), f.role.clone(), hue(&f.color, &f.id)),
            (None, Some(id)) => ("Helper".to_string(), String::new(), String::new(), hue("", id)),
            (None, None) => ("Helper".to_string(), String::new(), String::new(), Hue::Slate),
        };
        people.push(Person {
            id: format!("{}/run/{}", stage.dir_name(), run.id),
            stage,
            own_run: true,
            name,
            emoji,
            role,
            hue: tint,
            place,
            state: if run.state == Dot::Running { PersonState::Working } else { PersonState::Queued },
            note: None,
            wait_text: None,
            dots: Vec::new(),
            live: None,
            last: None,
            open: Open::Stage(stage),
        });
    }
    view
}

fn is_live(state: Dot) -> bool {
    matches!(state, Dot::Waiting | Dot::Running)
}

/// True when the run has not ended at the time `t`. A run with an end state and no end time counts as ended.
fn live_at(run: &OfficeRun, t: i64) -> bool {
    run.ended_at.map_or(is_live(run.state), |end| end > t)
}

#[cfg(test)]
mod tests {
    use super::super::{WaitKind, WaitNote, map};
    use super::*;
    use StageKind::{Discuss, FeatureLock, Prototype};

    const CAP: Capacity = map::CAPACITY;

    fn face(id: &str) -> AgentFace {
        AgentFace {
            id: id.into(),
            name: format!("Agent {id}"),
            emoji: "🧭".into(),
            color: "green".into(),
            role: format!("Role of {id}."),
        }
    }

    fn room(stage: StageKind, status: StageStatus, agents: &[&str]) -> RoomInput {
        RoomInput {
            stage,
            status,
            score: Some(72),
            needs: "answers to 3 questions".into(),
            agents: agents.iter().map(|a| face(a)).collect(),
            wait: None,
        }
    }

    /// A run in Discuss that has not ended.
    fn run(id: &str, agent: &str, state: Dot, start: i64) -> OfficeRun {
        OfficeRun {
            id: id.into(),
            stage: Discuss,
            agent: Some(agent.into()),
            chat: "main".into(),
            label: format!("Research: {id}"),
            state,
            started_at: start,
            ended_at: None,
            level: Some("balanced".into()),
            model: Some("sonnet".into()),
            cost_usd: None,
            duration_ms: None,
        }
    }

    fn ended(id: &str, agent: &str, state: Dot, start: i64, end: i64) -> OfficeRun {
        OfficeRun {
            ended_at: Some(end),
            duration_ms: Some((end - start) as u64),
            cost_usd: Some(0.18),
            ..run(id, agent, state, start)
        }
    }

    /// Discuss is active with the agents lead, b and c. The other 5 rooms are not in the input.
    fn office(runs: Vec<OfficeRun>) -> OfficeInput {
        OfficeInput { rooms: vec![room(Discuss, StageStatus::Active, &["lead", "b", "c"])], runs, open_stage: Discuss }
    }

    fn waits(mut input: OfficeInput, kind: WaitKind, text: &str) -> OfficeInput {
        input.rooms[0].wait = Some(WaitNote { kind, text: text.into() });
        input
    }

    fn who<'a>(s: &'a Scene, id: &str) -> &'a Person {
        s.people.iter().find(|p| p.id == id).unwrap_or_else(|| panic!("no person {id}"))
    }

    fn ids(s: &Scene) -> Vec<&str> {
        let mut ids: Vec<&str> = s.people.iter().map(|p| p.id.as_str()).collect();
        ids.sort();
        ids
    }

    // Rule 1
    #[test]
    fn the_scene_has_6_rooms_in_stage_order() {
        let mut input = office(vec![]);
        input.rooms.insert(0, room(Prototype, StageStatus::Locked, &["p"]));
        let s = scene(&input, CAP);
        assert_eq!(s.rooms.iter().map(|r| r.stage).collect::<Vec<_>>(), StageKind::ALL);
        assert_eq!(s.rooms[0].status, StageStatus::Active);
        assert_eq!((s.rooms[0].score, s.rooms[0].needs.as_str()), (Some(72), "answers to 3 questions"));
        assert_eq!(s.rooms[1].status, StageStatus::NotStarted);
        assert_eq!(s.rooms[2].status, StageStatus::Locked);
    }

    // Rule 2
    #[test]
    fn each_agent_of_a_started_room_has_a_desk() {
        let mut input = office(vec![]);
        input.rooms.push(room(FeatureLock, StageStatus::NotStarted, &["x"]));
        let s = scene(&input, CAP);
        assert_eq!(ids(&s), ["01-discuss/b", "01-discuss/c", "01-discuss/lead"]);
        assert_eq!(who(&s, "01-discuss/lead").place, Place::Desk(0));
        assert_eq!(who(&s, "01-discuss/c").place, Place::Desk(2));
        let b = who(&s, "01-discuss/b");
        assert_eq!((b.name.as_str(), b.emoji.as_str(), b.role.as_str()), ("Agent b", "🧭", "Role of b."));
        assert_eq!((b.hue, b.own_run, b.state), (Hue::Green, false, PersonState::Idle));
    }

    // Rule 2
    #[test]
    fn a_room_shows_at_most_cap_desks_agents() {
        let small = Capacity { desks: 2, extra: 1, queue: 1 };
        assert_eq!(ids(&scene(&office(vec![]), small)), ["01-discuss/b", "01-discuss/lead"]);
        assert_eq!(scene(&office(vec![]), Capacity::NO_LIMIT).people.len(), 3);
    }

    // Rule 3
    #[test]
    fn a_run_belongs_to_the_agent_when_its_last_run_has_ended() {
        let runs = vec![ended("r1", "b", Dot::Done, 10, 20), run("r2", "b", Dot::Running, 30)];
        let s = scene(&office(runs), CAP);
        assert_eq!(s.people.len(), 3);
        assert_eq!(who(&s, "01-discuss/b").state, PersonState::Working);
        assert_eq!(who(&s, "01-discuss/b").place, Place::Desk(1));
    }

    // Rules 3, 4 and 6
    #[test]
    fn five_runs_then_the_oldest_ends_and_nobody_else_changes() {
        let five = |first: OfficeRun| {
            let mut runs = vec![first];
            runs.extend((2..=5).map(|n| run(&format!("r{n}"), "b", Dot::Running, n)));
            scene(&office(runs), CAP)
        };
        let before = five(run("r1", "b", Dot::Running, 1));
        assert_eq!(before.people.len(), 7);
        assert_eq!(who(&before, "01-discuss/b").state, PersonState::Working);
        for (n, desk) in [(2, 3), (3, 4), (4, 5), (5, 6)] {
            let p = who(&before, &format!("01-discuss/run/r{n}"));
            assert_eq!((p.own_run, p.place, p.state), (true, Place::Desk(desk), PersonState::Working));
            assert_eq!((p.name.as_str(), p.hue), ("Agent b", Hue::Green));
        }

        let after = five(ended("r1", "b", Dot::Done, 1, 50));
        assert_eq!(who(&after, "01-discuss/b").state, PersonState::Idle);
        assert_eq!(who(&after, "01-discuss/b").place, Place::Desk(1));
        for p in before.people.iter().filter(|p| p.id != "01-discuss/b") {
            assert_eq!(who(&after, &p.id), p, "{} changed", p.id);
        }
        assert_eq!(after.people.len(), 7);
    }

    // Rules 3 and 4
    #[test]
    fn a_run_of_an_agent_with_no_desk_gets_a_character() {
        let mut input = office(vec![run("r1", "x", Dot::Running, 1), run("r2", "nobody", Dot::Running, 2)]);
        input.rooms.push(room(FeatureLock, StageStatus::NotStarted, &["x"]));
        let s = scene(&input, CAP);
        let x = who(&s, "01-discuss/run/r1");
        assert_eq!((x.name.as_str(), x.own_run, x.place), ("Agent x", true, Place::Desk(3)));
        let nobody = who(&s, "01-discuss/run/r2");
        assert_eq!((nobody.name.as_str(), nobody.emoji.as_str(), nobody.place), ("Helper", "", Place::Desk(4)));
        assert_eq!(nobody.hue, hue("", "nobody"));
    }

    // Rule 3
    #[test]
    fn a_run_in_a_stage_that_has_not_started_gets_a_character() {
        let mut input = office(vec![OfficeRun { stage: Prototype, ..run("r1", "p", Dot::Running, 1) }]);
        input.rooms.push(room(Prototype, StageStatus::NotStarted, &["p"]));
        let s = scene(&input, CAP);
        assert!(s.people.iter().all(|p| p.id != "03-prototype/p"));
        let p = who(&s, "03-prototype/run/r1");
        assert_eq!((p.place, p.state, p.name.as_str()), (Place::Desk(1), PersonState::Working, "Agent p"));
    }

    // Rule 4
    #[test]
    fn a_run_with_no_agent_is_a_helper_in_the_neutral_hue() {
        let s = scene(&office(vec![OfficeRun { agent: None, ..run("r1", "", Dot::Waiting, 1) }]), CAP);
        let p = who(&s, "01-discuss/run/r1");
        assert_eq!(
            (p.name.as_str(), p.hue, p.state, p.place),
            ("Helper", Hue::Slate, PersonState::Queued, Place::Queue(0))
        );
    }

    // Rule 5
    #[test]
    fn states_follow_the_runs() {
        let runs = vec![
            run("r1", "lead", Dot::Running, 1),
            run("r2", "b", Dot::Waiting, 2),
            ended("r3", "c", Dot::Done, 3, 4),
            ended("r4", "c", Dot::Failed, 5, 6),
        ];
        let s = scene(&office(runs), CAP);
        assert_eq!(who(&s, "01-discuss/lead").state, PersonState::Working);
        assert_eq!(who(&s, "01-discuss/b").state, PersonState::Queued);
        assert_eq!(who(&s, "01-discuss/c").state, PersonState::Failed);
        assert_eq!(who(&s, "01-discuss/c").place, Place::Desk(2));
    }

    // Rule 5
    #[test]
    fn an_interrupted_run_does_not_make_a_character_failed() {
        for state in [Dot::Interrupted, Dot::Cancelled, Dot::Done] {
            let runs = vec![ended("r1", "c", Dot::Failed, 1, 2), ended("r2", "c", state, 3, 4)];
            assert_eq!(who(&scene(&office(runs), CAP), "01-discuss/c").state, PersonState::Idle, "{state:?}");
        }
        // An interrupted run can have no end time.
        let s = scene(&office(vec![run("r1", "c", Dot::Interrupted, 1)]), CAP);
        assert_eq!(who(&s, "01-discuss/c").state, PersonState::Idle);
    }

    // Rule 6
    #[test]
    fn a_run_character_takes_the_lowest_free_seat_and_keeps_it() {
        let cap = Capacity { desks: 4, extra: 2, queue: 4 };
        let mut runs = vec![
            run("own", "b", Dot::Running, 1),
            ended("r2", "b", Dot::Done, 2, 50),
            run("r3", "b", Dot::Running, 3),
            run("r4", "b", Dot::Waiting, 4),
        ];
        let s = scene(&office(runs.clone()), cap);
        // r2 had Desk(3). r3 has the first extra spot. r4 waits, and its seat is the second extra spot.
        assert_eq!(who(&s, "01-discuss/run/r3").place, Place::Extra(0));
        assert_eq!(who(&s, "01-discuss/run/r4").place, Place::Queue(0));
        // A run that starts after r2 ended takes the seat of r2. r3 and r4 keep their seats.
        runs[3].state = Dot::Running;
        runs.push(run("r5", "b", Dot::Running, 60));
        let s = scene(&office(runs), cap);
        assert_eq!(who(&s, "01-discuss/run/r5").place, Place::Desk(3));
        assert_eq!(who(&s, "01-discuss/run/r3").place, Place::Extra(0));
        assert_eq!(who(&s, "01-discuss/run/r4").place, Place::Extra(1));
    }

    // Rules 3, 6 and 7
    #[test]
    fn runs_with_the_same_start_do_not_depend_on_the_input_order() {
        let a = run("r1", "lead", Dot::Running, 1);
        let b = run("r2", "lead", Dot::Running, 1);
        let first = scene(&office(vec![a.clone(), b.clone()]), CAP);
        assert_eq!(scene(&office(vec![b, a]), CAP), first);
        assert_eq!(who(&first, "01-discuss/lead").state, PersonState::Working);
        assert_eq!(who(&first, "01-discuss/run/r2").place, Place::Desk(3));
        assert!(first.people.iter().all(|p| p.id != "01-discuss/run/r1"));
    }

    // Rule 7
    #[test]
    fn queued_people_stand_in_the_order_of_the_run_starts() {
        let runs = vec![
            run("r4", "c", Dot::Waiting, 4),
            run("r3", "lead", Dot::Waiting, 3),
            run("r1", "b", Dot::Running, 1),
            run("r2", "b", Dot::Waiting, 2),
        ];
        let s = scene(&office(runs), CAP);
        assert_eq!(who(&s, "01-discuss/run/r2").place, Place::Queue(0));
        assert_eq!(who(&s, "01-discuss/lead").place, Place::Queue(1));
        assert_eq!(who(&s, "01-discuss/c").place, Place::Queue(2));
        assert_eq!(who(&s, "01-discuss/c").state, PersonState::Queued);
    }

    // Rules 8 and 13
    #[test]
    fn a_full_room_gives_more_marks_and_the_counts_count_every_run() {
        let cap = Capacity { desks: 3, extra: 1, queue: 1 };
        let runs = vec![
            run("r1", "b", Dot::Running, 1),
            run("r2", "b", Dot::Running, 2),
            run("r3", "b", Dot::Running, 3),
            run("r4", "b", Dot::Waiting, 4),
            run("r5", "b", Dot::Waiting, 5),
            run("r6", "c", Dot::Waiting, 6),
        ];
        let s = scene(&office(runs), cap);
        assert_eq!(ids(&s), ["01-discuss/b", "01-discuss/lead", "01-discuss/run/r2", "01-discuss/run/r4"]);
        assert_eq!(who(&s, "01-discuss/run/r2").place, Place::Extra(0));
        assert_eq!((s.rooms[0].more_working, s.rooms[0].more_queued), (1, 2));
        assert_eq!(s.counts, Counts { working: 3, queued: 3, waiting_stages: 0 });
    }

    // Rule 13
    #[test]
    fn counts_count_runs_and_rooms_not_people() {
        let mut input = office(vec![
            OfficeRun { stage: StageKind::Ship, ..run("r1", "z", Dot::Running, 1) },
            OfficeRun { stage: StageKind::Ship, ..run("r2", "z", Dot::Waiting, 2) },
            ended("r3", "b", Dot::Done, 3, 4),
        ]);
        input.rooms.push(RoomInput {
            wait: Some(WaitNote { kind: WaitKind::Pass, text: "Pass to Prototype".into() }),
            ..room(FeatureLock, StageStatus::GatePassed, &[])
        });
        let none = Capacity { desks: 0, extra: 0, queue: 0 };
        let s = scene(&input, none);
        assert!(s.people.is_empty());
        assert_eq!(s.counts, Counts { working: 1, queued: 1, waiting_stages: 1 });
        assert_eq!((s.rooms[5].more_working, s.rooms[5].more_queued), (1, 1));
    }

    // Rule 16
    #[test]
    fn no_run_gives_nobody_at_work() {
        let mut input = waits(office(vec![]), WaitKind::WebAnswers, "Check 2 web answers");
        input.rooms.push(room(FeatureLock, StageStatus::Stale, &["x", "y"]));
        let s = scene(&input, CAP);
        assert_eq!(s.people.len(), 5);
        assert!(s.people.iter().all(|p| !p.own_run && p.live.is_none() && p.dots.is_empty()));
        assert!(s.people.iter().all(|p| !matches!(p.state, PersonState::Working | PersonState::Queued)));
        assert_eq!((s.counts.working, s.counts.queued), (0, 0));
        assert!(s.rooms.iter().all(|r| r.more_working == 0 && r.more_queued == 0));
    }
}
