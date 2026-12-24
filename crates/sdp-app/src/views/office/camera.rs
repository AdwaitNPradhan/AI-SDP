//! The camera of the map: a zoom factor and an offset. Plain numbers, so the tests need no window.
//! A "map point" is in pixels at 100%. A "view point" counts from the top left corner of the map area.

use sdp_core::office::map;

pub const ZOOM_MIN: f32 = 0.4;
pub const ZOOM_MAX: f32 = 3.0;
/// The free border around the map after Fit, in pixels.
const MARGIN: f32 = 20.0;
/// The font sizes that the map uses. A new size for each zoom factor fills the glyph cache.
const FONT_STEPS: [f32; 5] = [9.0, 11.0, 13.0, 16.0, 20.0];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    pub zoom: f32,
    /// The map point at the top left corner of the view.
    pub x: f32,
    pub y: f32,
}

impl Camera {
    pub fn to_view(self, (mx, my): (f32, f32)) -> (f32, f32) {
        ((mx - self.x) * self.zoom, (my - self.y) * self.zoom)
    }

    pub fn to_map(self, (vx, vy): (f32, f32)) -> (f32, f32) {
        (vx / self.zoom + self.x, vy / self.zoom + self.y)
    }

    /// The whole map in the middle of a view of this size, with a margin.
    pub fn fit((w, h): (f32, f32)) -> Camera {
        let zoom = ((w - 2.0 * MARGIN) / map::W).min((h - 2.0 * MARGIN) / map::H).clamp(ZOOM_MIN, ZOOM_MAX);
        Camera { zoom, x: (map::W - w / zoom) / 2.0, y: (map::H - h / zoom) / 2.0 }
    }

    /// Multiplies the zoom by `factor`. The map point under the view point `at` stays in its place, when the
    /// middle of the view stays on the map.
    pub fn zoom_at(&mut self, factor: f32, at: (f32, f32), size: (f32, f32)) {
        if !factor.is_finite() {
            return;
        }
        let anchor = self.to_map(at);
        self.zoom = (self.zoom * factor).clamp(ZOOM_MIN, ZOOM_MAX);
        self.x = anchor.0 - at.0 / self.zoom;
        self.y = anchor.1 - at.1 / self.zoom;
        self.pan((0.0, 0.0), size);
    }

    /// Moves the map by a distance in view pixels. The middle of the view stays on the map.
    pub fn pan(&mut self, (dx, dy): (f32, f32), (w, h): (f32, f32)) {
        let (half_w, half_h) = (w / self.zoom / 2.0, h / self.zoom / 2.0);
        self.x = (self.x - dx / self.zoom).clamp(-half_w, map::W - half_w);
        self.y = (self.y - dy / self.zoom).clamp(-half_h, map::H - half_h);
    }

