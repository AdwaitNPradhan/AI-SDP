//! The 40 px score ring: an arc for the score and a tick at the bar.

use gpui_kit::*;

use super::paint_arc;
use crate::theme::{MONO, Tokens};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RingGeometry {
    pub sweep_deg: f32,
    pub tick_deg: f32,
}

/// Starts at the top and runs clockwise; 0..=100 maps to 0..=360 degrees. None without a score: the
/// tick of the bar alone looks like a stray line.
pub fn ring_geometry(score: Option<u8>, bar: u8) -> Option<RingGeometry> {
    let deg = |v: u8| f32::from(v.min(100)) * 3.6;
    score.map(|score| RingGeometry { sweep_deg: deg(score), tick_deg: deg(bar) })
}

pub fn score_ring(score: Option<u8>, bar: u8, t: Tokens) -> impl IntoElement {
    let g = ring_geometry(score, bar);
    let arc = if score.is_some_and(|s| s >= bar) { t.accent } else { t.ink };
    let (track, tick) = (t.line, t.mute);
    div()
        .relative()
        .size(px(40.))
        .flex_none()
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    paint_arc(bounds, 3.0, 0.0, 360.0, track, window);
                    if let Some(g) = g {
                        paint_arc(bounds, 3.0, 0.0, g.sweep_deg, arc, window);
                        paint_arc(bounds, 5.0, g.tick_deg - 2.0, 4.0, tick, window);
                    }
                },
            )
            .absolute()
            .size_full(),
        )
        .child(
            div()
                .absolute()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .font_family(MONO)
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.ink)
                .child(score.map_or("–".to_string(), |s| s.to_string())),
        )
}

#[cfg(test)]
mod tests {
    use super::ring_geometry;

    #[test]
    fn ring_maps_score_and_bar() {
        let g = ring_geometry(Some(72), 80).unwrap();
        assert!((g.sweep_deg - 259.2).abs() < 0.01);
        assert!((g.tick_deg - 288.0).abs() < 0.01);
        assert_eq!(ring_geometry(Some(120), 80).unwrap().sweep_deg, 360.0);
        assert_eq!(ring_geometry(None, 80), None, "no score: only the track");
    }
}
