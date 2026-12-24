//! The list of keyboard shortcuts, over the page.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{FocusTrapElement as _, Sizable as _, h_flex, v_flex};
use gpui_kit::*;

use crate::shell::actions::has_feature;
use crate::shell::shortcuts::{SHORTCUTS, ShortcutGroup, display_keys};
use crate::theme::{MONO, Tokens};
use crate::views::workspace::Workspace;

pub fn render_shortcuts_sheet(focus: &FocusHandle, t: Tokens, cx: &mut Context<Workspace>) -> Div {
    let groups = ShortcutGroup::ALL.map(|group| {
        let rows = SHORTCUTS.iter().filter(|s| s.group == group && has_feature(s.id)).map(|s| {
            h_flex()
                .justify_between()
                .child(s.label)
                .children(s.keys.map(|k| div().font_family(MONO).text_color(t.mute).child(display_keys(k))))
        });
        v_flex().gap_1().child(div().text_xs().text_color(t.mute).child(group.label())).children(rows)
    });
    let close = Button::new("close-shortcuts")
        .small()
        .ghost()
        .label("Close")
        .on_click(cx.listener(|ws, _, _, cx| ws.set_sheet_open(false, cx)));
    let card = v_flex()
        .id("shortcuts-sheet")
        .role(Role::Dialog)
        .aria_label("Keyboard shortcuts")
        .w(px(420.))
        .max_h(relative(0.9))
        .p_4()
        .gap_3()
        .bg(t.card)
        .border_1()
        .border_color(t.line)
        .rounded(t.radius_card)
        .shadow_md()
        .text_sm()
        .child(
            h_flex()
                .justify_between()
                .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Keyboard shortcuts"))
                .child(close),
        )
        .child(
            div().id("shortcut-list").flex_1().min_h_0().overflow_y_scroll().child(v_flex().gap_3().children(groups)),
        )
        .focus_trap("shortcuts-sheet", focus);
    div().absolute().inset_0().occlude().flex().items_center().justify_center().child(card)
}
