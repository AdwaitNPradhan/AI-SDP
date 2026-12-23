//! AI-SDP desktop app: one window, a sidebar of projects and a chat per stage.

mod bridge;
#[cfg(feature = "dev-seed")]
mod dev_seed;
mod settings;
mod state;
#[cfg(test)]
mod test_util;
mod theme;
mod views;

use std::time::Duration;

use gpui_kit::*;
use sdp_agents::{Engine, EngineConfig};

use settings::Settings;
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
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        let cfg = EngineConfig {
            studio_root: s.studio_repo.clone(),
            agents_dir: s.agents_dir.clone(),
            max_parallel: s.max_parallel,
            default_model: s.default_model.clone(),
            claude_program: "claude".into(),
            run_timeout: RUN_TIMEOUT,
            rt: self.rt.clone(),
        };
        match Engine::new(cfg, tx) {
            Ok(engine) => {
                #[cfg(feature = "dev-seed")]
                dev_seed::seed(&engine);
                let ws = cx.new(|cx| Workspace::new(engine, window, cx));
                bridge::spawn_update_pump(rx, ws.downgrade(), cx);
                self.screen = Screen::Work(ws);
            }
            Err(e) => {
                let error = format!("Could not open the studio repo {}: {e}", s.studio_repo.display());
                self.show_setup(Some(error), window, cx);
            }
        }
    }
}

impl Render for AppRoot {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        #[cfg(feature = "dev-seed")]
        dev_seed::first_frame();
        match &self.screen {
            Screen::Setup(v) => div().size_full().child(v.clone()),
            Screen::Work(v) => div().size_full().child(v.clone()),
        }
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
        theme::apply(cx);
        views::workspace::bind_keys(cx);
        let options = WindowOptions {
            titlebar: Some(TitlebarOptions { title: Some("AI-SDP".into()), ..Default::default() }),
            window_min_size: Some(size(px(1000.), px(640.))),
            ..Default::default()
        };
        gpui_kit::open_window(options, cx, move |window, cx| cx.new(|cx| AppRoot::new(handle, window, cx)))
            .detach_and_log_err(cx);
    });
}
