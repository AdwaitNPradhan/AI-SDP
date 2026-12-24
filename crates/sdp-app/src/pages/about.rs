//! Settings › About, and the setup checks that the first-run card shows too.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::button::Button;
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sdp_core::agent_catalog::{AgentCatalog, AgentSource};

use crate::settings::Settings;
use crate::shell::alerts::{Alert, AlertAction, AlertId};
use crate::shell::checks::{self, Check, CheckId, CheckState, ChecksInput, CommandRunner, run_checks};
use crate::shell::store::SettingsStore;
use crate::theme::{MONO, Tokens};
use crate::views::workspace::Workspace;

pub type Runner = Arc<dyn CommandRunner + Send + Sync>;

const LICENCES: [(&str, &str); 2] = [
    ("Instrument Sans", include_str!("../../assets/fonts/OFL-InstrumentSans.txt")),
    ("JetBrains Mono", include_str!("../../assets/fonts/OFL-JetBrainsMono.txt")),
];

/// The logo mark, in the accent colour.
pub fn mark(size: f32, t: Tokens) -> Svg {
    svg().data(include_bytes!("../../assets/icon/foreground-small.svg")).size(px(size)).flex_none().text_color(t.accent)
}

/// The setup checks and what they check.
pub struct Checks {
    pub studio: Option<PathBuf>,
    /// A CLI that the person chose on the first-run card. There is no settings file to hold it before Start.
    pub claude: Option<PathBuf>,
    /// None: the checks run now.
    pub results: Option<Vec<Check>>,
    /// The number of the newest run.
    run: u64,
    first_run: bool,
    /// Why the last choice was not saved.
    pub error: Option<String>,
    /// The app that a new program restarts. None on the first-run card.
    pub app: Option<WeakEntity<Workspace>>,
    runner: Runner,
}

impl Checks {
    pub fn new(studio: Option<PathBuf>, first_run: bool, runner: Runner, cx: &mut Context<Self>) -> Checks {
        let mut this =
            Checks { studio, claude: None, results: None, run: 0, first_run, error: None, app: None, runner };
        this.check(cx);
        this
    }

    pub fn check(&mut self, cx: &mut Context<Self>) {
        self.run += 1;
        self.results = None;
        self.error = None;
        let run = self.run;
        let claude = self.claude.clone().unwrap_or_else(|| checks::claude_program(cx));
        let settings = SettingsStore::settings(cx).clone();
        let (studio, runner) = (self.studio.clone(), self.runner.clone());
        let work = cx.background_spawn(async move {
            let input = ChecksInput {
                claude_program: &claude.to_string_lossy(),
                studio: studio.as_deref(),
                agents: agent_counts(&settings, studio.as_deref()),
            };
            run_checks(&input, runner.as_ref())
        });
        cx.spawn(async move |this, cx| {
            let results = work.await;
            let _ = this.update(cx, |this, cx| this.finish(run, results, cx));
        })
        .detach();
        cx.notify();
    }

    /// An answer of an older run is dropped.
    fn finish(&mut self, run: u64, results: Vec<Check>, cx: &mut Context<Self>) {
        if run == self.run {
            self.results = Some(results);
            cx.notify();
        }
    }

    /// A run that is older than the newest one answers with no checks.
    #[cfg(test)]
    pub fn answer_of_old_run(&mut self, cx: &mut Context<Self>) {
        self.finish(self.run - 1, Vec::new(), cx);
        assert!(self.results.as_ref().is_some_and(|r| !r.is_empty()));
    }

    pub fn can_start(&self) -> bool {
        self.studio.is_some() && self.results.as_deref().is_some_and(checks::can_start) && !self.bad_agents()
    }

    /// The engine does not open with these agents.
    pub fn bad_agents(&self) -> bool {
        self.results.iter().flatten().any(|c| c.id == CheckId::Agents && c.state == CheckState::Bad)
    }

