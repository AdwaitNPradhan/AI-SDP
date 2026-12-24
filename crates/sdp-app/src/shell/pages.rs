//! The pages of the app, and the one place that draws each of them.

use gpui_kit::component::v_flex;
use gpui_kit::*;

use crate::theme::Tokens;
use crate::views::workspace::Workspace;

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Page {
    Home,
    Office,
    Stage,
    Agents,
    Settings(SettingsSection),
    Achievements,
    ProjectSettings(String),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SettingsSection {
    General,
    Look,
    Studio,
    Models,
    Limits,
    Notifications,
    Shortcuts,
    About,
}

impl SettingsSection {
    pub const ALL: [SettingsSection; 8] = [
        Self::General,
        Self::Look,
        Self::Studio,
        Self::Models,
        Self::Limits,
        Self::Notifications,
        Self::Shortcuts,
        Self::About,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Look => "Look",
            Self::Studio => "Studio",
            Self::Models => "Models",
            Self::Limits => "Limits",
            Self::Notifications => "Notifications",
            Self::Shortcuts => "Shortcuts",
            Self::About => "About",
        }
    }
}

/// The title of a page. A stage page is named after its project and stage instead.
pub fn page_title(page: &Page) -> &'static str {
    match page {
        Page::Home => "Home",
        Page::Office => "Office",
        Page::Stage => "Stage",
        Page::Agents => "Agents",
        Page::Settings(_) => "Settings",
        Page::Achievements => "Achievements",
        Page::ProjectSettings(_) => "Project settings",
    }
}

impl Workspace {
    /// The person goes to a page. What belongs to the page before closes.
    pub fn open_page(&mut self, page: Page, cx: &mut Context<Self>) {
        self.page = page;
        self.new_project = None;
        self.summary = None;
        self.picked = None;
        self.viewer = None;
        self.confirm = None;
        self.sheet_open = false;
        self.checks = None;
        // The box with the focus can go away with its page, and the keys then reach nothing.
        self.refocus = true;
        cx.notify();
    }
}

/// The only place that maps a page to a view.
pub fn render_page(ws: &mut Workspace, t: Tokens, _window: &mut Window, cx: &mut Context<Workspace>) -> AnyElement {
    if let Some(form) = &ws.new_project {
        return div().size_full().child(form.clone()).into_any_element();
    }
    let placeholder = |line: &'static str| {
        v_flex()
            .size_full()
            .max_w(px(760.))
            .mx_auto()
            .p_6()
            .gap_2()
            .child(div().text_xl().font_weight(FontWeight::SEMIBOLD).child(page_title(&ws.page)))
            .child(div().text_sm().text_color(t.mute).child(line))
            .into_any_element()
    };
    match ws.page {
        Page::Stage => ws.render_main(t, cx),
        Page::Office => crate::pages::office::render_office(t),
        Page::Home => crate::pages::home::render_home(ws, t, cx),
        Page::Agents => placeholder("Your agents come here."),
        Page::Settings(SettingsSection::About) => crate::pages::about::render_about(ws, t, cx),
        Page::Settings(_) => placeholder("The settings come here."),
        Page::Achievements => crate::views::achievements::render_achievements(ws, t, cx),
        Page::ProjectSettings(_) => placeholder("The settings of this project come here."),
    }
}

#[cfg(test)]
mod tests {
    use super::{Page, SettingsSection};
    use crate::views::workspace::{Workspace, bind_keys};
    use gpui_kit::{Entity, TestAppContext, VisualTestContext};
    use sdp_core::{ProjectConfig, StageKind, Track};

