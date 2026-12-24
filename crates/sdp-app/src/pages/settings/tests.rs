use gpui_kit::{Entity, TestAppContext, VisualTestContext};
use sdp_core::{
    CriterionScore, Estimate, FeatureEstimate, Level, PlanReview, ProjectConfig, Question, RUBRIC, StageKind,
    StageState, StageStatus, Track,
};

use super::{Field, Folder, SettingsPage, push_label};
use crate::shell::checks::{CommandRunner, RunOutput};
use crate::shell::deliver::{Permission, fake::Fake};
use crate::shell::pages::{Page, SettingsSection};
use crate::shell::store::SettingsStore;
use crate::test_util::TestEngine;
use crate::views::office::demo;
use crate::views::workspace::{Workspace, bind_keys};

type Shown<'a> = (TestEngine, Entity<Workspace>, Entity<SettingsPage>, &'a mut VisualTestContext);

/// A studio and a settings file in the temp folder of the test, with the Settings page open.
fn open(te: TestEngine, section: SettingsSection, cx: &mut TestAppContext) -> Shown<'_> {
    let file = te.dir.path().join("settings.toml");
    let studio = te.dir.path().join("studio");
    let agents = te.dir.path().join("agents");
    let text = format!("studio_repo = {studio:?}\nagents_dir = {agents:?}\n");
    std::fs::write(&file, text).unwrap();
    cx.update(|cx| {
        gpui_kit::init(cx);
        bind_keys(cx);
        cx.set_global(SettingsStore::open(file).0);
    });
    te.engine.create_project(ProjectConfig::new("Acme CRM", "Acme", Track::Fixed)).unwrap();
    let engine = te.engine.clone();
    let (ws, cx) = cx.add_window_view(|window, cx| Workspace::new(engine, window, cx));
    // A box says that the person left it only in an active window.
    cx.update(|window, _| window.activate_window());
    ws.update(cx, |ws, cx| {
        ws.watch_restart(cx);
        ws.open_page(Page::Settings(section), cx);
    });
    cx.run_until_parked();
    let page = ws.read_with(cx, |ws, _| ws.settings_page.clone().unwrap());
    (te, ws, page, cx)
}

fn start(section: SettingsSection, cx: &mut TestAppContext) -> Shown<'_> {
    open(crate::test_util::test_engine(), section, cx)
}

fn put(page: &Entity<SettingsPage>, field: Field, text: &str, cx: &mut VisualTestContext) {
    let input = page.read_with(cx, |p, _| p.input(field).clone());
    cx.update(|window, cx| {
        input.update(cx, |s, cx| {
            s.set_value(text.to_string(), window, cx);
            s.focus(window, cx);
        })
    });
    cx.run_until_parked();
}

fn enter(page: &Entity<SettingsPage>, field: Field, text: &str, cx: &mut VisualTestContext) {
    put(page, field, text, cx);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
}

fn text(page: &Entity<SettingsPage>, field: Field, cx: &mut VisualTestContext) -> String {
    page.read_with(cx, |p, cx| p.input(field).read(cx).value().to_string())
}

fn error(page: &Entity<SettingsPage>, label: &str, cx: &mut VisualTestContext) -> Option<String> {
    page.read_with(cx, |p, _| p.error(label).map(str::to_string))
}

fn saved(te: &TestEngine) -> String {
    std::fs::read_to_string(te.dir.path().join("settings.toml")).unwrap()
}

