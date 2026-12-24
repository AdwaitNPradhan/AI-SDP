//! Small drawn parts the views share. Pure geometry and colour choices live here, so tests can check them.

pub mod badge;
pub mod chip;
pub mod gate_line;
pub mod run_dots;
pub mod score_ring;
pub mod stage_dots;

// Some parts wait for the task that draws them (chips A11, run dots A12, badges D2).
#[allow(unused_imports)]
pub use badge::badge;
#[allow(unused_imports)]
pub use chip::chip;
pub use gate_line::gate_line;
#[cfg(test)]
pub use gate_line::gate_text;
#[allow(unused_imports)]
pub use run_dots::{DotState, DotStyle, dot_style, run_dot};
pub use score_ring::score_ring;
pub use stage_dots::stage_dots;

use gpui_kit::{Bounds, Hsla, PathBuilder, Pixels, Window, point, px};

/// Strokes an arc that starts `start_deg` clockwise from the top and runs `sweep_deg`.
pub(crate) fn paint_arc(
    bounds: Bounds<Pixels>,
    width: f32,
    start_deg: f32,
    sweep_deg: f32,
    color: Hsla,
    window: &mut Window,
) {
    if sweep_deg <= 0.0 {
        return;
    }
    let size = f32::from(bounds.size.width.min(bounds.size.height));
    let r = (size - width) / 2.0;
    let (cx, cy) = (f32::from(bounds.origin.x) + size / 2.0, f32::from(bounds.origin.y) + size / 2.0);
    let at = |deg: f32| {
        let a = deg.to_radians();
        point(px(cx + r * a.sin()), px(cy - r * a.cos()))
    };
    let sweep = sweep_deg.min(359.99);
    let mut path = PathBuilder::stroke(px(width));
    path.move_to(at(start_deg));
    // Two halves, so a sweep near 360 degrees never flips the arc's direction.
    let mid = start_deg + sweep / 2.0;
    path.arc_to(point(px(r), px(r)), px(0.), false, true, at(mid));
    path.arc_to(point(px(r), px(r)), px(0.), false, true, at(start_deg + sweep));
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}