    /// Asks for a folder (the studio) or a file (the CLI), then runs the checks again.
    fn pick(&mut self, directory: bool, cx: &mut Context<Self>) {
        let options = PathPromptOptions { files: !directory, directories: directory, multiple: false, prompt: None };
        let rx = cx.prompt_for_paths(options);
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(mut paths))) = rx.await else { return };
            let Some(path) = paths.pop() else { return };
            let _ = this.update(cx, |this, cx| {
                if directory {
                    this.studio = Some(path);
                } else {
                    return this.use_claude(path, cx);
                }
                this.check(cx);
            });
        })
        .detach();
    }

    fn use_claude(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if self.first_run {
            self.claude = Some(path);
        } else {
            let app = self.app.as_ref().and_then(|ws| ws.upgrade());
            if let Some(why) = app.and_then(|ws| ws.read(cx).restart_block(cx)) {
                self.error = Some(why);
                return cx.notify();
            }
            let program = path.to_string_lossy().into_owned();
            if let Err(e) = SettingsStore::change(cx, |s| s.prefs.claude_program = program) {
                self.error = Some(e);
                return cx.notify();
            }
        }
        self.check(cx);
    }

    pub fn pick_studio(&mut self, cx: &mut Context<Self>) {
        self.pick(true, cx);
    }
}

impl Render for Checks {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        render_checks(self, Tokens::get(cx), cx)
    }
}

/// (all agents, the person's own agents), or the load error.
fn agent_counts(settings: &Settings, studio: Option<&Path>) -> Result<(usize, usize), String> {
    let failed = |e: String| format!("The agents could not be loaded: {e}. Check the agents folder, then check again.");
    if let Some(dir) = &settings.agents_dir {
        crate::agents::check_folder(dir).map_err(|why| match checks::is_refused(&why) {
            true => why,
            false => format!("Agents folder {}: {why}", dir.display()),
        })?;
    }
    let base = settings.agents().map_err(|e| failed(e.to_string()))?;
    // The check of the studio folder says that macOS refuses it.
    let own = studio.filter(|s| !sdp_core::refused(s)).map(|s| s.join("agents")).unwrap_or_default(); // an empty path is a folder that is not there
    let catalog = AgentCatalog::load(&base, &own).map_err(|e| failed(e.to_string()))?;
    let yours = catalog.agents.iter().filter(|a| a.source == AgentSource::Studio).count();
    Ok((catalog.agents.len(), yours))
}

/// The rows of the list: a good pair is 1 row, and a good studio folder has no row of its own.
fn rows(results: &[Check], chosen: bool) -> Vec<Check> {
    let mut rows: Vec<Check> = Vec::new();
    for check in results {
        let mut check = check.clone();
        if check.id == CheckId::StudioFolder {
            if check.state == CheckState::Good {
                continue;
            }
            if !chosen {
                check.state = CheckState::Info;
            }
        }
        if let Some(last) = rows.last_mut()
            && matches!(
                (last.id, check.id),
                (CheckId::Git, CheckId::GitIdentity) | (CheckId::ClaudeCli, CheckId::ClaudeSignIn)
            )
            && (last.state, check.state) == (CheckState::Good, CheckState::Good)
        {
            last.text = format!("{} · {}", last.text, check.text);
            continue;
        }
        rows.push(check);
    }
    rows
}

