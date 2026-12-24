//! Chats of a stage: which conversation an agent continues, and where its reply goes.

mod common;

use std::time::Duration;

use common::*;
use sdp_agents::AgentEvent;
use sdp_agents::{EngineError, EngineUpdate, PersonMessage};
use sdp_core::{ChatMeta, Memory, RowKey, RunPurpose, RunStatus, StageKind, StoreError, Studio, ThreadEntry};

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

/// 2 agents in 2 chats: a run of one does not stop a retry of the other.
#[tokio::test(flavor = "multi_thread")]
async fn a_retry_waits_for_its_own_agent_only() {
    let mut h = Harness::new(&["error.jsonl", "text.jsonl", "text.jsonl"], &["FAKE_DELAY=0.1"]);
    let c = h.chat("C", Memory::Separate);
    h.send_in(&c, "@product-manager hello").unwrap();
    h.until_runs_end(1).await;
    let id = h.engine.runs(SLUG).unwrap()[0].run_id.clone();
    h.send("@research-synthesist work").unwrap();
    h.engine.retry_run(SLUG, StageKind::Discuss, &id).unwrap();
    let again = h.engine.retry_run(SLUG, StageKind::Discuss, &id).unwrap_err();
    assert!(again.to_string().contains("still working"), "{again}");
    h.until_runs_end(2).await;
    assert_eq!(replies(&h.lines(&c)), 1);
}