fn click(selector: &'static str, cx: &mut VisualTestContext) {
    let bounds = cx.debug_bounds(selector).unwrap_or_else(|| panic!("no {selector}"));
    cx.simulate_click(bounds.center(), Default::default());
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_switch_saves_at_once(cx: &mut TestAppContext) {
    let (te, ws, page, cx) = start(SettingsSection::Limits, cx);
    let none = "Today about $0.00 · 0 runs. Last 7 days about $0.00.";
    page.read_with(cx, |p, _| assert_eq!(p.cost.as_deref(), Some(none)));
    click("switch-lower-level", cx);
    assert!(saved(&te).contains("lower_level_near_limit = false"), "{}", saved(&te));
    assert!(!ws.read_with(cx, |ws, _| ws.engine.limits().lower_level_near_limit));
}

#[gpui_kit::test]
fn a_wrong_number_is_not_saved(cx: &mut TestAppContext) {
    let (te, _ws, page, cx) = start(SettingsSection::Limits, cx);
    let label = Field::Parallel.label();
    for wrong in ["0", "9", "two"] {
        enter(&page, Field::Parallel, wrong, cx);
        assert_eq!(error(&page, label, cx).as_deref(), Some("Use a number from 1 to 8."), "{wrong}");
        assert_eq!(text(&page, Field::Parallel, cx), wrong, "the text stays");
        assert!(!saved(&te).contains("max_parallel"), "{wrong}");
    }
    enter(&page, Field::Parallel, "8", cx);
    assert_eq!(error(&page, label, cx), None);
    assert!(saved(&te).contains("max_parallel = 8"));
    for (field, wrong) in
        [(Field::Minutes, "121"), (Field::RunUsd, "0.05"), (Field::DayPause, "-1"), (Field::Questions, "6")]
    {
        enter(&page, field, wrong, cx);
        assert!(error(&page, field.label(), cx).is_some(), "{field:?}");
    }
    let rule = "Use an amount of $0.01 or more, or Off.";
    enter(&page, Field::DayPause, "0.001", cx);
    assert_eq!(error(&page, Field::DayPause.label(), cx).as_deref(), Some(rule));
    enter(&page, Field::DayWarn, "0.001", cx);
    assert_eq!(error(&page, Field::DayWarn.label(), cx).as_deref(), Some(rule));
    assert!(!saved(&te).contains("run_") && !saved(&te).contains("day_") && !saved(&te).contains("question"));
}

#[gpui_kit::test]
fn the_warning_about_the_cost_has_a_row(cx: &mut TestAppContext) {
    let (te, _ws, page, cx) = start(SettingsSection::Limits, cx);
    assert!(cx.debug_bounds("row-Warn me when today's cost passes").is_some());
    assert_eq!(text(&page, Field::DayWarn, cx), "Off");
    enter(&page, Field::DayWarn, "5", cx);
    assert_eq!(text(&page, Field::DayWarn, cx), "$5.00");
    assert!(saved(&te).contains("day_warn_usd = 5.0"), "{}", saved(&te));
}

/// The Notifications section on a macOS of the test.
fn with_macos(fake: &std::rc::Rc<Fake>, cx: &mut TestAppContext, check: impl FnOnce(Shown)) {
    let (te, ws, page, cx) = start(SettingsSection::Notifications, cx);
    ws.update(cx, |ws, cx| {
        ws.notifier.deliver = fake.clone();
        ws.read_permission(false, cx);
    });
    cx.run_until_parked();
    check((te, ws, page, cx));
}

#[gpui_kit::test]
fn each_kind_has_its_switches(cx: &mut TestAppContext) {
    let fake = Fake::new(true, Permission::NotAsked, Permission::Allowed);
    with_macos(&fake, cx, |(te, _ws, _page, cx)| {
        assert!(cx.debug_bounds("note-Badge-In app").is_some() && cx.debug_bounds("note-Badge-macOS").is_none());
        assert!(cx.debug_bounds("note-Limit-In app").is_none() && cx.debug_bounds("note-Limit-macOS").is_some());
        click("note-RunsDone-In app", cx);
        assert!(saved(&te).contains("in_app_off = [\"runs_done\"]"), "{}", saved(&te));
        click("note-RunsDone-In app", cx);
        assert_eq!(fake.asked.get(), 0, "only a macOS switch that goes on asks");
        // Without the permission the switch is off, so the click turns it on.
        click("note-RunsDone-macOS", cx);
        assert_eq!(fake.asked.get(), 1);
        assert!(!saved(&te).contains("runs_done"), "{}", saved(&te));
        click("note-RunsDone-macOS", cx);
        assert!(saved(&te).contains("system_off = [\"runs_done\"]"), "{}", saved(&te));
        click("note-RunsDone-macOS", cx);
        assert!(!saved(&te).contains("runs_done"), "{}", saved(&te));
        click("switch-dock-badge", cx);
        assert!(saved(&te).contains("dock_badge = false"), "{}", saved(&te));
        pick("menu-Mute notifications", "down down down down enter", cx);
        assert!(saved(&te).contains("until_turned_on"), "{}", saved(&te));
        pick("menu-Mute notifications", "down down enter", cx);
        cx.update(|_, cx| {
            let mute = SettingsStore::settings(cx).prefs.notifications.mute;
            assert!(matches!(mute, sdp_core::Mute::Until(_)), "{mute:?}");
        });
    });
}

#[gpui_kit::test]
fn the_section_asks_macos_and_sends_a_test(cx: &mut TestAppContext) {
    let fake = Fake::new(true, Permission::NotAsked, Permission::Allowed);
    with_macos(&fake, cx, |(_te, _ws, page, cx)| {
        assert_eq!(fake.asked.get(), 0);
        assert!(cx.debug_bounds("test-note").is_none());
        let text = page.read_with(cx, |p, cx| p.macos_text("help", cx));
        assert!(text.starts_with("Off. macOS shows nothing until you allow it."), "{text}");
        click("allow-notes", cx);
        assert_eq!(fake.asked.get(), 1);
        click("test-note", cx);
        assert_eq!(fake.lines(), ["AI-SDP — This is a test notification."]);
    });
}

#[gpui_kit::test]
fn a_refused_permission_says_where_to_change_it(cx: &mut TestAppContext) {
    let fake = Fake::new(true, Permission::Refused, Permission::Refused);
    with_macos(&fake, cx, |(_te, ws, page, cx)| {
        let text = |cx: &mut VisualTestContext| page.read_with(cx, |p, cx| p.macos_text("help", cx));
        assert!(text(cx).contains("System Settings › Notifications › AI-SDP"), "{}", text(cx));
        assert!(cx.debug_bounds("allow-notes").is_none() && cx.debug_bounds("test-note").is_none());
        assert!(cx.debug_bounds("system-settings").is_some());
        ws.update(cx, |ws, cx| {
            ws.notifier.deliver = Fake::new(false, Permission::Unknown, Permission::Unknown);
            cx.notify();
        });
        cx.run_until_parked();
        assert_eq!(text(cx), "macOS notifications need the installed app, AI-SDP.app in Applications.");
        assert!(cx.debug_bounds("system-settings").is_none());
    });
}

#[gpui_kit::test]
fn a_new_limit_reaches_the_engine(cx: &mut TestAppContext) {
    let (_te, ws, page, cx) = start(SettingsSection::Limits, cx);
    enter(&page, Field::Parallel, "2", cx);
    enter(&page, Field::RunUsd, "$2.5", cx);
    // The box saves when the person leaves it.
    put(&page, Field::Minutes, "45", cx);
    put(&page, Field::Questions, "5", cx);
    let limits = ws.read_with(cx, |ws, _| ws.engine.limits());
    assert_eq!((limits.max_parallel, limits.run_usd, limits.run_minutes), (2, Some(2.5), 45));
    assert_eq!(text(&page, Field::RunUsd, cx), "$2.50");
    enter(&page, Field::RunUsd, "Off", cx);
    assert_eq!(ws.read_with(cx, |ws, _| ws.engine.limits().run_usd), None);
}

#[gpui_kit::test]
fn a_value_that_changed_by_hand_shows_after_a_reload(cx: &mut TestAppContext) {
    let (te, _ws, page, cx) = start(SettingsSection::Limits, cx);
    std::fs::write(te.dir.path().join("settings.toml"), format!("{}max_parallel = 3\n", saved(&te))).unwrap();
    click("switch-lower-level", cx);
    assert_eq!(text(&page, Field::Parallel, cx), "3");
}

#[gpui_kit::test]
fn the_studio_folder_cannot_change_during_a_run(cx: &mut TestAppContext) {
    let (te, ws, page, cx) = open(crate::test_util::slow_engine(), SettingsSection::Studio, cx);
    let restarts = watch_restarts(&ws, cx);
    let msg = sdp_agents::PersonMessage { text: "@product-manager hi".into(), ..Default::default() };
    te.engine.send_message("acme-crm", StageKind::Discuss, msg).unwrap();
    let other = te.dir.path().join("other");
    std::fs::create_dir(&other).unwrap();
    let before = saved(&te);
    let why = "Wait for the 1 live run to end, or stop it first.";
    for (folder, label) in [(Folder::Studio, "Studio folder"), (Folder::Agents, "Agents folder")] {
        page.update(cx, |p, cx| p.use_folder(folder, Some(other.clone()), cx));
        assert_eq!(error(&page, label, cx).as_deref(), Some(why));
    }
    ws.update(cx, |ws, cx| ws.open_page(Page::Settings(SettingsSection::Models), cx));
    cx.run_until_parked();
    enter(&page, Field::Claude, "/opt/claude", cx);
    assert_eq!(error(&page, Field::Claude.label(), cx).as_deref(), Some(why));
    assert_eq!((saved(&te), restarts.get()), (before, 0));
    te.engine.cancel_all();
    cx.run_until_parked();
    page.update(cx, |p, cx| p.use_folder(Folder::Studio, Some(other.clone()), cx));
    cx.run_until_parked();
    assert!(saved(&te).contains("other"));
    assert_eq!(restarts.get(), 1);
}

/// The app stays on the folder that works.
#[gpui_kit::test]
fn a_refused_folder_is_not_saved(cx: &mut TestAppContext) {
    let (te, ws, page, cx) = start(SettingsSection::Studio, cx);
    let restarts = watch_restarts(&ws, cx);
    let (before, other) = (saved(&te), te.dir.path().join("other"));
    std::fs::create_dir(&other).unwrap();
    let closed = crate::test_util::Closed::new(&other);
    for (folder, label) in [(Folder::Agents, "Agents folder"), (Folder::Studio, "Studio folder")] {
        page.update(cx, |p, cx| p.use_folder(folder, Some(other.clone()), cx));
        cx.run_until_parked();
        let why = error(&page, label, cx).expect("a reason");
        assert!(why.starts_with("AI-SDP has no right to use this folder: "), "{why}");
    }
    assert_eq!((saved(&te), restarts.get()), (before, 0));
    assert!(cx.debug_bounds("open-privacy").is_none());
    page.update(cx, |p, cx| {
        p.errors.insert("Studio folder", crate::shell::checks::refused_text(&other, None, true));
        cx.notify();
    });
    cx.run_until_parked();
    click("open-privacy", cx);
    assert!(cx.opened_url().unwrap().ends_with("?Privacy_FilesAndFolders"));
    drop(closed);
    page.update(cx, |p, cx| p.use_folder(Folder::Studio, Some(other.clone()), cx));
    cx.run_until_parked();
    assert_eq!((error(&page, "Studio folder", cx), restarts.get()), (None, 1));
}

/// Git gives no answer: that is not "None".
#[gpui_kit::test]
fn a_studio_that_git_cannot_read_has_no_false_values(cx: &mut TestAppContext) {
    let (te, _ws, page, cx) = start(SettingsSection::Studio, cx);
    page.read_with(cx, |p, _| assert!(!p.studio.as_ref().unwrap().unread));
    let _closed = crate::test_util::Closed::new(&te.dir.path().join("studio"));
    page.update(cx, |p, cx| p.load(cx));
    cx.run_until_parked();
    page.read_with(cx, |p, _| assert!(p.studio.as_ref().unwrap().unread));
}

/// The second choice comes while the app still reads the first folder. The restart waits for both.
#[gpui_kit::test]
fn a_second_folder_does_not_cancel_the_first(cx: &mut TestAppContext) {
    let (te, ws, page, cx) = start(SettingsSection::Studio, cx);
    let restarts = watch_restarts(&ws, cx);
    let (studio, agents) = (te.dir.path().join("studio-2"), te.dir.path().join("agents-2"));
    for dir in [&studio, &agents] {
        std::fs::create_dir(dir).unwrap();
    }
    std::fs::write(agents.join("a.md"), "---\nname: a\ndescription: Test.\n---\nYou are a.\n").unwrap();
    page.update(cx, |p, cx| {
        p.use_folder(Folder::Studio, Some(studio.clone()), cx);
        p.use_folder(Folder::Agents, Some(agents.clone()), cx);
    });
    cx.run_until_parked();
    assert!(saved(&te).contains("studio-2") && saved(&te).contains("agents-2"), "{}", saved(&te));
    assert_eq!(restarts.get(), 1);
}

/// A run that waits for the usage limit is not live, but it starts by itself at the reset.
#[gpui_kit::test]
fn a_waiting_run_stops_a_restart(cx: &mut TestAppContext) {
    let (te, ws, _page, cx) = open(crate::test_util::limit_engine(), SettingsSection::Models, cx);
    let restarts = watch_restarts(&ws, cx);
    let send = || {
        let msg = sdp_agents::PersonMessage { text: "@product-manager hi".into(), ..Default::default() };
        te.engine.send_message("acme-crm", StageKind::Discuss, msg).unwrap();
    };
    send();
    for _ in 0..500 {
        if te.engine.limit().is_some() && te.engine.live_run_ids().is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    send();
    assert_eq!((te.engine.live_run_ids().len(), te.engine.waiting_runs()), (0, 1));
    let why = ws.read_with(cx, |ws, cx| ws.restart_block(cx));
    assert_eq!(why.as_deref(), Some("Wait for the 1 waiting run, or cancel it in its stage first."));
    let change = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| crate::shell::store::SettingsStore::change(cx, |s| s.agents_dir = None)).unwrap();
        cx.run_until_parked();
    };
    change(cx);
    assert_eq!(restarts.get(), 0);
    te.engine.cancel_held("acme-crm", StageKind::Discuss).unwrap();
    ws.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert_eq!(restarts.get(), 1);
}

