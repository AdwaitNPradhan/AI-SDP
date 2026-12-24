//! Performance aids, built only with `--features dev-seed`.
//!
//! `SDP_SEED_MESSAGES=10000` makes a project `seed-<n>` whose Discuss thread has n entries, and the
//! app prints how long the first frame took after the process started.

use std::sync::OnceLock;
use std::time::Instant;

use chrono::Utc;
use sdp_agents::Engine;
use sdp_core::{ProjectConfig, RunPurpose, RunStatus, StageKind, ThreadEntry, Track};

use crate::shell::pages::{Page, SettingsSection};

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
                ThreadEntry::run_started(ts, &format!("seed-{i}"), "seed-agent", RunPurpose::Chat),
                ThreadEntry::run_ended(ts, &format!("seed-{i}"), RunStatus::Done, body, None),
            ],
            _ => vec![ThreadEntry::System { ts, text: format!("Note {i}") }],
        };
        for e in &entries {
            lines.push_str(&serde_json::to_string(e).expect("entry"));
            lines.push('\n');
        }
        i += if i % 4 == 1 { 2 } else { 1 };
    }
    let stage = engine.stage_dir(&slug, StageKind::Discuss);
    if std::env::var_os("SDP_SEED_REVIEW").is_some() {
        lines.push_str(&seed_review(&stage));
    }
    let path = stage.join("thread.jsonl");
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&path).expect("thread file");
    std::io::Write::write_all(&mut f, lines.as_bytes()).expect("write seed");
    seed_chats(&stage, &slug);
    if std::env::var("SDP_SEED_PAGE").is_ok_and(|p| p == "prototype") {
        let text = "Inputs from Feature Lock copied: 22 files.".into();
        let line = serde_json::to_string(&ThreadEntry::System { ts: Utc::now(), text }).expect("entry");
        let stage = engine.stage_dir(&slug, StageKind::Prototype);
        std::fs::create_dir_all(&stage).expect("stage folder");
        std::fs::write(stage.join("thread.jsonl"), line + "\n").expect("thread line");
    }
    if std::env::var_os("SDP_SEED_FEATURES").is_some() {
        seed_features(engine, &stage, &slug);
    }
    eprintln!("dev-seed: {slug} has {n} thread entries");
}

/// Feature Lock is open, and its list has 1 feature without a size.
fn seed_features(engine: &Engine, stage: &std::path::Path, slug: &str) {
    use sdp_core::{BuiltIn, Estimate, FeatureEstimate, Risk, Size, StageState, StageStatus};
    let studio = sdp_core::Studio::open(stage.ancestors().nth(4).expect("studio root")).expect("studio");
    let state = |status| StageState { status, ..Default::default() };
    studio.write_stage(slug, StageKind::Discuss, &state(StageStatus::Locked)).expect("stage");
    studio.write_stage(slug, StageKind::FeatureLock, &state(StageStatus::Active)).expect("stage");
    let rows = [
        ("Sign-in and roles", Some(Size::M), 16, "", Risk::Low, 1, 2),
        ("Contacts and companies", Some(Size::L), 32, "f1", Risk::Low, 3, 6),
        ("Deal pipeline", Some(Size::L), 30, "f2", Risk::Medium, 7, 10),
        ("Billing", None, 20, "f1", Risk::High, 11, 13),
    ];
    let features = rows.into_iter().zip(1..).map(|((name, size, hours, dep, risk, start, end), n)| FeatureEstimate {
        id: format!("f{n}"),
        name: name.into(),
        summary: "The team can use it from day 1.".into(),
        scope_in: "Web only.".into(),
        scope_out: "Mobile apps.".into(),
        size,
        effort_hours: Some(hours),
        approach: "Use the module of the framework, and 1 table for each entity.".into(),
        order: Some(n),
        depends_on: if dep.is_empty() { vec![] } else { vec![dep.into()] },
        risk: Some(risk),
        risk_note: "The client did not decide the rules yet.".into(),
        built_in: Some(BuiltIn::Prototype),
        start_day: Some(start),
        end_day: Some(end),
    });
    let list = Estimate { version: 0, notes: "4 features for the first release.".into(), features: features.collect() };
    let answer = serde_json::to_value(&list).ok();
    let (ts, agent) = (Utc::now(), "product-manager");
    let mut end = ThreadEntry::run_ended(ts, "seed-list", RunStatus::Done, "", None);
    if let ThreadEntry::RunEnded { structured, .. } = &mut end {
        *structured = answer;
    }
    for e in [ThreadEntry::run_started(ts, "seed-list", agent, RunPurpose::FeatureList), end] {
        studio.append_thread(slug, StageKind::FeatureLock, &e).expect("thread line");
    }
    engine.save_estimate(slug, list).expect("list");
    let log = sdp_core::EventLog::new(&studio.project_dir(slug), "seed");
    let events = [
        (3, sdp_core::EventKind::ScoreRecorded, serde_json::json!({ "total": 92 })),
        (2, sdp_core::EventKind::AnswersSubmitted, serde_json::json!({ "count": 6 })),
        (1, sdp_core::EventKind::StageLocked, serde_json::json!({ "version": 1, "score": 92, "open_questions": 0 })),
    ];
    for (days, kind, data) in events {
        let ts = Utc::now() - chrono::Duration::days(days);
        let (project, run_id) = (slug.to_string(), None);
        log.append(&sdp_core::Event { ts, project, stage: StageKind::Discuss, run_id, kind, data }).expect("event");
    }
}

