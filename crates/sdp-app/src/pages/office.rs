//! The slot for the Office view.

use gpui_kit::component::v_flex;
use gpui_kit::*;

use crate::theme::Tokens;

pub fn render_office(t: Tokens) -> AnyElement {
    v_flex()
        .size_full()
        .items_center()
        .justify_center()
        .text_color(t.mute)
        .child("Office view comes here")
        .into_any_element()
}