fn watch_restarts(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> std::rc::Rc<std::cell::Cell<usize>> {
    let count = std::rc::Rc::new(std::cell::Cell::new(0));
    let seen = count.clone();
    cx.update(|_, cx| cx.subscribe(ws, move |_, _: &super::WorkspaceEvent, _| seen.set(seen.get() + 1)).detach());
    count
}

#[gpui_kit::test]
fn a_draft_stops_a_restart(cx: &mut TestAppContext) {
    let (te, ws, page, cx) = start(SettingsSection::Models, cx);
    let restarts = watch_restarts(&ws, cx);
    ws.update(cx, |ws, cx| ws.select("acme-crm".into(), StageKind::Discuss, cx));
    cx.run_until_parked();
    let composer = ws.read_with(cx, |ws, _| ws.composer.clone());
    cx.update(|window, cx| composer.update(cx, |c, cx| c.set_text("my draft", window, cx)));
    ws.update(cx, |ws, cx| ws.open_page(Page::Settings(SettingsSection::Models), cx));
    cx.run_until_parked();
    page.update(cx, |p, cx| p.use_folder(Folder::Agents, None, cx));
    let why = error(&page, "Agents folder", cx).unwrap();
    assert_eq!(why, "Send or clear the draft in Acme CRM · Discuss first. A restart would lose it.");
    assert!(saved(&te).contains("agents_dir"));
    assert_eq!(restarts.get(), 0);
}

#[gpui_kit::test]
fn a_draft_on_a_locked_stage_can_be_discarded(cx: &mut TestAppContext) {
    let (te, ws, page, cx) = start(SettingsSection::Models, cx);
    let restarts = watch_restarts(&ws, cx);
    ws.update(cx, |ws, cx| ws.select("acme-crm".into(), StageKind::Discuss, cx));
    cx.run_until_parked();
    let composer = ws.read_with(cx, |ws, _| ws.composer.clone());
    cx.update(|window, cx| composer.update(cx, |c, cx| c.set_text("my draft", window, cx)));
    let locked = StageState { status: StageStatus::Locked, ..Default::default() };
    sdp_core::Studio::open(&te.dir.path().join("studio"))
        .unwrap()
        .write_stage("acme-crm", StageKind::Discuss, &locked)
        .unwrap();
    ws.update(cx, |ws, cx| ws.select("acme-crm".into(), StageKind::Discuss, cx));
    cx.run_until_parked();
    assert!(composer.read_with(cx, |c, cx| c.unsent(cx).is_some()));
    let button = cx.debug_bounds("discard-draft").expect("the locked box shows the draft with a way out");
    cx.simulate_click(button.center(), gpui_kit::Modifiers::none());
    cx.run_until_parked();
    assert!(composer.read_with(cx, |c, cx| c.unsent(cx).is_none()));
    assert!(cx.debug_bounds("discard-draft").is_none());
    ws.update(cx, |ws, cx| ws.open_page(Page::Settings(SettingsSection::Models), cx));
    cx.run_until_parked();
    page.update(cx, |p, cx| p.use_folder(Folder::Agents, None, cx));
    cx.run_until_parked();
    assert_eq!(restarts.get(), 1);
}

#[gpui_kit::test]
fn the_remote_row_shows_the_host_only(cx: &mut TestAppContext) {
    let te = crate::test_util::test_engine();
    let studio = te.dir.path().join("studio");
    git(&studio, &["remote", "add", "origin", "https://token123@github.com/team/studio.git"]);
    let (_te, _ws, page, cx) = open(te, SettingsSection::Studio, cx);
    page.read_with(cx, |p, _| {
        let info = p.studio.as_ref().unwrap();
        assert_eq!(info.remote.as_deref(), Some("github.com"));
        assert_eq!(info.name.as_deref(), Some("Test Person"));
        assert!(info.branch.is_some());
        assert!(!format!("{info:?}").contains("token123"));
    });
    assert_eq!(text(&page, Field::Remote, cx), "");
    let bare = tempfile::tempdir().unwrap();
    git(bare.path(), &["init", "--bare", "-q"]);
    enter(&page, Field::Remote, &bare.path().display().to_string(), cx);
    assert_eq!(text(&page, Field::Remote, cx), "", "empty after a save");
    page.read_with(cx, |p, _| {
        assert_eq!(p.studio.as_ref().unwrap().remote.as_deref(), Some("A folder on this Mac"));
    });
    cx.update(|window, cx| page.update(cx, |p, cx| p.test_remote(window, cx)));
    cx.run_until_parked();
    page.read_with(cx, |p, _| assert_eq!(p.remote_status.as_deref(), Some("Connected")));
    // Remove asks first.
    let host = |cx: &mut VisualTestContext| page.read_with(cx, |p, _| p.studio.as_ref().unwrap().remote.clone());
    click("remove-remote", cx);
    assert!(host(cx).is_some(), "1 click removes nothing");
    click("keep-remote", cx);
    assert!(cx.debug_bounds("remove-remote-yes").is_none() && host(cx).is_some());
    click("remove-remote", cx);
    click("remove-remote-yes", cx);
    assert_eq!(host(cx), None);
    assert!(cx.debug_bounds("remove-remote-yes").is_none());
}

fn git(root: &std::path::Path, args: &[&str]) {
    assert!(std::process::Command::new("git").arg("-C").arg(root).args(args).status().unwrap().success());
}

#[gpui_kit::test]
fn a_refused_url_shows_why(cx: &mut TestAppContext) {
    let (te, _ws, page, cx) = start(SettingsSection::Studio, cx);
    enter(&page, Field::Remote, "ext::sh -c x", cx);
    assert_eq!(error(&page, Field::Remote.label(), cx).as_deref(), Some("The URL cannot contain `::`."));
    assert_eq!(text(&page, Field::Remote, cx), "ext::sh -c x");
    assert_eq!(sdp_agents::remote_url(&te.dir.path().join("studio")).unwrap(), None);
}

#[gpui_kit::test]
fn the_search_finds_a_row_in_another_section(cx: &mut TestAppContext) {
    let (_te, _ws, page, cx) = start(SettingsSection::General, cx);
    assert!(cx.debug_bounds("row-Dollar limit for one run").is_none());
    let search = page.read_with(cx, |p, _| p.search.clone());
    cx.update(|window, cx| search.update(cx, |s, cx| s.set_value("DOLLAR", window, cx)));
    page.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert!(cx.debug_bounds("row-Dollar limit for one run").is_some());
    assert!(cx.debug_bounds("row-Score needed to pass, for new projects").is_none());
}

#[gpui_kit::test]
fn each_section_shows_its_rows_and_the_arrows_move_between_them(cx: &mut TestAppContext) {
    let (_te, ws, page, cx) = start(SettingsSection::General, cx);
    for (section, row) in [
        (SettingsSection::General, "row-Score needed to pass, for new projects"),
        (SettingsSection::Look, "row-Theme"),
        (SettingsSection::Studio, "row-Remote"),
        (SettingsSection::Models, "row-Score and Feature list"),
        (SettingsSection::Limits, "row-Runs at the same time"),
        (SettingsSection::Notifications, "row-Work waits on you"),
        (SettingsSection::Shortcuts, "row-Keyboard shortcuts"),
        (SettingsSection::About, "about"),
    ] {
        ws.update(cx, |ws, cx| ws.open_page(Page::Settings(section), cx));
        cx.run_until_parked();
        assert!(cx.debug_bounds(row).is_some(), "{section:?}");
    }
    // A search on About shows the rows that it finds, in place of About.
    ws.update(cx, |ws, cx| ws.open_page(Page::Settings(SettingsSection::About), cx));
    let search = page.read_with(cx, |p, _| p.search.clone());
    cx.update(|window, cx| search.update(cx, |s, cx| s.set_value("theme", window, cx)));
    page.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert!(cx.debug_bounds("row-Theme").is_some() && cx.debug_bounds("about").is_none());
    cx.update(|window, cx| page.update(cx, |p, cx| p.go_to(SettingsSection::General, window, cx)));
    cx.run_until_parked();
    for (key, section) in
        [("down", SettingsSection::Look), ("down", SettingsSection::Studio), ("up", SettingsSection::Look)]
    {
        cx.simulate_keystrokes(key);
        cx.run_until_parked();
        ws.read_with(cx, |ws, _| assert_eq!(ws.page, Page::Settings(section), "{key}"));
    }
}

#[gpui_kit::test]
fn a_new_project_starts_with_the_score_of_the_setting(cx: &mut TestAppContext) {
    let (_te, ws, page, cx) = start(SettingsSection::General, cx);
    enter(&page, Field::ScoreBar, "65", cx);
    cx.simulate_keystrokes("cmd-n");
    let form = ws.read_with(cx, |ws, _| ws.new_project.clone().unwrap());
    form.read_with(cx, |f, cx| assert_eq!(f.score_text(cx), "65"));
}

#[gpui_kit::test]
fn the_push_button_counts_the_commits(cx: &mut TestAppContext) {
    let (_te, ws, _page, cx) = start(SettingsSection::Studio, cx);
    assert!(ws.read_with(cx, |ws, _| ws.unpushed) > 0, "the new project is not pushed");
    assert_eq!(push_label(0), "Push to team");
    assert_eq!(push_label(4), "Push to team (4)");
}

/// Another app gets the focus: nothing is saved, and the text stays.
#[gpui_kit::test]
fn a_window_that_becomes_inactive_saves_nothing(cx: &mut TestAppContext) {
    let (te, _ws, page, cx) = start(SettingsSection::Limits, cx);
    put(&page, Field::Parallel, "2", cx);
    cx.deactivate_window();
    cx.run_until_parked();
    assert!(!saved(&te).contains("max_parallel"), "{}", saved(&te));
    assert_eq!(text(&page, Field::Parallel, cx), "2");
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    // Now the focus goes to another box.
    put(&page, Field::Questions, "5", cx);
    assert!(saved(&te).contains("max_parallel = 2"), "{}", saved(&te));
}

/// The person comes back with a click on another control, before the window draws again.
#[gpui_kit::test]
fn a_click_that_also_activates_the_window_saves_the_box(cx: &mut TestAppContext) {
    use gpui_kit::{MouseButton, MouseDownEvent, MouseUpEvent, PlatformInput};
    let (te, _ws, page, cx) = start(SettingsSection::Limits, cx);
    put(&page, Field::Parallel, "2", cx);
    cx.deactivate_window();
    cx.run_until_parked();
    assert!(!saved(&te).contains("max_parallel"), "{}", saved(&te));
    let position = cx.debug_bounds("switch-lower-level").unwrap().center();
    cx.update(|window, cx| {
        window.activate_window();
        let button = MouseButton::Left;
        let down = MouseDownEvent { button, position, click_count: 1, first_mouse: false, ..Default::default() };
        window.dispatch_event(PlatformInput::MouseDown(down), cx);
        let up = MouseUpEvent { button, position, click_count: 1, ..Default::default() };
        window.dispatch_event(PlatformInput::MouseUp(up), cx);
    });
    cx.run_until_parked();
    assert!(saved(&te).contains("lower_level_near_limit = false"), "the click works: {}", saved(&te));
    assert!(saved(&te).contains("max_parallel = 2"), "{}", saved(&te));
}

/// A half typed path must not restart the engine.
#[gpui_kit::test]
fn the_claude_program_saves_on_enter_only(cx: &mut TestAppContext) {
    let (te, _ws, page, cx) = start(SettingsSection::Models, cx);
    put(&page, Field::Claude, "/opt/cl", cx);
    put(&page, Field::Fast, "haiku", cx);
    assert!(!saved(&te).contains("claude_program"), "{}", saved(&te));
    assert_eq!(text(&page, Field::Claude, cx), "/opt/cl");
    enter(&page, Field::Claude, "/opt/claude", cx);
    assert!(saved(&te).contains("claude_program = \"/opt/claude\""));
}

#[gpui_kit::test]
fn an_agents_folder_is_checked_before_it_is_saved(cx: &mut TestAppContext) {
    let (te, ws, page, cx) = start(SettingsSection::Models, cx);
    let restarts = watch_restarts(&ws, cx);
    let folder = |name: &str, file: &str, bytes: &[u8]| {
        let dir = te.dir.path().join(name);
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join(file), bytes).unwrap();
        dir
    };
    let empty = folder("empty", "notes.txt", b"no agent");
    let broken = folder("broken", "bad.md", b"---\nname: \xff\n---\nx\n");
    let good = folder("good", "a.md", b"---\nname: a\n---\nYou are a.\n");
    let before = saved(&te);
    let choose = |dir: &std::path::Path, cx: &mut VisualTestContext| {
        page.update(cx, |p, cx| p.use_folder(Folder::Agents, Some(dir.to_path_buf()), cx));
    };
    choose(&empty, cx);
    cx.run_until_parked();
    assert_eq!(error(&page, "Agents folder", cx).as_deref(), Some("This folder has no agent files."));
    choose(&broken, cx);
    cx.run_until_parked();
    let why = error(&page, "Agents folder", cx).unwrap();
    assert!(why.contains("bad.md: it is not UTF-8 text"), "{why}");
    assert_eq!((saved(&te), restarts.get()), (before, 0));
    // The answer about the older choice comes late, or first: the newest choice wins.
    choose(&good, cx);
    choose(&empty, cx);
    cx.run_until_parked();
    assert_eq!(error(&page, "Agents folder", cx).as_deref(), Some("This folder has no agent files."));
    assert_eq!(restarts.get(), 0);
    choose(&good, cx);
    cx.run_until_parked();
    assert_eq!(error(&page, "Agents folder", cx), None);
    assert!(saved(&te).contains("good"));
    assert_eq!(restarts.get(), 1);
}

