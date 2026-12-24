//! Problems of the app that the person must fix, and the line that shows the most important one.

use crate::shell::checks::SystemRunner;
use std::path::PathBuf;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::pages::{Page, SettingsSection};
use crate::theme::Tokens;
use crate::views::workspace::Workspace;

/// In order of importance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlertId {
    Push,
    GitIdentity,
    Claude,
    StudioFolder,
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

    pub fn len(&self) -> usize {
        self.open.len()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Alert> {
        self.open.iter()
    }
}

/// True when a text does not fit in 3 lines.
pub fn needs_more(text: &str) -> bool {
    text.lines().count() > 3 || text.chars().count() > 240
}

/// A text of at most 3 lines with "Show more". `full` is the text that the person opened.
pub fn capped_text(
    id: &'static str,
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

/// The most important alert, with its action and a close button. None: there is no alert.
pub fn render_alert_line(alerts: &Alerts, full: Option<&str>, t: Tokens, cx: &mut Context<Workspace>) -> Option<Div> {
    let alert = alerts.first()?;
    let (id, action) = (alert.id, alert.action.clone());
    let label = match action {
        AlertAction::AddRemote => Some("Add remote"),
        AlertAction::Copy(_) => Some("Copy commands"),
        AlertAction::ShowFile(_) => Some("Show the file"),
        AlertAction::OpenSettings(_) => Some("Open settings"),
        AlertAction::CheckAgain => Some("Check again"),
        AlertAction::None => None,
    };
    let button = label.map(|label| {
        Button::new("alert-action").xsmall().label(label).on_click(cx.listener(move |ws, _, _, cx| match &action {
            AlertAction::AddRemote => ws.open_page(Page::Settings(SettingsSection::Studio), cx),
            AlertAction::Copy(text) => cx.write_to_clipboard(ClipboardItem::new_string(text.clone())),
            AlertAction::ShowFile(path) => cx.reveal_path(path),
            AlertAction::OpenSettings(section) => ws.open_page(Page::Settings(*section), cx),
            AlertAction::CheckAgain => ws.check_claude(std::sync::Arc::new(SystemRunner::default()), cx),
            AlertAction::None => {}
        }))
    });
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
            .child(capped_text("alert-more", &alert.text, alert.details.as_deref(), full, cx))
            .children(button)
            .when(others > 0, |d| {
                d.child(
                    Button::new("alert-others")
                        .xsmall()
                        .ghost()
                        .label(format!("+{others} more"))
                        .on_click(cx.listener(|ws, _, _, cx| ws.open_page(Page::Home, cx))),
                )
            })
            .child(Button::new("alert-close").xsmall().ghost().label("✕").tooltip("Close").on_click(cx.listener(
                move |ws, _, _, cx| {
                    ws.alerts.close(id);
                    cx.notify();
                },
            ))),
    )
}

#[cfg(test)]
mod tests {
    use super::{Alert, AlertAction, AlertId, Alerts, needs_more};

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
