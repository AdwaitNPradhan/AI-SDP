//! A small rounded suggestion button (next steps, commands).

use gpui_kit::component::button::{Button, ButtonRounded};
use gpui_kit::component::Sizable as _;
use gpui_kit::*;

use crate::theme::Tokens;

pub fn chip(id: impl Into<ElementId>, label: &str, _t: Tokens) -> Button {
    Button::new(id).small().outline().rounded(ButtonRounded::Large).label(label.to_string())
}
