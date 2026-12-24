//! Problems of the app that the person must fix, and the line that shows the most important one.

use crate::shell::checks::{SystemRunner, needs_privacy, refused_text};
use std::path::{Path, PathBuf};

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sdp_agents::{EngineProblem, PushProblem};

use super::pages::{Page, SettingsSection};
use super::store::SettingsStore;
use crate::pages::about::{Runner, privacy_button, with_commands};
use crate::theme::Tokens;
use crate::views::workspace::Workspace;

/// In order of importance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlertId {
    /// The cause of most other problems.
    StudioFolder,
    Push,
    GitIdentity,
    Claude,
    SettingsFile,
    StudioFile,
    Limit,
    Budget,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AlertAction {
    AddRemote,
    Copy(String),
    ShowFile(PathBuf),
    OpenSettings(SettingsSection),
    CheckAgain,
    /// The app cannot use the studio folder.
    ReadAgain,
    None,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alert {
    pub id: AlertId,
    pub text: String,
    pub action: AlertAction,
    pub details: Option<String>,
}

#[derive(Debug, Default)]
pub struct Alerts {
    /// Sorted by id.
    open: Vec<Alert>,
    /// What the person closed; the same text does not come back until the alert is cleared.
    closed: Vec<(AlertId, String)>,
}

impl Alerts {
    pub fn raise(&mut self, alert: Alert) {
        if self.closed.iter().any(|(id, text)| *id == alert.id && *text == alert.text) {
            return;
        }
        self.clear(alert.id);
        let at = self.open.partition_point(|a| a.id < alert.id);
        self.open.insert(at, alert);
    }

    /// The problem is gone.
    pub fn clear(&mut self, id: AlertId) {
        self.open.retain(|a| a.id != id);
        self.closed.retain(|(closed, _)| *closed != id);
    }

    /// The person does not want to see it.
    pub fn close(&mut self, id: AlertId) {
        if let Some(at) = self.open.iter().position(|a| a.id == id) {
            let alert = self.open.remove(at);
            self.closed.push((id, alert.text));
        }
    }

    pub fn first(&self) -> Option<&Alert> {
        self.open.first()
    }

    pub fn is_empty(&self) -> bool {
        self.open.is_empty()
    }

    pub fn len(&self) -> usize {
        self.open.len()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Alert> {
        self.open.iter()
    }
}

impl Workspace {
    /// Keeps the alerts of the settings file and of the Claude CLI in step with the settings.
    pub fn watch_settings(&mut self, runner: Runner, cx: &mut Context<Self>) {
        self.runner = Some(runner.clone());
        let mut program = SettingsStore::settings(cx).prefs.claude_program.clone();
        self.check_claude(runner.clone(), cx);
        self.show_settings_problems(cx);
        cx.observe_global::<SettingsStore>(move |ws, cx| {
            ws.show_settings_problems(cx);
            let now = &SettingsStore::settings(cx).prefs.claude_program;
            if *now != program {
                program = now.clone();
                ws.check_claude(runner.clone(), cx);
            }
            cx.notify();
        })
        .detach();
    }

    /// After each read of Home: it reads the whole studio, so it knows when macOS refuses the folder, and when not.
    pub fn watch_folder(&mut self, cx: &mut Context<Self>) {
        let (refused, by_macos) = (self.home.read(cx).refused, self.home.read(cx).by_macos);
        if refused == self.folder_refused {
            return;
        }
        self.folder_refused = refused;
        if refused {
            let text = refused_text(self.engine.studio_root(), dirs::home_dir().as_deref(), by_macos);
            let action = AlertAction::ReadAgain;
            return self.alerts.raise(Alert { id: AlertId::StudioFolder, text, action, details: None });
        }
        self.alerts.clear(AlertId::StudioFolder);
        self.read_again(cx);
    }

    fn show_settings_problems(&mut self, cx: &App) {
        let store = cx.global::<SettingsStore>();
        if store.problems.is_empty() && store.copy.is_none() {
            return self.alerts.clear(AlertId::SettingsFile);
        }
        let mut text = "Some settings could not be read.".to_string();
        if !store.problems.is_empty() {
            text += " The defaults are used for them.";
        }
        if let Some(name) = store.copy.as_ref().and_then(|copy| copy.file_name()) {
            text += &format!(" The old file is kept as {}.", name.display());
        }
        self.alerts.raise(Alert {
            id: AlertId::SettingsFile,
            text,
            action: AlertAction::ShowFile(store.path().to_path_buf()),
            details: (!store.problems.is_empty()).then(|| store.problems.join(", ")),
        });
    }
}

/// A push that failed.
pub fn push_alert(problem: &PushProblem, studio: &Path) -> Alert {
    let command = |rest: &str| format!("git -C {} {rest}", shell_word(studio));
    let run = |text: &str, command: String| (format!("{text}: `{command}`"), AlertAction::Copy(command));
    let (text, action) = match problem {
        PushProblem::NoRemote => ("The studio repo has no remote.".to_string(), AlertAction::AddRemote),
        PushProblem::SignIn => {
            run("Git could not sign in to the remote. Run this once in a terminal", command("push -u origin HEAD"))
        }
        PushProblem::Behind => {
            run("The remote has changes that you do not have. Run this in a terminal", command("pull --rebase"))
        }
        PushProblem::Timeout => (
            "The remote did not answer in 60 seconds. Check the network, then push again.".to_string(),
            AlertAction::None,
        ),
        PushProblem::Other(line) => (format!("Push failed: {}", no_command(line)), AlertAction::None),
    };
    Alert { id: AlertId::Push, text, action, details: None }
}

/// A problem that the engine reports.
pub fn engine_alert(problem: EngineProblem, studio: &Path) -> Alert {
    match problem {
        EngineProblem::GitIdentity => Alert {
            id: AlertId::GitIdentity,
            text: "Git needs your name and email before AI-SDP can save.".into(),
            action: AlertAction::Copy(
                "git config --global user.name \"Your Name\"\ngit config --global user.email \"you@example.com\""
                    .into(),
            ),
            details: None,
        },
        // Only 1 commit problem is true at a time, so both use the same place.
        EngineProblem::Commit { first_line, details } => Alert {
            id: AlertId::GitIdentity,
            text: format!("Could not save to the studio repo: {}", no_command(&first_line)),
            action: AlertAction::None,
            details: Some(details),
        },
        EngineProblem::StudioFile(text) => Alert {
            id: AlertId::StudioFile,
            text: no_command(&text),
            action: AlertAction::ShowFile(studio.join(sdp_core::STUDIO_FILE)),
            details: None,
        },
    }
}

/// The alert line offers to copy the text between backticks. A text from git must not get that.
fn no_command(text: &str) -> String {
    text.replace('`', "'")
}

/// A path as 1 word of a shell command.
pub fn shell_word(path: &Path) -> String {
    let path = path.to_string_lossy();
    if path.chars().all(|c| c.is_ascii_alphanumeric() || "/._-".contains(c)) {
        return path.into_owned();
    }
    format!("'{}'", path.replace('\'', r"'\''"))
}

/// True when a text does not fit in 3 lines.
pub fn needs_more(text: &str) -> bool {
    text.lines().count() > 3 || text.chars().count() > 240
}

/// A text of at most 3 lines with "Show more". `full` is the text that the person opened.
pub fn capped_text(
    id: impl Into<ElementId>,
    text: &str,
    details: Option<&str>,
    full: Option<&str>,
    cx: &mut Context<Workspace>,
) -> Div {
    let whole = details.map_or_else(|| text.to_string(), |d| format!("{text}\n{d}"));
    let open = full == Some(whole.as_str());
    let more = needs_more(text) || details.is_some();
    let shown = if open { whole.clone() } else { text.to_string() };
    v_flex()
        .flex_1()
        .min_w_0()
        .items_start()
        .child(div().w_full().line_height(px(18.)).when(!open, |d| d.max_h(px(54.)).overflow_hidden()).child(shown))
        .when(more, |d| {
            d.child(Button::new(id).xsmall().link().label(if open { "Show less" } else { "Show more" }).on_click(
                cx.listener(move |ws, _, _, cx| {
                    ws.shown_in_full = (!open).then(|| whole.clone());
                    cx.notify();
                }),
            ))
        })
}

/// The "✕" of a line. Its click must set `refocus`, because the button goes away with the line.
pub fn close_button(id: impl Into<ElementId>) -> Button {
    Button::new(id).xsmall().ghost().label("✕").accessibility_label("Close").tooltip("Close")
}

/// The text of an alert. A command in it has its own Copy button.
pub fn alert_text(alert: &Alert, full: Option<&str>, t: Tokens, cx: &mut Context<Workspace>) -> Div {
    let id = format!("alert-{:?}", alert.id);
    if alert.text.contains('`') {
        with_commands(&id, &alert.text, t.warn, t)
    } else {
        capped_text(SharedString::from(id), &alert.text, alert.details.as_deref(), full, cx)
    }
}

/// The buttons that help with an alert.
pub fn alert_buttons(alert: &Alert, cx: &mut Context<Workspace>) -> Vec<Button> {
    let action = alert.action.clone();
    let label = match &action {
        AlertAction::AddRemote => "Add remote",
        AlertAction::Copy(text) if text.contains('\n') => "Copy commands",
        AlertAction::Copy(_) => "Copy command",
        AlertAction::ShowFile(_) => "Show the file",
        AlertAction::OpenSettings(_) => "Open settings",
        AlertAction::CheckAgain => "Check again",
        AlertAction::ReadAgain => "Try again",
        AlertAction::None => return vec![],
    };
    let privacy = needs_privacy(&alert.text).then(|| privacy_button("alert-privacy".to_string()));
    let id = SharedString::from(format!("alert-action-{:?}", alert.id));
    let selector = id.to_string();
    let button = Button::new(id).debug_selector(move || selector).xsmall().label(label);
    let button = button.on_click(cx.listener(move |ws, _, _, cx| match &action {
        AlertAction::AddRemote => ws.open_page(Page::Settings(SettingsSection::Studio), cx),
        AlertAction::Copy(text) => cx.write_to_clipboard(ClipboardItem::new_string(text.clone())),
        AlertAction::ShowFile(path) => cx.reveal_path(path),
        AlertAction::OpenSettings(section) => ws.open_page(Page::Settings(*section), cx),
        AlertAction::CheckAgain => {
            ws.refocus = true; // a good answer takes this button away
            ws.check_claude(std::sync::Arc::new(SystemRunner::default()), cx);
        }
        AlertAction::ReadAgain => {
            ws.refocus = true;
            ws.home.update(cx, |home, cx| home.refresh(cx));
        }
        AlertAction::None => {}
    }));
    privacy.into_iter().chain([button]).collect()
}

/// The "✕" of an alert.
pub fn alert_close(id: AlertId, cx: &mut Context<Workspace>) -> Button {
    close_button(SharedString::from(format!("alert-close-{id:?}"))).on_click(cx.listener(move |ws, _, _, cx| {
        ws.alerts.close(id);
        ws.refocus = true;
        cx.notify();
    }))
}

/// The most important alert, with its action and a close button. None: there is no alert.
pub fn render_alert_line(alerts: &Alerts, full: Option<&str>, t: Tokens, cx: &mut Context<Workspace>) -> Option<Div> {
    let alert = alerts.first()?;
    let others = alerts.len() - 1;
    Some(
        h_flex()
            .flex_none()
            .px_6()
            .py_1p5()
            .gap_3()
            .items_start()
            .bg(t.warn_bg)
            .text_xs()
            .text_color(t.warn)
            .child(alert_text(alert, full, t, cx))
            .children(alert_buttons(alert, cx))
            .when(others > 0, |d| {
                d.child(
                    Button::new("alert-others")
                        .xsmall()
                        .ghost()
                        .label(format!("+{others} more"))
                        .on_click(cx.listener(|ws, _, _, cx| ws.open_page(Page::Home, cx))),
                )
            })
            .child(alert_close(alert.id, cx)),
    )
}

#[cfg(test)]
mod tests {
    use super::{Alert, AlertAction, AlertId, Alerts, engine_alert, needs_more, push_alert};
    use sdp_agents::{EngineProblem, PushProblem};
    use std::path::Path;

    #[test]
    fn each_push_problem_has_its_alert() {
        let shown = |problem: PushProblem| {
            let alert = push_alert(&problem, Path::new("/Users/me/studio"));
            assert_eq!((alert.id, alert.details), (AlertId::Push, None));
            (alert.text, alert.action)
        };
        let copy = |text: &str| AlertAction::Copy(text.into());
        assert_eq!(
            shown(PushProblem::NoRemote),
            ("The studio repo has no remote.".to_string(), AlertAction::AddRemote)
        );
        assert_eq!(
            shown(PushProblem::SignIn),
            (
                "Git could not sign in to the remote. Run this once in a terminal: `git -C /Users/me/studio push -u origin HEAD`"
                    .into(),
                copy("git -C /Users/me/studio push -u origin HEAD")
            )
        );
        assert_eq!(
            shown(PushProblem::Behind),
            (
                "The remote has changes that you do not have. Run this in a terminal: `git -C /Users/me/studio pull --rebase`"
                    .into(),
                copy("git -C /Users/me/studio pull --rebase")
            )
        );
        assert_eq!(
            shown(PushProblem::Timeout),
            ("The remote did not answer in 60 seconds. Check the network, then push again.".into(), AlertAction::None)
        );
        // A server can write what it wants: its text never becomes a command to copy.
        assert_eq!(
            shown(PushProblem::Other("run `rm x`".into())),
            ("Push failed: run 'rm x'".into(), AlertAction::None)
        );
    }

    #[test]
    fn a_command_works_for_every_folder_name() {
        let alert = push_alert(&PushProblem::SignIn, Path::new("/Users/me/Ann's studio"));
        assert_eq!(alert.action, AlertAction::Copy(r"git -C '/Users/me/Ann'\''s studio' push -u origin HEAD".into()));
    }

    #[test]
    fn each_engine_problem_has_its_alert() {
        let shown = |problem| engine_alert(problem, Path::new("/s"));
        let alert = shown(EngineProblem::GitIdentity);
        assert_eq!(alert.text, "Git needs your name and email before AI-SDP can save.");
        let commands =
            "git config --global user.name \"Your Name\"\ngit config --global user.email \"you@example.com\"";
        assert_eq!((alert.action, alert.details), (AlertAction::Copy(commands.into()), None));
        let alert = shown(EngineProblem::Commit { first_line: "No `space`".into(), details: "all".into() });
        assert_eq!(alert.text, "Could not save to the studio repo: No 'space'");
        assert_eq!(alert.details.as_deref(), Some("all"));
        let alert = shown(EngineProblem::StudioFile("studio.toml cannot be read.".into()));
        assert_eq!(alert.action, AlertAction::ShowFile("/s/studio.toml".into()));
    }

    fn alert(id: AlertId, text: &str) -> Alert {
        Alert { id, text: text.into(), action: AlertAction::None, details: None }
    }

    #[test]
    fn an_alert_with_the_same_id_replaces_the_old_one() {
        let mut alerts = Alerts::default();
        alerts.raise(alert(AlertId::Push, "old"));
        alerts.raise(alert(AlertId::Push, "new"));
        assert_eq!((alerts.len(), alerts.first().unwrap().text.as_str()), (1, "new"));
        alerts.clear(AlertId::Push);
        assert_eq!(alerts.len(), 0);
    }

    #[test]
    fn the_most_important_alert_is_first() {
        let mut alerts = Alerts::default();
        alerts.raise(alert(AlertId::Budget, "budget"));
        alerts.raise(alert(AlertId::GitIdentity, "git"));
        alerts.raise(alert(AlertId::Limit, "limit"));
        assert_eq!(alerts.iter().map(|a| a.text.as_str()).collect::<Vec<_>>(), ["git", "limit", "budget"]);
        assert_eq!(alerts.first().unwrap().id, AlertId::GitIdentity);
    }

    #[test]
    fn a_closed_alert_stays_away_until_it_changes_or_is_cleared() {
        let mut alerts = Alerts::default();
        alerts.raise(alert(AlertId::Limit, "a"));
        alerts.close(AlertId::Limit);
        alerts.raise(alert(AlertId::Limit, "a"));
        assert_eq!(alerts.len(), 0);
        alerts.raise(alert(AlertId::Limit, "b"));
        assert_eq!(alerts.len(), 1);
        alerts.close(AlertId::Limit);
        alerts.clear(AlertId::Limit);
        alerts.raise(alert(AlertId::Limit, "b"));
        assert_eq!(alerts.len(), 1);
    }

    #[test]
    fn a_long_text_needs_more() {
        assert!(needs_more("1\n2\n3\n4"));
        assert!(needs_more(&"a".repeat(241)));
        assert!(!needs_more("1\n2\n3"));
    }
}