fn blocked(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<String> {
    cx.run_until_parked();
    ws.read_with(cx, |ws, cx| ws.restart_block(cx))
}

#[gpui_kit::test]
fn typed_answers_stop_a_restart(cx: &mut TestAppContext) {
    let (te, ws, _page, cx) = start(SettingsSection::Models, cx);
    let question = Question {
        id: "r1-q1".into(),
        text: "Which one?".into(),
        criterion: "goal".into(),
        gain: 3,
        options: vec!["Yes".into(), "No".into()],
        web: false,
    };
    let score = |(id, _, _): &(&str, _, _)| CriterionScore { id: id.to_string(), score: 60, reason: "thin".into() };
    let feature = sdp_core::FeatureBrief { name: "Login".into(), summary: "Email login".into() };
    let criteria = RUBRIC.iter().map(score).collect();
    let review = PlanReview { summary: "A CRM.".into(), criteria, questions: vec![question], features: vec![feature] };
    let artifacts = te.engine.stage_dir("acme-crm", StageKind::Discuss).join("artifacts");
    std::fs::create_dir_all(&artifacts).unwrap();
    std::fs::write(artifacts.join("plan-review.json"), serde_json::to_vec(&review).unwrap()).unwrap();
    let go = |stage, cx: &mut VisualTestContext| {
        ws.update(cx, |ws, cx| ws.select("acme-crm".into(), stage, cx));
        cx.run_until_parked();
    };
    go(StageKind::Discuss, cx);
    assert_eq!(blocked(&ws, cx), None);
    let cards = ws.read_with(cx, |ws, cx| ws.thread.read(cx).cards());
    cards.read_with(cx, |c, _| assert_eq!(c.open_ids(), ["r1-q1"]));
    let why = Some("Send or clear your answers in Acme CRM · Discuss first. A restart would lose them.".to_string());
    cards.update(cx, |c, cx| c.choose("r1-q1", 0, cx));
    assert_eq!(blocked(&ws, cx), why);
    go(StageKind::FeatureLock, cx);
    assert_eq!(blocked(&ws, cx), why, "the cards of a stage that is not on the screen");
    go(StageKind::Discuss, cx);
    assert_eq!(blocked(&ws, cx), why, "back");
    cards.update(cx, |c, cx| c.choose("r1-q1", 0, cx));
    assert_eq!(blocked(&ws, cx), None, "the pick is gone");
    let answer = |text: &str, cx: &mut VisualTestContext| {
        cx.update(|window, cx| cards.update(cx, |c, cx| c.type_for_test("r1-q1", text, window, cx)));
    };
    answer("Both", cx);
    assert_eq!(blocked(&ws, cx), why);
    answer("", cx);
    assert_eq!(blocked(&ws, cx), None);
}

#[gpui_kit::test]
fn unsaved_features_stop_a_restart(cx: &mut TestAppContext) {
    use crate::views::feature_table::Column;
    let (te, ws, _page, cx) = start(SettingsSection::Models, cx);
    te.engine.create_project(ProjectConfig::new("Beta", "B", Track::Fixed)).unwrap();
    let studio = sdp_core::Studio::open(&te.dir.path().join("studio")).unwrap();
    let state = |status| StageState { status, ..Default::default() };
    for slug in ["acme-crm", "beta"] {
        studio.write_stage(slug, StageKind::Discuss, &state(StageStatus::Locked)).unwrap();
        studio.write_stage(slug, StageKind::FeatureLock, &state(StageStatus::Active)).unwrap();
        let feature = FeatureEstimate { id: "f1".into(), name: "Login".into(), ..Default::default() };
        te.engine.save_estimate(slug, Estimate { features: vec![feature], ..Default::default() }).unwrap();
    }
    ws.update(cx, |ws, cx| ws.select("acme-crm".into(), StageKind::FeatureLock, cx));
    assert_eq!(blocked(&ws, cx), None);
    let table = ws.read_with(cx, |ws, cx| ws.thread.read(cx).table());
    let set = |size: &str, cx: &mut VisualTestContext| table.update(cx, |t, cx| t.set_cell(0, Column::Size, size, cx));
    set("M", cx);
    let why = "Save or discard your changes to the feature list of Acme CRM first. A restart would lose them.";
    assert_eq!(blocked(&ws, cx).as_deref(), Some(why));
    ws.update(cx, |ws, cx| ws.select("beta".into(), StageKind::FeatureLock, cx));
    assert_eq!(blocked(&ws, cx).as_deref(), Some(why), "the list of a project that is not on the screen");
    ws.update(cx, |ws, cx| ws.select("acme-crm".into(), StageKind::FeatureLock, cx));
    set("", cx);
    assert_eq!(blocked(&ws, cx), None, "the same as the saved list");
}

#[gpui_kit::test]
fn the_new_project_form_and_an_unlock_reason_stop_a_restart(cx: &mut TestAppContext) {
    let (te, ws, _page, cx) = start(SettingsSection::Models, cx);
    cx.simulate_keystrokes("cmd-n");
    assert_eq!(blocked(&ws, cx), None, "an empty form");
    cx.simulate_input("Gamma");
    let why = "Create or cancel the new project first. A restart would lose the text of its form.";
    assert_eq!(blocked(&ws, cx).as_deref(), Some(why));
    cx.simulate_keystrokes("cmd-,");
    assert_eq!(blocked(&ws, cx).as_deref(), Some(why), "the form is closed, and it keeps its text");
    cx.simulate_keystrokes("cmd-n");
    cx.run_until_parked();
    cx.simulate_keystrokes("cmd-a backspace");
    assert_eq!(blocked(&ws, cx), None);

    let studio = sdp_core::Studio::open(&te.dir.path().join("studio")).unwrap();
    let locked = StageState { status: StageStatus::Locked, version: 1, ..Default::default() };
    studio.write_stage("acme-crm", StageKind::Discuss, &locked).unwrap();
    ws.update(cx, |ws, cx| ws.select("acme-crm".into(), StageKind::Discuss, cx));
    cx.run_until_parked();
    cx.update(|window, cx| ws.update(cx, |ws, cx| ws.ask_unlock(window, cx)));
    assert_eq!(blocked(&ws, cx), None);
    cx.simulate_input("A new wish");
    let why = "Unlock Acme CRM · Discuss, or clear your reason there first. A restart would lose it.";
    assert_eq!(blocked(&ws, cx).as_deref(), Some(why));
}

/// The menu opens with a click. The keys pick a row.
fn pick(menu: &'static str, keys: &str, cx: &mut VisualTestContext) {
    click(menu, cx);
    cx.simulate_keystrokes(keys);
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_menu_saves_the_pick(cx: &mut TestAppContext) {
    let (te, ws, _page, cx) = start(SettingsSection::Look, cx);
    pick("menu-Theme", "down down enter", cx);
    assert!(saved(&te).contains("theme = \"light\""), "{}", saved(&te));
    ws.update(cx, |ws, cx| ws.open_page(Page::Settings(SettingsSection::Models), cx));
    cx.run_until_parked();
    pick("menu-Default model", "down down enter", cx);
    pick("menu-Chat", "down down down down enter", cx);
    pick("menu-If the model is busy", "down down enter", cx);
    let limits = ws.read_with(cx, |ws, _| ws.engine.limits());
    assert_eq!(limits.default_model, sdp_core::ModelChoice::Level(Level::Fast));
    assert_eq!(limits.purpose_levels.get("chat"), Some(&Level::Deep));
    assert!(limits.busy_fallback);
    pick("menu-Chat", "down enter", cx);
    assert!(ws.read_with(cx, |ws, _| ws.engine.limits().purpose_levels.is_empty()), "Auto takes the level out");
}

#[gpui_kit::test]
fn the_office_uses_the_saved_motion_at_once(cx: &mut TestAppContext) {
    let (te, ws, _page, cx) = start(SettingsSection::Look, cx);
    let office = ws.read_with(cx, |ws, _| ws.office.clone());
    // Full and Reduced say the opposite of the computer.
    for (keys, saved_as, system, walks) in [
        ("down down down enter", "full", true, true),
        ("down down enter", "reduced", false, false),
        ("down enter", "system", false, true),
    ] {
        cx.update(|_, cx| cx.set_reduce_motion(system));
        ws.update(cx, |ws, cx| ws.open_page(Page::Settings(SettingsSection::Look), cx));
        cx.run_until_parked();
        pick("menu-Office motion", keys, cx);
        assert!(saved(&te).contains(&format!("office_motion = \"{saved_as}\"")), "{}", saved(&te));
        ws.update(cx, |ws, cx| ws.open_page(Page::Office, cx));
        cx.run_until_parked();
        // The first data shows people in their places. A new person comes in after it.
        office.update(cx, |o, cx| o.set_input("acme-crm", demo::small(false, &[]), cx));
        cx.run_until_parked();
        office.update(cx, |o, cx| o.set_input("acme-crm", demo::input(), cx));
        office.read_with(cx, |o, _| assert_eq!(o.moving(), walks, "{saved_as}"));
    }
}

#[gpui_kit::test]
fn reset_brings_the_default_model_back(cx: &mut TestAppContext) {
    let (_te, ws, page, cx) = start(SettingsSection::Models, cx);
    enter(&page, Field::Deep, "opus-next", cx);
    let deep = |cx: &mut VisualTestContext| ws.read_with(cx, |ws, _| ws.engine.limits().level_models[2].clone());
    assert_eq!(deep(cx), "opus-next");
    click("reset-Deep model", cx);
    assert_eq!((deep(cx).as_str(), text(&page, Field::Deep, cx).as_str()), ("opus", "opus"));
}

/// The check runs again, and the path of the program shows 1 time.
#[gpui_kit::test]
fn check_asks_the_claude_program_again(cx: &mut TestAppContext) {
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Cli(AtomicUsize);
    impl CommandRunner for Cli {
        fn run(&self, program: &str, args: &[&str]) -> Option<RunOutput> {
            if program == "git" {
                return None;
            }
            let version = args == ["--version"];
            let n = if version { self.0.fetch_add(1, Ordering::SeqCst) } else { 0 };
            let stdout = if version { format!("2.{n}.0") } else { r#"{"loggedIn": true}"#.into() };
            Some(RunOutput { success: true, stdout })
        }
    }
    let (_te, ws, page, cx) = start(SettingsSection::Models, cx);
    ws.update(cx, |ws, _| ws.runner = Some(std::sync::Arc::new(Cli(AtomicUsize::new(0)))));
    enter(&page, Field::Claude, "/opt/claude", cx);
    let lines = |cx: &mut VisualTestContext| page.read_with(cx, |p, cx| p.claude_lines(cx));
    click("check-claude", cx);
    assert_eq!(lines(cx), ["Claude CLI 2.0.0", "signed in"], "the box has the path");
    click("check-claude", cx);
    assert_eq!(lines(cx), ["Claude CLI 2.1.0", "signed in"]);
}

#[gpui_kit::test]
fn push_is_off_with_no_remote(cx: &mut TestAppContext) {
    let (te, ws, _page, cx) = start(SettingsSection::Studio, cx);
    let push = |button: &'static str, cx: &mut VisualTestContext| {
        ws.update(cx, |ws, cx| {
            ws.push_status = None;
            ws.alerts.clear(crate::shell::alerts::AlertId::Push);
            cx.notify();
        });
        cx.run_until_parked();
        click(button, cx);
        ws.read_with(cx, |ws, _| ws.push_status.is_some() || !ws.alerts.is_empty())
    };
    assert!(cx.debug_bounds("push-needs-a-remote").is_some());
    assert!(!push("settings-push", cx));
    ws.update(cx, |ws, cx| {
        ws.select("acme-crm".into(), StageKind::Discuss, cx);
        ws.toggle_right_panel(cx);
    });
    cx.run_until_parked();
    assert!(!push("push", cx));
    // A remote from a terminal. The page reads git again when it opens.
    let bare = tempfile::tempdir().unwrap();
    git(bare.path(), &["init", "--bare", "-q"]);
    git(&te.dir.path().join("studio"), &["remote", "add", "origin", bare.path().to_str().unwrap()]);
    ws.update(cx, |ws, cx| ws.open_page(Page::Settings(SettingsSection::Studio), cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("push-needs-a-remote").is_none());
    assert!(push("settings-push", cx));
}
