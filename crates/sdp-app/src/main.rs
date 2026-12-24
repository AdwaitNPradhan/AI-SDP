//! AI-SDP desktop app: one window, a sidebar of projects and a chat per stage.

mod agents;
mod bridge;
#[cfg(feature = "dev-seed")]
mod dev_seed;
mod pages;
mod settings;
mod shell;
mod state;
#[cfg(test)]
mod test_util;
mod theme;
mod views;

use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Sizable as _, TitleBar, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sdp_agents::{Engine, EngineConfig, EngineUpdate};

use pages::about::Runner;
use pages::settings::WorkspaceEvent;
use settings::{Settings, run_limits};
use shell::notifier::{render_muted, render_toast};
use shell::pages::Page;
use shell::store::{Loaded, SettingsStore, keep_window, usable_place};
use shell::{checks, programs};
use views::setup::{SetupDone, SetupView};
use views::workspace::Workspace;

/// What to do about research that belongs to the studio folder of before.
const PAUSED_BEHIND: &str = "To start it, open the old studio folder and score the plan again.";

enum Screen {
    Setup(Entity<SetupView>),
    Work(Entity<Workspace>),
    /// The office page with fixed data, for look checks.
    #[cfg(feature = "dev-seed")]
    Office(Entity<views::office::OfficePage>),
    /// The engine opens off the UI thread.
    Opening,
}

struct AppRoot {
    rt: tokio::runtime::Handle,
    screen: Screen,
    /// For the setup checks.
    runner: Runner,
    /// What belongs to the engine of now; a restart drops it.
    engine_subs: Vec<Subscription>,
    /// The engine that a restart replaces. It stays until the new one is open: it has the research that waits for a
    /// click.
    old_engine: Option<Arc<Engine>>,
    /// The page to open after a restart, and the place of the person in the office.
    return_to: Option<(Page, views::office::Kept)>,
    /// What the person must know after a restart.
    restart_notice: Option<String>,
    _subs: Vec<Subscription>,
}

