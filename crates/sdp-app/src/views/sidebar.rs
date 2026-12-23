//! Projects and their six stages, with a mark, a label and the score.

use gpui_kit::component::button::Button;
use gpui_kit::component::Sizable as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use sdp_core::StageKind;

use super::workspace::Workspace;
use crate::state::{stage_mark, status_name};
use crate::theme::Tokens;

pub fn render_sidebar(ws: &Workspace, t: Tokens, cx: &mut Context<Workspace>) -> impl IntoElement {
    let mut list = v_flex().gap_3();
    for p in &ws.projects {
        let slug = p.config.slug.clone();
        let mut rows = v_flex().gap_px();
        for (stage, state) in &p.stages {
            let selected = ws.selected.as_ref().is_some_and(|(s, k)| *s == slug && k == stage);
            let (row_slug, row_stage) = (slug.clone(), *stage);
            let status = status_name(state.status);
            let score = state.score.map(|s| s.to_string()).unwrap_or_default();
            rows = rows.child(
                h_flex()
                    .id(SharedString::from(format!("stage-{slug}-{}", stage.dir_name())))
                    .gap_2()
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .when(selected, |d| d.bg(t.accent.opacity(0.14)))
                    .hover(|d| d.bg(t.accent.opacity(0.08)))
                    .on_click(cx.listener(move |this, _, _, cx| this.select(row_slug.clone(), row_stage, cx)))
                    .child(
                        div()
                            .id(SharedString::from(format!("mark-{slug}-{}", stage.dir_name())))
                            .w(px(16.))
                            .child(stage_mark(state.status))
                            .tooltip(move |window, cx| Tooltip::new(status).build(window, cx)),
                    )
                    .child(div().flex_1().text_sm().child(stage_label(*stage)))
                    .child(div().text_xs().text_color(t.muted).child(score)),
            );
        }
        list = list
            .child(
                v_flex()
                    .gap_1()
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(p.config.name.clone()))
                    .child(rows),
            );
    }
    if ws.projects.is_empty() {
        list = list.child(div().text_sm().text_color(t.muted).child("No projects yet."));
    }
    v_flex()
        .w(px(260.))
        .h_full()
        .flex_none()
        .bg(t.panel)
        .border_r_1()
        .border_color(t.border)
        .p_3()
        .gap_3()
        .child(
            h_flex()
                .justify_between()
                .child(div().text_sm().text_color(t.muted).child("Projects"))
                .child(
                    Button::new("new-project")
                        .small()
                        .label("+ Project")
                        .on_click(cx.listener(|this, _, window, cx| this.open_new_project(window, cx))),
                ),
        )
        .child(div().id("project-list").flex_1().overflow_y_scroll().child(list))
}

fn stage_label(stage: StageKind) -> &'static str {
    stage.label()
}
