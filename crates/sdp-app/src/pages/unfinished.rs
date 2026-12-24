//! The pages that this build does not have yet. Each one says what the person can do today.

use gpui_kit::component::v_flex;
use gpui_kit::*;

use super::about::with_commands;
use crate::settings::Settings;
use crate::shell::pages::{Page, page_title};
use crate::shell::store::SettingsStore;
use crate::theme::Tokens;

const NOT_YET: &str = "This page is not in this build yet.";

/// The lines of a page. A part between backticks gets a Copy button.
fn lines(page: &Page, settings: &Settings) -> Vec<String> {
    match page {
        Page::Office => {
            vec!["The office view is not in this build yet.".into(), "Home shows what each agent does now.".into()]
        }
        Page::Agents => {
            let folder = settings.agents_dir.clone().unwrap_or_else(crate::agents::default_dir);
            vec![
                NOT_YET.into(),
                "To pick an agent for a message, type @ at the start of the message box.".into(),
                format!("The agent files are in this folder: `{}`", folder.display()),
            ]
        }
        _ => vec![NOT_YET.into()],
    }
}

pub fn render_unfinished(page: &Page, t: Tokens, cx: &App) -> AnyElement {
    let lines = lines(page, SettingsStore::settings(cx));
    let lines = lines
        .iter()
        .enumerate()
        .map(|(i, line)| div().w_full().flex().child(with_commands(&format!("unfinished-{i}"), line, t.mute, t)));
    let body = v_flex()
        .w_full()
        .max_w(px(760.))
        .mx_auto()
        .p_6()
        .gap_3()
        .text_sm()
        .child(div().text_xl().font_weight(FontWeight::SEMIBOLD).child(page_title(page)))
        .children(lines);
    div()
        .id("unfinished")
        .debug_selector(|| "unfinished".to_string())
        .size_full()
        .overflow_y_scroll()
        .child(body)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{NOT_YET, lines};
    use crate::settings::Settings;
    use crate::shell::pages::Page;

    #[test]
    fn each_page_says_what_works_today() {
        let mut settings = Settings::new("/Users/me/my studio".into());
        settings.agents_dir = Some("/Users/me/agents".into());
        let text = |page: Page| lines(&page, &settings).join("\n");
        assert!(text(Page::Office).starts_with("The office view is not in this build yet.\nHome shows"));
        let agents = text(Page::Agents);
        assert!(agents.starts_with(NOT_YET) && agents.contains("`/Users/me/agents`") && agents.contains("type @"));
        assert_eq!(text(Page::ProjectSettings("acme".into())), NOT_YET);
    }
}
