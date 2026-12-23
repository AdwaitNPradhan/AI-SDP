//! Performance aids, built only with `--features dev-seed`.
//!
//! `SDP_SEED_MESSAGES=10000` makes a project `seed-<n>` whose Discuss thread has n entries, and the
//! app prints how long the first frame took after the process started.

use std::sync::OnceLock;
use std::time::Instant;

use chrono::Utc;
use sdp_agents::Engine;
use sdp_core::{ProjectConfig, RunPurpose, RunStatus, StageKind, ThreadEntry, Track};

static START: OnceLock<Instant> = OnceLock::new();
static FIRST_FRAME: OnceLock<()> = OnceLock::new();

pub fn mark_start() {
    START.get_or_init(Instant::now);
}

pub fn first_frame() {
    if FIRST_FRAME.set(()).is_ok()
        && let Some(start) = START.get()
    {
        eprintln!("dev-seed: first frame {} ms after start", start.elapsed().as_millis());
    }
}

/// Adds the seed project once; a second start with the same n reuses it.
pub fn seed(engine: &Engine) {
    let Some(n) = std::env::var("SDP_SEED_MESSAGES").ok().and_then(|v| v.parse::<usize>().ok()) else { return };
    let cfg = ProjectConfig::new(&format!("Seed {n}"), "Seed", Track::Fixed);
    let slug = cfg.slug.clone();
    if engine.create_project(cfg).is_err() {
        return; // already there
    }
    // One write: append_thread syncs each entry, which takes minutes for 10,000.
    let mut lines = String::new();
    let body =
        "Some **markdown** with a list:\n\n- one\n- two\n\nAnd a longer line of text that wraps in a narrow window.";
    let mut i = 0;
    while i < n {
        let ts = Utc::now();
        let entries = match i % 4 {
            0 => vec![ThreadEntry::Person {
                ts,
                author: "Seed".into(),
                text: format!("Message {i}"),
                attachments: vec![],
                to_agent: None,
            }],
            1 => vec![
                ThreadEntry::RunStarted {
                    ts,
                    run_id: format!("seed-{i}"),
                    agent: "seed-agent".into(),
                    purpose: RunPurpose::Chat,
                },
                ThreadEntry::RunEnded {
                    ts,
                    run_id: format!("seed-{i}"),
                    status: RunStatus::Done,
                    text: body.into(),
                    structured: None,
                },
            ],
            _ => vec![ThreadEntry::System { ts, text: format!("Note {i}") }],
        };
        for e in &entries {
            lines.push_str(&serde_json::to_string(e).expect("entry"));
            lines.push('\n');
        }
        i += if i % 4 == 1 { 2 } else { 1 };
    }
    let path = engine.stage_dir(&slug, StageKind::Discuss).join("thread.jsonl");
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&path).expect("thread file");
    std::io::Write::write_all(&mut f, lines.as_bytes()).expect("write seed");
    eprintln!("dev-seed: {slug} has {n} thread entries");
}
