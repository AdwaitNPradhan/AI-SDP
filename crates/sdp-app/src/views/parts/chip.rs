//! A small rounded suggestion button (next steps, commands).

use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonRounded};
use gpui_kit::*;

use crate::theme::Tokens;

pub fn chip(id: impl Into<ElementId>, label: &str, _t: Tokens) -> Button {
    with_label(Button::new(id).small().outline().rounded(ButtonRounded::Large), label)
}

/// A long label of an agent is cut; the tooltip has all of it.
pub fn with_label(button: Button, label: &str) -> Button {
    let short = short(label);
    let cut = short.ends_with('…') && short != label;
    let button = button.label(short);
    if cut { button.tooltip(label.to_string()) } else { button }
}

/// At most 60 characters on 1 line.
fn short(label: &str) -> String {
    const MAX: usize = 60;
    let line = label.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= MAX {
        return line;
    }
    line.chars().take(MAX - 1).chain(['…']).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_long_label_is_cut() {
        assert_eq!(super::short("Stripe"), "Stripe");
        assert_eq!(super::short(&"ü".repeat(60)), "ü".repeat(60));
        assert_eq!(super::short(&"ü".repeat(61)), format!("{}…", "ü".repeat(59)));
        assert_eq!(super::short("a\nb"), "a b");
    }
}
