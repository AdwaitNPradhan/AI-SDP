//! First run: choose the studio repo and pass the setup checks. The agents ship with the app.

use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::*;

use crate::pages::about::{Checks, Runner, mark};
use crate::shell::deliver::{Deliver, MacOs, Permission};
use crate::shell::store::SettingsStore;
use crate::theme::{MONO, Tokens};

/// The settings hold the chosen studio.
pub struct SetupDone;

pub struct SetupView {
    checks: Entity<Checks>,
    error: Option<String>,
    deliver: Rc<dyn Deliver>,
    permission: Permission,
    /// The person used the row of the notifications, so the app shows no hint about them later.
    asked: bool,
    _subs: [Subscription; 2],
}

impl EventEmitter<SetupDone> for SetupView {}

impl SetupView {
    /// `studio`: the saved folder, when there is one.
    pub fn new(
        error: Option<String>,
        studio: Option<PathBuf>,
        runner: Runner,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> SetupView {
        let checks = cx.new(|cx| Checks::new(studio, true, runner, cx));
        let mut seen = checks.read(cx).studio.clone();
        let sub = cx.observe(&checks, move |this, checks, cx| {
            let studio = &checks.read(cx).studio;
            // The error was about the folder before.
            if *studio != seen {
                seen = studio.clone();
                this.error = None;
            }
            cx.notify();
        });
        // The person can come back from System Settings.
        let back = cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() {
                this.read_permission(false, cx);
            }
        });
        let deliver = Rc::new(MacOs);
        let mut view =
            SetupView { checks, error, deliver, permission: Permission::Unknown, asked: false, _subs: [sub, back] };
        view.read_permission(false, cx);
        view
    }

    /// `ask`: the person clicked "Allow notifications". Only then macOS can open its dialog.
    fn read_permission(&mut self, ask: bool, cx: &mut Context<Self>) {
        self.asked |= ask;
        let answer = self.deliver.permission(ask, cx);
        cx.spawn(async move |this, cx| {
            let permission = answer.await;
            let _ = this.update(cx, |this, cx| {
                this.permission = permission;
                cx.notify();
            });
        })
        .detach();
    }

    /// What the row of the notifications says. None: it has the button.
    fn notes_text(&self) -> Option<&'static str> {
        match self.permission {
            _ if !self.deliver.bundled() => Some("Needs the installed app."),
            Permission::Unknown => Some("Checking…"),
            Permission::NotAsked => None,
            Permission::Refused => Some("Off. Turn them on in System Settings › Notifications › AI-SDP."),
            Permission::Allowed => Some("Notifications are on."),
        }
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        if self.checks.read(cx).can_start() {
            self.open(false, cx);
        }
    }

    /// Saves the choices of the card, then the app opens. `bundled`: it forgets the saved agents folder.
    fn open(&mut self, bundled: bool, cx: &mut Context<Self>) {
        let checks = self.checks.read(cx);
        let studio = checks.studio.clone();
        let ready = studio.is_some();
        let asked = self.asked;
        let claude = checks.claude.as_ref().map(|p| p.to_string_lossy().into_owned());
        let saved = SettingsStore::change(cx, |s| {
            if let Some(studio) = studio {
                s.studio_repo = studio;
            }
            s.prefs.notes_hint_done |= asked;
            if bundled {
                s.agents_dir = None;
            }
            if let Some(claude) = claude {
                s.prefs.claude_program = claude;
            }
        });
        match saved {
            Ok(()) if ready => cx.emit(SetupDone),
            // The card still needs a studio folder.
            Ok(()) => self.checks.update(cx, |checks, cx| checks.check(cx)),
            Err(e) => {
                self.error = Some(e);
                cx.notify();
            }
        }
    }
}

