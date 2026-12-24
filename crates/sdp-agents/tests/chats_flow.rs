//! Chats of a stage: which conversation an agent continues, and where its reply goes.

mod common;

use std::time::Duration;

use common::*;
use sdp_agents::{EngineError, PersonMessage};
use sdp_core::{ChatMeta, Memory, RunPurpose, RunStatus, StageKind, StoreError, Studio, ThreadEntry};

const PM: &str = "product-manager";

impl Harness {
    fn studio(&self) -> Studio {
        Studio::open(&self.root()).unwrap()
    }
    fn chat(&self, title: &str, memory: Memory) -> ChatMeta {
        self.studio().create_chat(SLUG, StageKind::Discuss, title, memory).unwrap()
    }
    fn meta(&self, id: &str) -> ChatMeta {
        self.studio().read_chat_meta(SLUG, StageKind::Discuss, Some(id)).unwrap()
    }
    fn send_in(&self, chat: &ChatMeta, text: &str) -> Result<(), EngineError> {
        let msg = PersonMessage { text: text.into(), chat: Some(chat.id.clone()), ..Default::default() };
        self.engine.send_message(SLUG, StageKind::Discuss, msg)
    }
    fn lines(&self, chat: &ChatMeta) -> Vec<ThreadEntry> {
        self.studio().read_chat(SLUG, StageKind::Discuss, Some(&chat.id)).unwrap()
    }
}

/// The session argument of each CLI call: "new" or "resume", and the id.
fn sessions(h: &Harness) -> Vec<(&'static str, String)> {
    let of = |call: &Vec<String>| {
        let after = |flag: &str| call.iter().find_map(|a| a.strip_prefix(flag)).map(str::to_string);
        after("--session-id=").map(|id| ("new", id)).or(after("--resume=").map(|id| ("resume", id))).unwrap()
    };
    h.calls().iter().map(of).collect()
}

fn replies(entries: &[ThreadEntry]) -> usize {
    entries.iter().filter(|e| matches!(e, ThreadEntry::RunEnded { status: RunStatus::Done, .. })).count()
}