pub fn render_checks(checks: &Checks, t: Tokens, cx: &mut Context<Checks>) -> Div {
    let glyph = |mark: &'static str, color: Hsla| div().w(px(16.)).flex_none().text_color(color).child(mark);
    let mut list = v_flex().gap_1().text_sm();
    match &checks.results {
        None => {
            for _ in 0..4 {
                list = list.child(h_flex().gap_2().text_color(t.mute).child(glyph("–", t.mute)).child("Checking…"));
            }
        }
        Some(results) => {
            for check in rows(results, checks.studio.is_some()) {
                let (sign, sign_color, text_color) = match check.state {
                    CheckState::Good => ("✓", t.accent, t.ink),
                    CheckState::Info => ("–", t.mute, t.mute),
                    CheckState::Bad => ("✕", t.warn, t.warn),
                };
                let refused = checks::is_refused(&check.text);
                let fix = match check.id {
                    _ if refused => None,
                    CheckId::ClaudeCli if check.state == CheckState::Bad => Some(("choose-claude", "Choose…", false)),
                    CheckId::StudioFolder if check.state == CheckState::Bad && checks.first_run => {
                        Some(("choose-studio-again", "Choose folder…", true))
                    }
                    _ => None,
                };
                list = list.child(
                    h_flex()
                        .gap_2()
                        .items_start()
                        .child(glyph(sign, sign_color))
                        .child(with_commands(&format!("{:?}", check.id), &check.text, text_color, t))
                        .when(checks::needs_privacy(&check.text), |d| {
                            d.child(privacy_button(format!("privacy-{:?}", check.id)))
                        })
                        .when(refused, |d| {
                            d.child(
                                Button::new(SharedString::from(format!("try-again-{:?}", check.id)))
                                    .debug_selector(|| "try-again".to_string())
                                    .xsmall()
                                    .outline()
                                    .label("Try again")
                                    .on_click(cx.listener(|this, _, _, cx| this.check(cx))),
                            )
                        })
                        .children(fix.map(|(id, label, directory)| {
                            Button::new(id)
                                .xsmall()
                                .outline()
                                .label(label)
                                .on_click(cx.listener(move |this, _, _, cx| this.pick(directory, cx)))
                        })),
                );
            }
        }
    }
    list.children(checks.error.clone().map(|e| div().text_color(t.danger).child(e))).child(
        h_flex().pt_1().child(
            Button::new("check-again")
                .xsmall()
                .outline()
                .label("Check again")
                .on_click(cx.listener(|this, _, _, cx| this.check(cx))),
        ),
    )
}

/// Opens the place where the person lets the app use a folder.
pub fn privacy_button(id: String) -> Button {
    Button::new(SharedString::from(id))
        .debug_selector(|| "open-privacy".to_string())
        .xsmall()
        .outline()
        .label("Open System Settings")
        .accessibility_label("Open Files and Folders in System Settings")
        .on_click(|_, _, cx| cx.open_url(checks::PRIVACY_SETTINGS))
}

/// A part between backticks is a command: mono, with a button to copy it. `id` is for the buttons.
pub fn with_commands(id: &str, text: &str, color: Hsla, t: Tokens) -> Div {
    let parts = text.split('`').enumerate().map(|(i, part)| {
        if i % 2 == 0 {
            return div().min_w_0().text_color(color).child(part.trim().to_string()).into_any_element();
        }
        let command = part.to_string();
        h_flex()
            .gap_2()
            .min_w_0()
            .child(div().min_w_0().font_family(MONO).text_xs().text_color(t.ink).child(command.clone()))
            .child(
                Button::new(SharedString::from(format!("copy-{id}-{i}")))
                    .xsmall()
                    .outline()
                    .label("Copy")
                    .on_click(move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(command.clone()))),
            )
            .into_any_element()
    });
    h_flex().flex_1().min_w_0().flex_wrap().gap_1().children(parts)
}

