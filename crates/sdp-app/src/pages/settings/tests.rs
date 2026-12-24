use gpui_kit::{Entity, TestAppContext, VisualTestContext};
use sdp_core::{ProjectConfig, StageKind, Track};

use super::{Field, Folder, SettingsPage, push_label};
use crate::shell::pages::{Page, SettingsSection};
use crate::shell::store::SettingsStore;
use crate::test_util::TestEngine;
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
    assert!(!saved(&te).contains("run_") && !saved(&te).contains("day_") && !saved(&te).contains("question"));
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
    cx.update(|window, cx| page.update(cx, |p, cx| p.remove_remote(window, cx)));
    cx.run_until_parked();
    page.read_with(cx, |p, _| assert_eq!(p.studio.as_ref().unwrap().remote, None));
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
        (SettingsSection::Shortcuts, "row-Keyboard shortcuts"),
        (SettingsSection::About, "about"),
        // Its rows come with the notifications. Until then it is General.
        (SettingsSection::Notifications, "row-Theme"),
    ] {
        ws.update(cx, |ws, cx| ws.open_page(Page::Settings(section), cx));
        cx.run_until_parked();
        let row =
            if section == SettingsSection::Notifications { "row-Score needed to pass, for new projects" } else { row };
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