    /// Moves the view by the least distance that shows a whole block with a free border.
    pub fn keep_visible(&mut self, r: map::Rect, (w, h): (f32, f32)) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let pad = MARGIN / self.zoom;
        self.x = self.x.min(r.x - pad).max(r.x + r.w + pad - w / self.zoom);
        self.y = self.y.min(r.y - pad).max(r.y + r.h + pad - h / self.zoom);
    }

    /// The font size for a text that is `base` pixels at 100%: the nearest step.
    pub fn font_px(&self, base: f32) -> f32 {
        let want = base * self.zoom;
        FONT_STEPS.into_iter().min_by(|a, b| (a - want).abs().total_cmp(&(b - want).abs())).unwrap_or(base)
    }

    /// True when a block is in a view of this size, in part or as a whole.
    pub fn shows(&self, r: map::Rect, (w, h): (f32, f32)) -> bool {
        let (x0, y0) = self.to_view((r.x, r.y));
        let (x1, y1) = self.to_view((r.x + r.w, r.y + r.h));
        x1 > 0.0 && y1 > 0.0 && x0 < w && y0 < h
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: (f32, f32), b: (f32, f32)) -> bool {
        (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01
    }

    #[test]
    fn a_point_maps_to_the_map_and_back() {
        for zoom in [0.5, 1.0, 2.5] {
            let cam = Camera { zoom, x: 130.0, y: -40.0 };
            for p in [(0.0, 0.0), (333.0, 17.5), (1240.0, 680.0)] {
                assert!(near(cam.to_map(cam.to_view(p)), p), "{zoom} {p:?}");
            }
            assert!(near(cam.to_view((230.0, -40.0)), (100.0 * zoom, 0.0)));
        }
    }

    #[test]
    fn fit_shows_the_whole_map_in_the_middle() {
        let view = (1500.0, 1000.0);
        let cam = Camera::fit(view);
        let (left, top) = cam.to_view((0.0, 0.0));
        let (right, bottom) = cam.to_view((map::W, map::H));
        assert!(left >= MARGIN - 0.1 && top >= MARGIN - 0.1);
        assert!(near((left, top), (view.0 - right, view.1 - bottom)));
        assert_eq!(Camera::fit((200.0, 100.0)).zoom, ZOOM_MIN);
        assert_eq!(Camera::fit((90000.0, 90000.0)).zoom, ZOOM_MAX);
    }

    #[test]
    fn zoom_keeps_the_point_under_the_pointer_and_stays_in_the_limits() {
        let mut cam = Camera { zoom: 1.0, x: 50.0, y: 20.0 };
        let (at, view) = ((400.0, 300.0), (800.0, 600.0));
        let under = cam.to_map(at);
        for (factor, limit) in [(1.25, ZOOM_MAX), (0.8, ZOOM_MIN)] {
            for _ in 0..40 {
                cam.zoom_at(factor, at, view);
            }
            assert_eq!(cam.zoom, limit);
            assert!(near(cam.to_map(at), under));
        }
        let before = cam;
        cam.zoom_at(f32::NAN, at, view);
        assert_eq!(cam, before);
        // A zoom at the empty border never loses the map.
        let tall = (400.0, 900.0);
        let mut cam = Camera::fit(tall);
        cam.zoom_at(100.0, (0.0, 0.0), tall);
        let (x, y) = cam.to_map((200.0, 450.0));
        assert!((0.0..=map::W).contains(&x) && (0.0..=map::H).contains(&y), "{x} {y}");
    }

    #[test]
    fn pan_moves_the_map_with_the_pointer_and_never_loses_it() {
        let view = (600.0, 400.0);
        let mut cam = Camera { zoom: 2.0, x: 100.0, y: 100.0 };
        let before = cam.to_view((300.0, 300.0));
        cam.pan((30.0, -10.0), view);
        assert!(near(cam.to_view((300.0, 300.0)), (before.0 + 30.0, before.1 - 10.0)));
        cam.pan((1.0e6, -1.0e6), view);
        assert!(near(cam.to_map((300.0, 200.0)), (0.0, map::H)));
    }

    #[test]
    fn font_sizes_change_in_steps() {
        let size = |zoom| Camera { zoom, x: 0.0, y: 0.0 }.font_px(11.0);
        assert_eq!((size(0.5), size(1.0), size(1.1), size(1.5), size(2.5)), (9.0, 11.0, 13.0, 16.0, 20.0));
    }

    #[test]
    fn shows_is_false_for_a_block_on_each_side_outside_the_view() {
        let cam = Camera { zoom: 1.0, x: 100.0, y: 100.0 };
        let block = |x, y| map::Rect { x, y, w: 50.0, h: 50.0 };
        assert!(cam.shows(block(80.0, 80.0), (300.0, 300.0)));
        for b in [block(40.0, 200.0), block(410.0, 200.0), block(200.0, 40.0), block(200.0, 410.0)] {
            assert!(!cam.shows(b, (300.0, 300.0)), "{b:?}");
        }
    }

    #[test]
    fn keep_visible_moves_the_least_distance_and_leaves_a_visible_block_alone() {
        let view = (400.0, 300.0);
        let mut cam = Camera { zoom: 2.0, x: 100.0, y: 100.0 };
        let block = |x, y| map::Rect { x, y, w: 20.0, h: 30.0 };
        let before = cam;
        cam.keep_visible(block(150.0, 150.0), view);
        assert_eq!(cam, before);
        for b in [block(20.0, 160.0), block(600.0, 20.0), block(150.0, 700.0)] {
            cam.keep_visible(b, view);
            let (x0, y0) = cam.to_view((b.x, b.y));
            let (x1, y1) = cam.to_view((b.x + b.w, b.y + b.h));
            assert!(x0 >= MARGIN - 0.1 && y0 >= MARGIN - 0.1, "{b:?}");
            assert!(x1 <= view.0 - MARGIN + 0.1 && y1 <= view.1 - MARGIN + 0.1, "{b:?}");
        }
        // Before the first layout the view has no size: nothing moves.
        let before = cam;
        cam.keep_visible(block(900.0, 900.0), (0.0, 0.0));
        assert_eq!(cam, before);
    }
}