/// Settings › About.
pub fn render_about(ws: &mut Workspace, t: Tokens, cx: &mut Context<Workspace>) -> AnyElement {
    let settings = SettingsStore::settings(cx);
    let folders = [
        ("Settings file", cx.global::<SettingsStore>().path().to_path_buf()),
        ("Agents", settings.agents_dir.clone().unwrap_or_else(crate::agents::default_dir)),
        ("Studio", settings.studio_repo.clone()),
    ];
    let studio = settings.studio_repo.clone();
    let head = h_flex()
        .gap_3()
        .child(mark(40., t))
        .child(
            v_flex()
                .flex_1()
                .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("AI-SDP"))
                .child(div().text_sm().text_color(t.mute).child(concat!("Version ", env!("CARGO_PKG_VERSION")))),
        )
        .child(Button::new("check-setup").small().outline().label("Check setup").on_click(cx.listener(
            move |ws, _, _, cx| {
                let studio = studio.clone();
                let app = cx.weak_entity();
                ws.checks = Some(cx.new(|cx| {
                    let runner = Arc::new(checks::SystemRunner::default());
                    let mut checks = Checks::new(Some(studio), false, runner, cx);
                    checks.app = Some(app);
                    checks
                }));
                cx.notify();
            },
        )));
    let folders = folders.into_iter().enumerate().map(|(i, (name, path))| {
        h_flex()
            .gap_3()
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(name)
                    .child(div().font_family(MONO).text_xs().text_color(t.mute).child(path.display().to_string())),
            )
            .child(
                Button::new(("show-folder", i))
                    .xsmall()
                    .outline()
                    .label("Show in Finder")
                    .on_click(move |_, _, cx| cx.reveal_path(&path)),
            )
    });
    let licences = LICENCES.map(|(font, text)| {
        v_flex()
            .gap_1()
            .child(format!("{font} (SIL Open Font License)"))
            .child(div().text_xs().text_color(t.mute).child(text))
    });
    let heading = |text: &'static str| div().pt_2().text_xs().text_color(t.mute).child(text);
    div()
        .id("about")
        .debug_selector(|| "about".to_string())
        .size_full()
        .overflow_y_scroll()
        .child(
            v_flex()
                .w_full()
                .max_w(px(760.))
                .mx_auto()
                .p_6()
                .gap_3()
                .text_sm()
                .child(head)
                .when_some(ws.checks.clone(), |d, checks| d.child(checks))
                .child(heading("Folders"))
                .children(folders)
                .child(heading("Licences"))
                .children(licences),
        )
        .into_any_element()
}