/// SDP_SEED_FEATURES=1 opens Feature Lock; =open also opens the first feature, =badges the achievements page.
pub fn show_features(
    ws: &mut crate::views::workspace::Workspace,
    cx: &mut gpui_kit::Context<crate::views::workspace::Workspace>,
) {
    let Ok(how) = std::env::var("SDP_SEED_FEATURES") else { return };
    let Some((slug, _)) = ws.selected.clone() else { return };
    ws.show_features(&slug, cx);
    if how == "badges" {
        ws.show_achievements(true, cx);
        // Before the first frame: macOS draws no later frame while another window covers the app.
        ws.set_progress(ws.engine.progress().expect("progress"), cx);
    }
    if how == "open" {
        let table = ws.thread.read(cx).table();
        table.update(cx, |t, cx| t.toggle("f1", cx));
    }
}

/// 2 more chats in Discuss: 1 with a message and a reply, 1 with nothing in it.
fn seed_chats(stage: &std::path::Path, slug: &str) {
    use sdp_core::Memory;
    let root = stage.ancestors().nth(4).expect("studio root");
    let studio = sdp_core::Studio::open(root).expect("studio");
    let new = |title, memory| studio.create_chat(slug, StageKind::Discuss, title, memory).expect("chat");
    let pricing = new("Pricing", Memory::Shared);
    new("Data migration", Memory::Separate);
    let (ts, agent) = (Utc::now(), "product-manager");
    let entries = [
        ThreadEntry::Person {
            ts,
            author: "Seed".into(),
            text: "@product-manager Is a price per seat right for this client?".into(),
            attachments: vec![],
            to_agent: Some(agent.into()),
        },
        ThreadEntry::run_started(ts, "seed-chat", agent, RunPurpose::Chat),
        ThreadEntry::run_ended(
            ts,
            "seed-chat",
            RunStatus::Done,
            "Yes, with a floor of 5 seats:\n\n- the team has 12 people today\n- the client wants 1 invoice each month",
            None,
        ),
    ];
    for e in &entries {
        studio.append_chat(slug, StageKind::Discuss, pricing.place(), e).expect("chat line");
    }
}

/// The look checks of this file are about a stage.
pub fn show_stage(
    ws: &mut crate::views::workspace::Workspace,
    cx: &mut gpui_kit::Context<crate::views::workspace::Workspace>,
) {
    if std::env::vars_os().any(|(k, _)| k.to_string_lossy().starts_with("SDP_SEED_")) {
        ws.open_page(Page::Stage, cx);
        // The box can take the focus for SDP_SEED_TYPE.
        ws.refocus = false;
    }
}

