//! One 10 px dot per run. Only a running dot moves: its arc turns once each second.
#![allow(dead_code)] // No view uses this part yet.

use std::time::Duration;

use gpui_kit::*;

use super::paint_arc;
use crate::theme::Tokens;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DotState {
    Waiting,
    Running,
    Done,
    Failed,
    Cancelled,
    Interrupted,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DotStyle {
    pub fill: Option<Hsla>,
    pub ring: Hsla,
    pub spins: bool,
}

pub fn dot_style(s: DotState, t: Tokens) -> DotStyle {
    match s {
        DotState::Waiting => DotStyle { fill: None, ring: t.mute, spins: false },
        DotState::Running => DotStyle { fill: None, ring: t.accent, spins: true },
        DotState::Done => DotStyle { fill: Some(t.accent), ring: t.accent, spins: false },
        DotState::Failed => DotStyle { fill: Some(t.danger), ring: t.danger, spins: false },
        DotState::Cancelled | DotState::Interrupted => DotStyle { fill: Some(t.line), ring: t.mute, spins: false },
    }
}

pub fn run_dot(s: DotState, t: Tokens) -> Div {
    let style = dot_style(s, t);
    let dot = div().size(px(10.)).flex_none().rounded_full();
    if style.spins {
        let (ring, track) = (style.ring, t.line);
        return dot.child(div().size_full().with_animation(
            "run-dot-spin",
            Animation::new(Duration::from_secs(1)).repeat(),
            move |d, delta| {
                d.child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| {
                            paint_arc(bounds, 2.0, 0.0, 360.0, track, window);
                            paint_arc(bounds, 2.0, delta * 360.0, 120.0, ring, window);
                        },
                    )
                    .size_full(),
                )
            },
        ));
    }
    let dot = dot.border_2().border_color(style.ring);
    match style.fill {
        Some(fill) => dot.bg(fill),
        None => dot,
    }
}

#[cfg(test)]
mod tests {
    use super::{DotState, dot_style};
    use crate::theme::Tokens;

    #[test]
    fn dot_styles_follow_status() {
        let t = Tokens::light();
        assert_eq!(dot_style(DotState::Waiting, t).fill, None);
        assert!(dot_style(DotState::Running, t).spins);
        assert_eq!(dot_style(DotState::Done, t).fill, Some(t.accent));
        assert_eq!(dot_style(DotState::Failed, t).fill, Some(t.danger));
    }
}