fn notes(entries: &[ThreadEntry]) -> Vec<&str> {
    entries
        .iter()
        .filter_map(|e| if let ThreadEntry::System { text, .. } = e { Some(text.as_str()) } else { None })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn shared_chats_share_the_agent_session() {
    let mut h = Harness::new(&["text.jsonl"; 3], &[]);
    let (a, b) = (h.chat("A", Memory::Shared), h.chat("B", Memory::Shared));
    h.send("@product-manager in main").unwrap();
    h.until_runs_end(1).await;
    for chat in [&a, &b] {
        h.send_in(chat, "@product-manager hello").unwrap();
        h.until_runs_end(1).await;
    }
    let s = sessions(&h);
    let id = h.state().sessions[PM].clone();
    assert_eq!(s, [("new", id.clone()), ("resume", id.clone()), ("resume", id)]);
    assert!(h.meta(&a.id).sessions.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn separate_chat_has_its_own_session() {
    let mut h = Harness::new(&["text.jsonl"; 3], &[]);
    let c = h.chat("C", Memory::Separate);
    h.send("@product-manager in main").unwrap();
    h.until_runs_end(1).await;
    for _ in 0..2 {
        h.send_in(&c, "@product-manager hello").unwrap();
        h.until_runs_end(1).await;
    }
    let own = h.meta(&c.id).sessions[PM].clone();
    let main = h.state().sessions[PM].clone();
    assert_ne!(own, main);
    assert_eq!(sessions(&h), [("new", main), ("new", own.clone()), ("resume", own)]);
}

#[tokio::test(flavor = "multi_thread")]
async fn reply_goes_to_the_sending_chat() {
    let mut h = Harness::new(&["text.jsonl"], &[]);
    let a = h.chat("A", Memory::Shared);
    h.send_in(&a, "@product-manager hello").unwrap();
    h.until_runs_end(1).await;
    let lines = h.lines(&a);
    assert!(matches!(&lines[0], ThreadEntry::Person { text, .. } if text == "@product-manager hello"));
    assert!(matches!(&lines[1], ThreadEntry::RunStarted { chat, .. } if chat.as_deref() == Some(&*a.id)));
    assert_eq!(replies(&lines), 1);
    assert!(!h.stage_dir().join("thread.jsonl").exists(), "nothing goes to Main");
    // The Summary and the office view read the chat of a run here.
    let run = &h.engine.runs(SLUG).unwrap()[0];
    assert_eq!((run.agent.as_str(), run.chat.as_deref()), (PM, Some(&*a.id)));
    assert!(h.engine.cost_today(SLUG).unwrap() > 0.0, "the cost of today counts every chat");
}

/// 2 first messages before any reply: the second one waits, and its reply goes to its own chat.
#[tokio::test(flavor = "multi_thread")]
async fn fast_messages_from_2_shared_chats_use_1_session() {
    let mut h = Harness::new(&["text.jsonl"; 2], &["FAKE_DELAY=0.05"]);
    let (a, b) = (h.chat("A", Memory::Shared), h.chat("B", Memory::Shared));
    h.send_in(&a, "@product-manager one").unwrap();
    h.send_in(&b, "@product-manager two").unwrap();
    h.until_runs_end(2).await;
    let id = h.state().sessions[PM].clone();
    assert_eq!(sessions(&h), [("new", id.clone()), ("resume", id)]);
    assert_eq!((replies(&h.lines(&a)), replies(&h.lines(&b))), (1, 1));
    assert_eq!(notes(&h.lines(&a)), Vec::<&str>::new());
    assert_eq!(notes(&h.lines(&b)).len(), 2, "waiting, then sending");
}

/// The first of 3 fast messages fails, so its new session is dropped. The 2 that wait still go.
#[tokio::test(flavor = "multi_thread")]
async fn waiting_messages_outlive_a_dropped_session() {
    let mut h = Harness::new(&["error.jsonl", "text.jsonl", "text.jsonl"], &["FAKE_DELAY=0.05"]);
    let (a, b) = (h.chat("A", Memory::Shared), h.chat("B", Memory::Shared));
    for (chat, text) in [(&a, "one"), (&b, "two"), (&a, "three")] {
        h.send_in(chat, &format!("@product-manager {text}")).unwrap();
    }
    h.until_runs_end(3).await;
    let s = sessions(&h);
    assert_ne!(s[0].1, s[1].1);
    assert_eq!((s[1].0, s[2].0, &s[1].1), ("new", "resume", &s[2].1));
    assert_eq!((replies(&h.lines(&a)), replies(&h.lines(&b))), (1, 1));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_separate_chat_does_not_wait_for_main() {
    let mut h = Harness::new(&["text.jsonl"; 2], &["FAKE_DELAY=0.1"]);
    let c = h.chat("C", Memory::Separate);
    h.send("@product-manager in main").unwrap();
    h.send_in(&c, "@product-manager at the same time").unwrap();
    let entries = h.until_runs_end(1).await;
    assert_eq!(started(&entries).len(), 2);
    assert!(notes(&h.lines(&c)).is_empty());
    h.until_runs_end(1).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn critic_in_separate_chat_does_not_score() {
    let mut h = Harness::new(&["text.jsonl"], &[]);
    let c = h.chat("C", Memory::Separate);
    h.send_in(&c, "What is the weakest part?").unwrap();
    let entries = h.until_runs_end(1).await;
    assert_eq!(started(&entries), [(LEAD.to_string(), RunPurpose::Chat)]);
    assert!(!h.stage_dir().join("artifacts/plan-review.json").exists());
    assert!(!h.state().score_failed);
    assert_eq!(h.engine.fixed_level(SLUG, StageKind::Discuss, Some(&c.id), "hello"), None, "the person may choose");
    assert!(h.engine.fixed_level(SLUG, StageKind::Discuss, None, "hello").is_some());
}

#[tokio::test(flavor = "multi_thread")]
async fn critic_in_shared_chat_scores_into_main() {
    let mut h = Harness::new(&["low.jsonl", "error.jsonl", "low.jsonl"], &[]);
    let a = h.chat("A", Memory::Shared);
    h.send_in(&a, "Here is the plan").unwrap();
    let entries = h.until_runs_end(1).await;
    assert_eq!(started(&entries), [(LEAD.to_string(), RunPurpose::Score)]);
    eventually(|| h.stage_dir().join("artifacts/plan-review.json").is_file()).await;
    assert_eq!((replies(&h.thread()), replies(&h.lines(&a))), (1, 0));
    assert_eq!(notes(&h.lines(&a)), ["Scoring runs in Main."]);
    // The message stands in the shared chat; a retry in Main still sends it, not a general text.
    h.send_in(&a, "The budget is 5 lakh").unwrap();
    h.until_runs_end(1).await;
    let failed = ended(&h, RunStatus::Failed).pop().unwrap();
    h.engine.retry_run(SLUG, StageKind::Discuss, &failed).unwrap();
    h.until_runs_end(1).await;
    assert_eq!(messages(&h).iter().filter(|m| m.contains("The budget is 5 lakh")).count(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_lost_session_of_a_separate_chat_leaves_main_alone() {
    let mut h = Harness::new(&["text.jsonl", "text.jsonl", "no-session.jsonl", "text.jsonl"], &[]);
    let c = h.chat("C", Memory::Separate);
    h.send("@product-manager in main").unwrap();
    h.until_runs_end(1).await;
    h.send_in(&c, "@product-manager one").unwrap();
    h.until_runs_end(1).await;
    let (main, old) = (h.state().sessions[PM].clone(), h.meta(&c.id).sessions[PM].clone());
    h.send_in(&c, "@product-manager two").unwrap();
    h.until_runs_end(2).await;
    assert_eq!(h.state().sessions[PM], main);
    let new = h.meta(&c.id).sessions[PM].clone();
    assert_ne!(new, old);
    assert_eq!(sessions(&h)[2..], [("resume", old), ("new", new)]);
    assert_eq!(replies(&h.lines(&c)), 2);
}

/// The chat file comes from a shared repo, and the session id is an argument of the CLI.
#[tokio::test(flavor = "multi_thread")]
async fn a_session_id_that_is_no_uuid_is_not_used() {
    let mut h = Harness::new(&["text.jsonl"; 2], &[]);
    let mut c = h.chat("C", Memory::Separate);
    c.sessions.insert(PM.into(), "--dangerous".into());
    h.studio().write_chat(SLUG, StageKind::Discuss, &c).unwrap();
    h.send_in(&c, "@product-manager one").unwrap();
    h.until_runs_end(1).await;
    let mut state = h.state();
    state.sessions.insert(PM.into(), "--dangerous".into());
    h.studio().write_stage(SLUG, StageKind::Discuss, &state).unwrap();
    h.send("@product-manager one").unwrap();
    h.until_runs_end(1).await;
    assert_eq!(sessions(&h).iter().map(|s| s.0).collect::<Vec<_>>(), ["new", "new"]);
    assert!(!h.calls().iter().flatten().any(|a| a.contains("--dangerous")));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_held_run_starts_in_its_chat() {
    let mut h = Harness::new(&["limit-rejected.jsonl", "text.jsonl"], &[]);
    let c = h.chat("C", Memory::Separate);
    h.send("@product-manager in main").unwrap();
    h.until_runs_end(1).await;
    h.send_in(&c, "@product-manager hello").unwrap();
    assert!(notes(&h.lines(&c))[0].contains("usage limit"));
    h.until_runs_end(1).await;
    assert_eq!(replies(&h.lines(&c)), 1);
}

/// A waiting message is in memory only. The chat that sent it must say that it did not go.
#[tokio::test(flavor = "multi_thread")]
async fn a_restart_reads_every_chat() {
    let mut h = Harness::new(&["text.jsonl"; 2], &["FAKE_DELAY=0.1"]);
    let a = h.chat("A", Memory::Shared);
    h.send("@product-manager one").unwrap();
    h.send_in(&a, "@product-manager two").unwrap();
    let again = h.restart();
    assert!(notes(&h.lines(&a))[1].starts_with("Not sent to product-manager"), "{:?}", notes(&h.lines(&a)));
    h.until_runs_end(2).await;
    // A chat run that has no end and is not live counts as interrupted, in every chat.
    let id = "0191e2b0-0000-7000-8000-000000000009";
    let mut start = ThreadEntry::run_started(chrono::Utc::now(), id, PM, RunPurpose::Chat);
    if let ThreadEntry::RunStarted { chat, .. } = &mut start {
        *chat = Some(a.id.clone());
    }
    h.studio().append_chat(SLUG, StageKind::Discuss, Some(&a.id), &start).unwrap();
    let run = again.runs(SLUG).unwrap().into_iter().find(|r| r.run_id == id).unwrap();
    assert_eq!((run.state, run.chat), (sdp_core::RunDot::Interrupted, Some(a.id.clone())));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_retry_stays_in_its_chat() {
    let mut h = Harness::new(&["error.jsonl", "text.jsonl"], &[]);
    let c = h.chat("C", Memory::Separate);
    h.send_in(&c, "@product-manager hello").unwrap();
    h.until_runs_end(1).await;
    let id = h.engine.runs(SLUG).unwrap()[0].run_id.clone();
    h.engine.retry_run(SLUG, StageKind::Discuss, &id).unwrap();
    h.until_runs_end(1).await;
    assert_eq!(replies(&h.lines(&c)), 1);
    assert_eq!(messages(&h).iter().filter(|m| m.contains("hello")).count(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_to_an_unknown_chat_leaves_no_trace() {
    let h = Harness::new(&["text.jsonl"], &[]);
    for id in ["../../x", "c-0191e2b0-0000-7000-8000-000000000000"] {
        let msg = PersonMessage { text: "hello".into(), chat: Some(id.into()), ..Default::default() };
        let err = h.engine.send_message(SLUG, StageKind::Discuss, msg).unwrap_err();
        assert!(matches!(err, EngineError::Store(StoreError::NoChat(_))), "{err}");
    }
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(h.calls().is_empty() && !h.stage_dir().join("chats").exists());
}