/// 1 damaged chat file: the app says so once, and the others keep working.
#[tokio::test(flavor = "multi_thread")]
async fn a_damaged_chat_is_reported_at_the_start() {
    let mut h = Harness::new(&["text.jsonl"], &[]);
    let (bad, good) = (h.chat("Bad", Memory::Shared), h.chat("Good", Memory::Shared));
    h.send_in(&good, "@product-manager hello").unwrap();
    h.until_runs_end(1).await;
    eventually(|| h.run_commits() == 1).await; // 2 engines must not use git at the same time.
    let file = h.stage_dir().join("chats").join(&bad.id).join("thread.jsonl");
    std::fs::write(file, "not json\nnot json\n").unwrap();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let engine = sdp_agents::Engine::new(Harness::config(h.dir.path()), tx).unwrap();
    let mut told = vec![];
    while let Ok(up) = rx.try_recv() {
        if let sdp_agents::EngineUpdate::Notice(text) = up {
            told.push(text);
        }
    }
    assert!(told.len() == 1 && told[0].contains("Bad"), "{told:?}");
    assert_eq!(engine.runs(SLUG).unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn new_chats_get_the_next_free_title() {
    let mut h = Harness::new(&["schema.jsonl", "research.jsonl", "research.jsonl"], &[]);
    let new = |h: &Harness, memory| h.engine.new_chat(SLUG, StageKind::Discuss, memory, None).unwrap();
    let a = new(&h, Memory::Shared);
    let b = new(&h, Memory::Separate);
    assert_eq!((a.title.as_str(), a.memory), ("Chat 2", Memory::Shared));
    assert_eq!((b.title.as_str(), b.memory), ("Chat 3", Memory::Separate));
    let titles: Vec<_> = h.engine.chats(SLUG, StageKind::Discuss).unwrap().into_iter().map(|c| c.title).collect();
    assert_eq!(titles, ["Main", "Chat 2", "Chat 3"]);
    h.pass_gate().await;
    h.engine.lock(SLUG, StageKind::Discuss).unwrap();
    let err = h.engine.new_chat(SLUG, StageKind::Discuss, Memory::Shared, None).unwrap_err();
    assert!(err.to_string().contains("locked"), "{err}");
}

/// The brief of 2 chats: a separate chat that opens with a text for the person to send.
#[tokio::test(flavor = "multi_thread")]
async fn brief_chat_starts_separate_with_brief() {
    let mut h = Harness::new(&["text.jsonl", "text.jsonl", "brief.jsonl", "text.jsonl"], &[]);
    let a = h.chat("Pricing", Memory::Shared);
    h.send("@product-manager in main").unwrap();
    h.until_runs_end(1).await;
    h.send_in(&a, "@product-manager 5 lakh is the limit").unwrap();
    h.until_runs_end(1).await;
    let from = Some(("main".to_string(), a.id.clone()));
    let c = h.engine.new_chat(SLUG, StageKind::Discuss, Memory::Shared, from).unwrap();
    assert_eq!((c.title.as_str(), c.memory), ("Main + Pricing", Memory::Separate));
    let mut told = None;
    while told.is_none() {
        let up = tokio::time::timeout(Duration::from_secs(20), h.rx.recv()).await.unwrap().unwrap();
        if let EngineUpdate::ChatBrief { chat, text, .. } = up {
            told = Some((chat, text));
        }
    }
    let (chat, text) = told.unwrap();
    assert_eq!((chat, text.split_whitespace().count()), (c.id.clone(), 600), "the fixture has 700 words");
    assert!(text.starts_with("Decisions:\n- "), "line breaks stay: {}", &text[..20]);
    assert_eq!(h.meta(&c.id).brief.as_deref(), Some(text.as_str()));
    // The run reads the text of both chats and has no web tools.
    let message = messages(&h).pop().unwrap();
    for part in ["in main", "5 lakh is the limit", "Hello", "\"Pricing\""] {
        assert!(message.contains(part), "{part} in {message}");
    }
    let call = h.calls().pop().unwrap();
    assert!(call.contains(&"--model=haiku".to_string()) && !call.iter().any(|a| a.contains("Web")));
    assert_eq!(h.engine.runs(SLUG).unwrap().last().unwrap().chat, Some(c.id.clone()));
    // It is no message: nobody has said anything in the new chat, and no agent knows it yet.
    assert!(h.meta(&c.id).sessions.is_empty());
    // The first message carries the brief whole, not as a pasted input file that the critic reads.
    h.send_in(&c, &format!("@product-manager {text}")).unwrap();
    h.until_runs_end(1).await;
    assert_eq!(h.meta(&c.id).brief, None);
    assert!(h.inputs().is_empty(), "{:?}", h.inputs());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_brief_that_does_not_finish_says_so_and_can_start_again() {
    let mut h = Harness::new(&["text.jsonl", "text.jsonl", "error.jsonl", "brief.jsonl"], &[]);
    let a = h.chat("A", Memory::Shared);
    h.send("@product-manager one").unwrap();
    h.until_runs_end(1).await;
    h.send_in(&a, "@product-manager two").unwrap();
    h.until_runs_end(1).await;
    let from = Some(("main".to_string(), a.id.clone()));
    let c = h.engine.new_chat(SLUG, StageKind::Discuss, Memory::Separate, from).unwrap();
    h.until_runs_end(1).await;
    eventually(|| notes(&h.lines(&c)) == ["The brief did not finish."]).await;
    let failed = h.engine.runs(SLUG).unwrap().into_iter().find(|r| r.purpose == RunPurpose::ChatBrief).unwrap();
    h.engine.retry_run(SLUG, StageKind::Discuss, &failed.run_id).unwrap();
    h.until_runs_end(1).await;
    eventually(|| h.meta(&c.id).brief.is_some()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_brief_needs_2_chats_with_messages() {
    let mut h = Harness::new(&["text.jsonl"], &[]);
    let a = h.chat("A", Memory::Shared);
    h.send("@product-manager one").unwrap();
    h.until_runs_end(1).await;
    let new = |from: (&str, &str)| {
        let from = Some((from.0.to_string(), from.1.to_string()));
        h.engine.new_chat(SLUG, StageKind::Discuss, Memory::Separate, from).unwrap_err().to_string()
    };
    assert!(new(("main", "main")).contains("2 different chats"));
    assert!(new(("main", &a.id)).contains("A has no messages"), "{}", new(("main", &a.id)));
    assert!(new(("main", "c-0191e2b0-0000-7000-8000-000000000000")).contains("no chat"));
    assert_eq!(h.engine.chats(SLUG, StageKind::Discuss).unwrap().len(), 2, "no empty chat stays behind");
}

const FORKED: &str = "0193f1d2-6c8e-7a00-8000-0000000000f0";

fn row(h: &Harness, chat: Option<&ChatMeta>, i: usize) -> RowKey {
    h.engine.chat_items(SLUG, StageKind::Discuss, chat.map(|c| c.id.as_str())).unwrap()[i].key()
}

fn fork(h: &Harness, chat: Option<&ChatMeta>, at: usize, text: Option<&str>) -> Result<ChatMeta, EngineError> {
    fork_at(h, chat, &row(h, chat, at), text)
}

fn fork_at(h: &Harness, chat: Option<&ChatMeta>, at: &RowKey, text: Option<&str>) -> Result<ChatMeta, EngineError> {
    let then_send = text.map(|t| PersonMessage { text: t.into(), ..Default::default() });
    h.engine.fork_chat(SLUG, StageKind::Discuss, chat.map(|c| c.id.clone()), at, then_send)
}

fn main_file(h: &Harness) -> Vec<u8> {
    std::fs::read(h.stage_dir().join("thread.jsonl")).unwrap()
}

/// The last CLI call: its session argument, and whether it forks.
fn last_session(h: &Harness) -> (&'static str, String, bool) {
    let (mode, id) = sessions(h).pop().unwrap();
    (mode, id, h.calls().pop().unwrap().contains(&"--fork-session".to_string()))
}

#[tokio::test(flavor = "multi_thread")]
async fn fork_makes_separate_chat_from_session() {
    let mut h = Harness::new(&["text.jsonl", "fork.jsonl", "text.jsonl"], &[]);
    h.send("@product-manager one").unwrap();
    h.until_runs_end(1).await;
    let (id, before) = (h.state().sessions[PM].clone(), main_file(&h));
    let c = fork(&h, None, 1, None).unwrap();
    assert_eq!((c.title.as_str(), c.memory), ("Fork of Main", Memory::Separate));
    assert_eq!(notes(&h.lines(&c)), ["Continues from Main. The agents remember that chat."]);
    // The first message forks; from then on the chat has a conversation of its own.
    h.send_in(&c, "@product-manager two").unwrap();
    h.until_runs_end(1).await;
    assert_eq!(last_session(&h), ("resume", id.clone(), true));
    eventually(|| h.meta(&c.id).sessions.get(PM).is_some_and(|s| s == FORKED)).await;
    h.send_in(&c, "@product-manager three").unwrap();
    h.until_runs_end(1).await;
    assert_eq!(last_session(&h), ("resume", FORKED.into(), false));
    assert_eq!((h.state().sessions[PM].clone(), main_file(&h)), (id, before), "Main stays as it was");
    // A second fork gets its own title.
    assert_eq!(fork(&h, None, 1, None).unwrap().title, "Fork of Main 2");
}

#[tokio::test(flavor = "multi_thread")]
async fn edit_forks_and_sends_edited_text() {
    let mut h = Harness::new(&["text.jsonl"; 2], &[]);
    h.send("@product-manager frist").unwrap();
    h.until_runs_end(1).await;
    let before = main_file(&h);
    // Nothing stands before the first message, so the agent starts fresh.
    let c = fork(&h, None, 0, Some("@product-manager first")).unwrap();
    h.until_runs_end(1).await;
    assert!(matches!(&h.lines(&c)[0], ThreadEntry::Person { text, .. } if text == "@product-manager first"));
    assert_eq!(last_session(&h).0, "new");
    assert_eq!(main_file(&h), before);
    // A text that nobody can get leaves no chat behind.
    assert!(fork(&h, None, 0, Some("@nobody first")).is_err());
    assert_eq!(h.engine.chats(SLUG, StageKind::Discuss).unwrap().len(), 2);
}

/// The CLI cannot go back inside a conversation: a brief of the part before the point opens the chat.
#[tokio::test(flavor = "multi_thread")]
async fn a_fork_at_an_earlier_message_opens_with_a_brief() {
    let mut h = Harness::new(&["text.jsonl", "text.jsonl", "brief.jsonl", "brief.jsonl"], &[]);
    for text in ["@product-manager alpha", "@product-manager beta"] {
        h.send(text).unwrap();
        h.until_runs_end(1).await;
    }
    let before = main_file(&h);
    let edited = fork(&h, None, 2, Some("@product-manager gamma")).unwrap();
    h.until_runs_end(1).await;
    assert!(!edited.from.is_empty(), "the app keeps the text: the person sends it with the brief");
    let message = messages(&h).pop().unwrap();
    assert!(message.contains("alpha") && !message.contains("beta") && !message.contains("gamma"), "{message}");
    assert!(!h.lines(&edited).iter().any(|e| matches!(e, ThreadEntry::Person { .. })));
    eventually(|| h.meta(&edited.id).brief.is_some()).await;
    // Fork at the first reply: that reply is part of it.
    let c = fork(&h, None, 1, None).unwrap();
    h.until_runs_end(1).await;
    let message = messages(&h).pop().unwrap();
    assert!(message.contains("alpha") && message.contains("Hello") && !message.contains("beta"), "{message}");
    assert!(!c.from.is_empty());
    assert_eq!(main_file(&h), before);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_fork_waits_for_its_agent_and_an_open_stage() {
    let mut h = Harness::new(&["text.jsonl", "schema.jsonl", "research.jsonl", "research.jsonl"], &["FAKE_DELAY=0.1"]);
    h.send("@product-manager one").unwrap();
    let err = fork(&h, None, 1, None).unwrap_err();
    assert!(err.to_string().contains("still working"), "{err}");
    h.until_runs_end(1).await;
    let err = fork_at(&h, None, &RowKey::Run("gone".into()), None).unwrap_err();
    assert!(err.to_string().contains("The chat changed"), "{err}");
    h.pass_gate().await;
    h.engine.lock(SLUG, StageKind::Discuss).unwrap();
    let err = fork(&h, None, 1, None).unwrap_err();
    assert!(err.to_string().contains("locked"), "{err}");
}

/// The first run of a fork fails: the next message forks again. The CLI lost the conversation: it starts new.
#[tokio::test(flavor = "multi_thread")]
async fn a_fork_that_fails_is_tried_again() {
    let mut h = Harness::new(&["text.jsonl", "error.jsonl", "no-session.jsonl", "text.jsonl"], &[]);
    h.send("@product-manager one").unwrap();
    h.until_runs_end(1).await;
    let c = fork(&h, None, 1, None).unwrap();
    for call in [1, 2] {
        h.send_in(&c, "@product-manager two").unwrap();
        h.until_runs_end(1).await;
        assert!(h.calls()[call].contains(&"--fork-session".to_string()), "call {call}");
    }
    h.until_runs_end(1).await;
    assert_eq!(last_session(&h).0, "new", "the message went out again without the lost conversation");
    assert!(h.meta(&c.id).forks.is_empty());
}

/// A fork knows the chat that it comes from. What starts from the fork must know it too.
#[tokio::test(flavor = "multi_thread")]
async fn what_starts_from_a_fork_knows_the_first_chat() {
    let seq = ["text.jsonl", "fork.jsonl", "text.jsonl", "text.jsonl", "brief.jsonl", "brief.jsonl"];
    let mut h = Harness::new(&seq, &[]);
    h.send("@product-manager alpha").unwrap();
    h.until_runs_end(1).await;
    let main = h.state().sessions[PM].clone();
    let c = fork(&h, None, 1, None).unwrap();
    for text in ["@product-manager beta", "@product-manager gamma"] {
        h.send_in(&c, text).unwrap();
        h.until_runs_end(1).await;
    }
    // Rows of the fork: the note, beta, its reply, gamma, its reply.
    let first = fork(&h, Some(&c), 1, Some("@product-manager beta 2")).unwrap();
    h.until_runs_end(1).await;
    assert_eq!(last_session(&h), ("resume", main, true), "the first message goes on from Main again");
    assert!(first.from.is_empty());
    assert_eq!(notes(&h.lines(&first)), ["Continues from Main. The agents remember that chat."]);
    fork(&h, Some(&c), 3, Some("@product-manager gamma 2")).unwrap();
    h.until_runs_end(1).await;
    let brief = messages(&h).pop().unwrap();
    assert!(brief.contains("alpha") && brief.contains("beta") && !brief.contains("gamma"), "{brief}");
    // A fork with no message of its own is not empty for a brief of 2 chats.
    let empty = fork(&h, None, 1, None).unwrap();
    let from = Some((empty.id.clone(), c.id.clone()));
    h.engine.new_chat(SLUG, StageKind::Discuss, Memory::Separate, from).unwrap();
    h.until_runs_end(1).await;
    let brief = messages(&h).pop().unwrap();
    assert!(brief.matches("alpha").count() == 2 && brief.contains("gamma"), "{brief}");
}

/// The CLI may not keep a conversation that was cancelled at its start.
#[tokio::test(flavor = "multi_thread")]
async fn a_cancelled_first_run_keeps_the_fork() {
    let seq = ["text.jsonl", "fork.jsonl", "no-session.jsonl", "fork.jsonl"];
    let mut h = Harness::new(&seq, &["FAKE_DELAY=0.3"]);
    h.send("@product-manager one").unwrap();
    h.until_runs_end(1).await;
    let main = h.state().sessions[PM].clone();
    let c = fork(&h, None, 1, None).unwrap();
    h.send_in(&c, "@product-manager two").unwrap();
    let run = loop {
        let up = tokio::time::timeout(Duration::from_secs(20), h.rx.recv()).await.unwrap().unwrap();
        if let EngineUpdate::Run { run_id, event: AgentEvent::Init { .. }, .. } = up {
            break run_id;
        }
    };
    h.engine.cancel_run(&run);
    h.until_runs_end(1).await;
    h.send_in(&c, "@product-manager three").unwrap();
    h.until_runs_end(2).await;
    assert_eq!(last_session(&h), ("resume", main, true), "it forks again");
    eventually(|| h.meta(&c.id).sessions.get(PM).is_some_and(|s| s == FORKED)).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn two_fast_messages_in_a_fork_are_1_conversation() {
    let mut h = Harness::new(&["text.jsonl", "fork.jsonl", "text.jsonl"], &["FAKE_DELAY=0.1"]);
    h.send("@product-manager one").unwrap();
    h.until_runs_end(1).await;
    let c = fork(&h, None, 1, None).unwrap();
    h.send_in(&c, "@product-manager two").unwrap();
    h.send_in(&c, "@product-manager three").unwrap();
    h.until_runs_end(2).await;
    let forks = h.calls().iter().filter(|c| c.contains(&"--fork-session".to_string())).count();
    assert_eq!((forks, last_session(&h)), (1, ("resume", FORKED.into(), false)));
}

/// The first chat goes on while the fork has no run yet. A copy in the middle of a reply is broken.
#[tokio::test(flavor = "multi_thread")]
async fn the_first_run_of_a_fork_waits_for_the_first_chat() {
    let mut h = Harness::new(&["text.jsonl", "text.jsonl", "fork.jsonl"], &["FAKE_DELAY=0.2"]);
    h.send("@product-manager one").unwrap();
    h.until_runs_end(1).await;
    let c = fork(&h, None, 1, None).unwrap();
    h.send("@product-manager two").unwrap();
    h.send_in(&c, "@product-manager three").unwrap();
    assert_eq!(h.engine.live_run_ids().len(), 1, "the fork waits");
    assert!(notes(&h.lines(&c)).last().unwrap().starts_with("Waiting for product-manager"));
    h.until_runs_end(2).await;
    assert!(last_session(&h).2, "the fork ran last");
    assert_eq!(replies(&h.lines(&c)), 1);
}

/// The first message of a fork waits behind the held run of the first chat. A cancel takes both.
#[tokio::test(flavor = "multi_thread")]
async fn a_cancel_takes_the_message_of_a_fork_too() {
    let mut h = Harness::new(&["text.jsonl", "limit-rejected.jsonl"], &["FAKE_RESET_IN=600"]);
    h.send("@product-manager one").unwrap();
    h.until_runs_end(1).await;
    let c = fork(&h, None, 1, None).unwrap();
    h.send("@product-manager two").unwrap();
    h.until_runs_end(1).await;
    h.send("@product-manager three").unwrap();
    h.send_in(&c, "@product-manager four").unwrap();
    let held = |h: &Harness| h.engine.stage_view(SLUG, StageKind::Discuss).unwrap().held;
    assert_eq!(held(&h), 1, "the fork waits for the first chat");
    h.engine.cancel_held(SLUG, StageKind::Discuss).unwrap();
    assert_eq!(held(&h), 0);
    let lines = h.lines(&c);
    assert_eq!(notes(&lines).last(), Some(&"Cancelled: the waiting message to product-manager is not sent."));
}

/// 1 chat that cannot be written must not leave the other chats without a word.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_cancel_tells_every_chat_that_it_can() {
    use std::os::unix::fs::PermissionsExt as _;
    let mut h = Harness::new(&["limit-rejected.jsonl"], &["FAKE_RESET_IN=600"]);
    let a = h.chat("Pricing", Memory::Separate);
    h.send("@product-manager hello").unwrap();
    h.until_runs_end(1).await;
    h.send("@product-manager one").unwrap();
    h.send_in(&a, "@product-manager two").unwrap();
    h.send_in(&a, "@product-manager three").unwrap();
    let main = h.stage_dir().join("thread.jsonl");
    std::fs::set_permissions(&main, std::fs::Permissions::from_mode(0o444)).unwrap();
    assert!(h.engine.cancel_held(SLUG, StageKind::Discuss).is_err());
    let lines = h.lines(&a);
    let said = notes(&lines);
    assert!(said.contains(&"Cancelled: the waiting run of product-manager does not start."), "{said:?}");
    assert!(said.contains(&"Cancelled: the waiting message to product-manager is not sent."), "{said:?}");
}

/// A sync removed the chat of a held run. The message behind it must not stay in the list for ever.
#[tokio::test(flavor = "multi_thread")]
async fn a_held_run_that_cannot_start_frees_the_messages_behind_it() {
    let mut h = Harness::new(&["limit-rejected.jsonl"], &[]);
    let a = h.chat("Pricing", Memory::Separate);
    h.send("@product-manager hello").unwrap();
    h.until_runs_end(1).await;
    h.send_in(&a, "@product-manager one").unwrap();
    h.send_in(&a, "@product-manager two").unwrap();
    std::fs::remove_dir_all(h.stage_dir().join("chats").join(&a.id)).unwrap();
    let mut told = vec![];
    for _ in 0..120 {
        while let Ok(u) = h.rx.try_recv() {
            if let EngineUpdate::Notice(text) = u {
                told.push(text);
            }
        }
        if told.iter().any(|t| t.starts_with("Could not start the next message for product-manager")) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("the second message still waits: {told:?}");
}

/// A score from a shared chat waits, and its note goes to Main. The run is kept, so the send worked:
/// an error would make the person send the message again.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_held_run_without_its_note_is_still_sent() {
    use std::os::unix::fs::PermissionsExt as _;
    let mut h = Harness::new(&["limit-rejected.jsonl"], &["FAKE_RESET_IN=600"]);
    let a = h.chat("Ideas", Memory::Shared);
    h.send("@product-manager hello").unwrap();
    h.until_runs_end(1).await;
    let main = h.stage_dir().join("thread.jsonl");
    std::fs::set_permissions(&main, std::fs::Permissions::from_mode(0o444)).unwrap();
    h.send_in(&a, "the plan").unwrap();
    assert_eq!(h.engine.stage_view(SLUG, StageKind::Discuss).unwrap().held, 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_retry_in_a_fork_waits_for_the_first_chat() {
    let mut h = Harness::new(&["text.jsonl", "error.jsonl", "text.jsonl"], &["FAKE_DELAY=0.2"]);
    h.send("@product-manager one").unwrap();
    h.until_runs_end(1).await;
    let c = fork(&h, None, 1, None).unwrap();
    h.send_in(&c, "@product-manager two").unwrap();
    h.until_runs_end(1).await;
    let failed = h.lines(&c).into_iter().rev().find_map(|e| match e {
        ThreadEntry::RunEnded { run_id, .. } => Some(run_id),
        _ => None,
    });
    h.send("@product-manager three").unwrap();
    assert!(h.engine.retry_run(SLUG, StageKind::Discuss, &failed.unwrap()).is_err());
    assert_eq!(h.engine.live_run_ids().len(), 1);
}

/// A fork takes the conversations of every agent of the chat, so it waits for each of them.
#[tokio::test(flavor = "multi_thread")]
async fn a_fork_of_a_separate_chat_takes_all_its_agents() {
    let mut h = Harness::new(&["text.jsonl"; 4], &["FAKE_DELAY=0.1"]);
    let a = h.chat("Pricing", Memory::Separate);
    for agent in ["product-manager", "product-trend-researcher"] {
        h.send_in(&a, &format!("@{agent} hello")).unwrap();
        h.until_runs_end(1).await;
    }
    let c = fork(&h, Some(&a), 3, None).unwrap();
    assert_eq!(c.title, "Fork of Pricing");
    assert_eq!(c.forks, h.meta(&a.id).sessions);
    assert_eq!(c.forks.len(), 2);
    h.send_in(&a, "@product-manager more").unwrap();
    assert!(h.engine.agent_busy(SLUG, StageKind::Discuss, Some(&a.id), PM));
    assert!(!h.engine.agent_busy(SLUG, StageKind::Discuss, None, PM), "Main has its own conversation");
    h.until_runs_end(1).await;
    h.send_in(&a, "@product-trend-researcher more").unwrap();
    let err = fork_at(&h, Some(&a), &row(&h, Some(&a), 5), None);
    // Rows after the point: the message to the other agent. That is a brief, and it needs no waiting.
    assert!(err.is_ok_and(|c| !c.from.is_empty()));
    h.until_runs_end(2).await;
}

/// The files are shared: a sync can put lines before the message that the person sees.
#[tokio::test(flavor = "multi_thread")]
async fn a_fork_finds_its_message_after_a_sync() {
    let mut h = Harness::new(&["text.jsonl", "text.jsonl", "brief.jsonl"], &[]);
    for text in ["@product-manager alpha", "@product-manager beta"] {
        h.send(text).unwrap();
        h.until_runs_end(1).await;
    }
    let beta = row(&h, None, 2);
    let path = h.stage_dir().join("thread.jsonl");
    let early = ThreadEntry::System { ts: chrono::Utc::now(), text: "A line of a teammate.".into() };
    let old = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, format!("{}\n{old}", serde_json::to_string(&early).unwrap())).unwrap();
    fork_at(&h, None, &beta, Some("@product-manager gamma")).unwrap();
    h.until_runs_end(1).await;
    let brief = messages(&h).pop().unwrap();
    assert!(brief.contains("alpha") && !brief.contains("beta"), "{brief}");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_edit_that_is_not_sent_leaves_no_chat() {
    let mut h = Harness::new(&["text.jsonl"], &[]);
    h.send("@product-manager one").unwrap();
    h.until_runs_end(1).await;
    let gone = PersonMessage {
        text: "@product-manager 1".into(),
        attachments: vec![h.dir.path().join("no-such-file.png")],
        ..Default::default()
    };
    assert!(h.engine.fork_chat(SLUG, StageKind::Discuss, None, &row(&h, None, 0), Some(gone)).is_err());
    assert_eq!(h.engine.chats(SLUG, StageKind::Discuss).unwrap().len(), 1);
}

/// In a shared chat the agents knew the other shared chats. An edit cannot bring that back, so it says so.
#[tokio::test(flavor = "multi_thread")]
async fn an_edit_of_the_first_message_of_a_shared_chat_says_what_is_lost() {
    let mut h = Harness::new(&["text.jsonl"; 2], &[]);
    let a = h.chat("Pricing", Memory::Shared);
    h.send_in(&a, "@product-manager one").unwrap();
    h.until_runs_end(1).await;
    let c = fork(&h, Some(&a), 0, Some("@product-manager 1")).unwrap();
    h.until_runs_end(1).await;
    assert_eq!(notes(&h.lines(&c)), ["The agents start fresh here. They do not know the other chats."]);
}

/// The critic reads the files in inputs/ as the plan. Only a shared chat adds to the plan.
#[tokio::test(flavor = "multi_thread")]
async fn a_long_message_of_a_separate_chat_is_no_input_file() {
    let mut h = Harness::new(&["text.jsonl"; 2], &[]);
    let long = format!("@product-manager {}", "word ".repeat(1000));
    let c = h.chat("Brief", Memory::Separate);
    h.send_in(&c, &long).unwrap();
    h.until_runs_end(1).await;
    assert!(h.inputs().is_empty(), "{:?}", h.inputs());
    let a = h.chat("Shared", Memory::Shared);
    h.send_in(&a, &long).unwrap();
    h.until_runs_end(1).await;
    assert_eq!(h.inputs().len(), 1);
}

/// The chat of a waiting message is gone: the message behind it still goes out.
#[tokio::test(flavor = "multi_thread")]
async fn a_lost_chat_does_not_stop_the_queue() {
    let mut h = Harness::new(&["text.jsonl"; 2], &["FAKE_DELAY=0.1"]);
    let a = h.chat("Pricing", Memory::Shared);
    h.send("@product-manager one").unwrap();
    h.send_in(&a, "@product-manager lost").unwrap();
    h.send("@product-manager last").unwrap();
    let dir = h.stage_dir().join("chats").join(&a.id);
    std::fs::remove_dir_all(&dir).unwrap();
    h.until_runs_end(2).await;
    assert!(messages(&h).pop().unwrap().contains("last"));
    assert!(!dir.exists(), "no line makes the folder again");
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