impl AppRoot {
    fn new(
        rt: tokio::runtime::Handle,
        runner: Runner,
        loaded: Loaded,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AppRoot {
        window.on_window_should_close(cx, |window, cx| {
            keep_window(window, cx);
            true
        });
        let handle = window.window_handle();
        let quit = cx.on_app_quit(move |_, cx| {
            // An error means that the window is closed, and the close saved its place.
            let _ = handle.update(cx, |_, window, cx| keep_window(window, cx));
            async {}
        });
        let look =
            cx.observe_window_appearance(window, |_, _, cx| theme::choose(SettingsStore::settings(cx).prefs.theme, cx));
        let mut root = AppRoot {
            rt,
            screen: Screen::Opening,
            runner,
            engine_subs: vec![],
            old_engine: None,
            return_to: None,
            restart_notice: None,
            _subs: vec![quit, look],
        };
        // Look checks: SDP_OFFICE=1 shows the office page with demo data. `OfficePage::look` reads other values.
        #[cfg(feature = "dev-seed")]
        if let Ok(id) = std::env::var("SDP_OFFICE") {
            let page = cx.new(|cx| {
                let mut page = views::office::OfficePage::new(cx);
                page.set_input("acme-crm", views::office::demo::input(), cx);
                page.look(&id);
                page
            });
            root.screen = Screen::Office(page);
            return root;
        }
        match loaded {
            Loaded::Missing => root.show_setup(None, None, window, cx),
            Loaded::NoStudio { .. } => {
                let text = if cx.global::<SettingsStore>().only_lacks_studio() {
                    "The settings file names no studio folder. Choose it."
                } else {
                    "The settings file could not be read. Choose the studio folder again."
                };
                root.show_setup(Some(text.into()), None, window, cx);
            }
            Loaded::Read { settings, .. } => root.start(settings, window, cx),
        }
        root
    }

    fn show_setup(
        &mut self,
        error: Option<String>,
        studio: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        shell::dock_badge::set_badge(0); // the count of the engine before
        let runner = self.runner.clone();
        let setup = cx.new(|cx| SetupView::new(error, studio, runner, window, cx));
        let sub = cx.subscribe_in(&setup, window, |this, _, _: &SetupDone, window, cx| {
            this.start(SettingsStore::settings(cx).clone(), window, cx);
            cx.notify();
        });
        self._subs.push(sub);
        self.screen = Screen::Setup(setup);
    }

    fn start(&mut self, s: Settings, window: &mut Window, cx: &mut Context<Self>) {
        // A run can start between the check and the restart. 2 engines must not write the same files.
        let old = self.old_engine.clone();
        let closed = cx.background_spawn(async move { old.into_iter().for_each(|old| old.cancel_all()) });
        self.screen = Screen::Opening;
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        let (claude_program, rt, studio) = (checks::claude_program(cx), self.rt.clone(), s.studio_repo.clone());
        let work = cx.background_spawn(async move {
            closed.await;
            // The first read of the studio: it waits while the question of macOS about the folder is open.
            // The card says that the folder is refused or not there. The engine would make it again.
            if sdp_core::refused(&s.studio_repo) || !s.studio_repo.is_dir() {
                return Err(None);
            }
            let agents_dir = s.agents().map_err(|e| Some(format!("Could not set up the agents: {e}")))?;
            // The setup card says why, next to the way out.
            sdp_core::AgentLibrary::load(&agents_dir)
                .map_err(|_| Some("The app cannot open with these agents.".to_string()))?;
            let error = format!("Could not open the studio repo {}", s.studio_repo.display());
            let limits = run_limits(&s);
            let cfg = EngineConfig { studio_root: s.studio_repo, agents_dir, claude_program, limits, rt };
            Engine::new(cfg, tx).map_err(|e| Some(format!("{error}: {e}")))
        });
        cx.spawn_in(window, async move |this, cx| {
            let opened = work.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.opened(opened, rx, studio, window, cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn opened(
        &mut self,
        opened: Result<Arc<Engine>, Option<String>>,
        rx: tokio::sync::mpsc::UnboundedReceiver<EngineUpdate>,
        studio: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match opened {
            Ok(engine) => {
                #[cfg(feature = "dev-seed")]
                dev_seed::seed(&engine);
                let mut notices: Vec<String> = self.restart_notice.take().into_iter().collect();
                match self.old_engine.take().map_or(0, |old| engine.take_paused(&old)) {
                    0 => {}
                    1 => notices.push(format!("1 research run that waited for a click stays behind. {PAUSED_BEHIND}")),
                    n => {
                        notices.push(format!("{n} research runs that waited for a click stay behind. {PAUSED_BEHIND}"))
                    }
                }
                let live = engine.clone();
                // Blocks for up to 3 seconds: a run must not go on after the window is gone.
                let quit = cx.on_app_quit(move |_, _| {
                    live.cancel_all();
                    async {}
                });
                let ws = cx.new(|cx| Workspace::new(engine, window, cx));
                // The top bar shows the selected project and stage.
                let shown = cx.observe(&ws, |_, _, cx| cx.notify());
                let restart = cx.subscribe_in(&ws, window, |this, ws, event: &WorkspaceEvent, window, cx| {
                    let WorkspaceEvent::Restart { notice } = event;
                    this.restart_notice = notice.clone();
                    let old = ws.read(cx);
                    this.return_to = Some((old.page.clone(), old.office.read(cx).keep()));
                    this.old_engine = Some(ws.read(cx).engine.clone());
                    this.start(SettingsStore::settings(cx).clone(), window, cx);
                    cx.notify();
                });
                self.engine_subs = vec![quit, shown, restart];
                bridge::spawn_update_pump(rx, ws.downgrade(), cx);
                // Look checks show a stage; SDP_SEED_PAGE picks another page at the end.
                #[cfg(feature = "dev-seed")]
                ws.update(cx, dev_seed::show_stage);
                ws.update(cx, |ws, cx| ws.watch_badges(cx));
                // Look checks: SDP_SEED_PANEL=1 starts with live runs and the right panel open.
                #[cfg(feature = "dev-seed")]
                if std::env::var_os("SDP_SEED_PANEL").is_some() {
                    ws.update(cx, dev_seed::show_live_runs);
                }
                // Look checks: SDP_SEED_SUMMARY=1 starts with the Summary open.
                #[cfg(feature = "dev-seed")]
                if std::env::var_os("SDP_SEED_SUMMARY").is_some() {
                    ws.update(cx, |ws, cx| ws.set_summary_open(true, cx));
                }
                #[cfg(feature = "dev-seed")]
                ws.update(cx, dev_seed::show_chat);
                #[cfg(feature = "dev-seed")]
                ws.update(cx, dev_seed::show_features);
                // Look checks: SDP_SEED_TYPE=@pro puts this text in the box as if the person typed it.
                #[cfg(feature = "dev-seed")]
                if let Ok(text) = std::env::var("SDP_SEED_TYPE") {
                    let composer = ws.read(cx).composer.clone();
                    composer.update(cx, |c, cx| c.type_for_look(&text, window, cx));
                }
                #[cfg(feature = "dev-seed")]
                ws.update(cx, dev_seed::show_page);
                #[cfg(feature = "dev-seed")]
                ws.update(cx, dev_seed::show_toast);
                let runner = self.runner.clone();
                let back_to = self.return_to.take();
                ws.update(cx, |ws, cx| {
                    ws.watch_settings(runner, cx);
                    ws.watch_restart(cx);
                    if let Some((page, office)) = back_to {
                        ws.office.update(cx, |page, _| page.restore(office));
                        ws.open_page(page, cx);
                        ws.history = Default::default();
                    }
                    if !notices.is_empty() {
                        ws.notice = Some(notices.join(" "));
                    }
                });
                self.screen = Screen::Work(ws);
            }
            Err(error) => self.show_setup(error, Some(studio), window, cx),
        }
    }
}

impl AppRoot {
    /// The mark in the top bar; it opens Home.
    fn mark(&self, t: theme::Tokens, cx: &mut Context<Self>) -> Stateful<Div> {
        div()
            .id("mark")
            .role(Role::Button)
            .aria_label("AI-SDP, open Home")
            .tab_index(0)
            .debug_selector(|| "mark".to_string())
            .px_1()
            .rounded(t.radius_btn)
            .cursor_pointer()
            .text_sm()
            .font_weight(FontWeight::SEMIBOLD)
            .focus_visible(move |s| s.bg(t.wash))
            .on_click(cx.listener(|this, _, _, cx| {
                if let Screen::Work(ws) = &this.screen {
                    ws.update(cx, |ws, cx| ws.open_page(Page::Home, cx));
                }
            }))
            .flex()
            .items_center()
            .gap_1p5()
            .child(pages::about::mark(16., t))
            .child("AI-SDP")
    }
}

impl AppRoot {
    /// The 1 Back button of all pages. It says where it goes.
    fn back(&self, t: theme::Tokens, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let Screen::Work(ws) = &self.screen else { return None };
        let label = ws.read(cx).back_label()?;
        let (ws, tip) = (ws.clone(), SharedString::from(&label));
        let button = div()
            .id("back")
            .debug_selector(|| "back".to_string())
            .role(Role::Button)
            .aria_label(label)
            .tab_index(0)
            .h(px(24.))
            .px_2()
            .flex()
            .items_center()
            .rounded(t.radius_btn)
            .cursor_pointer()
            .text_sm()
            .text_color(t.mute)
            .hover(move |s| s.bg(t.wash))
            .focus_visible(move |s| s.bg(t.wash))
            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            .on_click(move |_, _, cx| ws.update(cx, |ws, cx| ws.go_back(cx)))
            .child("‹ Back");
        Some(button)
    }
}

impl Render for AppRoot {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(feature = "dev-seed")]
        dev_seed::first_frame();
        let t = theme::Tokens::get(cx);
        let (title, usage, body) = match &self.screen {
            Screen::Opening => {
                let text = div().text_sm().text_color(t.mute).child("Opening the studio…");
                (None, None, div().flex().size_full().items_center().justify_center().child(text).into_any_element())
            }
            Screen::Setup(v) => (None, None, v.clone().into_any_element()),
            Screen::Work(v) => (v.read(cx).title(), v.read(cx).usage_note(), v.clone().into_any_element()),
            #[cfg(feature = "dev-seed")]
            Screen::Office(v) => (Some("Office · demo data".to_string()), None, v.clone().into_any_element()),
        };
        let no_note = usage.is_none();
        let usage = usage.map(|(text, warn)| {
            let color = if warn { t.warn } else { t.mute };
            div().pr_4().text_xs().font_family(theme::MONO).text_color(color).child(text)
        });
        let summary = match &self.screen {
            Screen::Work(ws) if ws.read(cx).page == Page::Stage && ws.read(cx).selected.is_some() => {
                let ws = ws.clone();
                Some(Button::new("summary").small().ghost().label("Summary").on_click(move |_, _, cx| {
                    ws.update(cx, |ws, cx| {
                        ws.refocus = true; // the keys of the page do not work from the top bar
                        ws.set_summary_open(ws.summary.is_none(), cx)
                    })
                }))
            }
            _ => None,
        };
        let (toast, muted) = match &self.screen {
            Screen::Work(ws) => (render_toast(ws, t, cx), render_muted(ws, t, cx)),
            _ => (None, None),
        };
        // Clear space after the window buttons. In full screen they are gone, and the library's padding stays.
        let bar = TitleBar::new().h(px(48.)).when(!window.is_fullscreen(), |bar| bar.pl(px(88.))).child(
            h_flex()
                .flex_1()
                .gap_2()
                .items_center()
                .child(self.mark(t, cx))
                .children(self.back(t, cx))
                .children(title.map(|s| div().text_sm().text_color(t.mute).child(s)))
                .child(div().flex_1().min_w_0().flex().justify_center().children(toast))
                .children(muted)
                .children(summary.map(|button| div().when(no_note, |d| d.pr_4()).child(button)))
                .children(usage),
        );
        let root = v_flex().size_full().child(bar).child(div().flex_1().min_h_0().child(body));
        match &self.screen {
            // Also when the focus is in the top bar, which is not a part of the workspace.
            Screen::Work(ws) => ws.update(cx, |_, cx| shell::actions::on_page_actions(root, cx)),
            _ => root,
        }
    }
}

fn main() {
    let extra = programs::extra_dirs(&dirs::home_dir().unwrap_or_default());
    let path = programs::run_path(std::env::var_os("PATH").as_deref(), &extra);
    // SAFETY: this is the start of `main`, so no other thread runs that could read the environment.
    unsafe { std::env::set_var("PATH", path) };
    #[cfg(feature = "dev-seed")]
    dev_seed::mark_start();
    // Agent runs live on tokio; the UI stays on GPUI's own executor.
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("tokio runtime");
    let handle = rt.handle().clone();
    std::thread::spawn(move || rt.block_on(std::future::pending::<()>()));

    gpui_kit::application().run(move |cx| {
        gpui_kit::init(cx);
        theme::register_fonts(cx);
        theme::apply(cx);
        let (store, loaded) = SettingsStore::open(Settings::path());
        theme::choose(store.settings.prefs.theme, cx);
        let screen = cx.primary_display();
        let place = screen.as_ref().and_then(|s| usable_place(store.settings.prefs.window, s.visible_bounds()));
        cx.set_global(store);
        // Look checks: SDP_THEME=dark shows the dark look whatever the system uses.
        #[cfg(feature = "dev-seed")]
        if std::env::var("SDP_THEME").is_ok_and(|v| v == "dark") {
            gpui_kit::component::Theme::change(gpui_kit::component::ThemeMode::Dark, None, cx);
        }
        views::workspace::bind_keys(cx);
        views::office::bind_keys(cx);
        shell::actions::set_up_menu_bar(cx);
        #[cfg_attr(not(feature = "dev-seed"), allow(unused_mut))]
        let mut options = WindowOptions {
            titlebar: Some(TitlebarOptions {
                title: Some("AI-SDP".into()),
                // Centred in the 48 px top bar.
                traffic_light_position: Some(point(px(16.), px(16.))),
                ..TitleBar::title_bar_options()
            }),
            window_bounds: place.map(WindowBounds::Windowed),
            // The place was checked against this screen.
            display_id: place.and(screen).map(|s| s.id()),
            window_min_size: Some(size(px(1000.), px(640.))),
            ..TitleBar::window_options()
        };
        // Look checks: SDP_SIZE=900x600 opens a window of that size.
        #[cfg(feature = "dev-seed")]
        if let Some((w, h)) = std::env::var("SDP_SIZE").ok().as_deref().and_then(|v| v.split_once('x'))
            && let (Ok(w), Ok(h)) = (w.parse::<f32>(), h.parse::<f32>())
        {
            let wanted = size(px(w), px(h));
            options.window_min_size = Some(wanted);
            options.window_bounds = Some(WindowBounds::Windowed(Bounds::centered(None, wanted, cx)));
        }
        gpui_kit::open_window(options, cx, move |window, cx| {
            let runner = Arc::new(checks::SystemRunner::default());
            cx.new(|cx| AppRoot::new(handle, runner, loaded, window, cx))
        })
        .detach_and_log_err(cx);
    });
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui_kit::{AppContext as _, TestAppContext, px};
    use sdp_core::{ProjectConfig, StageKind, Track};

    use super::{AppRoot, Screen, Settings, checks, shell, shell::pages::Page, views};

    /// No program is there, so no test runs the real CLI.
    struct NoProgram;
    impl checks::CommandRunner for NoProgram {
        fn run(&self, _: &str, _: &[&str]) -> Option<checks::RunOutput> {
            None
        }
    }

    /// A new agents folder builds the engine and the workspace again, on the same page.
    #[gpui_kit::test]
    fn a_new_agents_folder_restarts_the_engine(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        cx.executor().allow_parking();
        let te = crate::test_util::test_engine();
        let dir = te.dir.path().to_path_buf();
        std::fs::create_dir(dir.join("more-agents")).unwrap();
        cx.update(|cx| cx.set_global(shell::store::SettingsStore::open(dir.join("settings.toml")).0));
        cx.update(|cx| {
            shell::store::SettingsStore::change(cx, |s| {
                s.studio_repo = dir.join("studio");
                s.agents_dir = Some(dir.join("agents"));
                s.prefs.claude_program = dir.join("no-such-claude").display().to_string();
            })
        })
        .unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let (root, cx) = cx.add_window_view(|window, cx| {
            let loaded = Settings::load_from(&dir.join("settings.toml"));
            AppRoot::new(rt.handle().clone(), Arc::new(NoProgram), loaded, window, cx)
        });
        cx.run_until_parked();
        let workspace = |cx: &mut gpui_kit::VisualTestContext| {
            root.read_with(cx, |root, _| match &root.screen {
                Screen::Work(ws) => ws.clone(),
                _ => panic!("no workspace"),
            })
        };
        let first = workspace(cx);
        let page = Page::Settings(shell::pages::SettingsSection::Models);
        first.update(cx, |ws, cx| ws.open_page(page.clone(), cx));
        cx.run_until_parked();
        cx.update(|_, cx| shell::store::SettingsStore::change(cx, |s| s.agents_dir = Some(dir.join("more-agents"))))
            .unwrap();
        cx.run_until_parked();
        let second = workspace(cx);
        assert_ne!(first.entity_id(), second.entity_id());
        let old = first.read_with(cx, |ws, _| ws.engine.clone());
        old.create_project(ProjectConfig::new("Acme CRM", "Acme", Track::Fixed)).unwrap();
        let msg = sdp_agents::PersonMessage { text: "@product-manager hi".into(), ..Default::default() };
        old.send_message("acme-crm", StageKind::Discuss, msg).unwrap();
        assert!(old.runs("acme-crm").unwrap().is_empty(), "the old engine starts no run");
        second.read_with(cx, |ws, _| assert_eq!(ws.page, page));
    }

    /// The research that waits for a click goes on in the new engine. A change by hand in the file has a notice.
    #[gpui_kit::test]
    fn a_restart_says_what_changed_and_keeps_the_paused_research(cx: &mut TestAppContext) {
        use sdp_core::StepAction;
        use shell::store::SettingsStore;
        cx.executor().allow_parking();
        let te = crate::test_util::score_engine();
        let dir = te.dir.path().to_path_buf();
        for name in ["agents-2", "agents-3"] {
            std::fs::create_dir(dir.join(name)).unwrap();
            for file in std::fs::read_dir(dir.join("agents")).unwrap() {
                let file = file.unwrap();
                std::fs::copy(file.path(), dir.join(name).join(file.file_name())).unwrap();
            }
        }
        let file = dir.join("settings.toml");
        let text = format!(
            "studio_repo = {:?}\nagents_dir = {:?}\nclaude_program = {:?}\nday_pause_usd = 0.01\n",
            dir.join("studio"),
            dir.join("agents"),
            dir.join("fake-cli")
        );
        std::fs::write(&file, &text).unwrap();
        let (store, loaded) = SettingsStore::open(file.clone());
        cx.update(|cx| {
            gpui_kit::init(cx);
            views::office::bind_keys(cx);
            cx.set_global(store);
        });
        let handle = te._rt.handle().clone();
        let (root, cx) = cx.add_window_view(|window, cx| AppRoot::new(handle, Arc::new(NoProgram), loaded, window, cx));
        cx.run_until_parked();
        let workspace = |cx: &mut gpui_kit::VisualTestContext| {
            cx.run_until_parked();
            root.read_with(cx, |root, _| match &root.screen {
                Screen::Work(ws) => ws.clone(),
                _ => panic!("no workspace"),
            })
        };
        let first = workspace(cx).read_with(cx, |ws, _| ws.engine.clone());
        first.create_project(ProjectConfig::new("Acme CRM", "Acme", Track::Fixed)).unwrap();
        let msg = sdp_agents::PersonMessage { text: "the plan".into(), ..Default::default() };
        first.send_message("acme-crm", StageKind::Discuss, msg).unwrap();
        let waits = |engine: &sdp_agents::Engine| {
            let steps = engine.next_steps("acme-crm", StageKind::Discuss).unwrap();
            steps.iter().any(|s| s.action == StepAction::StartHeld)
        };
        for _ in 0..500 {
            if waits(&first) && first.live_run_ids().is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(waits(&first));

        first.create_project(ProjectConfig::new("North", "North", Track::Fixed)).unwrap();
        // The office is the last page of each restart.
        workspace(cx).update(cx, |ws, cx| {
            ws.apply_updates(vec![sdp_agents::EngineUpdate::ProjectsChanged], cx);
            ws.open_page(Page::Office, cx);
        });
        let office = |cx: &mut gpui_kit::VisualTestContext| {
            workspace(cx).read_with(cx, |ws, cx| {
                assert_eq!(ws.page, Page::Office);
                let office = ws.office.read(cx);
                (office.shown_project().map(str::to_string), office.error().map(str::to_string))
            })
        };
        assert_eq!(office(cx), (Some("acme-crm".to_string()), None));
        // The project, the camera, the list and "You" of the office come over each restart.
        let page = workspace(cx).read_with(cx, |ws, _| ws.office.clone());
        page.update(cx, |_, cx| cx.emit(views::office::OfficeEvent::SelectProject("north".into())));
        cx.run_until_parked();
        let fit = page.read_with(cx, |o, _| o.camera());
        let door = page.read_with(cx, |o, _| o.you());
        cx.simulate_keystrokes("= = right l");
        let look = |cx: &mut gpui_kit::VisualTestContext| {
            let page = workspace(cx).read_with(cx, |ws, _| ws.office.clone());
            page.read_with(cx, |o, _| (o.mode(), o.camera(), o.you()))
        };
        let before = look(cx);
        assert_eq!(before.0, views::office::Mode::List);
        assert_ne!(before.1, fit);
        assert_ne!(before.2, door);
        let north = (Some("north".to_string()), None);
        // A change in the app needs no notice.
        cx.update(|_, cx| SettingsStore::change(cx, |s| s.agents_dir = Some(dir.join("agents-2")))).unwrap();
        let ws = workspace(cx);
        ws.read_with(cx, |ws, _| {
            assert_eq!(ws.notice, None);
            assert!(waits(&ws.engine) && !Arc::ptr_eq(&ws.engine, &first));
        });
        assert_eq!((office(cx), look(cx)), (north, before));
        // A change by hand comes in with the next change in the app.
        std::fs::write(&file, text.replace("agents\"", "agents-3\"")).unwrap();
        cx.update(|_, cx| SettingsStore::change(cx, |s| s.max_parallel = 2)).unwrap();
        let notice = |cx: &mut gpui_kit::VisualTestContext| workspace(cx).read_with(cx, |ws, _| ws.notice.clone());
        let folder = dir.join("agents-3").display().to_string();
        let want =
            format!("The settings file was changed by hand, so the engine started again. New agents folder: {folder}.");
        assert_eq!(notice(cx), Some(want));
        // Another studio does not have that research.
        std::fs::create_dir(dir.join("studio-2")).unwrap();
        cx.update(|_, cx| SettingsStore::change(cx, |s| s.studio_repo = dir.join("studio-2"))).unwrap();
        let text = notice(cx).unwrap();
        assert!(text.starts_with("2 research runs that waited for a click stay behind"), "{text}");
        // The office shows the studio of the new engine, and it follows the news of that engine.
        assert_eq!(office(cx), (None, None));
        let engine = workspace(cx).read_with(cx, |ws, _| ws.engine.clone());
        engine.create_project(ProjectConfig::new("Beta Shop", "Beta", Track::Fixed)).unwrap();
        assert_eq!(office(cx), (Some("beta-shop".to_string()), None));
    }

    #[gpui_kit::test]
    fn the_top_bar_has_back_on_every_page_but_a_first_home(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            views::workspace::bind_keys(cx);
        });
        let te = crate::test_util::test_engine();
        // The About page reads the settings. They come from the temp folder.
        cx.update(|cx| cx.set_global(shell::store::SettingsStore::open(te.dir.path().join("settings.toml")).0));
        te.engine.create_project(ProjectConfig::new("Acme CRM", "Acme", Track::Fixed)).unwrap();
        let engine = te.engine.clone();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let mut ws = None;
        let (_root, cx) = cx.add_window_view(|window, cx| {
            let made = cx.new(|cx| views::workspace::Workspace::new(engine, window, cx));
            cx.observe(&made, |_, _, cx| cx.notify()).detach();
            ws = Some(made.clone());
            let runner = Arc::new(checks::SystemRunner::default());
            AppRoot {
                rt: rt.handle().clone(),
                screen: Screen::Work(made),
                runner,
                engine_subs: vec![],
                old_engine: None,
                return_to: None,
                restart_notice: None,
                _subs: vec![],
            }
        });
        let ws = ws.unwrap();
        cx.run_until_parked();
        assert!(cx.debug_bounds("back").is_none(), "Home with no step");
        // The third window button ends near 71 px. 16 px of clear space come after it.
        let mark = cx.debug_bounds("mark").unwrap();
        assert!(mark.left() >= px(87.), "{mark:?}");
        let pages = [
            Page::Office,
            Page::Stage,
            Page::Agents,
            Page::Settings(shell::pages::SettingsSection::General),
            Page::Settings(shell::pages::SettingsSection::About),
            Page::Achievements,
            Page::ProjectSettings("acme-crm".into()),
        ];
        for page in pages {
            ws.update(cx, |ws, cx| ws.open_page(page.clone(), cx));
            cx.run_until_parked();
            let button = cx.debug_bounds("back").unwrap_or_else(|| panic!("no Back on {page:?}"));
            assert!(button.size.height >= px(24.), "{button:?}");
        }
        cx.simulate_keystrokes("cmd-n");
        cx.run_until_parked();
        assert!(cx.debug_bounds("back").is_some(), "the form");
        // A click, then Enter and Space on the button.
        ws.update(cx, |ws, cx| {
            ws.open_page(Page::Home, cx);
            ws.history = Default::default();
            ws.open_page(Page::Office, cx);
            ws.open_page(Page::Agents, cx);
            ws.select("acme-crm".into(), StageKind::Discuss, cx);
        });
        cx.run_until_parked();
        let button = cx.debug_bounds("back").unwrap();
        cx.simulate_click(button.center(), Default::default());
        cx.run_until_parked();
        ws.read_with(cx, |ws, _| assert_eq!(ws.page, Page::Agents));
        for (key, expected) in [("enter", Page::Office), ("space", Page::Home)] {
            // Tab order: the mark, then Back.
            cx.update(|window, cx| {
                window.blur(cx);
                window.focus_next(cx);
            });
            cx.run_until_parked();
            cx.update(|window, cx| window.focus_next(cx));
            cx.run_until_parked();
            cx.simulate_keystrokes(key);
            // A button takes the press when the key comes up.
            cx.simulate_event(gpui_kit::KeyUpEvent { keystroke: gpui_kit::Keystroke::parse(key).unwrap() });
            cx.run_until_parked();
            ws.read_with(cx, |ws, _| assert_eq!(ws.page, expected, "{key}"));
        }
        assert!(cx.debug_bounds("back").is_none());
    }
}
