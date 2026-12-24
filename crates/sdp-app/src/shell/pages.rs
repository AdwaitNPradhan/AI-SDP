//! The pages of the app, and the one place that draws each of them.

use gpui_kit::*;
use sdp_core::StageKind;

use super::history::Place;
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
            Self::Models => "Agents and models",
            Self::Limits => "Cost and limits",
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
        self.move_to(page, self.selected.clone(), self.chat.clone(), cx);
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

    /// The only function that changes where the person is, so that Back knows each step.
    pub(crate) fn move_to(
        &mut self,
        page: Page,
        selected: Option<(String, StageKind)>,
        chat: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let from = self.place();
        (self.page, self.selected, self.chat) = (page, selected, chat);
        if from.page == Page::Office {
            self.office.update(cx, |office, _| office.hidden());
        }
        if self.page == Page::Office {
            self.load_office(cx);
        }
        self.history.push(from, &self.place());
    }

    /// Where the person is. Only a stage page has a project, a stage and a chat.
    pub(crate) fn place(&self) -> Place {
        let at = self.selected.as_ref().filter(|_| self.page == Page::Stage);
        Place {
            page: self.page.clone(),
            project: at.map(|(project, _)| project.clone()),
            stage: at.map(|(_, stage)| *stage),
            chat: at.and(self.chat.clone()),
        }
    }

    /// False for a step that Back skips: it is the place of now, or its project is gone.
    fn can_return_to(&self, place: &Place) -> bool {
        let project = match &place.page {
            Page::ProjectSettings(project) => Some(project),
            _ => place.project.as_ref(),
        };
        !place.same(&self.place()) && project.is_none_or(|p| self.projects.iter().any(|s| &s.config.slug == p))
    }

    /// A chat can go away on disk. Read on a press only, not in a render.
    fn has_chat(&self, place: &Place) -> bool {
        let (Some(project), Some(stage), Some(chat)) = (&place.project, place.stage, &place.chat) else { return true };
        // A list that cannot be read keeps the step: the stage page then says why.
        self.engine.chats(project, stage).map_or(true, |chats| chats.iter().any(|c| &c.id == chat))
    }

    /// What the Back button says. None: there is no button.
    pub fn back_label(&self) -> Option<String> {
        let covered = self.new_project.is_some()
            || self.sheet_open
            || self.confirm.is_some()
            || self.summary.is_some()
            || self.viewer.is_some();
        let to = match self.history.peek(|p| self.can_return_to(p)) {
            // What lies on top closes first, and shows the page under it.
            _ if covered => self.place(),
            Some(place) => place.clone(),
            None if self.page == Page::Home => return None,
            None => Place { page: Page::Home, project: None, stage: None, chat: None },
        };
        let name = match (&to.project, to.stage) {
            (Some(slug), Some(stage)) => {
                let project = self.projects.iter().find(|p| &p.config.slug == slug);
                format!("{} · {}", project.map_or(slug.as_str(), |p| &p.config.name), stage.label())
            }
            _ => page_title(&to.page).to_string(),
        };
        Some(format!("Back to {name}"))
    }

    /// 1 press closes 1 layer. With no layer, the person goes to the place before.
    pub fn go_back(&mut self, cx: &mut Context<Self>) {
        // The keys do not work from the top bar, where the button is.
        self.refocus = true;
        cx.notify();
        if self.sheet_open {
            self.sheet_open = false;
        } else if self.new_project.is_some() {
            self.new_project = None;
        } else if self.confirm.is_some() {
            self.confirm = None;
        } else if self.summary.is_some() {
            self.summary = None;
        } else if self.viewer.is_some() {
            self.viewer = None;
        } else {
            // Going back adds no step, so the steps wait aside while the place changes.
            let mut steps = std::mem::take(&mut self.history);
            let to = loop {
                match steps.pop(|p| self.can_return_to(p)) {
                    Some(p) if !self.has_chat(&p) => {}
                    to => break to,
                }
            };
            match to {
                Some(Place { page: Page::Stage, project: Some(p), stage: Some(s), chat }) => {
                    self.open_chat(p, s, chat, cx)
                }
                Some(Place { page: Page::Achievements, .. }) => self.show_achievements(true, cx),
                Some(place) => self.open_page(place.page, cx),
                None => self.open_page(Page::Home, cx),
            }
            self.history = steps;
        }
    }
}

