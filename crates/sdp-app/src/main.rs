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
use std::time::Duration;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Sizable as _, TitleBar, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sdp_agents::{Engine, EngineConfig, EngineUpdate};

use pages::about::Runner;
use settings::Settings;
use shell::pages::Page;
use shell::store::{Loaded, SettingsStore, keep_window, usable_place};
use shell::{checks, programs};
use views::setup::{SetupDone, SetupView};
use views::workspace::Workspace;

enum Screen {
    Setup(Entity<SetupView>),
    Work(Entity<Workspace>),
    /// The engine opens off the UI thread.
    Opening,
}

struct AppRoot {
    rt: tokio::runtime::Handle,
    screen: Screen,
    /// For the setup checks.
    runner: Runner,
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
        let mut root = AppRoot { rt, screen: Screen::Opening, runner, _subs: vec![quit, look] };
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
        let runner = self.runner.clone();
        let setup = cx.new(|cx| SetupView::new(error, studio, runner, cx));
        let sub = cx.subscribe_in(&setup, window, |this, _, _: &SetupDone, window, cx| {
            this.start(SettingsStore::settings(cx).clone(), window, cx);
            cx.notify();
        });
        self._subs.push(sub);
        self.screen = Screen::Setup(setup);
    }

    fn start(&mut self, s: Settings, window: &mut Window, cx: &mut Context<Self>) {
        // The card says that the folder is not there. The engine would make it again.
        if !s.studio_repo.is_dir() {
            return self.show_setup(None, Some(s.studio_repo), window, cx);
        }
        self.screen = Screen::Opening;
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        let (claude_program, rt, studio) = (checks::claude_program(cx), self.rt.clone(), s.studio_repo.clone());
        let work = cx.background_spawn(async move {
            let agents_dir = s.agents().map_err(|e| format!("Could not set up the agents: {e}"))?;
            let error = format!("Could not open the studio repo {}", s.studio_repo.display());
            let cfg = EngineConfig {
                studio_root: s.studio_repo,
                agents_dir,
                max_parallel: s.max_parallel,
                default_model: s.default_model,
                purpose_levels: s.purpose_levels,
                claude_program,
                run_timeout: Duration::from_secs(u64::from(s.prefs.run_minutes) * 60),
                rt,
            };
            Engine::new(cfg, tx).map_err(|e| format!("{error}: {e}"))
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
        opened: Result<Arc<Engine>, String>,
        rx: tokio::sync::mpsc::UnboundedReceiver<EngineUpdate>,
        studio: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match opened {
            Ok(engine) => {
                #[cfg(feature = "dev-seed")]
                dev_seed::seed(&engine);
                let live = engine.clone();
                // Blocks for up to 3 seconds: a run must not go on after the window is gone.
                cx.on_app_quit(move |_, _| {
                    live.cancel_all();
                    async {}
                })
                .detach();
                let ws = cx.new(|cx| Workspace::new(engine, window, cx));
                // The top bar shows the selected project and stage.
                self._subs.push(cx.observe(&ws, |_, _, cx| cx.notify()));
                bridge::spawn_update_pump(rx, ws.downgrade(), cx);
                // Look checks show a stage; SDP_SEED_PAGE picks another page at the end.
                #[cfg(feature = "dev-seed")]
                ws.update(cx, dev_seed::show_stage);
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
                // Look checks: SDP_SEED_TYPE=@pro puts this text in the box as if the person typed it.
                #[cfg(feature = "dev-seed")]
                if let Ok(text) = std::env::var("SDP_SEED_TYPE") {
                    let composer = ws.read(cx).composer.clone();
                    composer.update(cx, |c, cx| c.type_for_look(&text, window, cx));
                }
                #[cfg(feature = "dev-seed")]
                ws.update(cx, dev_seed::show_page);
                let runner = self.runner.clone();
                ws.update(cx, |ws, cx| ws.watch_settings(runner, cx));
                self.screen = Screen::Work(ws);
            }
            Err(error) => self.show_setup(Some(error), Some(studio), window, cx),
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

impl Render for AppRoot {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
        let bar = TitleBar::new().h(px(48.)).child(
            h_flex()
                .flex_1()
                .gap_2()
                .items_center()
                .child(self.mark(t, cx))
                .children(title.map(|s| div().text_sm().text_color(t.mute).child(s)))
                .child(div().flex_1())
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
        shell::actions::set_up_menu_bar(cx);
        let options = WindowOptions {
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
        gpui_kit::open_window(options, cx, move |window, cx| {
            let runner = Arc::new(checks::SystemRunner::default());
            cx.new(|cx| AppRoot::new(handle, runner, loaded, window, cx))
        })
        .detach_and_log_err(cx);
    });
}
