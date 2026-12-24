use std::rc::Rc;
use std::time::Duration;

use chrono::{Local, Utc};
use gpui_kit::{AppContext as _, Entity, TestAppContext, VisualTestContext};
use sdp_agents::{EngineUpdate, HomeProject, PushProblem};
use sdp_core::{
    LimitState, Mute, NeedItem, ProjectConfig, RunDot, RunPurpose, RunStatus, RunUsage, StageKind, StageState,
    StageStatus, StepAction, ThreadEntry, Track,
};

use super::{MuteChoice, Permission, line, prefs, push_note};
use crate::shell::alerts::{Alert, AlertAction, AlertId, push_alert};
use crate::shell::deliver::fake::Fake;
use crate::shell::pages::{Page, SettingsSection};
use crate::shell::store::SettingsStore;
use crate::test_util::{TestEngine, test_engine};
use crate::views::workspace::{Workspace, bind_keys};

type Shown<'a> = (TestEngine, Entity<Workspace>, Rc<Fake>, &'a mut VisualTestContext);

/// 2 projects, Home on the screen, the window in front, and a macOS that says yes.
fn start(cx: &mut TestAppContext) -> Shown<'_> {
    start_with(test_engine(), Fake::new(true, Permission::Allowed, Permission::Allowed), cx)
}