    type Shown<'a> = (crate::test_util::TestEngine, Entity<Workspace>, &'a mut VisualTestContext);

    fn start(cx: &mut TestAppContext) -> Shown<'_> {
        cx.update(|cx| {
            gpui_kit::init(cx);
            bind_keys(cx);
        });
        let te = crate::test_util::test_engine();
        te.engine.create_project(ProjectConfig::new("Acme CRM", "Acme", Track::Fixed)).unwrap();
        let engine = te.engine.clone();
        let (ws, cx) = cx.add_window_view(|window, cx| Workspace::new(engine, window, cx));
        (te, ws, cx)
    }

    fn page(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> Page {
        ws.read_with(cx, |ws, _| ws.page.clone())
    }

    #[gpui_kit::test]
    fn the_app_opens_on_home(cx: &mut TestAppContext) {
        let (_te, ws, cx) = start(cx);
        ws.read_with(cx, |ws, _| {
            assert_eq!(ws.page, Page::Home);
            assert!(ws.selected.is_some(), "the first project is ready in the background");
            assert_eq!(ws.title().as_deref(), Some("Home"));
        });
    }

    #[gpui_kit::test]
    fn each_go_to_shortcut_opens_its_page(cx: &mut TestAppContext) {
        let (_te, ws, cx) = start(cx);
        let cases = [
            ("cmd-2", Page::Office),
            ("cmd-3", Page::Agents),
            ("cmd-,", Page::Settings(SettingsSection::General)),
            ("cmd-1", Page::Home),
        ];
        for (keys, expected) in cases {
            cx.simulate_keystrokes(keys);
            assert_eq!(page(&ws, cx), expected, "{keys}");
        }
        // The focused box of a stage goes away with its page. The keys must still work.
        ws.update(cx, |ws, cx| ws.select("acme-crm".into(), StageKind::Discuss, cx));
        cx.run_until_parked();
        let composer = ws.read_with(cx, |ws, _| ws.composer.clone());
        cx.update(|window, cx| composer.update(cx, |c, cx| c.focus(window, cx)));
        cx.simulate_keystrokes("cmd-2");
        cx.run_until_parked();
        cx.simulate_keystrokes("cmd-3");
        assert_eq!(page(&ws, cx), Page::Agents);
    }

    #[gpui_kit::test]
    fn a_click_on_a_project_opens_its_stage_from_any_page(cx: &mut TestAppContext) {
        let (_te, ws, cx) = start(cx);
        for from in [Page::Home, Page::Office, Page::Agents, Page::Settings(SettingsSection::Look)] {
            ws.update(cx, |ws, cx| ws.open_page(from, cx));
            // The click of a project row calls select.
            ws.update(cx, |ws, cx| ws.select("acme-crm".into(), StageKind::Discuss, cx));
            assert_eq!(page(&ws, cx), Page::Stage);
        }
    }

    #[gpui_kit::test]
    fn achievements_is_a_page(cx: &mut TestAppContext) {
        let (_te, ws, cx) = start(cx);
        ws.update(cx, |ws, cx| ws.show_achievements(true, cx));
        cx.run_until_parked();
        ws.read_with(cx, |ws, _| assert_eq!(ws.title().as_deref(), Some("Achievements")));
        cx.simulate_keystrokes("cmd-3");
        assert_eq!(page(&ws, cx), Page::Agents);
        // The form covers the page, and Esc must not close what the person cannot see.
        ws.update(cx, |ws, cx| ws.show_achievements(true, cx));
        cx.simulate_keystrokes("cmd-n");
        ws.read_with(cx, |ws, _| assert!(!ws.achievements_open() && ws.page == Page::Achievements));
        ws.update(cx, |ws, cx| ws.show_achievements(true, cx));
        assert_eq!(page(&ws, cx), Page::Achievements);
        ws.read_with(cx, |ws, _| assert!(ws.new_project.is_none()));
        cx.simulate_keystrokes("escape");
        assert_eq!(page(&ws, cx), Page::Agents, "it closes to the page before it");
    }

    #[gpui_kit::test]
    fn the_new_project_form_closes_when_a_page_opens(cx: &mut TestAppContext) {
        let (_te, ws, cx) = start(cx);
        cx.simulate_keystrokes("cmd-n");
        ws.read_with(cx, |ws, _| assert!(ws.new_project.is_some()));
        cx.simulate_keystrokes("cmd-3");
        ws.read_with(cx, |ws, _| assert!(ws.new_project.is_none()));
    }

    #[gpui_kit::test]
    fn stage_keys_do_nothing_on_home(cx: &mut TestAppContext) {
        let (_te, ws, cx) = start(cx);
        cx.simulate_keystrokes("cmd-] cmd-[ cmd-i");
        ws.update(cx, |ws, cx| ws.set_summary_open(true, cx));
        ws.read_with(cx, |ws, _| {
            assert_eq!(ws.page, Page::Home);
            assert_eq!(ws.selected.as_ref().unwrap().1, StageKind::Discuss);
            assert!(!ws.right_panel_open());
            assert!(ws.summary.is_none());
        });
    }

    #[gpui_kit::test]
    fn escape_closes_the_shortcuts_sheet(cx: &mut TestAppContext) {
        let (_te, ws, cx) = start(cx);
        cx.simulate_keystrokes("cmd-/");
        cx.run_until_parked();
        cx.update(|window, cx| {
            let ws = ws.read(cx);
            assert!(ws.sheet_open && ws.sheet_focus.is_focused(window), "Tab starts inside the sheet");
        });
        cx.simulate_keystrokes("escape");
        ws.read_with(cx, |ws, _| assert!(!ws.sheet_open));
    }
}
