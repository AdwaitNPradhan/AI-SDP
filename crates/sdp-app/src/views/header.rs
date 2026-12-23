//! Stage title, score, gate, and the Lock and Pass buttons (each asks first).

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sdp_core::StageKind;

use super::workspace::{Confirm, Workspace};
use crate::state::{gate_label, header_actions};
use crate::theme::Tokens;

pub fn render_header(ws: &Workspace, slug: &str, stage: StageKind, t: Tokens, cx: &mut Context<Workspace>) -> Div {
    let title = format!("{} · {}", &stage.dir_name()[..2], stage.label());
    let mut row = h_flex()
        .gap_3()
        .px_4()
        .py_3()
        .border_b_1()
        .border_color(t.line)
        .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child(title));
    let Some(view) = &ws.view else { return row };
    if stage == StageKind::Discuss {
        let bar = ws.projects.iter().find(|p| p.config.slug == slug).map_or(80, |p| p.config.score_bar);
        let score = view.state.score.map_or("–".to_string(), |s| s.to_string());
        row = row.child(div().text_sm().text_color(t.mute).child(format!("Score {score} / bar {bar}")));
    }
    let gate = gate_label(&view.gate);
    let gate_color = if view.gate.passed { t.accent } else { t.mute };
    row = row.child(div().text_sm().text_color(gate_color).child(gate)).child(div().flex_1());

    let live = ws.thread.read(cx).live_count();
    let actions = header_actions(&view.state, view.next_state.as_ref(), live);
    match ws.confirm {
        Some(c) => {
            let ask = match c {
                Confirm::Lock => "Lock this stage? Its plan is then fixed and saved to git.",
                Confirm::Pass => "Move to the next stage? The results go with it.",
                Confirm::Unlock => "Unlock? Later stages must then be done again.",
            };
            let yes = match c {
                Confirm::Lock => "Lock",
                Confirm::Pass => "Pass",
                Confirm::Unlock => "Unlock",
            };
            row.child(div().text_sm().child(ask))
                .when(c == Confirm::Unlock, |r| r.child(div().w(px(300.)).child(Input::new(&ws.unlock_reason).small())))
                .child(
                    Button::new("confirm-no")
                        .small()
                        .label("Cancel")
                        .on_click(cx.listener(|this, _, _, cx| this.set_confirm(None, cx))),
                )
                .child(
                    Button::new("confirm-yes")
                        .small()
                        .primary()
                        .label(yes)
                        .on_click(cx.listener(move |this, _, window, cx| this.confirmed(c, window, cx))),
                )
        }
        None if actions.unlock => row.child(
            Button::new("unlock")
                .small()
                .label("Unlock")
                .on_click(cx.listener(|this, _, _, cx| this.set_confirm(Some(Confirm::Unlock), cx))),
        ),
        None => row.child(
            Button::new("lock")
                .small()
                .label("Lock")
                .disabled(!actions.lock)
                .on_click(cx.listener(|this, _, _, cx| this.set_confirm(Some(Confirm::Lock), cx))),
        ),
    }
    .when(ws.confirm.is_none(), |row| {
        row.child(
            Button::new("pass")
                .small()
                .primary()
                .label("Next stage ▸")
                .disabled(!actions.pass)
                .on_click(cx.listener(|this, _, _, cx| this.set_confirm(Some(Confirm::Pass), cx))),
        )
    })
}