fn start_with(te: TestEngine, fake: Rc<Fake>, cx: &mut TestAppContext) -> Shown<'_> {
    cx.update(|cx| {
        gpui_kit::init(cx);
        bind_keys(cx);
        cx.set_global(SettingsStore::open(te.dir.path().join("settings.toml")).0);
    });
    for (name, client) in [("Acme CRM", "Acme"), ("Beta Shop", "Beta")] {
        te.engine.create_project(ProjectConfig::new(name, client, Track::Fixed)).unwrap();
    }
    let engine = te.engine.clone();
    let (ws, cx) = cx.add_window_view(|window, cx| Workspace::new(engine, window, cx));
    ws.update(cx, |ws, cx| {
        ws.notifier.deliver = fake.clone();
        ws.read_permission(false, cx);
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (te, ws, fake, cx)
}

fn wait(cx: &mut VisualTestContext, ms: u64) {
    cx.executor().advance_clock(Duration::from_millis(ms));
    cx.run_until_parked();
}

fn started(project: &str, stage: StageKind, run: &str) -> EngineUpdate {
    let entry = ThreadEntry::RunStarted {
        ts: Utc::now(),
        run_id: run.into(),
        agent: "critic".into(),
        purpose: RunPurpose::Chat,
        level: None,
        model: None,
        chat: None,
        asked: Default::default(),
    };
    EngineUpdate::Thread { project: project.into(), stage, chat: None, entry }
}

fn ended(project: &str, stage: StageKind, run: &str, status: RunStatus) -> EngineUpdate {
    let entry = ThreadEntry::RunEnded {
        ts: Utc::now(),
        run_id: run.into(),
        status,
        text: "the secret plan at https://token@host/x".into(),
        structured: None,
        model: None,
        usage: None,
    };
    EngineUpdate::Thread { project: project.into(), stage, chat: None, entry }
}

fn tell(ws: &Entity<Workspace>, updates: Vec<EngineUpdate>, cx: &mut VisualTestContext) {
    ws.update(cx, |ws, cx| ws.apply_updates(updates, cx));
    cx.run_until_parked();
}

/// 1 run of a stage ends.
fn run(ws: &Entity<Workspace>, project: &str, stage: StageKind, status: RunStatus, cx: &mut VisualTestContext) {
    tell(ws, vec![started(project, stage, "r"), ended(project, stage, "r", status)], cx);
}

fn toasts(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> Vec<String> {
    ws.read_with(cx, |ws, _| ws.notifier.toasts.iter().map(line).collect())
}

fn need(project: &str, name: &str, stage: StageKind, action: StepAction, text: &str) -> NeedItem {
    NeedItem { project: project.into(), project_name: name.into(), stage, text: text.into(), action }
}

/// Home with these needs, as if a read of the studio ended.
fn show_needs(ws: &Entity<Workspace>, needs: Vec<NeedItem>, cx: &mut VisualTestContext) {
    let home = ws.read_with(cx, |ws, _| ws.home.clone());
    home.update(cx, |home, cx| {
        home.data.as_mut().unwrap().needs = needs;
        cx.notify();
    });
    cx.run_until_parked();
}

fn ready_to_lock() -> NeedItem {
    let stage = StageKind::Discuss;
    need("beta-shop", "Beta Shop", stage, StepAction::Lock(stage), "Ready to lock")
}

/// Home shows a live run in Beta Shop, or no run.
fn show_run(ws: &Entity<Workspace>, live: bool, cx: &mut VisualTestContext) {
    let home = ws.read_with(cx, |ws, _| ws.home.clone());
    home.update(cx, |home, _| {
        for project in &mut home.data.as_mut().unwrap().projects {
            project.runs = if live && project.slug == "beta-shop" { vec![RunDot::Running] } else { vec![] };
        }
    });
}

fn questions(n: usize) -> NeedItem {
    let text = format!("Answer {n} questions · about +9");
    need("acme-crm", "Acme CRM", StageKind::Discuss, StepAction::AnswerQuestions, &text)
}

#[gpui_kit::test]
fn the_first_list_sends_nothing(cx: &mut TestAppContext) {
    let (_te, ws, _fake, cx) = start(cx);
    // As at a start and after a restart of the engine: no list is known.
    ws.update(cx, |ws, _| ws.notifier.needs = None);
    show_needs(&ws, vec![questions(3)], cx);
    wait(cx, 2000);
    assert!(toasts(&ws, cx).is_empty());
    show_needs(&ws, vec![questions(2)], cx);
    wait(cx, 2000);
    assert!(toasts(&ws, cx).is_empty(), "a new count is not a new item");
    let lock = ready_to_lock();
    let retry = StepAction::RetryRun("r1".into());
    let retry = need("beta-shop", "Beta Shop", StageKind::FeatureLock, retry, "Retry research: Secret feature");
    show_needs(&ws, vec![lock, questions(2), retry], cx);
    wait(cx, 2000);
    assert_eq!(toasts(&ws, cx), ["Beta Shop · Discuss — ready to lock"]);
}

/// A live run hides "Ready to lock". Its return after the run is not news.
#[gpui_kit::test]
fn a_need_that_a_run_hid_is_not_new_after_it(cx: &mut TestAppContext) {
    let (_te, ws, _fake, cx) = start(cx);
    let discuss = StageKind::Discuss;
    let score = || need("beta-shop", "Beta Shop", discuss, StepAction::Rescore, "Re-score");
    let ask = || need("beta-shop", "Beta Shop", discuss, StepAction::AnswerQuestions, "Answer 2 questions");
    show_needs(&ws, vec![ready_to_lock(), ask()], cx);
    wait(cx, 2000);
    wait(cx, 4000);
    assert!(toasts(&ws, cx).is_empty());
    show_run(&ws, true, cx);
    show_needs(&ws, vec![], cx);
    show_run(&ws, false, cx);
    show_needs(&ws, vec![ready_to_lock()], cx);
    wait(cx, 2000);
    assert!(toasts(&ws, cx).is_empty(), "{:?}", toasts(&ws, cx));
    // The person started a new score, and it brought nothing: this is news.
    show_needs(&ws, vec![ready_to_lock(), score()], cx);
    wait(cx, 2000);
    wait(cx, 4000);
    show_run(&ws, true, cx);
    show_needs(&ws, vec![], cx);
    show_run(&ws, false, cx);
    show_needs(&ws, vec![ready_to_lock(), score()], cx);
    wait(cx, 2000);
    assert_eq!(toasts(&ws, cx).len(), 1, "{:?}", toasts(&ws, cx));
    wait(cx, 4000);
    show_needs(&ws, vec![ready_to_lock()], cx);
    // A run does not hide questions: these are new ones.
    show_run(&ws, true, cx);
    show_needs(&ws, vec![ask()], cx);
    wait(cx, 2000);
    assert_eq!(toasts(&ws, cx), ["Beta Shop · Discuss — 2 questions wait for you"]);
    wait(cx, 4000);
    // The gate closed: the stage is still not ready after the run.
    show_run(&ws, false, cx);
    show_needs(&ws, vec![], cx);
    show_needs(&ws, vec![ready_to_lock()], cx);
    wait(cx, 2000);
    assert_eq!(toasts(&ws, cx), ["Beta Shop · Discuss — ready to lock"]);
}

#[gpui_kit::test]
fn a_project_that_cannot_be_read_for_a_moment_gives_no_note(cx: &mut TestAppContext) {
    let (_te, ws, _fake, cx) = start(cx);
    show_needs(&ws, vec![questions(3)], cx);
    wait(cx, 2000);
    wait(cx, 4000);
    let home = ws.read_with(cx, |ws, _| ws.home.clone());
    let projects = |list: Vec<HomeProject>, cx: &mut VisualTestContext| {
        home.update(cx, |home, _| std::mem::replace(&mut home.data.as_mut().unwrap().projects, list))
    };
    let all = projects(vec![], cx);
    show_needs(&ws, vec![], cx);
    projects(all, cx);
    show_needs(&ws, vec![questions(3)], cx);
    wait(cx, 2000);
    assert!(toasts(&ws, cx).is_empty());
}

#[gpui_kit::test]
fn five_runs_of_one_stage_give_one_note(cx: &mut TestAppContext) {
    let (_te, ws, _fake, cx) = start(cx);
    let stage = StageKind::Discuss;
    let ids = ["a", "b", "c", "d", "e"];
    tell(&ws, ids.iter().map(|id| started("acme-crm", stage, id)).collect(), cx);
    for id in &ids[..4] {
        tell(&ws, vec![ended("acme-crm", stage, id, RunStatus::Done)], cx);
        wait(cx, 3000);
    }
    assert!(toasts(&ws, cx).is_empty(), "a run is still live");
    tell(&ws, vec![ended("acme-crm", stage, "e", RunStatus::Failed)], cx);
    assert!(toasts(&ws, cx).is_empty(), "the app collects for 2 seconds");
    wait(cx, 2000);
    assert_eq!(toasts(&ws, cx), ["Acme CRM · Discuss — 4 runs are done. 1 run failed."]);
}

/// The research starts right after the score: that is 1 burst.
#[gpui_kit::test]
fn research_after_a_score_is_the_same_burst(cx: &mut TestAppContext) {
    let (_te, ws, _fake, cx) = start(cx);
    let stage = StageKind::Discuss;
    run(&ws, "acme-crm", stage, RunStatus::Done, cx);
    tell(&ws, vec![started("acme-crm", stage, "a"), started("acme-crm", stage, "b")], cx);
    wait(cx, 5000);
    assert!(toasts(&ws, cx).is_empty());
    tell(&ws, vec![ended("acme-crm", stage, "a", RunStatus::Done)], cx);
    tell(&ws, vec![ended("acme-crm", stage, "b", RunStatus::Cancelled)], cx);
    wait(cx, 2000);
    assert_eq!(toasts(&ws, cx), ["Acme CRM · Discuss — 2 runs are done."]);
}

/// A lost session, or a reply that is not valid: only the last result counts.
#[gpui_kit::test]
fn a_run_that_the_app_starts_again_counts_once(cx: &mut TestAppContext) {
    let (_te, ws, _fake, cx) = start(cx);
    let stage = StageKind::Discuss;
    let again = |status| EngineUpdate::RunAgain { project: "acme-crm".into(), stage, status };
    for first in [RunStatus::Failed, RunStatus::Done] {
        run(&ws, "acme-crm", stage, first, cx);
        tell(&ws, vec![again(first)], cx);
        wait(cx, 2000);
        assert!(toasts(&ws, cx).is_empty(), "{:?}", toasts(&ws, cx));
        run(&ws, "acme-crm", stage, RunStatus::Done, cx);
        wait(cx, 2000);
        assert_eq!(toasts(&ws, cx), ["Acme CRM · Discuss — 1 run is done."]);
        wait(cx, 4000);
    }
    // Another run of the stage is live, and 1 is done.
    tell(&ws, ["a", "b", "c"].map(|id| started("acme-crm", stage, id)).to_vec(), cx);
    tell(&ws, vec![ended("acme-crm", stage, "a", RunStatus::Done)], cx);
    tell(&ws, vec![ended("acme-crm", stage, "b", RunStatus::Failed), again(RunStatus::Failed)], cx);
    tell(&ws, vec![started("acme-crm", stage, "d"), ended("acme-crm", stage, "d", RunStatus::Failed)], cx);
    tell(&ws, vec![ended("acme-crm", stage, "c", RunStatus::Done)], cx);
    wait(cx, 2000);
    assert_eq!(toasts(&ws, cx), ["Acme CRM · Discuss — 2 runs are done. 1 run failed."]);
    wait(cx, 4000);
    // The other results of a burst do not wait for the new run, and a new run that is over at once still counts.
    tell(&ws, ["a", "b"].map(|id| started("acme-crm", stage, id)).to_vec(), cx);
    tell(&ws, ["a", "b"].map(|id| ended("acme-crm", stage, id, RunStatus::Done)).to_vec(), cx);
    tell(&ws, vec![again(RunStatus::Done)], cx);
    wait(cx, 2000);
    assert_eq!(toasts(&ws, cx), ["Acme CRM · Discuss — 1 run is done."]);
    wait(cx, 4000);
    run(&ws, "acme-crm", stage, RunStatus::Failed, cx);
    run(&ws, "acme-crm", stage, RunStatus::Failed, cx);
    tell(&ws, vec![again(RunStatus::Failed)], cx);
    wait(cx, 2000);
    assert_eq!(toasts(&ws, cx), ["Acme CRM · Discuss — 1 run failed."]);
}

#[gpui_kit::test]
fn a_note_for_the_open_stage_is_not_shown(cx: &mut TestAppContext) {
    let (_te, ws, fake, cx) = start(cx);
    ws.update(cx, |ws, cx| ws.select("acme-crm".into(), StageKind::Discuss, cx));
    run(&ws, "acme-crm", StageKind::Discuss, RunStatus::Done, cx);
    run(&ws, "beta-shop", StageKind::Discuss, RunStatus::Done, cx);
    wait(cx, 2000);
    assert_eq!(toasts(&ws, cx), ["Beta Shop · Discuss — 1 run is done."]);
    // A sheet covers the stage.
    wait(cx, 4000);
    ws.update(cx, |ws, cx| ws.set_sheet_open(true, cx));
    run(&ws, "acme-crm", StageKind::Discuss, RunStatus::Done, cx);
    wait(cx, 2000);
    assert_eq!(toasts(&ws, cx), ["Acme CRM · Discuss — 1 run is done."]);
    assert!(fake.lines().is_empty());
}

#[gpui_kit::test]
fn a_gate_that_passes_gives_one_note(cx: &mut TestAppContext) {
    let (_te, ws, _fake, cx) = start(cx);
    let gate = |status| {
        let state = StageState { status, ..Default::default() };
        EngineUpdate::Stage { project: "beta-shop".into(), stage: StageKind::FeatureLock, state }
    };
    tell(&ws, vec![gate(StageStatus::Active), gate(StageStatus::GatePassed)], cx);
    wait(cx, 2000);
    assert_eq!(toasts(&ws, cx), ["Beta Shop · Feature Lock — gate passed, ready to lock"]);
    wait(cx, 4000);
    tell(&ws, vec![gate(StageStatus::GatePassed)], cx);
    wait(cx, 2000);
    assert!(toasts(&ws, cx).is_empty(), "it passed before");
}

#[gpui_kit::test]
fn mute_stops_toasts_but_not_alerts(cx: &mut TestAppContext) {
    let (_te, ws, fake, cx) = start(cx);
    cx.simulate_keystrokes("cmd-shift-m");
    cx.update(|_, cx| assert_eq!(prefs(cx).mute, Mute::UntilTurnedOn));
    run(&ws, "acme-crm", StageKind::Discuss, RunStatus::Failed, cx);
    let alert = Alert { id: AlertId::Push, text: "Push failed".into(), action: AlertAction::None, details: None };
    ws.update(cx, |ws, cx| {
        ws.alerts.raise(alert);
        ws.add_note(push_note(&PushProblem::NoRemote), cx);
        cx.notify();
    });
    cx.deactivate_window();
    wait(cx, 2000);
    assert!(toasts(&ws, cx).is_empty() && fake.lines().is_empty());
    let needs = ws.read_with(cx, |ws, cx| ws.home.read(cx).data.as_ref().unwrap().needs.len());
    assert_eq!((ws.read_with(cx, |ws, _| ws.alerts.len()), fake.badge.get()), (1, Some(needs + 1)));
    cx.simulate_keystrokes("cmd-shift-m");
    cx.update(|_, cx| assert_eq!(prefs(cx).mute, Mute::Off));
    run(&ws, "acme-crm", StageKind::Discuss, RunStatus::Failed, cx);
    wait(cx, 2000);
    assert_eq!(fake.lines().len(), 1, "the notes are back");
}

#[gpui_kit::test]
fn a_mute_takes_the_waiting_toasts_away_and_ends_at_its_time(cx: &mut TestAppContext) {
    let (_te, ws, _fake, cx) = start(cx);
    run(&ws, "acme-crm", StageKind::Discuss, RunStatus::Done, cx);
    wait(cx, 2000);
    assert_eq!(toasts(&ws, cx).len(), 1);
    ws.update(cx, |ws, cx| ws.set_mute(MuteChoice::Hour.mute(), cx));
    cx.run_until_parked();
    assert!(toasts(&ws, cx).is_empty());
    cx.update(|_, cx| {
        let mute = prefs(cx).mute;
        assert!(mute.is_muted(Utc::now() + chrono::Duration::minutes(59)));
        assert!(!mute.is_muted(Utc::now() + chrono::Duration::minutes(61)));
    });
    run(&ws, "acme-crm", StageKind::Discuss, RunStatus::Done, cx);
    wait(cx, 59 * 60_000);
    assert!(toasts(&ws, cx).is_empty());
    run(&ws, "acme-crm", StageKind::Discuss, RunStatus::Failed, cx);
    wait(cx, 2000);
    assert!(toasts(&ws, cx).is_empty(), "still muted");
    wait(cx, 60_000);
    cx.update(|_, cx| assert_eq!(super::muted_tip(cx), None));
    run(&ws, "acme-crm", StageKind::Discuss, RunStatus::Done, cx);
    wait(cx, 2000);
    assert_eq!(toasts(&ws, cx), ["Acme CRM · Discuss — 1 run is done."]);
    assert!(super::mute_text(MuteChoice::Tomorrow.mute()).unwrap().contains("08:00"));
    assert_eq!(super::mute_text(Mute::Until(Utc::now())), None);
}

#[gpui_kit::test]
fn a_muted_project_is_quiet(cx: &mut TestAppContext) {
    let (te, ws, _fake, cx) = start(cx);
    ws.update(cx, |ws, cx| ws.toggle_project_mute("acme-crm", cx));
    run(&ws, "acme-crm", StageKind::Discuss, RunStatus::Failed, cx);
    run(&ws, "beta-shop", StageKind::Discuss, RunStatus::Failed, cx);
    wait(cx, 2000);
    assert_eq!(toasts(&ws, cx), ["Beta Shop · Discuss — 1 run failed."]);
    let file = std::fs::read_to_string(te.dir.path().join("settings.toml")).unwrap();
    assert!(file.contains("muted_projects = [\"acme-crm\"]"), "{file}");
    ws.update(cx, |ws, cx| ws.toggle_project_mute("acme-crm", cx));
    cx.update(|_, cx| assert!(prefs(cx).muted_projects.is_empty()));
}

#[gpui_kit::test]
fn the_menu_of_a_project_row_mutes_it(cx: &mut TestAppContext) {
    let (_te, ws, _fake, cx) = start(cx);
    let button = cx.debug_bounds("project-menu-beta-shop").expect("the menu button");
    cx.simulate_click(button.center(), Default::default());
    cx.run_until_parked();
    assert_eq!(ws.read_with(cx, |ws, _| ws.page.clone()), Page::Home, "the row below does not open");
    cx.simulate_keystrokes("down enter");
    cx.run_until_parked();
    cx.update(|_, cx| assert!(prefs(cx).muted_projects.contains("beta-shop")));
    assert_eq!(ws.read_with(cx, |ws, _| ws.page.clone()), Page::Home);
}

#[gpui_kit::test]
fn muted_in_the_top_bar_names_the_time(cx: &mut TestAppContext) {
    let (_te, ws, _fake, cx) = start(cx);
    let t = cx.update(|_, cx| crate::theme::Tokens::get(cx));
    assert!(cx.update(|_, cx| super::render_muted(&ws, t, cx).is_none()));
    let at = Local::now() + chrono::Duration::minutes(5);
    ws.update(cx, |ws, cx| ws.set_mute(Mute::Until(at.to_utc()), cx));
    assert!(cx.update(|_, cx| super::render_muted(&ws, t, cx).is_some()));
    let tip = cx.update(|_, cx| super::muted_tip(cx)).unwrap();
    assert!(tip.starts_with("Muted until ") && tip.contains(&at.format("%H:%M").to_string()), "{tip}");
    ws.update(cx, |ws, cx| ws.set_mute(Mute::UntilTurnedOn, cx));
    let tip = cx.update(|_, cx| super::muted_tip(cx)).unwrap();
    assert_eq!(tip, "Muted until you turn it on. Click to turn the notifications on.");
}

#[gpui_kit::test]
fn the_toast_queue_holds_three(cx: &mut TestAppContext) {
    let (_te, ws, _fake, cx) = start(cx);
    for stage in &StageKind::ALL[..5] {
        run(&ws, "acme-crm", *stage, RunStatus::Done, cx);
    }
    wait(cx, 2000);
    assert_eq!(toasts(&ws, cx).len(), 4, "1 on the screen and 3 that wait");
    let second = toasts(&ws, cx)[1].clone();
    wait(cx, 3900);
    assert_eq!(toasts(&ws, cx).len(), 4);
    wait(cx, 100);
    assert_eq!((toasts(&ws, cx).len(), &toasts(&ws, cx)[0]), (3, &second));
    for left in [2, 1, 0] {
        wait(cx, 4000);
        assert_eq!(toasts(&ws, cx).len(), left);
    }
}

#[gpui_kit::test]
fn a_background_window_gets_the_system_note(cx: &mut TestAppContext) {
    let (_te, ws, fake, cx) = start(cx);
    ws.update(cx, |ws, cx| ws.select("acme-crm".into(), StageKind::Discuss, cx));
    cx.deactivate_window();
    run(&ws, "acme-crm", StageKind::Discuss, RunStatus::Done, cx);
    ws.update(cx, |ws, cx| ws.add_note(push_note(&PushProblem::NoRemote), cx));
    wait(cx, 2000);
    assert!(toasts(&ws, cx).is_empty());
    let want = ["Acme CRM · Discuss — 1 run is done.", "Push failed — The studio repo has no remote."];
    assert_eq!(fake.lines(), want);
    // A click opens the place.
    ws.update(cx, |ws, cx| ws.open_page(Page::Agents, cx));
    let open = |i: usize| fake.sent.borrow()[i].1.clone();
    let (stage, home) = (open(0), open(1));
    cx.update(|window, cx| stage(window, cx));
    ws.read_with(cx, |ws, _| assert_eq!(ws.title().as_deref(), Some("Acme CRM · Discuss")));
    cx.update(|window, cx| home(window, cx));
    ws.read_with(cx, |ws, _| assert_eq!(ws.page, Page::Home));
}

#[gpui_kit::test]
fn outside_a_bundle_nothing_goes_to_macos(cx: &mut TestAppContext) {
    let fake = Fake::new(false, Permission::Unknown, Permission::Unknown);
    let (_te, ws, fake, cx) = start_with(test_engine(), fake, cx);
    cx.deactivate_window();
    run(&ws, "acme-crm", StageKind::Discuss, RunStatus::Failed, cx);
    cx.update(|window, cx| ws.update(cx, |ws, cx| ws.send_test_note(window, cx)));
    wait(cx, 2000);
    assert!(fake.lines().is_empty() && toasts(&ws, cx).is_empty());
    // The real one says no in a test, also when the test program has a bundle.
    assert!(!super::Deliver::bundled(&super::MacOs));
}

/// In a bundle with no answer yet, a note must not open the dialog of macOS. A refused permission stops only macOS.
#[gpui_kit::test]
fn the_app_does_not_ask_by_itself(cx: &mut TestAppContext) {
    let fake = Fake::new(true, Permission::NotAsked, Permission::Refused);
    let (_te, ws, fake, cx) = start_with(test_engine(), fake, cx);
    cx.deactivate_window();
    run(&ws, "acme-crm", StageKind::Discuss, RunStatus::Failed, cx);
    wait(cx, 2000);
    assert!(fake.lines().is_empty());
    assert_eq!(fake.asked.get(), 0);
    ws.update(cx, |ws, cx| ws.read_permission(true, cx));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    run(&ws, "acme-crm", StageKind::Discuss, RunStatus::Failed, cx);
    wait(cx, 2000);
    assert_eq!(toasts(&ws, cx), ["Acme CRM · Discuss — 1 run failed."]);
    assert!(fake.lines().is_empty());
    // The person changes it in System Settings and comes back.
    fake.permission.set(Permission::Allowed);
    cx.deactivate_window();
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    assert_eq!(ws.read_with(cx, |ws, _| ws.notifier.permission), Permission::Allowed);
    assert_eq!(fake.asked.get(), 1);
}

#[gpui_kit::test]
fn a_note_has_no_message_text(cx: &mut TestAppContext) {
    let (_te, ws, fake, cx) = start(cx);
    cx.deactivate_window();
    // The run ends with text that holds a plan and an address.
    run(&ws, "acme-crm", StageKind::Discuss, RunStatus::Failed, cx);
    let secret = "Complete the feature list: secret plan";
    let (a, b, c) = (StageKind::Prototype, StageKind::FeatureLock, StageKind::Discuss);
    let needs = vec![
        need("beta-shop", "Beta Shop", a, StepAction::OpenStage(a), "Open the secret plan"),
        need("beta-shop", "Beta Shop", b, StepAction::FillFeatures, secret),
        need("beta-shop", "Beta Shop", c, StepAction::CheckWebAnswers, "Check 1 web answer · about +3"),
        need("acme-crm", "Acme CRM", b, StepAction::StartHeld, "Start 3 research runs (paused by today's budget)"),
    ];
    show_needs(&ws, needs, cx);
    let push = PushProblem::Other("fatal: https://token@host/secret plan".into());
    ws.update(cx, |ws, cx| ws.add_note(push_note(&push), cx));
    wait(cx, 2000);
    let mut lines = fake.lines();
    lines.sort();
    assert_eq!(
        lines,
        [
            "Acme CRM · Discuss — 1 run failed.",
            "Acme CRM · Feature Lock — 3 research runs wait for your click",
            "Beta Shop · Discuss — 1 web answer waits for your check",
            "Beta Shop · Feature Lock — the feature list is not complete",
            "Beta Shop · Prototype — the next step waits for you",
            "Push failed — Open AI-SDP to see why.",
        ]
    );
}

#[gpui_kit::test]
fn a_click_on_a_toast_opens_the_place(cx: &mut TestAppContext) {
    let (_te, ws, _fake, cx) = start(cx);
    run(&ws, "beta-shop", StageKind::Discuss, RunStatus::Done, cx);
    run(&ws, "acme-crm", StageKind::Discuss, RunStatus::Done, cx);
    wait(cx, 2000);
    let first = toasts(&ws, cx)[0].split(" — ").next().unwrap().to_string();
    ws.update(cx, |ws, cx| ws.click_toast(cx));
    ws.read_with(cx, |ws, _| assert_eq!(ws.title(), Some(first)));
    assert_eq!(toasts(&ws, cx).len(), 1, "the next one shows");
}

#[gpui_kit::test]
fn the_limit_gives_an_alert_and_a_note_and_ends(cx: &mut TestAppContext) {
    let (te, ws, fake, cx) = {
        let fake = Fake::new(true, Permission::Allowed, Permission::Allowed);
        start_with(crate::test_util::limit_engine(), fake, cx)
    };
    let msg = sdp_agents::PersonMessage { text: "@product-manager hi".into(), ..Default::default() };
    te.engine.send_message("acme-crm", StageKind::Discuss, msg).unwrap();
    for _ in 0..500 {
        if te.engine.limit().is_some_and(|l| l.status == LimitState::Rejected) && te.engine.live_run_ids().is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    cx.deactivate_window();
    let alerts = |cx: &mut VisualTestContext| {
        ws.read_with(cx, |ws, _| ws.alerts.iter().map(|a| (a.id, a.text.clone())).collect::<Vec<_>>())
    };
    tell(&ws, vec![EngineUpdate::ProjectsChanged], cx);
    tell(&ws, vec![EngineUpdate::ProjectsChanged], cx);
    wait(cx, 2000);
    let [(AlertId::Limit, text)] = &alerts(cx)[..] else { panic!("{:?}", alerts(cx)) };
    assert!(text.starts_with("The subscription limit is reached. Runs start again on "), "{text}");
    let lines = fake.lines();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].starts_with("The subscription limit is reached — Runs start again on "), "{lines:?}");
    ws.update(cx, |ws, cx| ws.watch_limit(Utc::now() + chrono::Duration::days(3), cx));
    wait(cx, 2000);
    assert!(alerts(cx).is_empty());
    assert_eq!(fake.lines()[1], "Runs can start again");
}

#[gpui_kit::test]
fn the_cost_of_today_warns_once_a_day(cx: &mut TestAppContext) {
    let (te, ws, fake, cx) = start(cx);
    cx.deactivate_window();
    let change = |cx: &mut VisualTestContext, edit: fn(&mut crate::settings::Settings)| {
        cx.update(|_, cx| SettingsStore::change(cx, edit)).unwrap();
    };
    let costly = |usd: f64| {
        let EngineUpdate::Thread { mut entry, .. } = ended("acme-crm", StageKind::Discuss, "r", RunStatus::Done) else {
            unreachable!()
        };
        if let ThreadEntry::RunEnded { usage, .. } = &mut entry {
            *usage = Some(RunUsage { tokens: 1, cost_usd: Some(usd), duration_ms: 1 });
        }
        sdp_core::Studio::open(&te.dir.path().join("studio"))
            .unwrap()
            .append_thread("acme-crm", StageKind::Discuss, &entry)
            .unwrap();
    };
    let end = |cx: &mut VisualTestContext| {
        run(&ws, "beta-shop", StageKind::Discuss, RunStatus::Cancelled, cx);
        wait(cx, 2000);
    };
    costly(3.0);
    end(cx);
    assert!(fake.lines().is_empty(), "the warning is off");
    change(cx, |s| s.prefs.day_warn_usd = Some(5.0));
    end(cx);
    assert!(fake.lines().is_empty(), "$3 of $5");
    costly(2.5);
    end(cx);
    let want = "Cost of today — It passed the amount that you set.";
    assert_eq!(fake.lines(), [want]);
    ws.read_with(cx, |ws, _| {
        let alerts: Vec<_> = ws.alerts.iter().map(|a| (a.id, a.text.as_str())).collect();
        assert_eq!(alerts, [(AlertId::Budget, "Today's cost passed $5.00. It is about $5.50 now.")]);
    });
    costly(9.0);
    change(cx, |s| s.prefs.day_warn_usd = Some(6.0));
    // A new engine has a new notifier. The file knows the day.
    ws.update(cx, |ws, _| ws.notifier.warned_on = None);
    end(cx);
    assert_eq!(fake.lines(), [want], "1 time for each day");
    change(cx, |s| s.prefs.day_warned_on = Local::now().date_naive().pred_opt());
    end(cx);
    assert_eq!(fake.lines(), [want, want], "the next day");
}

#[gpui_kit::test]
fn the_cost_alert_of_yesterday_goes_away_when_the_person_comes_back(cx: &mut TestAppContext) {
    let (_te, ws, fake, cx) = start(cx);
    let day = Local::now().date_naive();
    let come_back = |cx: &mut VisualTestContext| {
        cx.deactivate_window();
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
    };
    show_needs(&ws, vec![], cx);
    ws.update(cx, |ws, cx| {
        let text = "Today's cost passed $5.00.".into();
        ws.alerts.raise(Alert { id: AlertId::Budget, text, action: AlertAction::None, details: None });
        ws.notifier.warned_on = Some(day);
        cx.notify();
    });
    come_back(cx);
    assert_eq!((ws.read_with(cx, |ws, _| ws.alerts.len()), fake.badge.get()), (1, Some(1)));
    ws.update(cx, |ws, _| ws.notifier.warned_on = day.pred_opt());
    come_back(cx);
    assert_eq!((ws.read_with(cx, |ws, _| ws.alerts.len()), fake.badge.get()), (0, Some(0)));
}

/// A change of a folder in Settings makes a new engine and a new workspace in the same window.
#[gpui_kit::test]
fn an_old_note_opens_its_stage_after_a_restart_of_the_engine(cx: &mut TestAppContext) {
    let (te, ws, fake, cx) = start(cx);
    cx.deactivate_window();
    run(&ws, "beta-shop", StageKind::Discuss, RunStatus::Done, cx);
    wait(cx, 2000);
    let open = fake.sent.borrow()[0].1.clone();
    let engine = te.engine.clone();
    let new = cx.update(|window, cx| cx.new(|cx| Workspace::new(engine, window, cx)));
    cx.update(|window, cx| open(window, cx));
    new.read_with(cx, |ws, _| assert_eq!(ws.title().as_deref(), Some("Beta Shop · Discuss")));
}

#[gpui_kit::test]
fn a_note_of_a_project_that_is_gone_opens_home(cx: &mut TestAppContext) {
    let (te, ws, fake, cx) = start(cx);
    cx.deactivate_window();
    run(&ws, "beta-shop", StageKind::Discuss, RunStatus::Done, cx);
    wait(cx, 2000);
    std::fs::remove_dir_all(te.engine.studio_root().join("projects/beta-shop")).unwrap();
    ws.update(cx, |ws, cx| ws.open_page(Page::Agents, cx));
    let open = fake.sent.borrow()[0].1.clone();
    cx.update(|window, cx| open(window, cx));
    ws.read_with(cx, |ws, _| {
        assert_eq!(ws.page, Page::Home);
        assert_eq!(ws.notice.as_deref(), Some("This project is not in the studio any more."));
    });
}

/// A person with a studio from before never saw the first-run card.
#[gpui_kit::test]
fn a_hint_shows_until_the_person_uses_or_closes_it(cx: &mut TestAppContext) {
    let not_asked = || Fake::new(true, Permission::NotAsked, Permission::Allowed);
    let (te, ws, fake, cx) = start_with(test_engine(), not_asked(), cx);
    let path = te.dir.path().join("settings.toml");
    let shown = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        cx.debug_bounds("notes-hint").is_some()
    };
    let alerts = ws.read_with(cx, |ws, _| ws.alerts.len());
    assert!(shown(cx) && alerts == 0, "it is no alert");
    for (bundled, permission) in [(false, Permission::Unknown), (true, Permission::Refused)] {
        ws.update(cx, |ws, cx| {
            ws.notifier.deliver = Fake::new(bundled, permission, permission);
            ws.read_permission(false, cx);
        });
        assert!(!shown(cx), "{permission:?}");
    }
    for button in ["notes-hint-open", "notes-hint-close"] {
        cx.update(|_, cx| cx.set_global(SettingsStore::open(te.dir.path().join(format!("{button}.toml"))).0));
        ws.update(cx, |ws, cx| {
            ws.notifier.deliver = fake.clone();
            ws.open_page(Page::Home, cx);
            ws.read_permission(false, cx);
        });
        assert!(shown(cx));
        let at = cx.debug_bounds(button).unwrap().center();
        cx.simulate_click(at, Default::default());
        assert!(!shown(cx));
        let settings = Page::Settings(SettingsSection::Notifications);
        assert_eq!(ws.read_with(cx, |ws, _| ws.page == settings), button == "notes-hint-open");
        let file = std::fs::read_to_string(te.dir.path().join(format!("{button}.toml"))).unwrap();
        assert!(file.contains("notes_hint_done = true"), "{file}");
    }
    assert_eq!(fake.asked.get(), 0, "the hint does not ask macOS");
    assert!(!path.exists() || !std::fs::read_to_string(&path).unwrap().contains("notes_hint_done"));
}

#[gpui_kit::test]
fn the_badge_counts_needs_and_alerts(cx: &mut TestAppContext) {
    let (te, ws, fake, cx) = start(cx);
    show_needs(&ws, vec![questions(3)], cx);
    assert_eq!(fake.badge.get(), Some(1));
    let alert = push_alert(&PushProblem::NoRemote, te.engine.studio_root());
    ws.update(cx, |ws, cx| {
        ws.alerts.raise(alert);
        cx.notify();
    });
    assert_eq!(fake.badge.get(), Some(2));
    cx.update(|_, cx| SettingsStore::change(cx, |s| s.prefs.notifications.dock_badge = false)).unwrap();
    cx.run_until_parked();
    assert_eq!(fake.badge.get(), Some(0));
}
