//! The read of the office view, against the fake CLI: no tokens spent.

mod common;

use sdp_agents::{PersonMessage, RunLimits, RunRecord};
use sdp_core::{Level, Memory, RunDot, StageKind, StepAction};

use common::*;

/// The newest run of an agent.
fn run(h: &Harness, agent: &str) -> Option<RunRecord> {
    h.engine.office(SLUG).unwrap().runs.into_iter().rfind(|r| r.brief.agent == agent)
}

fn state(h: &Harness, agent: &str) -> Option<RunDot> {
    run(h, agent).map(|r| r.brief.state)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_has_its_chat_and_the_numbers_of_its_card() {
    let mut h = Harness::new(&["text.jsonl"], &[]);
    let studio = sdp_core::Studio::open(&h.root()).unwrap();
    let chat = studio.create_chat(SLUG, StageKind::Discuss, "Pricing", Memory::Shared).unwrap();
    let place = chat.place().map(str::to_string);
    let msg = PersonMessage { text: "@product-manager hello".into(), chat: place.clone(), ..Default::default() };
    h.engine.send_message(SLUG, StageKind::Discuss, msg).unwrap();
    let live = run(&h, "product-manager").unwrap();
    assert_eq!((live.ended, live.usage), (None, None));
    h.until_runs_end(1).await;
    eventually(|| state(&h, "product-manager") == Some(RunDot::Done)).await;
    let done = run(&h, "product-manager").unwrap();
    assert!(place.is_some());
    assert_eq!((done.brief.chat.clone(), done.started), (place, live.started));
    assert!(done.ended.unwrap() >= done.started);
    assert_eq!(done.level, Some(Level::Balanced));
    assert!(done.model.is_some() && done.usage.is_some());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_in_the_queue_waits_and_keeps_its_start() {
    let mut h = Harness::new(&["live-text.jsonl", "text.jsonl"], &["FAKE_DELAY=0.3"]);
    h.engine.set_limits(RunLimits { max_parallel: 1, ..Harness::config(h.dir.path()).limits });
    h.send("@product-manager hello").unwrap();
    eventually(|| state(&h, "product-manager") == Some(RunDot::Running)).await;
    h.send("@research-synthesist hello").unwrap();
    let waits = run(&h, "research-synthesist").unwrap();
    assert_eq!((waits.brief.state, waits.held), (RunDot::Waiting, false));
    eventually(|| state(&h, "research-synthesist") == Some(RunDot::Running)).await;
    assert_eq!(run(&h, "research-synthesist").unwrap().started, waits.started);
    h.until_runs_end(2).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_broken_chat_is_named_and_the_others_stay() {
    let mut h = Harness::new(&["text.jsonl"], &[]);
    h.send("@product-manager hello").unwrap();
    h.until_runs_end(1).await;
    let studio = sdp_core::Studio::open(&h.root()).unwrap();
    let make = |title: &str| studio.create_chat(SLUG, StageKind::Discuss, title, Memory::Shared).unwrap().id;
    let (pricing, damaged) = (make("Pricing"), make("Damaged"));
    make("Good");
    let chats = studio.stage_dir(SLUG, StageKind::Discuss).join("chats");
    std::fs::write(chats.join(&pricing).join("thread.jsonl"), "<<<<<<< HEAD\n{}\n").unwrap();
    std::fs::write(chats.join(&damaged).join("chat.toml"), "<<<<<<< HEAD\n").unwrap();
    std::fs::create_dir(chats.join("no-chat-here")).unwrap();
    let data = h.engine.office(SLUG).unwrap();
    let mut broken = [(StageKind::Discuss, "Pricing".to_string()), (StageKind::Discuss, damaged)];
    broken.sort();
    let mut found = data.broken;
    found.sort();
    assert_eq!((found.as_slice(), data.runs.len()), (broken.as_slice(), 1));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_held_run_waits_and_keeps_its_start() {
    let mut h = Harness::new(&["limit-rejected.jsonl", "live-text.jsonl"], &["FAKE_DELAY=0.3"]);
    h.send("@product-manager hello").unwrap();
    h.until_runs_end(1).await;
    h.send("@research-synthesist hello").unwrap();
    let held = run(&h, "research-synthesist").unwrap();
    assert_eq!((held.brief.state, held.ended, held.level), (RunDot::Waiting, None, Some(Level::Balanced)));
    assert!(held.held && !run(&h, "product-manager").unwrap().held);
    eventually(|| state(&h, "research-synthesist") == Some(RunDot::Running)).await;
    let works = run(&h, "research-synthesist").unwrap();
    assert_eq!((works.brief.run_id, works.started, works.held), (held.brief.run_id, held.started, false));
    h.until_runs_end(1).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_room_has_the_steps_and_the_agents_of_its_stage() {
    let mut h = Harness::new(&["low.jsonl"], &[]);
    // The same agent 2 times, and 1 with no file.
    let file = h.root().join("projects").join(SLUG).join("project.toml");
    let studio = sdp_core::Studio::open(&h.root()).unwrap();
    let mut cfg = studio.read_project(SLUG).unwrap();
    let agents = cfg.agents.get_mut(StageKind::Discuss.dir_name()).unwrap();
    let lead = agents[0].clone();
    agents.push(lead.clone());
    agents.push(sdp_core::AgentRef { agent: "no-file".into(), ..lead });
    let want = agents.len() - 1;
    std::fs::write(file, toml::to_string(&cfg).unwrap()).unwrap();

    h.send("the plan").unwrap();
    h.until_runs_end(1).await;
    eventually(|| h.run_commits() == 1).await;
    let office = h.engine.office(SLUG).unwrap();
    assert_eq!(office.rooms.iter().map(|r| r.line.stage).collect::<Vec<_>>(), StageKind::ALL);
    let ids: Vec<&str> = office.rooms[0].agents.iter().map(|a| a.id.as_str()).collect();
    assert_eq!((ids[0], ids.len(), ids[ids.len() - 1]), (LEAD, want, "no-file"));
    for room in &office.rooms {
        assert_eq!(room.steps, h.engine.next_steps(SLUG, room.line.stage).unwrap());
    }
    assert!(office.rooms[0].steps.iter().any(|s| s.action == StepAction::AnswerQuestions));
    assert_eq!(office.rooms.into_iter().map(|r| r.line).collect::<Vec<_>>(), h.engine.summary(SLUG).unwrap().stages);
}

/// Run it by hand: `cargo test --release -p sdp-agents --test office_flow -- --ignored --nocapture`.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "a measurement"]
async fn the_time_of_1_read_of_a_large_project() {
    let mut h = Harness::new(&["text.jsonl"], &[]);
    h.send("@product-manager hello").unwrap();
    h.until_runs_end(1).await;
    let studio = sdp_core::Studio::open(&h.root()).unwrap();
    // 1 real run is the pattern: 50 chats with 10 runs each, and 4 kB of text for each run.
    let entries = studio.read_thread(SLUG, StageKind::Discuss).unwrap();
    let lines: Vec<String> = entries.iter().map(|e| serde_json::to_string(e).unwrap()).collect();
    let id = h.engine.runs(SLUG).unwrap()[0].run_id.clone();
    for n in 0..50 {
        let stage = StageKind::ALL[n % 6];
        let chat = studio.create_chat(SLUG, stage, &format!("Chat {n}"), Memory::Shared).unwrap();
        let mut text = String::new();
        for _ in 0..10 {
            let new = uuid::Uuid::now_v7().to_string();
            for line in &lines {
                let mut entry: serde_json::Value = serde_json::from_str(&line.replace(&id, &new)).unwrap();
                if let Some(t) = entry.get_mut("text") {
                    *t = "word ".repeat(800).into();
                }
                text += &format!("{entry}\n");
            }
        }
        std::fs::write(studio.stage_dir(SLUG, stage).join("chats").join(&chat.id).join("thread.jsonl"), text).unwrap();
    }
    let mut times: Vec<_> = (0..20)
        .map(|_| {
            let start = std::time::Instant::now();
            assert_eq!(h.engine.office(SLUG).unwrap().runs.len(), 501);
            start.elapsed()
        })
        .collect();
    times.sort();
    println!("office read: middle {:?}, slowest {:?}", times[10], times[19]);
}