/// The only place that maps a page to a view.
pub fn render_page(ws: &mut Workspace, t: Tokens, window: &mut Window, cx: &mut Context<Workspace>) -> AnyElement {
    if let Some(form) = &ws.new_project {
        return div().size_full().child(form.clone()).into_any_element();
    }
    match ws.page {
        Page::Stage => ws.render_main(t, cx),
        Page::Home => crate::pages::home::render_home(ws, t, cx),
        Page::Settings(_) => crate::pages::settings::render_settings(ws, t, window, cx),
        Page::Achievements => crate::views::achievements::render_achievements(ws, t),
        Page::Office => crate::pages::office::render_office(ws, t, cx),
        Page::Agents | Page::ProjectSettings(_) => crate::pages::unfinished::render_unfinished(&ws.page, t, cx),
    }
}

#[cfg(test)]
mod tests {
    use super::{Page, SettingsSection};
    use crate::shell::store::SettingsStore;
    use crate::test_util::TestEngine;
    use crate::views::office::{OfficeEvent, OfficePage};
    use crate::views::workspace::{Workspace, bind_keys};
    use gpui_kit::{Entity, Modifiers, TestAppContext, VisualTestContext};
    use sdp_agents::{EngineUpdate, PersonMessage};
    use sdp_core::office::Open;
    use sdp_core::{ProjectConfig, StageKind, Track};

