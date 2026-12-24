//! The scene rules of the office: one pure function from the project data to rooms, people and counts.

use super::{
    AgentFace, Capacity, Counts, Dot, Hue, OfficeInput, OfficeRun, Open, Person, PersonState, Place, RoomInput,
    RoomView, RunInfo, Scene, hue,
};
use crate::{StageKind, StageStatus};

/// Builds everything that the map and the list show. It reads no clock and no file.
pub fn scene(input: &OfficeInput, cap: Capacity) -> Scene {
    // Runs in the order of their start, then by id: the input order never changes who a person is.
    // An office with no rooms has no data yet, so it has no people.
    let mut runs: Vec<&OfficeRun> = input.runs.iter().filter(|_| !input.rooms.is_empty()).collect();
    runs.sort_by(|a, b| (a.started_at, &a.id).cmp(&(b.started_at, &b.id)));
    let count = |state: Dot| runs.iter().filter(|r| r.state == state).count() as u32;
    let counts = Counts { working: count(Dot::Running), queued: count(Dot::Waiting), held: 0, waiting_stages: 0 };
    let mut out = Scene { rooms: Vec::new(), people: Vec::new(), counts };
    for stage in StageKind::ALL {
        let room = input.rooms.iter().find(|r| r.stage == stage);
        let in_stage: Vec<&OfficeRun> = runs.iter().copied().filter(|r| r.stage == stage).collect();
        out.counts.waiting_stages += u32::from(room.is_some_and(|r| r.wait.is_some()));
        let view = room_scene(stage, room, &in_stage, input, cap, &mut out.people);
        out.counts.held += view.held;
        out.rooms.push(view);
    }
    out.people.sort_by_key(|p| (p.stage, p.place));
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
        held: runs.iter().filter(|r| is_held(r)).count() as u32,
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
        // The ended runs of the agent, then its own live run. A live run with a character of its own is not here.
        let dots: Vec<Dot> =
            theirs.iter().filter(|r| !is_live(r.state)).copied().chain(live).map(|r| r.state).collect();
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
            dots: dots[dots.len().saturating_sub(5)..].to_vec(),
            live: live.map(info),
            last: last.filter(|_| live.is_none()).map(info),
            open: live.map_or(Open::Stage(stage), open_run),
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
            dots: vec![run.state],
            live: Some(info(run)),
            last: None,
            open: open_run(run),
        });
    }

    // The lead with no live run waits at the front. If not, the label is on the name plate.
    if let Some(wait) = room.and_then(|r| r.wait.as_ref()) {
        let lead = agents.first().map(|a| format!("{}/{}", stage.dir_name(), a.id));
        match people.iter_mut().find(|p| Some(&p.id) == lead.as_ref() && p.live.is_none()) {
            Some(p) => {
                p.place = Place::Front;
                p.state = PersonState::WaitsOnYou;
                p.note = Some(wait.kind.label());
                p.wait_text = Some(wait.text.clone());
            }
            None => view.plate_note = Some(wait.kind.label()),
        }
    }
    view
}

fn is_held(run: &OfficeRun) -> bool {
    run.held && run.state == Dot::Waiting
}

fn is_live(state: Dot) -> bool {
    matches!(state, Dot::Waiting | Dot::Running)
}

/// True when the run has not ended at the time `t`. A run with an end state and no end time counts as ended.
fn live_at(run: &OfficeRun, t: i64) -> bool {
    run.ended_at.map_or(is_live(run.state), |end| end > t)
}

/// The facts of a run. A live run has no end, no duration and no cost: the scene has no clock.
fn info(run: &OfficeRun) -> RunInfo {
    let ended = !is_live(run.state);
    RunInfo {
        run_id: run.id.clone(),
        label: run.label.clone(),
        state: run.state,
        held: is_held(run),
        level: run.level.clone(),
        model: run.model.clone(),
        started_at: run.started_at,
        ended_at: run.ended_at.filter(|_| ended),
        duration_ms: run.duration_ms.filter(|_| ended),
        cost_usd: run.cost_usd.filter(|_| ended),
    }
}