impl Workspace {
    /// A CLI that is missing or not signed in raises the alert; a good one removes it.
    pub fn check_claude(&mut self, runner: Runner, cx: &mut Context<Self>) {
        let claude = checks::claude_program(cx);
        // A new check drops the one before it, so an old answer cannot win.
        self.claude_check = Some(cx.spawn(async move |this, cx| {
            for last in [false, true] {
                let (claude, runner) = (claude.clone(), runner.clone());
                let work = cx.background_spawn(async move {
                    let claude = claude.to_string_lossy();
                    let input = ChecksInput { claude_program: &claude, studio: None, agents: Ok((0, 0)) };
                    run_checks(&input, runner.as_ref())
                });
                let results = work.await;
                let bad = results
                    .iter()
                    .find(|c| matches!(c.id, CheckId::ClaudeCli | CheckId::ClaudeSignIn) && c.state == CheckState::Bad);
                // The CLI works, but it gave no answer about the sign-in.
                let unknown = bad.is_none()
                    && results.iter().any(|c| c.id == CheckId::ClaudeSignIn && c.state == CheckState::Info);
                let bad = bad.map(|check| check.text.clone());
                let _ = this.update(cx, |ws, cx| {
                    match bad {
                        Some(text) => ws.alerts.raise(Alert {
                            id: AlertId::Claude,
                            text,
                            action: AlertAction::CheckAgain,
                            details: None,
                        }),
                        None if unknown && ws.alerts.iter().any(|a| a.text == checks::NOT_SIGNED_IN) => {}
                        None => ws.alerts.clear(AlertId::Claude),
                    }
                    cx.notify();
                });
                if last || !unknown {
                    return;
                }
                // Then 1 more time, with no word to the person.
                cx.background_executor().timer(Duration::from_secs(30)).await;
            }
        }));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui_kit::{AppContext as _, Entity, TestAppContext, VisualTestContext};

    use super::Checks;

    use crate::shell::alerts::AlertId;
    use crate::shell::checks::{CommandRunner, RunOutput};
    use crate::shell::store::SettingsStore;
    use crate::views::workspace::Workspace;

    /// A CLI that is there, and signed in, or not. It is never the real one.
    struct Cli(bool);

    /// A CLI with this answer to the question about the sign-in.
    struct SignIn(&'static str);

    impl CommandRunner for SignIn {
        fn run(&self, _: &str, args: &[&str]) -> Option<RunOutput> {
            let out = if args.contains(&"auth") { self.0 } else { "2.1.357" };
            Some(RunOutput { success: true, stdout: out.into() })
        }
    }

    impl CommandRunner for Cli {
        fn run(&self, _: &str, args: &[&str]) -> Option<RunOutput> {
            let out = if args.contains(&"auth") { r#"{"loggedIn": true}"# } else { "2.1.357" };
            self.0.then(|| RunOutput { success: true, stdout: out.into() })
        }
    }

    type Shown<'a> = (crate::test_util::TestEngine, Entity<Workspace>, &'a mut VisualTestContext);

    fn start(cx: &mut TestAppContext) -> Shown<'_> {
        let te = crate::test_util::test_engine();
        cx.update(|cx| {
            gpui_kit::init(cx);
            cx.set_global(SettingsStore::open(te.dir.path().join("settings.toml")).0);
        });
        let engine = te.engine.clone();
        let (ws, cx) = cx.add_window_view(|window, cx| Workspace::new(engine, window, cx));
        (te, ws, cx)
    }

    fn claude_alerts(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> usize {
        cx.run_until_parked();
        ws.read_with(cx, |ws, _| ws.alerts.iter().filter(|a| a.id == AlertId::Claude).count())
    }

    #[gpui_kit::test]
    fn the_claude_alert_comes_and_goes(cx: &mut TestAppContext) {
        let (_te, ws, cx) = start(cx);
        for (there, alerts) in [(false, 1), (true, 0)] {
            ws.update(cx, |ws, cx| ws.check_claude(Arc::new(Cli(there)), cx));
            assert_eq!(claude_alerts(&ws, cx), alerts);
        }
    }

    #[gpui_kit::test]
    fn a_program_that_is_not_saved_says_why(cx: &mut TestAppContext) {
        let (te, _ws, cx) = start(cx);
        std::fs::create_dir(te.dir.path().join("settings.toml")).unwrap();
        let checks = cx.new(|cx| Checks::new(None, false, Arc::new(Cli(false)), cx));
        checks.update(cx, |c, cx| c.use_claude("/opt/claude".into(), cx));
        cx.run_until_parked();
        checks.read_with(cx, |c, _| assert!(c.error.as_ref().unwrap().contains("could not be saved")));
    }

    #[gpui_kit::test]
    fn a_program_from_the_card_waits_for_the_draft(cx: &mut TestAppContext) {
        let (te, ws, cx) = start(cx);
        let config = sdp_core::ProjectConfig::new("Acme CRM", "Acme", sdp_core::Track::Fixed);
        te.engine.create_project(config).unwrap();
        ws.update(cx, |ws, cx| {
            ws.apply_updates(vec![sdp_agents::EngineUpdate::ProjectsChanged], cx);
            ws.select("acme-crm".into(), sdp_core::StageKind::Discuss, cx);
        });
        cx.run_until_parked();
        let composer = ws.read_with(cx, |ws, _| ws.composer.clone());
        cx.update(|window, cx| composer.update(cx, |c, cx| c.set_text("my draft", window, cx)));
        let checks = cx.new(|cx| {
            let mut checks = Checks::new(None, false, Arc::new(Cli(false)), cx);
            checks.app = Some(ws.downgrade());
            checks
        });
        checks.update(cx, |c, cx| c.use_claude("/opt/claude".into(), cx));
        checks.read_with(cx, |c, _| assert!(c.error.as_ref().unwrap().contains("Send or clear the draft")));
        cx.update(|_, cx| assert_eq!(SettingsStore::settings(cx).prefs.claude_program, "claude"));
    }

    #[gpui_kit::test]
    fn a_new_program_is_checked_at_once(cx: &mut TestAppContext) {
        let (_te, ws, cx) = start(cx);
        /// Only the new program is there.
        struct OnlyNew;
        impl CommandRunner for OnlyNew {
            fn run(&self, program: &str, args: &[&str]) -> Option<RunOutput> {
                Cli(program == "/opt/new-claude").run(program, args)
            }
        }
        ws.update(cx, |ws, cx| ws.watch_settings(Arc::new(OnlyNew), cx));
        assert_eq!(claude_alerts(&ws, cx), 1);
        cx.update(|_, cx| SettingsStore::change(cx, |s| s.prefs.claude_program = "/opt/new-claude".into())).unwrap();
        assert_eq!(claude_alerts(&ws, cx), 0);
    }

    #[gpui_kit::test(iterations = 30)]
    fn the_newest_claude_check_wins(cx: &mut TestAppContext) {
        let (_te, ws, cx) = start(cx);
        ws.update(cx, |ws, cx| {
            ws.check_claude(Arc::new(Cli(false)), cx);
            ws.check_claude(Arc::new(Cli(true)), cx);
        });
        assert_eq!(claude_alerts(&ws, cx), 0);
    }

    /// The CLI gives no answer about the sign-in at first. The app asks 1 more time and says nothing about it.
    #[gpui_kit::test]
    fn an_unknown_sign_in_is_checked_1_more_time(cx: &mut TestAppContext) {
        use std::sync::atomic::{AtomicUsize, Ordering};
        /// The answers to the question about the sign-in, in order. Then none.
        struct Later(AtomicUsize, &'static [&'static str]);
        impl CommandRunner for Later {
            fn run(&self, program: &str, args: &[&str]) -> Option<RunOutput> {
                let n = if args.contains(&"auth") { self.0.fetch_add(1, Ordering::SeqCst) } else { 0 };
                SignIn(self.1.get(n).copied().unwrap_or("no answer")).run(program, args)
            }
        }
        let (_te, ws, cx) = start(cx);
        let cases: [(&'static [&'static str], usize, usize); 3] =
            [(&["", r#"{"loggedIn": false}"#], 2, 1), (&[r#"{"loggedIn": true}"#], 1, 0), (&[], 2, 0)];
        for (answers, asked, alerts) in cases {
            let cli = Arc::new(Later(AtomicUsize::new(0), answers));
            ws.update(cx, |ws, cx| ws.check_claude(cli.clone(), cx));
            assert_eq!((claude_alerts(&ws, cx), cli.0.load(Ordering::SeqCst)), (0, 1));
            cx.executor().advance_clock(std::time::Duration::from_secs(29));
            assert_eq!((claude_alerts(&ws, cx), cli.0.load(Ordering::SeqCst)), (0, 1), "not yet");
            for _ in 0..3 {
                cx.executor().advance_clock(std::time::Duration::from_secs(31));
                assert_eq!((claude_alerts(&ws, cx), cli.0.load(Ordering::SeqCst)), (alerts, asked), "{answers:?}");
            }
            ws.update(cx, |ws, _| ws.alerts.clear(AlertId::Claude));
        }
    }

    #[gpui_kit::test]
    fn an_unknown_sign_in_keeps_the_sign_in_alert(cx: &mut TestAppContext) {
        let (_te, ws, cx) = start(cx);
        let check = |answer, cx: &mut VisualTestContext| {
            ws.update(cx, |ws, cx| ws.check_claude(Arc::new(SignIn(answer)), cx));
            claude_alerts(&ws, cx)
        };
        assert_eq!(check("not json", cx), 0);
        assert_eq!(check(r#"{"loggedIn": false}"#, cx), 1);
        assert_eq!(check("not json", cx), 1);
        assert_eq!(check(r#"{"loggedIn": true}"#, cx), 0);
        // The CLI was not there; now it is.
        ws.update(cx, |ws, cx| ws.check_claude(Arc::new(Cli(false)), cx));
        assert_eq!(claude_alerts(&ws, cx), 1);
        assert_eq!(check("not json", cx), 0);
    }
}