impl Render for SetupView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Tokens::get(cx);
        let checks = self.checks.read(cx);
        let ready = checks.can_start();
        // The way out of an agents folder that stops each start.
        let way_out = checks.bad_agents().then(|| {
            let button = match SettingsStore::settings(cx).agents_dir {
                Some(_) => Button::new("use-bundled")
                    .debug_selector(|| "use-bundled".to_string())
                    .label("Use the bundled agents")
                    .on_click(cx.listener(|this, _, _, cx| this.open(true, cx))),
                // The app's own copy: the person takes the bad file out, then checks again.
                None => Button::new("show-agents")
                    .label("Show in Finder")
                    .accessibility_label("Show the agents folder in Finder")
                    .on_click(|_, _, cx| cx.reveal_path(&crate::agents::default_dir())),
            };
            h_flex().child(button.small().outline())
        });
        let shown = checks.studio.as_ref().map_or("No folder chosen".to_string(), |p| p.display().to_string());
        let folder = h_flex()
            .gap_3()
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child("Folder for your projects")
                    .child(div().text_xs().text_color(t.mute).child("AI-SDP keeps plans and chats there, in git."))
                    .child(div().id("studio-path").pt_1().font_family(MONO).text_xs().child(shown)),
            )
            .child(
                Button::new("pick-studio")
                    .small()
                    .outline()
                    .label("Choose folder…")
                    .on_click(cx.listener(|this, _, _, cx| this.checks.update(cx, |c, cx| c.pick_studio(cx)))),
            );
        let notes = match self.notes_text() {
            Some(text) => div().text_xs().text_color(t.mute).child(text).into_any_element(),
            None => Button::new("allow-notes")
                .debug_selector(|| "allow-notes".to_string())
                .small()
                .outline()
                .label("Allow notifications")
                .on_click(cx.listener(|this, _, _, cx| this.read_permission(true, cx)))
                .into_any_element(),
        };
        let notes =
            h_flex().gap_3().child(div().flex_1().min_w_0().child("Tell me when work waits on me")).child(notes);
        let card = v_flex()
            .w(px(560.))
            .m_auto()
            .gap_4()
            .p_6()
            .rounded(t.radius_card)
            .border_1()
            .border_color(t.line)
            .bg(t.card)
            .text_sm()
            .child(
                h_flex()
                    .gap_2()
                    .child(mark(28., t))
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Welcome to AI-SDP")),
            )
            .child(folder)
            .child(self.checks.clone())
            .children(way_out)
            .child(notes)
            .children(self.error.clone().map(|e| div().text_color(t.danger).child(e)))
            .child(
                v_flex().items_end().child(
                    Button::new("save-settings")
                        .primary()
                        .label("Start")
                        .disabled(!ready)
                        .on_click(cx.listener(|this, _, _, cx| this.save(cx))),
                ),
            );
        div().id("setup").flex().size_full().overflow_y_scroll().bg(t.bg).text_color(t.ink).child(card)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::path::Path;
    use std::sync::{Arc, Mutex};

    use gpui_kit::{Entity, TestAppContext, VisualTestContext};

    use super::SetupView;
    use crate::settings::Settings;
    use crate::shell::checks::{Check, CheckId, CheckState, CommandRunner, RunOutput};
    use crate::shell::pages::Page;
    use crate::shell::prefs::ThemeChoice;
    use crate::shell::store::{Loaded, SettingsStore};
    use crate::{AppRoot, Screen};

    /// Answers by the program name and its arguments, without `-C <folder>`.
    struct Fake(Mutex<HashMap<String, String>>);

    impl Fake {
        fn good() -> Arc<Fake> {
            let rows = [
                ("git --version", "git version 2.54.0"),
                ("git config user.name", "Test Person"),
                ("git config user.email", "person@example.invalid"),
                ("claude --version", "2.1.357 (Claude Code)"),
                ("claude auth status --json", r#"{"loggedIn": true}"#),
            ];
            Arc::new(Fake(Mutex::new(rows.map(|(k, v)| (k.to_string(), v.to_string())).into())))
        }

        fn set(&self, key: &str, answer: Option<&str>) {
            let mut rows = self.0.lock().unwrap();
            match answer {
                Some(answer) => rows.insert(key.into(), answer.into()),
                None => rows.remove(key),
            };
        }
    }

    impl CommandRunner for Fake {
        fn run(&self, program: &str, args: &[&str]) -> Option<RunOutput> {
            let args = if args.first() == Some(&"-C") { &args[2..] } else { args };
            let name = Path::new(program).file_name()?.to_str()?;
            let key = std::iter::once(name).chain(args.iter().copied()).collect::<Vec<_>>().join(" ");
            let rows = self.0.lock().unwrap();
            rows.get(&key).map(|out| RunOutput { success: true, stdout: out.clone() })
        }
    }

    /// Settings in a temp folder. Its agents folder keeps the checks away from the real data folder.
    fn settings(cx: &mut TestAppContext) -> (tempfile::TempDir, Settings) {
        let d = tempfile::tempdir().unwrap();
        let agents = d.path().join("agents");
        std::fs::create_dir(&agents).unwrap();
        std::fs::write(agents.join("a.md"), "---\nname: a\ndescription: Test.\n---\nYou are a.\n").unwrap();
        let (mut store, _) = SettingsStore::open(d.path().join("settings.toml"));
        store.settings.agents_dir = Some(agents);
        let settings = store.settings.clone();
        cx.update(|cx| {
            gpui_kit::init(cx);
            cx.set_global(store);
        });
        (d, settings)
    }

    type Shown<'a> = (Entity<SetupView>, &'a mut VisualTestContext);

    fn view<'a>(fake: &Arc<Fake>, studio: &Path, cx: &'a mut TestAppContext) -> Shown<'a> {
        let (fake, studio) = (fake.clone(), studio.to_path_buf());
        cx.add_window_view(|window, cx| SetupView::new(None, Some(studio), fake, window, cx))
    }

    fn ready(view: &Entity<SetupView>, cx: &mut VisualTestContext) -> bool {
        view.read_with(cx, |v, cx| v.checks.read(cx).can_start())
    }

    fn check(view: &Entity<SetupView>, id: CheckId, cx: &mut VisualTestContext) -> Check {
        view.read_with(cx, |v, cx| {
            v.checks.read(cx).results.as_ref().unwrap().iter().find(|c| c.id == id).unwrap().clone()
        })
    }

    #[gpui_kit::test]
    fn start_is_off_until_the_checks_pass(cx: &mut TestAppContext) {
        let (d, _) = settings(cx);
        let fake = Fake::good();
        let (view, cx) = cx.add_window_view(|window, cx| {
            let view = SetupView::new(None, Some(d.path().to_path_buf()), fake, window, cx);
            assert!(view.checks.read(cx).results.is_none() && !view.checks.read(cx).can_start());
            view
        });
        cx.run_until_parked();
        assert!(ready(&view, cx));
        assert_eq!(check(&view, CheckId::Agents, cx).text, "1 agents, 0 yours");
    }

    #[gpui_kit::test]
    fn macos_asks_only_after_the_click(cx: &mut TestAppContext) {
        use crate::shell::deliver::{Permission, fake::Fake as MacOs};
        let (d, _) = settings(cx);
        let (view, cx) = view(&Fake::good(), d.path(), cx);
        cx.run_until_parked();
        view.read_with(cx, |v, _| assert_eq!(v.notes_text(), Some("Needs the installed app.")));
        assert!(cx.debug_bounds("allow-notes").is_none());
        for (answer, text) in [(Permission::Allowed, "are on"), (Permission::Refused, "System Settings")] {
            let macos = MacOs::new(true, Permission::NotAsked, answer);
            view.update(cx, |v, cx| {
                v.deliver = macos.clone();
                v.read_permission(false, cx);
            });
            cx.run_until_parked();
            assert_eq!(macos.asked.get(), 0);
            let button = cx.debug_bounds("allow-notes").expect("the button");
            cx.simulate_click(button.center(), Default::default());
            cx.run_until_parked();
            assert_eq!(macos.asked.get(), 1);
            view.read_with(cx, |v, _| assert!(v.notes_text().unwrap().contains(text)));
            // The person changes it in System Settings and comes back.
            macos.permission.set(Permission::Allowed);
            cx.deactivate_window();
            cx.update(|window, _| window.activate_window());
            cx.run_until_parked();
            view.read_with(cx, |v, _| assert_eq!(v.notes_text(), Some("Notifications are on.")));
        }
        // The hint in the app is for a person who did not use this row.
        view.update(cx, |v, cx| v.open(false, cx));
        cx.update(|_, cx| assert!(SettingsStore::settings(cx).prefs.notes_hint_done));
    }

    #[gpui_kit::test]
    fn a_missing_git_name_blocks_start_and_shows_the_command(cx: &mut TestAppContext) {
        let (d, _) = settings(cx);
        let fake = Fake::good();
        fake.set("git config user.name", None);
        let (view, cx) = view(&fake, d.path(), cx);
        cx.run_until_parked();
        assert!(!ready(&view, cx));
        let identity = check(&view, CheckId::GitIdentity, cx);
        assert_eq!(identity.text, "Set your name: `git config --global user.name \"Your Name\"`");
    }

    #[gpui_kit::test]
    fn not_signed_in_does_not_block_start(cx: &mut TestAppContext) {
        let (d, _) = settings(cx);
        let fake = Fake::good();
        fake.set("claude auth status --json", Some(r#"{"loggedIn": false}"#));
        let (view, cx) = view(&fake, d.path(), cx);
        cx.run_until_parked();
        assert_eq!(check(&view, CheckId::ClaudeSignIn, cx).state, CheckState::Bad);
        assert!(ready(&view, cx));
    }

    #[gpui_kit::test]
    fn a_missing_studio_folder_shows_its_path_and_makes_no_folder(cx: &mut TestAppContext) {
        let (d, mut s) = settings(cx);
        let missing = d.path().join("gone");
        s.studio_repo = missing.clone();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let handle = rt.handle().clone();
        let loaded = Loaded::Read { settings: s, problems: vec![] };
        let (root, cx) = cx.add_window_view(|window, cx| AppRoot::new(handle, Fake::good(), loaded, window, cx));
        cx.run_until_parked();
        // No engine: the card is on the screen.
        let view = root.read_with(cx, |root, _| match &root.screen {
            Screen::Setup(view) => view.clone(),
            _ => panic!("not the first-run card"),
        });
        let text =
            format!("The studio folder {} is not there. Choose it again, or choose another folder.", missing.display());
        assert_eq!(check(&view, CheckId::StudioFolder, cx).text, text);
        assert!(!ready(&view, cx) && !missing.exists());
    }

    /// The window with the settings of `text`, on the studio and the agents of a test engine.
    fn app<'a>(
        te: &crate::test_util::TestEngine,
        text: &str,
        cx: &'a mut TestAppContext,
    ) -> (Entity<AppRoot>, &'a mut VisualTestContext) {
        let path = te.dir.path().join("settings.toml");
        std::fs::write(&path, text.replace("DIR", te.dir.path().to_str().unwrap())).unwrap();
        let (store, loaded) = SettingsStore::open(path);
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::views::workspace::bind_keys(cx);
            cx.set_global(store);
        });
        let handle = te._rt.handle().clone();
        cx.add_window_view(|window, cx| AppRoot::new(handle, Fake::good(), loaded, window, cx))
    }

    const STUDIO: &str = "agents_dir = \"DIR/agents\"\nstudio_repo = \"DIR/studio\"\n";

    fn click(selector: &'static str, cx: &mut VisualTestContext) {
        let bounds = cx.debug_bounds(selector).unwrap_or_else(|| panic!("no {selector}"));
        cx.simulate_click(bounds.center(), Default::default());
        cx.run_until_parked();
    }

    fn card(root: &Entity<AppRoot>, cx: &mut VisualTestContext) -> Entity<SetupView> {
        root.read_with(cx, |root, _| match &root.screen {
            Screen::Setup(view) => view.clone(),
            _ => panic!("not the first-run card"),
        })
    }

    /// "Don't Allow": the card keeps the folder, says what to do, and opens the same studio after the change.
    #[gpui_kit::test]
    fn a_refused_studio_has_a_way_back(cx: &mut TestAppContext) {
        let te = crate::test_util::test_engine();
        te.engine.create_project(sdp_core::ProjectConfig::new("Acme CRM", "A", sdp_core::Track::Fixed)).unwrap();
        let studio = te.dir.path().join("studio");
        let closed = crate::test_util::Closed::new(&studio);
        let (root, cx) = app(&te, STUDIO, cx);
        cx.run_until_parked();
        let view = card(&root, cx);
        let text = check(&view, CheckId::StudioFolder, cx).text;
        assert!(text.starts_with("AI-SDP has no right to use this folder: "), "{text}");
        assert!(text.contains(studio.to_str().unwrap()));
        assert_eq!(check(&view, CheckId::Agents, cx).state, CheckState::Good, "the agents are not the problem");
        view.read_with(cx, |v, _| assert_eq!(v.error, None));
        assert!(!ready(&view, cx) && cx.debug_bounds("use-bundled").is_none());
        assert_eq!(cx.opened_url(), None, "only a click opens System Settings");
        assert!(cx.debug_bounds("open-privacy").is_none(), "a switch does not change the rights of a folder");
        // "Don't Allow" gives another error, which a test cannot make.
        view.update(cx, |v, cx| {
            v.checks.update(cx, |checks, cx| {
                let row = checks.results.as_mut().unwrap().iter_mut().find(|c| c.id == CheckId::StudioFolder).unwrap();
                row.text = crate::shell::checks::refused_text(&studio, None, true);
                cx.notify();
            })
        });
        cx.run_until_parked();
        click("open-privacy", cx);
        assert!(cx.opened_url().unwrap().ends_with("?Privacy_FilesAndFolders"));
        click("try-again", cx);
        assert!(!ready(&view, cx));
        drop(closed);
        click("try-again", cx);
        assert!(ready(&view, cx) && cx.debug_bounds("open-privacy").is_none());
        view.update(cx, |v, cx| v.save(cx));
        cx.run_until_parked();
        root.read_with(cx, |root, cx| match &root.screen {
            Screen::Work(ws) => assert_eq!(ws.read(cx).projects.len(), 1),
            _ => panic!("the studio is not open"),
        });
    }

    #[gpui_kit::test]
    fn a_refused_agents_folder_says_so(cx: &mut TestAppContext) {
        let te = crate::test_util::test_engine();
        let _closed = crate::test_util::Closed::new(&te.dir.path().join("agents"));
        let (root, cx) = app(&te, STUDIO, cx);
        cx.run_until_parked();
        let text = check(&card(&root, cx), CheckId::Agents, cx).text;
        assert!(text.starts_with("AI-SDP has no right to use this folder: "), "{text}");
        assert!(cx.debug_bounds("try-again").is_some() && cx.debug_bounds("use-bundled").is_some());
    }

    /// The card says what is wrong with the saved agents folder, and 1 click removes the setting.
    #[gpui_kit::test]
    fn a_bad_agents_folder_has_a_way_out(cx: &mut TestAppContext) {
        let te = crate::test_util::test_engine();
        std::fs::write(te.dir.path().join("agents/bad.md"), b"---\nname: \xff\n---\nx\n").unwrap();
        let (root, cx) = app(&te, STUDIO, cx);
        cx.run_until_parked();
        let view = root.read_with(cx, |root, _| match &root.screen {
            Screen::Setup(view) => view.clone(),
            _ => panic!("not the first-run card"),
        });
        let text = check(&view, CheckId::Agents, cx).text;
        assert!(text.contains("agents: ") && text.contains("bad.md: it is not UTF-8 text"), "{text}");
        assert!(!ready(&view, cx), "Start would open this card again");
    }

    #[gpui_kit::test]
    fn the_bundled_agents_button_removes_the_setting_and_starts(cx: &mut TestAppContext) {
        for gone in [false, true] {
            let (d, _) = settings(cx);
            let agents = d.path().join("agents");
            std::fs::remove_file(agents.join("a.md")).unwrap();
            let why = if gone { "No such file" } else { "This folder has no agent files." };
            if gone {
                std::fs::remove_dir(&agents).unwrap();
            }
            let (view, cx) = view(&Fake::good(), d.path(), cx);
            cx.run_until_parked();
            assert!(check(&view, CheckId::Agents, cx).text.contains(why));
            let done = std::rc::Rc::new(std::cell::Cell::new(0));
            let seen = done.clone();
            cx.update(|_, cx| cx.subscribe(&view, move |_, _: &super::SetupDone, _| seen.set(seen.get() + 1)).detach());
            let button = cx.debug_bounds("use-bundled").expect("the button");
            cx.simulate_click(button.center(), Default::default());
            cx.run_until_parked();
            assert_eq!(done.get(), 1);
            cx.update(|_, cx| {
                let s = SettingsStore::settings(cx);
                assert_eq!((s.agents_dir.as_ref(), s.studio_repo.as_path()), (None, d.path()));
            });
        }
    }

    #[gpui_kit::test]
    fn a_bad_key_shows_the_alert_and_then_the_copy(cx: &mut TestAppContext) {
        let te = crate::test_util::test_engine();
        let (root, cx) = app(&te, &format!("{STUDIO}theme = \"sepia\"\n"), cx);
        cx.run_until_parked();
        let ws = root.read_with(cx, |root, _| match &root.screen {
            Screen::Work(ws) => ws.clone(),
            _ => panic!("not the workspace"),
        });
        let texts = |cx: &mut VisualTestContext| {
            cx.run_until_parked();
            ws.read_with(cx, |ws, _| ws.alerts.iter().map(|a| a.text.clone()).collect::<Vec<_>>())
        };
        assert_eq!(texts(cx), ["Some settings could not be read. The defaults are used for them."]);
        cx.update(|_, cx| SettingsStore::change(cx, |s| s.prefs.theme = ThemeChoice::Dark)).unwrap();
        assert_eq!(texts(cx), ["Some settings could not be read. The old file is kept as settings.toml.bak."]);
    }

    #[gpui_kit::test]
    fn the_page_keys_work_from_the_top_bar(cx: &mut TestAppContext) {
        let te = crate::test_util::test_engine();
        let (root, cx) = app(&te, STUDIO, cx);
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.blur(cx);
            window.focus_next(cx);
            let Screen::Work(ws) = &root.read(cx).screen else { panic!("not the workspace") };
            assert!(!ws.read(cx).has_focus(window, cx), "the focus is on the mark");
        });
        cx.simulate_keystrokes("cmd-3");
        root.read_with(cx, |root, cx| {
            let Screen::Work(ws) = &root.screen else { panic!("not the workspace") };
            assert_eq!(ws.read(cx).page, Page::Agents);
        });
        // Now the focus is in the page: a key must not act 2 times.
        cx.run_until_parked();
        cx.simulate_keystrokes("cmd-/");
        root.read_with(cx, |root, cx| {
            let Screen::Work(ws) = &root.screen else { panic!("not the workspace") };
            assert!(ws.read(cx).sheet_open);
        });
    }

    #[gpui_kit::test]
    fn check_again_reads_new_results(cx: &mut TestAppContext) {
        let (d, _) = settings(cx);
        let fake = Fake::good();
        fake.set("git --version", None);
        let (view, cx) = view(&fake, d.path(), cx);
        cx.run_until_parked();
        assert!(!ready(&view, cx));
        fake.set("git --version", Some("git version 2.54.0"));
        view.update(cx, |v, cx| v.checks.update(cx, |c, cx| c.check(cx)));
        assert!(!ready(&view, cx), "off while the checks run");
        cx.run_until_parked();
        assert!(ready(&view, cx));
    }

    #[gpui_kit::test]
    fn a_late_answer_of_an_old_check_is_ignored(cx: &mut TestAppContext) {
        let (d, _) = settings(cx);
        let (view, cx) = view(&Fake::good(), d.path(), cx);
        cx.run_until_parked();
        view.update(cx, |v, cx| v.checks.update(cx, |c, cx| c.answer_of_old_run(cx)));
        assert!(ready(&view, cx));
    }
}