/// `SDP_SEED_PAGE=home|office|agents|settings` opens that page, `=prototype` that stage, and
/// `=settings-look|studio|models|limits|notifications` that section.
pub fn show_page(
    ws: &mut crate::views::workspace::Workspace,
    cx: &mut gpui_kit::Context<crate::views::workspace::Workspace>,
) {
    let page = match std::env::var("SDP_SEED_PAGE").as_deref() {
        Ok("prototype") => {
            let Some((slug, _)) = ws.selected.clone() else { return };
            return ws.select(slug, StageKind::Prototype, cx);
        }
        Ok("home") => Page::Home,
        Ok("office") => Page::Office,
        Ok("agents") => Page::Agents,
        Ok("settings") => Page::Settings(SettingsSection::General),
        Ok("settings-look") => Page::Settings(SettingsSection::Look),
        Ok("settings-studio") => Page::Settings(SettingsSection::Studio),
        Ok("settings-models") => Page::Settings(SettingsSection::Models),
        Ok("settings-limits") => Page::Settings(SettingsSection::Limits),
        Ok("settings-notifications") => Page::Settings(SettingsSection::Notifications),
        _ => return,
    };
    ws.open_page(page, cx);
}

/// `SDP_SEED_TOAST=1` shows a toast 2 seconds after the start, when the window is in front.
pub fn show_toast(
    ws: &mut crate::views::workspace::Workspace,
    cx: &mut gpui_kit::Context<crate::views::workspace::Workspace>,
) {
    if std::env::var_os("SDP_SEED_TOAST").is_some() {
        ws.add_note(crate::shell::notifier::badge_note("Badge unlocked: First Lock".into()), cx);
    }
}

/// Look checks: `SDP_SEED_CHAT=1` opens the second chat (0 is Main), `SDP_SEED_PICK=1` opens the picker.
pub fn show_chat(
    ws: &mut crate::views::workspace::Workspace,
    cx: &mut gpui_kit::Context<crate::views::workspace::Workspace>,
) {
    let n = std::env::var("SDP_SEED_CHAT").ok().and_then(|v| v.parse::<usize>().ok());
    if let Some(chat) = n.and_then(|n| ws.chats.get(n).cloned())
        && let Some((slug, stage)) = ws.selected.clone()
    {
        ws.open_chat(slug, stage, chat.place().map(str::to_string), cx);
    }
    // SDP_SEED_VIEW=<file under artifacts/> opens it in the viewer (with SDP_SEED_REVIEW=1).
    if let Ok(file) = std::env::var("SDP_SEED_VIEW") {
        ws.open_file("artifacts", &file, "Payments for EU B2B", cx);
    }
    if std::env::var_os("SDP_SEED_PICK").is_some() {
        ws.pick_chats(cx);
        for chat in ws.chats.clone().iter().take(2) {
            ws.toggle_pick(&chat.id, cx);
        }
    }
}

const RESEARCH: &str = "# Recommendation\n\nStart with **Stripe**. It covers cards, SEPA Direct Debit and recurring invoices in one account.\n\n## Invoices and SEPA\n\nMany EU business buyers pay by bank transfer or direct debit. Offer both next to cards.\n\n| Provider | SEPA | Invoices |\n|---|---|---|\n| Stripe | yes | yes |\n| Adyen | yes | no |\n\n## Card checks (SCA)\n\nThe bank asks the buyer to confirm. `3DS2` does this.\n\n```\n# not a heading\n```\n\n## Open points\n\n- Check the fees for the country of the client.\n- Check the expected volume before you lock.\n\n## Sources\n\n- [SEPA Direct Debit](https://stripe.com/payments/sepa-debit)\n- [Invoicing](https://stripe.com/invoicing)\n- https://www.adyen.com/payment-methods\n";

