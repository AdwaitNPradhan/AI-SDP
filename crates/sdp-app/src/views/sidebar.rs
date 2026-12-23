//! Projects and stages. The selected project is open; the others show their six stage dots.

use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::parts::stage_dots;
use super::workspace::Workspace;
use crate::state::{current_stage, stage_mark, status_name};
use crate::theme::{MONO, Tokens};

pub fn render_sidebar(ws: &Workspace, t: Tokens, cx: &mut Context<Workspace>) -> impl IntoElement {
    let mut list = v_flex().gap_2();
    for p in &ws.projects {
        let slug = p.config.slug.clone();
        let shown = ws.selected.as_ref().filter(|(s, _)| *s == slug).map(|(_, k)| *k);
        let active = shown.unwrap_or_else(|| current_stage(&p.stages));
        let dots: Vec<_> = p.stages.iter().map(|(k, s)| (*k, s.status, s.score)).collect();
        let head_slug = slug.clone();
        let mut block = v_flex().gap_px().child(
            h_flex()
                .id(SharedString::from(format!("project-{slug}")))
                .gap_2()
                .px_2()
                .py_1p5()
                .rounded(t.radius_btn)
                .cursor_pointer()
                .hover(|d| d.bg(t.soft))
                .on_click(cx.listener(move |this, _, _, cx| this.select(head_slug.clone(), active, cx)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_sm()
                        .font_weight(if shown.is_some() { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                        .text_color(if shown.is_some() { t.ink } else { t.mute })
                        .child(p.config.name.clone()),
                )
                .child(stage_dots(&dots, active, t)),
        );
        if shown.is_some() {
            for (stage, state) in &p.stages {
                let selected = shown == Some(*stage);
                let (row_slug, row_stage) = (slug.clone(), *stage);
                let status = status_name(state.status);
                block = block.child(
                    h_flex()
                        .id(SharedString::from(format!("stage-{slug}-{}", stage.dir_name())))
                        .gap_2()
                        .pl_4()
                        .pr_2()
                        .py_1p5()
                        .rounded(t.radius_btn)
                        .cursor_pointer()
                        .text_sm()
                        .text_color(if selected { t.ink } else { t.mute })
                        .when(selected, |d| d.bg(t.soft).font_weight(FontWeight::MEDIUM))
                        .hover(|d| d.bg(t.soft))
                        .on_click(cx.listener(move |this, _, _, cx| this.select(row_slug.clone(), row_stage, cx)))
                        .tooltip(move |window, cx| Tooltip::new(status).build(window, cx))
                        .child(div().w(px(14.)).text_xs().child(stage_mark(state.status)))
                        .child(div().flex_1().child(stage.label()))
                        .children(state.score.map(|s| div().font_family(MONO).text_xs().child(s.to_string()))),
                );
            }
        }
        list = list.child(block);
    }
    if ws.projects.is_empty() {
        list = list.child(div().px_2().text_sm().text_color(t.mute).child("No projects yet."));
    }
    v_flex()
        .w(px(248.))
        .h_full()
        .flex_none()
        .bg(t.side)
        .p_3()
        .gap_3()
        .child(div().id("project-list").flex_1().overflow_y_scroll().child(list))
        .child(
            Button::new("new-project")
                .small()
                .ghost()
                .label("+ Project")
                .on_click(cx.listener(|this, _, window, cx| this.open_new_project(window, cx))),
        )
}