    type Shown<'a> = (crate::test_util::TestEngine, Entity<Workspace>, &'a mut VisualTestContext);

    fn start(cx: &mut TestAppContext) -> Shown<'_> {
        cx.update(|cx| {
            gpui_kit::init(cx);
            bind_keys(cx);
        });
        let te = crate::test_util::test_engine();
        cx.update(|cx| cx.set_global(SettingsStore::open(te.dir.path().join("settings.toml")).0));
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

    /// The office with 2 projects. Acme CRM is the last open one. In Beta Shop an agent works in a chat of its own.
    /// Gives the chat too.
    fn office(cx: &mut TestAppContext) -> (TestEngine, Entity<Workspace>, String, &mut VisualTestContext) {
        office_of(crate::test_util::slow_engine(), cx)
    }

    fn office_of(
        te: TestEngine,
        cx: &mut TestAppContext,
    ) -> (TestEngine, Entity<Workspace>, String, &mut VisualTestContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            bind_keys(cx);
            crate::views::office::bind_keys(cx);
            cx.set_global(SettingsStore::open(te.dir.path().join("settings.toml")).0);
        });
        for name in ["Acme CRM", "Beta Shop"] {
            te.engine.create_project(ProjectConfig::new(name, "Client", Track::Fixed)).unwrap();
        }
        let chat = te.engine.new_chat("beta-shop", StageKind::Discuss, sdp_core::Memory::Shared, None).unwrap().id;
        let msg =
            PersonMessage { text: "@product-manager hello".into(), chat: Some(chat.clone()), ..Default::default() };
        te.engine.send_message("beta-shop", StageKind::Discuss, msg).unwrap();
        let engine = te.engine.clone();
        let (ws, cx) = cx.add_window_view(|window, cx| Workspace::new(engine, window, cx));
        ws.update(cx, |ws, cx| ws.select("acme-crm".into(), StageKind::Discuss, cx));
        cx.simulate_keystrokes("cmd-2");
        cx.run_until_parked();
        (te, ws, chat, cx)
    }

    fn page_of(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> Entity<OfficePage> {
        ws.read_with(cx, |ws, _| ws.office.clone())
    }

    fn select_beta(ws: &Entity<Workspace>, cx: &mut VisualTestContext) {
        page_of(ws, cx).update(cx, |_, cx| cx.emit(OfficeEvent::SelectProject("beta-shop".into())));
        cx.run_until_parked();
    }

    #[gpui_kit::test]
    fn back_from_the_chat_of_a_person_returns_to_the_same_office(cx: &mut TestAppContext) {
        let (te, ws, chat, cx) = office(cx);
        let office = page_of(&ws, cx);
        let state = |cx: &mut VisualTestContext| {
            office.read_with(cx, |o, _| (o.project().map(str::to_string), o.mode(), o.camera(), o.you()))
        };
        assert_eq!(state(cx).0.as_deref(), Some("acme-crm"), "the first time, the last open project");
        select_beta(&ws, cx);
        assert_eq!(at(&ws, cx).1.unwrap().0, "acme-crm", "the office has a project of its own");
        // The keys of the office work at once.
        let fit = state(cx).2;
        cx.simulate_keystrokes("= right up");
        let person = office.read_with(cx, |o, _| {
            let working = o.scene().people.iter().find(|p| p.live.is_some()).unwrap();
            o.person_point(&working.id).unwrap()
        });
        cx.simulate_mouse_move(person, None, Modifiers::none());
        let before = state(cx);
        assert_ne!(before.2, fit);

        cx.simulate_click(person, Modifiers::none());
        cx.run_until_parked();
        let there = (Page::Stage, Some(("beta-shop".to_string(), StageKind::Discuss)), Some(chat.clone()));
        assert_eq!(at(&ws, cx), there);
        assert_eq!(label(&ws, cx).as_deref(), Some("Back to Office"));
        let run = te.engine.runs("beta-shop").unwrap().remove(0).run_id;
        ws.read_with(cx, |ws, cx| assert!(ws.thread.read(cx).runs().any(|r| r.run_id == run)));
        back(cx);
        assert_eq!((page(&ws, cx), state(cx)), (Page::Office, before));

        // The same from the list.
        cx.simulate_keystrokes("l tab tab tab");
        let before = state(cx);
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(page(&ws, cx), Page::Stage);
        back(cx);
        assert_eq!((page(&ws, cx), state(cx)), (Page::Office, before));
        // A stage opens its Main chat.
        office.update(cx, |_, cx| cx.emit(OfficeEvent::Open(Open::Stage(StageKind::Build))));
        cx.run_until_parked();
        let build = Some(("beta-shop".to_string(), StageKind::Build));
        assert_eq!(at(&ws, cx), (Page::Stage, build, None));
        te.engine.cancel_all();
    }

    #[gpui_kit::test]
    fn the_office_reads_again_only_while_it_is_open(cx: &mut TestAppContext) {
        let (te, ws, _chat, cx) = office(cx);
        let office = page_of(&ws, cx);
        let live = |cx: &mut VisualTestContext| {
            let news = vec![EngineUpdate::ProjectsChanged];
            ws.update(cx, |ws, cx| ws.apply_updates(news, cx));
            cx.run_until_parked();
            office.read_with(cx, |o, _| o.scene().people.iter().filter(|p| p.live.is_some()).count())
        };
        assert_eq!(live(cx), 0);
        let msg = PersonMessage { text: "@product-manager hello".into(), ..Default::default() };
        te.engine.send_message("acme-crm", StageKind::Discuss, msg).unwrap();
        cx.simulate_keystrokes("cmd-3");
        assert_eq!(live(cx), 0, "nobody looks at it");
        cx.simulate_keystrokes("cmd-2");
        cx.run_until_parked();
        assert_eq!(live(cx), 1);
        te.engine.cancel_all();
    }

    fn news(update: EngineUpdate, ws: &Entity<Workspace>, cx: &mut VisualTestContext) {
        ws.update(cx, |ws, cx| ws.apply_updates(vec![update], cx));
        cx.run_until_parked();
    }

    #[gpui_kit::test]
    fn only_news_of_its_project_makes_the_office_read_and_not_more_than_2_times_a_second(cx: &mut TestAppContext) {
        let (te, ws, _chat, cx) = office_of(crate::test_util::limit_engine(), cx);
        for _ in 0..500 {
            if te.engine.limit().is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(te.engine.limit().is_some());
        let office = page_of(&ws, cx);
        let reads = |cx: &mut VisualTestContext| office.read_with(cx, |o, _| o.reads);
        let pause = |cx: &mut VisualTestContext| {
            cx.executor().advance_clock(std::time::Duration::from_millis(500));
            cx.run_until_parked();
        };
        let stage = |project: &str| EngineUpdate::Stage {
            project: project.into(),
            stage: StageKind::Discuss,
            state: Default::default(),
        };
        pause(cx);
        let start = reads(cx);
        // The usage limit is for all projects.
        news(EngineUpdate::Notice("x".into()), &ws, cx);
        assert_eq!(reads(cx), start + 1);
        pause(cx);
        news(EngineUpdate::Notice("x".into()), &ws, cx);
        news(stage("beta-shop"), &ws, cx);
        pause(cx);
        assert_eq!(reads(cx), start + 1, "nothing here is about Acme CRM");
        news(stage("acme-crm"), &ws, cx);
        assert_eq!(reads(cx), start + 2, "the first news does not wait");
        for _ in 0..5 {
            news(stage("acme-crm"), &ws, cx);
        }
        assert_eq!(reads(cx), start + 2);
        pause(cx);
        assert_eq!(reads(cx), start + 3, "the last news is read");
        pause(cx);
        assert_eq!(reads(cx), start + 3);
        // The person does not wait.
        news(stage("acme-crm"), &ws, cx);
        select_beta(&ws, cx);
        assert_eq!(reads(cx), start + 5);
        te.engine.cancel_all();
    }

    #[gpui_kit::test]
    fn an_office_that_cannot_read_its_project_does_not_go_back_to_the_one_before(cx: &mut TestAppContext) {
        let (te, ws, _chat, cx) = office(cx);
        let office = page_of(&ws, cx);
        let studio = sdp_core::Studio::open(&te.dir.path().join("studio")).unwrap();
        let main = studio.stage_dir("beta-shop", StageKind::Discuss).join("thread.jsonl");
        std::fs::write(&main, "<<<<<<< HEAD\n{}\n").unwrap();
        let after_news = |cx: &mut VisualTestContext| {
            cx.executor().advance_clock(std::time::Duration::from_millis(500));
            news(EngineUpdate::ProjectsChanged, &ws, cx);
            office.read_with(cx, |o, _| {
                let text = |s: Option<&str>| s.map(str::to_string);
                (text(o.project()), text(o.shown_project()), text(o.error()))
            })
        };
        select_beta(&ws, cx);
        let (project, shown, error) = after_news(cx);
        assert_eq!((project.as_deref(), shown.as_deref()), (Some("beta-shop"), Some("acme-crm")));
        assert!(error.unwrap().contains("beta-shop"));
        // The person can go back to the project of the picture.
        office.update(cx, |_, cx| cx.emit(OfficeEvent::SelectProject("acme-crm".into())));
        cx.run_until_parked();
        assert_eq!(after_news(cx), (Some("acme-crm".into()), Some("acme-crm".into()), None));
        // It works again.
        select_beta(&ws, cx);
        std::fs::write(&main, "").unwrap();
        assert_eq!(after_news(cx), (Some("beta-shop".into()), Some("beta-shop".into()), None));
        te.engine.cancel_all();
    }

    #[gpui_kit::test]
    fn an_office_with_no_run_and_with_no_project_says_what_to_do(cx: &mut TestAppContext) {
        let (te, ws, _chat, cx) = office(cx);
        assert!(cx.debug_bounds("office-note").is_some(), "Acme CRM has no run");
        select_beta(&ws, cx);
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        assert!(cx.debug_bounds("office-note").is_none());
        te.engine.cancel_all();

        for slug in ["acme-crm", "beta-shop"] {
            std::fs::remove_dir_all(te.dir.path().join("studio/projects").join(slug)).unwrap();
        }
        ws.update(cx, |ws, cx| ws.apply_updates(vec![EngineUpdate::ProjectsChanged], cx));
        cx.run_until_parked();
        assert!(cx.debug_bounds("office-empty").is_some());
        cx.update(|window, cx| assert!(ws.read(cx).has_focus(window, cx), "the office had the focus"));
        let button = cx.debug_bounds("office-new-project").unwrap().center();
        cx.simulate_click(button, Modifiers::none());
        ws.read_with(cx, |ws, _| assert!(ws.new_project.is_some()));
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

    fn label(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<String> {
        ws.read_with(cx, |ws, _| ws.back_label())
    }

    fn back(cx: &mut VisualTestContext) {
        cx.simulate_keystrokes("cmd-alt-left");
        cx.run_until_parked();
    }

    fn at(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> (Page, Option<(String, StageKind)>, Option<String>) {
        ws.read_with(cx, |ws, _| (ws.page.clone(), ws.selected.clone(), ws.chat.clone()))
    }

    const DISCUSS: &str = "Back to Acme CRM · Discuss";

    #[gpui_kit::test]
    fn back_returns_to_the_exact_place(cx: &mut TestAppContext) {
        let (_te, ws, cx) = start(cx);
        assert_eq!(label(&ws, cx), None, "Home with no step");
        back(cx);
        assert_eq!(page(&ws, cx), Page::Home);
        ws.update(cx, |ws, cx| ws.select("acme-crm".into(), StageKind::Discuss, cx));
        assert_eq!(label(&ws, cx).as_deref(), Some("Back to Home"));
        ws.update(cx, |ws, cx| ws.new_chat(sdp_core::Memory::Shared, None, cx));
        let chat = ws.read_with(cx, |ws, _| ws.chat.clone());
        assert!(chat.is_some());
        cx.simulate_keystrokes("cmd-]");
        cx.simulate_keystrokes("cmd-,");
        assert_eq!(label(&ws, cx).as_deref(), Some("Back to Acme CRM · Feature Lock"));
        back(cx);
        let discuss = Some(("acme-crm".to_string(), StageKind::Discuss));
        let lock = Some(("acme-crm".to_string(), StageKind::FeatureLock));
        assert_eq!(at(&ws, cx), (Page::Stage, lock, None));
        back(cx);
        assert_eq!(at(&ws, cx), (Page::Stage, discuss.clone(), chat));
        back(cx);
        assert_eq!(at(&ws, cx), (Page::Stage, discuss, None));
        back(cx);
        assert_eq!((page(&ws, cx), label(&ws, cx)), (Page::Home, None), "going back adds no step");
    }

    #[gpui_kit::test]
    fn with_no_earlier_place_back_goes_home(cx: &mut TestAppContext) {
        let (_te, ws, cx) = start(cx);
        // A start that opens straight into a stage.
        ws.update(cx, |ws, cx| {
            ws.select("acme-crm".into(), StageKind::Discuss, cx);
            ws.history = Default::default();
        });
        assert_eq!(label(&ws, cx).as_deref(), Some("Back to Home"));
        back(cx);
        assert_eq!((page(&ws, cx), label(&ws, cx)), (Page::Home, None));
    }

    #[gpui_kit::test]
    fn an_unfinished_page_shows_its_text_and_back_goes_home(cx: &mut TestAppContext) {
        let (_te, ws, cx) = start(cx);
        let pages = [Page::Agents, Page::ProjectSettings("acme-crm".into())];
        for open in pages {
            ws.update(cx, |ws, cx| ws.open_page(open.clone(), cx));
            cx.run_until_parked();
            assert!(cx.debug_bounds("unfinished").is_some(), "{open:?}");
            back(cx);
            assert_eq!(page(&ws, cx), Page::Home, "{open:?}");
        }
    }

    #[gpui_kit::test]
    fn a_section_of_settings_is_not_a_step(cx: &mut TestAppContext) {
        let (_te, ws, cx) = start(cx);
        cx.simulate_keystrokes("cmd-3 cmd-,");
        ws.update(cx, |ws, cx| ws.open_page(Page::Settings(SettingsSection::Look), cx));
        assert_eq!(label(&ws, cx).as_deref(), Some("Back to Agents"));
        cx.simulate_keystrokes("cmd-2");
        assert_eq!(label(&ws, cx).as_deref(), Some("Back to Settings"));
        back(cx);
        assert_eq!(page(&ws, cx), Page::Settings(SettingsSection::Look));
        back(cx);
        assert_eq!(page(&ws, cx), Page::Agents);
    }

    #[gpui_kit::test]
    fn a_step_of_a_gone_project_or_chat_is_skipped(cx: &mut TestAppContext) {
        let (te, ws, cx) = start(cx);
        te.engine.create_project(ProjectConfig::new("Beta Shop", "Beta", Track::Fixed)).unwrap();
        ws.update(cx, |ws, cx| ws.apply_updates(vec![EngineUpdate::ProjectsChanged], cx));
        cx.simulate_keystrokes("cmd-3");
        ws.update(cx, |ws, cx| ws.select("beta-shop".into(), StageKind::Discuss, cx));
        ws.update(cx, |ws, cx| ws.select("acme-crm".into(), StageKind::Discuss, cx));
        ws.update(cx, |ws, cx| ws.new_chat(sdp_core::Memory::Shared, None, cx));
        let chat = ws.read_with(cx, |ws, _| ws.chat.clone().unwrap());
        cx.simulate_keystrokes("cmd-2");
        let studio = sdp_core::Studio::open(&te.dir.path().join("studio")).unwrap();
        std::fs::remove_dir_all(studio.stage_dir("acme-crm", StageKind::Discuss).join("chats").join(chat)).unwrap();
        std::fs::remove_dir_all(studio.project_dir("beta-shop")).unwrap();
        ws.update(cx, |ws, cx| ws.apply_updates(vec![EngineUpdate::ProjectsChanged], cx));
        back(cx);
        assert_eq!((page(&ws, cx), at(&ws, cx).2), (Page::Stage, None), "Main of Acme, not the gone chat");
        back(cx);
        assert_eq!(page(&ws, cx), Page::Agents, "not the gone project");
    }

    #[gpui_kit::test]
    fn each_layer_takes_1_press_and_the_place_stays(cx: &mut TestAppContext) {
        let (te, ws, cx) = start(cx);
        let dir = te.engine.stage_dir("acme-crm", StageKind::Discuss).join("artifacts/research");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("x.md"), "# A").unwrap();
        ws.update(cx, |ws, cx| {
            ws.select("acme-crm".into(), StageKind::Discuss, cx);
            ws.open_file("artifacts", "research/x.md", "X", cx);
            ws.set_summary_open(true, cx);
            ws.set_confirm(Some(crate::views::workspace::Confirm::Lock), cx);
            ws.set_sheet_open(true, cx);
        });
        let open = |cx: &mut VisualTestContext| {
            ws.read_with(cx, |ws, _| [ws.sheet_open, ws.confirm.is_some(), ws.summary.is_some(), ws.viewer.is_some()])
        };
        assert_eq!(open(cx), [true; 4]);
        for left in [[false, true, true, true], [false, false, true, true], [false, false, false, true], [false; 4]] {
            assert_eq!(label(&ws, cx).as_deref(), Some(DISCUSS), "the page under the layer");
            back(cx);
            assert_eq!((open(cx), page(&ws, cx)), (left, Page::Stage));
        }
        // The form for a new project lies on a page too.
        cx.simulate_keystrokes("cmd-n");
        assert_eq!(label(&ws, cx).as_deref(), Some(DISCUSS));
        back(cx);
        ws.read_with(cx, |ws, _| assert!(ws.new_project.is_none() && ws.page == Page::Stage));
        back(cx);
        assert_eq!(page(&ws, cx), Page::Home);
    }

    #[gpui_kit::test]
    fn back_keeps_the_draft_and_the_run(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            bind_keys(cx);
        });
        let te = crate::test_util::slow_engine();
        te.engine.create_project(ProjectConfig::new("Acme CRM", "Acme", Track::Fixed)).unwrap();
        let engine = te.engine.clone();
        let (ws, cx) = cx.add_window_view(|window, cx| Workspace::new(engine, window, cx));
        ws.update(cx, |ws, cx| ws.select("acme-crm".into(), StageKind::Discuss, cx));
        cx.run_until_parked();
        let msg = sdp_agents::PersonMessage { text: "@product-manager hi".into(), ..Default::default() };
        te.engine.send_message("acme-crm", StageKind::Discuss, msg).unwrap();
        let composer = ws.read_with(cx, |ws, _| ws.composer.clone());
        cx.update(|window, cx| {
            composer.update(cx, |c, cx| {
                c.set_text("my draft", window, cx);
                c.focus(window, cx);
            })
        });
        // The key works while the person types.
        back(cx);
        assert_eq!(page(&ws, cx), Page::Home);
        assert!(!te.engine.live_run_ids().is_empty(), "the run goes on");
        ws.update(cx, |ws, cx| ws.select("acme-crm".into(), StageKind::Discuss, cx));
        cx.run_until_parked();
        composer.read_with(cx, |c, cx| assert_eq!(c.text(cx), "my draft"));
        te.engine.cancel_all();
    }

    #[gpui_kit::test]
    fn a_home_row_that_goes_2_places_is_1_step(cx: &mut TestAppContext) {
        let (_te, ws, cx) = start(cx);
        let need = sdp_core::NeedItem {
            project: "acme-crm".into(),
            project_name: "Acme CRM".into(),
            stage: StageKind::Discuss,
            text: String::new(),
            action: sdp_core::StepAction::OpenStage(StageKind::FeatureLock),
        };
        ws.update(cx, |ws, cx| ws.open_need(need, cx));
        assert_eq!(at(&ws, cx).1.unwrap().1, StageKind::FeatureLock);
        back(cx);
        assert_eq!((page(&ws, cx), label(&ws, cx)), (Page::Home, None));
    }

    /// The match has no `_`: a new page must join this walk.
    fn after(page: &Page) -> Option<Page> {
        match page {
            Page::Home => Some(Page::Office),
            Page::Office => Some(Page::Stage),
            Page::Stage => Some(Page::Agents),
            Page::Agents => Some(Page::Settings(SettingsSection::General)),
            Page::Settings(_) => Some(Page::Achievements),
            Page::Achievements => Some(Page::ProjectSettings("acme-crm".into())),
            Page::ProjectSettings(_) => None,
        }
    }

    #[gpui_kit::test]
    fn every_page_has_a_way_back_to_home(cx: &mut TestAppContext) {
        let (_te, ws, cx) = start(cx);
        let mut next = Some(Page::Home);
        while let Some(to) = next {
            next = after(&to);
            ws.update(cx, |ws, cx| {
                ws.open_page(Page::Home, cx);
                ws.history = Default::default();
                ws.open_page(to.clone(), cx);
            });
            assert_eq!(label(&ws, cx).is_none(), to == Page::Home, "{to:?}");
            back(cx);
            assert_eq!(page(&ws, cx), Page::Home, "{to:?}");
        }
    }
}
