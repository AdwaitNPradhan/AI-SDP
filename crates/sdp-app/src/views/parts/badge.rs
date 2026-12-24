//! A pill label; earned badges carry the accent wash, the rest stay grey.
#![allow(dead_code)] // No view uses this part yet.

use gpui_kit::*;

use crate::theme::Tokens;

pub fn badge(label: &str, earned: bool, t: Tokens) -> Div {
    let (bg, fg) = if earned { (t.wash, t.accent) } else { (t.soft, t.mute) };
    div().px_2().py_0p5().rounded_full().bg(bg).text_color(fg).text_xs().child(label.to_string())
}
