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

use std::time::Duration;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Sizable as _, TitleBar, h_flex, v_flex};
use gpui_kit::*;
use sdp_agents::{Engine, EngineConfig};

use settings::Settings;
use shell::pages::Page;
use views::setup::{SetupDone, SetupView};
use views::workspace::Workspace;

const RUN_TIMEOUT: Duration = Duration::from_secs(30 * 60);

enum Screen {
    Setup(Entity<SetupView>),
    Work(Entity<Workspace>),
}

struct AppRoot {
    rt: tokio::runtime::Handle,
    screen: Screen,
    _subs: Vec<Subscription>,
}

impl AppRoot {
    fn new(rt: tokio::runtime::Handle, window: &mut Window, cx: &mut Context<Self>) -> AppRoot {
        let mut root = AppRoot { rt, screen: Screen::Setup(cx.new(|_| SetupView::new(None))), _subs: vec![] };
        match Settings::load() {
            Some(settings) => root.start(settings, window, cx),
            None => root.show_setup(None, window, cx),
        }
        root
    }

    fn show_setup(&mut self, error: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let setup = cx.new(|_| SetupView::new(error));
        let sub = cx.subscribe_in(&setup, window, |this, _, done: &SetupDone, window, cx| {
            this.start(done.0.clone(), window, cx);
            cx.notify();
        });
        self._subs.push(sub);
        self.screen = Screen::Setup(setup);
    }

    fn start(&mut self, s: Settings, window: &mut Window, cx: &mut Context<Self>) {
        let agents_dir = match s.agents() {
            Ok(dir) => dir,
            Err(e) => return self.show_setup(Some(format!("Could not set up the agents: {e}")), window, cx),
        };
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        let cfg = EngineConfig {
            studio_root: s.studio_repo.clone(),
            agents_dir,
            max_parallel: s.max_parallel,
            default_model: s.default_model.clone(),
            purpose_levels: s.purpose_levels.clone(),
            claude_program: "claude".into(),
            run_timeout: RUN_TIMEOUT,
            rt: self.rt.clone(),
        };
        match Engine::new(cfg, tx) {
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
                self.screen = Screen::Work(ws);
            }
            Err(e) => {
                let error = format!("Could not open the studio repo {}: {e}", s.studio_repo.display());
                self.show_setup(Some(error), window, cx);
            }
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
            .child("AI-SDP")
    }
}

impl Render for AppRoot {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(feature = "dev-seed")]
        dev_seed::first_frame();
        let t = theme::Tokens::get(cx);
        let (title, usage, body) = match &self.screen {
            Screen::Setup(v) => (None, None, v.clone().into_any_element()),
            Screen::Work(v) => (v.read(cx).title(), v.read(cx).usage_note(), v.clone().into_any_element()),
        };
        let usage = usage.map(|(text, warn)| {
            let color = if warn { t.warn } else { t.mute };
            div().pr_4().text_xs().font_family(theme::MONO).text_color(color).child(text)
        });
        let summary =
            match &self.screen {
                Screen::Work(ws) if ws.read(cx).page == Page::Stage && ws.read(cx).selected.is_some() => {
                    let ws = ws.clone();
                    Some(Button::new("summary").small().ghost().label("Summary").on_click(move |_, _, cx| {
                        ws.update(cx, |ws, cx| ws.set_summary_open(ws.summary.is_none(), cx))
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
                .children(summary)
                .children(usage),
        );
        v_flex().size_full().child(bar).child(div().flex_1().min_h_0().child(body))
    }
}

fn main() {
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
            window_min_size: Some(size(px(1000.), px(640.))),
            ..TitleBar::window_options()
        };
        gpui_kit::open_window(options, cx, move |window, cx| cx.new(|cx| AppRoot::new(handle, window, cx)))
            .detach_and_log_err(cx);
    });
}
