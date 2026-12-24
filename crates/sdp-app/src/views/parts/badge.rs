//! A badge: a round medal, its name, how to earn it, and where it stands. An earned one is green.

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use sdp_core::game::Badge;

use crate::theme::Tokens;

pub fn badge(b: &Badge, state: String, t: Tokens) -> Div {
    let (bg, fg, ink) = if b.earned.is_some() { (t.accent, t.on_accent, t.ink) } else { (t.soft, t.mute, t.mute) };
    let mark = if b.earned.is_some() { "✓" } else { "" };
    let medal = h_flex().flex_none().size(px(40.)).rounded_full().justify_center().bg(bg).text_color(fg).child(mark);
    h_flex().items_start().gap_3().child(medal).child(
        v_flex()
            .flex_1()
            .min_w_0()
            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(ink).child(b.title))
            .child(div().text_xs().text_color(t.mute).child(b.rule))
            .child(div().text_xs().text_color(if b.earned.is_some() { t.accent } else { t.mute }).child(state)),
    )
}
