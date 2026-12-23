//! Inputs, artifacts and runs of the stage, and Push to team.

use gpui_kit::component::button::Button;
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::*;
use sdp_core::{RunState, StageKind, ThreadItem};

use super::workspace::Workspace;
use crate::state::{CardStatus, open_args};
use crate::theme::{MONO, Tokens};

pub fn render_right_panel(ws: &Workspace, slug: &str, stage: StageKind, t: Tokens, cx: &mut Context<Workspace>) -> Div {
    let dir = ws.engine.stage_dir(slug, stage);
    let section = |title: &'static str| div().pt_2().text_xs().text_color(t.mute).child(title);
    let file_rows = |sub: &'static str, files: &[String]| {
        let mut list = v_flex().gap_px();
        for f in files {
            let path = dir.join(sub).join(f);
            list = list.child(
                div()
                    .id(SharedString::from(format!("{sub}-{f}")))
                    .text_sm()
                    .px_1()
                    .rounded_sm()
                    .cursor_pointer()
                    .hover(|d| d.bg(t.soft))
                    .child(f.clone())
                    .on_click(move |_, _, _| {
                        let _ = std::process::Command::new("open").args(open_args(&path)).spawn();
                    }),
            );
        }
        if files.is_empty() {
            list = list.child(div().text_sm().text_color(t.mute).child("None yet"));
        }
        list
    };
    let (inputs, artifacts, runs) = match &ws.view {
        Some(v) => (v.inputs.clone(), v.artifacts.clone(), v.thread.clone()),
        None => Default::default(),
    };
    let mut run_list = v_flex().gap_px();
    for item in runs.iter().rev() {
        if let ThreadItem::Run(r) = item {
            let status = match r.state {
                RunState::Ended(s) => CardStatus::from_ended(s, &r.text),
                RunState::Running => CardStatus::Running,
            };
            let short: String = r.run_id.chars().rev().take(6).collect::<Vec<_>>().into_iter().rev().collect();
            run_list = run_list.child(
                h_flex()
                    .gap_2()
                    .text_xs()
                    .child(div().font_family(MONO).text_color(t.mute).child(short))
                    .child(div().flex_1().min_w_0().truncate().child(ws.engine.agent_name(&r.agent)))
                    .child(div().flex_none().child(status.label())),
            );
        }
    }
    v_flex()
        .w(px(280.))
        .h_full()
        .flex_none()
        .border_l_1()
        .border_color(t.line)
        .bg(t.side)
        .p_3()
        .gap_1()
        .child(
            div()
                .id("right-lists")
                .flex_1()
                .overflow_y_scroll()
                .child(section("Inputs"))
                .child(file_rows("inputs", &inputs))
                .child(section("Artifacts"))
                .child(file_rows("artifacts", &artifacts))
                .child(section("Runs"))
                .child(run_list),
        )
        .children(ws.push_status.clone().map(|s| div().text_xs().text_color(t.mute).child(s)))
        .child(
            Button::new("push")
                .small()
                .label("Push to team")
                .on_click(cx.listener(|this, _, _, cx| this.push_to_team(cx))),
        )
}