/// `SDP_SEED_REVIEW=1`: the thread ends with a plan review that has 3 open questions, 1 of them
/// with a web answer, so the question cards can be looked at without a real run.
fn seed_review(stage: &std::path::Path) -> String {
    use sdp_core::{CriterionScore, FeatureBrief, PlanReview, Question, RUBRIC, Source, WebAnswer};
    let q = |n: u8, text: &str, criterion: &str, gain: u8, options: &[&str], web: bool| Question {
        id: format!("r1-q{n}"),
        text: text.into(),
        criterion: criterion.into(),
        gain,
        options: options.iter().map(|o| o.to_string()).collect(),
        web,
    };
    let review = PlanReview {
        summary: "A CRM for a small B2B sales team. The scope is clear; sign-off and dates are open.".into(),
        criteria: RUBRIC
            .iter()
            .zip([90, 80, 75, 70, 35, 60, 85, 95])
            .map(|((id, _, _), score)| {
                let reason = if score < 50 { "Most features have no acceptance test." } else { "Mostly covered." };
                CriterionScore { id: id.to_string(), score, reason: reason.into() }
            })
            .collect(),
        questions: vec![
            q(1, "Who signs off each release?", "acceptance", 5, &["Client PM", "You", "Both"], false),
            q(2, "Which payment provider fits an EU B2B CRM?", "integrations", 3, &["Stripe", "Adyen"], true),
            q(3, "What is the target launch date?", "constraints", 4, &[], false),
        ],
        features: vec![FeatureBrief { name: "Login".into(), summary: "Email login".into() }],
    };
    let web = WebAnswer {
        question: "Which payment provider fits an EU B2B CRM?".into(),
        answer: "Stripe covers cards, SEPA Direct Debit and invoices in 1 account.".into(),
        options: vec!["Stripe".into(), "Adyen".into()],
        sources: vec![Source {
            title: "SEPA Direct Debit".into(),
            url: "https://stripe.com/payments/sepa-debit".into(),
        }],
    };
    let artifacts = stage.join("artifacts");
    std::fs::create_dir_all(artifacts.join("answers")).expect("artifacts folder");
    std::fs::write(artifacts.join("plan-review.json"), serde_json::to_vec_pretty(&review).expect("review"))
        .expect("write review");
    std::fs::create_dir_all(artifacts.join("research")).expect("research folder");
    std::fs::write(artifacts.join("research/payments.md"), RESEARCH).expect("research");
    std::fs::write(artifacts.join("answers/r1-q2.json"), serde_json::to_vec_pretty(&web).expect("answer"))
        .expect("write web answer");
    let ts = Utc::now();
    let entries = [
        ThreadEntry::RunStarted {
            ts,
            run_id: "seed-score".into(),
            agent: "specialized-master-plan-architect".into(),
            purpose: RunPurpose::Score,
            level: Some(sdp_core::Level::Deep),
            model: Some("opus".into()),
            chat: None,
            asked: None,
        },
        ThreadEntry::RunEnded {
            ts,
            run_id: "seed-score".into(),
            status: RunStatus::Done,
            text: String::new(),
            structured: Some(serde_json::to_value(&review).expect("review")),
            model: Some("claude-opus-5-6".into()),
            usage: Some(sdp_core::RunUsage { tokens: 12_400, cost_usd: Some(0.18), duration_ms: 41_000 }),
        },
    ];
    // Runs in other states: 1 done, 1 failed, and 1 with no end, which the app shows as interrupted.
    let run = |id: &str, feature: &str| {
        ThreadEntry::run_started(ts, id, "product-trend-researcher", RunPurpose::Research { feature: feature.into() })
    };
    let more = [
        run("seed-r1", "Login"),
        ThreadEntry::run_ended(ts, "seed-r1", RunStatus::Done, "Login research is saved.", None),
        run("seed-r2", "Billing"),
        ThreadEntry::run_ended(ts, "seed-r2", RunStatus::Failed, "The run stopped with an error.", None),
        run("seed-r3", "Import"),
    ];
    let (before, last) = (&more[..], &entries[..]);
    before.iter().chain(last).map(|e| serde_json::to_string(e).expect("entry") + "\n").collect()
}

/// 1 running and 2 waiting research runs. They are on screen only, not in the studio files.
pub fn show_live_runs(
    ws: &mut crate::views::workspace::Workspace,
    cx: &mut gpui_kit::Context<crate::views::workspace::Workspace>,
) {
    use sdp_agents::{AgentEvent, EngineUpdate};
    let Some((project, stage)) = ws.selected.clone() else { return };
    let mut updates = vec![];
    for (id, feature) in [("live-1", "Reports"), ("live-2", "Search"), ("live-3", "Payments")] {
        let purpose = RunPurpose::Research { feature: feature.into() };
        let entry = ThreadEntry::run_started(Utc::now(), id, "product-trend-researcher", purpose);
        updates.push(EngineUpdate::Thread { project: project.clone(), stage, chat: None, entry });
    }
    let event = AgentEvent::Spawned { pid: 0 };
    updates.push(EngineUpdate::Run { project, stage, run_id: "live-1".into(), event });
    ws.apply_updates(updates, cx);
    ws.toggle_right_panel(cx);
}
