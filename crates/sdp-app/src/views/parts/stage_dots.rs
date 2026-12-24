//! The six stages as a row of small dots: filled when locked, a ring for the active one.

use gpui_kit::component::h_flex;
use gpui_kit::*;
use sdp_core::{StageKind, StageStatus};

use crate::theme::Tokens;

pub fn stage_dots(stages: &[(StageKind, StageStatus, Option<u8>)], active: StageKind, t: Tokens) -> Div {
    let mut row = h_flex().gap_1p5().items_center();
    for (kind, status, _) in stages {
        let is_active = *kind == active;
        let size = if is_active { 10. } else { 8. };
        let dot = div().size(px(size)).flex_none().rounded_full().border_1();
        let dot = match status {
            StageStatus::Locked => dot.bg(t.accent).border_color(t.accent),
            StageStatus::GatePassed => dot.bg(t.wash).border_color(t.accent),
            StageStatus::Stale => dot.bg(t.warn_bg).border_color(t.warn),
            StageStatus::Active | StageStatus::NotStarted => {
                dot.border_color(if is_active { t.accent } else { t.line })
            }
        };
        row = row.child(if is_active { dot.border_2() } else { dot });
    }
    row
}
