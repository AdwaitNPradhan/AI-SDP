//! The office page of the shell: the office view, or the first step when there is no project.

use gpui_kit::component::v_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sdp_core::office::Open;

use super::home::new_project_button;
use crate::theme::Tokens;
use crate::views::office::OfficeEvent;
use crate::views::workspace::Workspace;

pub fn render_office(ws: &Workspace, t: Tokens, cx: &mut Context<Workspace>) -> AnyElement {
    if !ws.projects.is_empty() {
        return div().size_full().child(ws.office.clone()).into_any_element();
    }
    let unreadable = ws.home.read(cx).unreadable();
    let text = match unreadable {
        true => "The projects cannot be read.",
        false => "The office shows the agents of a project.",
    };
    v_flex()
        .debug_selector(|| "office-empty".to_string())
        .size_full()
        .items_center()
        .justify_center()
        .gap_3()
        .child(div().text_sm().text_color(t.mute).child(text))
        .when(!unreadable, |d| {
            d.child(div().debug_selector(|| "office-new-project".to_string()).child(new_project_button(cx)))
        })
        .into_any_element()
}

impl Workspace {
    /// The office keeps its own project. The first time, it takes the last open one.
    pub(crate) fn load_office(&mut self, cx: &mut Context<Self>) {
        let projects: Vec<_> = self.projects.iter().map(|p| (p.config.slug.clone(), p.config.name.clone())).collect();
        let kept = self.office.read(cx).project().map(str::to_string);
        let wanted = kept.into_iter().chain(self.selected.iter().map(|(slug, _)| slug.clone()));
        let slug = wanted.chain(projects.iter().map(|(slug, _)| slug.clone()));
        let slug = slug.into_iter().find(|slug| projects.iter().any(|(s, _)| s == slug));
        let engine = self.engine.clone();
        self.office.update(cx, |office, cx| {
            office.set_projects(projects, cx);
            if let Some(slug) = slug {
                office.load(engine, slug, cx);
            }
        });
    }

    pub(crate) fn on_office_event(&mut self, event: &OfficeEvent, cx: &mut Context<Self>) {
        // The picture that the person clicked is of this project.
        let shown = self.office.read(cx).shown_project().map(str::to_string);
        match (event, shown) {
            (OfficeEvent::Open(Open::Stage(stage)), Some(slug)) => self.select(slug, *stage, cx),
            (OfficeEvent::Open(Open::Run { stage, chat, run_id }), Some(slug)) => {
                self.open_chat(slug, *stage, chat.clone(), cx);
                self.thread.update(cx, |th, cx| th.scroll_to_run(run_id, cx));
            }
            (OfficeEvent::SelectProject(slug), _) => {
                let (engine, slug) = (self.engine.clone(), slug.clone());
                self.office.update(cx, |office, cx| office.load(engine, slug, cx));
            }
            _ => {}
        }
    }
}