fn open_run(run: &OfficeRun) -> Open {
    Open::Run { stage: run.stage, chat: run.chat.clone(), run_id: run.id.clone() }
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
            chat: None,
            label: format!("Research: {id}"),
            state,
            held: false,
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
        OfficeInput { rooms: vec![room(Discuss, StageStatus::Active, &["lead", "b", "c"])], runs }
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

    #[test]
    fn an_office_with_no_rooms_has_no_people() {
        let mut input = office(vec![run("r1", "b", Dot::Running, 10)]);
        input.rooms.clear();
        let s = scene(&input, CAP);
        assert_eq!((s.rooms.len(), s.people.len(), s.counts), (6, 0, Counts::default()));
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
        assert_eq!(s.counts, Counts { working: 3, queued: 3, held: 0, waiting_stages: 0 });
    }

    #[test]
    fn a_run_that_waits_for_the_usage_limit_is_marked_and_counted() {
        let held = OfficeRun { held: true, ..run("r2", "c", Dot::Waiting, 2) };
        let s = scene(&office(vec![run("r1", "b", Dot::Waiting, 1), held]), Capacity { queue: 1, ..CAP });
        assert_eq!(s.counts, Counts { working: 0, queued: 2, held: 1, waiting_stages: 0 });
        assert_eq!((s.rooms[0].more_queued, s.rooms[0].held), (1, 1));
        let held = OfficeRun { held: true, ..run("r2", "c", Dot::Waiting, 2) };
        let s = scene(&office(vec![held]), CAP);
        assert!(who(&s, "01-discuss/c").live.as_ref().unwrap().held);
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
        assert_eq!(s.counts, Counts { working: 1, queued: 1, held: 0, waiting_stages: 1 });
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
        // With no `wait` too, everybody is idle.
        input.rooms[0].wait = None;
        assert!(scene(&input, CAP).people.iter().all(|p| p.state == PersonState::Idle));
    }

    // Rule 9
    #[test]
    fn the_lead_waits_at_the_front_with_a_fixed_label() {
        let input =
            waits(office(vec![ended("r1", "lead", Dot::Failed, 1, 2)]), WaitKind::Questions, "Answer 3 questions");
        let s = scene(&input, CAP);
        let lead = who(&s, "01-discuss/lead");
        assert_eq!((lead.place, lead.state), (Place::Front, PersonState::WaitsOnYou));
        assert_eq!((lead.note, lead.wait_text.as_deref()), (Some("Questions"), Some("Answer 3 questions")));
        assert_eq!(lead.open, Open::Stage(Discuss));
        assert_eq!(s.rooms[0].plate_note, None);
        assert_eq!(s.counts.waiting_stages, 1);
        assert!(s.people.iter().filter(|p| p.id != "01-discuss/lead").all(|p| p.note.is_none()));
    }

    // Rule 9
    #[test]
    fn the_lead_at_work_sends_the_label_to_the_name_plate() {
        for state in [Dot::Running, Dot::Waiting] {
            let input = waits(office(vec![run("r1", "lead", state, 1)]), WaitKind::Lock, "Lock Discuss");
            let s = scene(&input, CAP);
            let lead = who(&s, "01-discuss/lead");
            assert_ne!(lead.place, Place::Front, "{state:?}");
            assert_eq!((lead.note, lead.wait_text.as_deref()), (None, None));
            assert_eq!(s.rooms[0].plate_note, Some("Ready to lock"));
            assert_eq!(s.counts.waiting_stages, 1);
        }
    }

    // Rule 9
    #[test]
    fn a_room_with_no_agent_character_shows_the_label_on_its_name_plate() {
        let mut input = office(vec![]);
        input.rooms[0].status = StageStatus::NotStarted;
        let s = scene(&waits(input, WaitKind::Other, "Open the stage"), CAP);
        assert!(s.people.is_empty());
        assert_eq!(s.rooms[0].plate_note, Some("Needs you"));
        assert_eq!(s.counts.waiting_stages, 1);
    }

    // Rule 10
    #[test]
    fn dots_are_the_last_5_runs_and_no_run_shows_2_times() {
        let mut runs: Vec<OfficeRun> = (1..=6).map(|n| ended(&format!("e{n}"), "b", Dot::Done, n, n)).collect();
        runs[4].state = Dot::Failed;
        runs.push(run("own", "b", Dot::Running, 10));
        runs.push(run("solo", "b", Dot::Waiting, 11));
        let s = scene(&office(runs), CAP);
        assert_eq!(who(&s, "01-discuss/b").dots, [Dot::Done, Dot::Done, Dot::Failed, Dot::Done, Dot::Running]);
        assert_eq!(who(&s, "01-discuss/run/solo").dots, [Dot::Waiting]);
        assert!(who(&s, "01-discuss/lead").dots.is_empty());
    }

    // Rule 10
    #[test]
    fn the_live_run_is_always_the_last_dot() {
        let mut runs = vec![run("r0", "b", Dot::Running, 1)];
        runs.extend((1..=5).map(|n| ended(&format!("r{n}"), "b", Dot::Done, n + 1, n + 10)));
        // The oldest ended run is Failed, so the test sees that it drops out.
        runs[1].state = Dot::Failed;
        let s = scene(&office(runs), CAP);
        let b = who(&s, "01-discuss/b");
        assert_eq!(b.state, PersonState::Working);
        assert_eq!(b.dots, [Dot::Done, Dot::Done, Dot::Done, Dot::Done, Dot::Running]);
        assert!(s.people.iter().all(|p| p.id != "01-discuss/run/r0"));
    }

    // Rule 10
    #[test]
    fn with_few_runs_the_live_dot_is_still_last() {
        let runs = vec![run("r0", "b", Dot::Running, 1), ended("r1", "b", Dot::Done, 2, 3)];
        assert_eq!(who(&scene(&office(runs), CAP), "01-discuss/b").dots, [Dot::Done, Dot::Running]);
    }

    // Rule 10
    #[test]
    fn an_ended_run_that_had_its_own_character_counts_in_the_dots_of_its_agent() {
        let runs = vec![ended("r1", "b", Dot::Done, 1, 10), ended("r2", "b", Dot::Failed, 2, 5)];
        assert_eq!(who(&scene(&office(runs), CAP), "01-discuss/b").dots, [Dot::Done, Dot::Failed]);
    }

    // Rules 8 and 9
    #[test]
    fn a_lead_queued_past_the_queue_sends_the_label_to_the_name_plate() {
        let input = waits(office(vec![run("r1", "lead", Dot::Waiting, 1)]), WaitKind::Lock, "Lock Discuss");
        let s = scene(&input, Capacity { queue: 0, ..CAP });
        assert_eq!(s.rooms[0].plate_note, Some("Ready to lock"));
        assert!(s.people.iter().all(|p| p.note.is_none()));
    }

    // Rule 9
    #[test]
    fn a_room_with_agents_but_no_desks_sends_the_label_to_the_name_plate() {
        let input = waits(office(vec![]), WaitKind::Retry, "Retry the run");
        let s = scene(&input, Capacity { desks: 0, ..CAP });
        assert_eq!(s.rooms[0].plate_note, Some("Retry"));
    }

    // Rules 3 and 4
    #[test]
    fn a_live_run_of_an_agent_past_the_desks_gets_a_character() {
        let mut input = office(vec![run("r1", "b", Dot::Running, 1)]);
        input.rooms[0] = room(Discuss, StageStatus::Active, &["lead", "b"]);
        let s = scene(&input, Capacity { desks: 1, ..CAP });
        assert_eq!(who(&s, "01-discuss/run/r1").state, PersonState::Working);
        assert!(s.people.iter().all(|p| p.id != "01-discuss/b"));
    }

    // Rule 3
    #[test]
    fn a_run_that_starts_when_the_last_one_ends_belongs_to_the_agent() {
        let runs = vec![ended("r1", "b", Dot::Done, 10, 20), run("r2", "b", Dot::Running, 20)];
        let s = scene(&office(runs), CAP);
        let b = who(&s, "01-discuss/b");
        assert_eq!((b.state, b.live.as_ref().map(|l| l.run_id.as_str())), (PersonState::Working, Some("r2")));
        assert!(s.people.iter().all(|p| p.id != "01-discuss/run/r2"));
    }

    // Rule 3
    #[test]
    fn an_interrupted_run_with_no_end_does_not_keep_the_agent() {
        let runs = vec![run("r1", "b", Dot::Interrupted, 10), run("r2", "b", Dot::Running, 30)];
        let s = scene(&office(runs), CAP);
        let b = who(&s, "01-discuss/b");
        assert_eq!((b.state, b.live.as_ref().map(|l| l.run_id.as_str())), (PersonState::Working, Some("r2")));
        assert!(s.people.iter().all(|p| p.id != "01-discuss/run/r2"));
    }

    // Rules 11 and 15
    #[test]
    fn live_and_last_carry_the_run_facts_and_a_live_run_has_no_duration() {
        let live = OfficeRun { cost_usd: Some(9.0), duration_ms: Some(9), ..run("r2", "b", Dot::Running, 30) };
        let runs = vec![
            ended("r0", "c", Dot::Done, 1, 5),
            ended("r1", "c", Dot::Failed, 2, 4),
            ended("old", "b", Dot::Done, 3, 4),
            live,
        ];
        let s = scene(&office(runs), CAP);
        let b = who(&s, "01-discuss/b");
        let info = b.live.as_ref().unwrap();
        assert_eq!((info.run_id.as_str(), info.label.as_str(), info.started_at), ("r2", "Research: r2", 30));
        assert_eq!((info.level.as_deref(), info.model.as_deref()), (Some("balanced"), Some("sonnet")));
        assert_eq!((info.ended_at, info.duration_ms, info.cost_usd), (None, None, None));
        assert_eq!(b.last, None);
        // The newest ended run is the run that ended last: r0.
        let c = who(&s, "01-discuss/c");
        let last = c.last.as_ref().unwrap();
        assert_eq!((last.run_id.as_str(), last.state, last.ended_at), ("r0", Dot::Done, Some(5)));
        assert_eq!((last.duration_ms, last.cost_usd, last.model.as_deref()), (Some(4), Some(0.18), Some("sonnet")));
        assert_eq!((c.live.as_ref(), c.state), (None, PersonState::Idle));
    }

    // Rule 12
    #[test]
    fn a_person_with_a_live_run_opens_that_run_and_the_others_open_the_stage() {
        let chat = |id: &str, start| OfficeRun { chat: Some(format!("c-{id}")), ..run(id, "b", Dot::Running, start) };
        let s = scene(&office(vec![chat("r1", 1), chat("r2", 2), ended("r0", "c", Dot::Done, 0, 1)]), CAP);
        let open = |id: &str| Open::Run { stage: Discuss, chat: Some(format!("c-{id}")), run_id: id.to_string() };
        assert_eq!(who(&s, "01-discuss/b").open, open("r1"));
        assert_eq!(who(&s, "01-discuss/run/r2").open, open("r2"));
        assert_eq!(who(&s, "01-discuss/c").open, Open::Stage(Discuss));
        assert_eq!(who(&s, "01-discuss/lead").open, Open::Stage(Discuss));
    }

    // Rule 14
    #[test]
    fn people_are_in_the_order_of_stage_then_place() {
        let mut input = waits(
            office(vec![
                run("r1", "b", Dot::Running, 1),
                run("r2", "b", Dot::Running, 2),
                run("r3", "c", Dot::Waiting, 3),
                OfficeRun { stage: FeatureLock, ..run("r4", "x", Dot::Running, 4) },
            ]),
            WaitKind::Questions,
            "Answer 3 questions",
        );
        input.rooms.insert(0, room(FeatureLock, StageStatus::Active, &["x"]));
        let s = scene(&input, CAP);
        let order: Vec<(&str, Place)> = s.people.iter().map(|p| (p.id.as_str(), p.place)).collect();
        let want = [
            ("01-discuss/b", Place::Desk(1)),
            ("01-discuss/run/r2", Place::Desk(3)),
            ("01-discuss/c", Place::Queue(0)),
            ("01-discuss/lead", Place::Front),
            ("02-feature-lock/x", Place::Desk(0)),
        ];
        assert_eq!(order, want);
    }

    // Rule 14
    #[test]
    fn the_id_of_a_person_does_not_change_with_its_state_and_the_scene_is_stable() {
        let cases = [
            office(vec![]),
            office(vec![run("r1", "lead", Dot::Waiting, 1)]),
            office(vec![run("r1", "lead", Dot::Running, 1)]),
            office(vec![ended("r1", "lead", Dot::Failed, 1, 2)]),
            waits(office(vec![]), WaitKind::Rescore, "Score the plan again"),
        ];
        let mut states = Vec::new();
        for input in &cases {
            let s = scene(input, CAP);
            assert_eq!(ids(&s), ["01-discuss/b", "01-discuss/c", "01-discuss/lead"]);
            assert_eq!(s, scene(input, CAP));
            states.push(who(&s, "01-discuss/lead").state);
        }
        use PersonState::{Failed, Idle, Queued, WaitsOnYou, Working};
        assert_eq!(states, [Idle, Queued, Working, Failed, WaitsOnYou]);
    }
}
