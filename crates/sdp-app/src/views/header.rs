//! Stage title, score ring, what the gate needs, and the Lock and Pass buttons (each asks first).

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sdp_core::StageKind;

use super::parts::{gate_line, score_ring};
use super::right_panel::run_circle;
use super::workspace::{Confirm, Workspace};
use crate::state::{LATER_BUTTON, header_actions, is_complete};
use crate::theme::{MONO, Tokens};

/// The right panel shows every run; the header has room for these.
const MAX_CIRCLES: usize = 8;

pub fn render_header(ws: &Workspace, slug: &str, stage: StageKind, t: Tokens, cx: &mut Context<Workspace>) -> Div {
    let mut row = h_flex().flex_none().h(px(64.)).gap_4().px_6().items_center().child(
        h_flex()
            .gap_2()
            .items_baseline()
            .child(div().font_family(MONO).text_sm().text_color(t.mute).child(format!("{} ·", &stage.dir_name()[..2])))
            .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child(stage.label())),
    );
    let Some(view) = &ws.view else { return row };
    if stage == StageKind::Discuss {
        let bar = ws.projects.iter().find(|p| p.config.slug == slug).map_or(80, |p| p.config.score_bar);
        row = row.child(score_ring(view.score(), bar, t));
    }
    if !view.gate.checks.is_empty() {
        row = row.child(gate_line(&view.gate, t).flex_1().min_w_0().truncate());
    } else {
        row = row.child(div().flex_1());
    }
    let thread = ws.thread.read(cx);
    let circles: Vec<_> = thread
        .research_runs()
        .take(MAX_CIRCLES)
        .map(|r| run_circle("header", ws, slug, stage, r, &thread.status_of(r), t))
        .collect();
    row = row.child(h_flex().flex_none().children(circles));
    row = row.child(
        Button::new("files")
            .small()
            .ghost()
            .label("Files")
            .tooltip("Inputs, results and runs of this stage (⌘I)")
            .on_click(cx.listener(|this, _, _, cx| this.toggle_right_panel(cx))),
    );

    // Every chat counts: the engine locks no stage with a live run.
    let live = ws.engine.live_runs(slug, stage);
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
                .children(
                    ws.unlock_reason()
                        .filter(|_| c == Confirm::Unlock)
                        .map(|reason| div().w(px(300.)).child(Input::new(reason).small())),
                )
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
                .on_click(cx.listener(|this, _, window, cx| this.ask_unlock(window, cx))),
        ),
        None => row.child(
            Button::new("lock")
                .small()
                .label("Lock")
                .disabled(!actions.lock)
                .when(!is_complete(stage), |b| b.tooltip(LATER_BUTTON))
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
                .when(!is_complete(stage), |b| b.tooltip(LATER_BUTTON))
                .on_click(cx.listener(|this, _, _, cx| this.set_confirm(Some(Confirm::Pass), cx))),
        )
    })
}
