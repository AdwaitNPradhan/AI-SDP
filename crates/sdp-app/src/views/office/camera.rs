//! The camera of the map: a zoom factor and an offset. Plain numbers, so the tests need no window.
//! A "map point" is in pixels at 100%. A "view point" counts from the top left corner of the map area.

use sdp_core::office::map::{self, Tile};

/// The side of 1 tile in pixels at 100%.
pub const TILE: f32 = 20.0;
pub const ZOOM_MIN: f32 = 0.5;
pub const ZOOM_MAX: f32 = 2.5;
/// The free border around the map after Fit, in pixels.
const MARGIN: f32 = 24.0;
/// The font sizes that the map uses. A new size for each zoom factor fills the glyph cache.
const FONT_STEPS: [f32; 5] = [9.0, 11.0, 13.0, 16.0, 20.0];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    pub zoom: f32,
    /// The map point at the top left corner of the view.
    pub x: f32,
    pub y: f32,
}

/// The middle of a tile as a map point.
pub fn center(t: Tile) -> (f32, f32) {
    ((t.x as f32 + 0.5) * TILE, (t.y as f32 + 0.5) * TILE)
}

impl Camera {
    pub fn to_view(self, (mx, my): (f32, f32)) -> (f32, f32) {
        ((mx - self.x) * self.zoom, (my - self.y) * self.zoom)
    }

    pub fn to_map(self, (vx, vy): (f32, f32)) -> (f32, f32) {
        (vx / self.zoom + self.x, vy / self.zoom + self.y)
    }

    pub fn tile_at(&self, at: (f32, f32)) -> Tile {
        let (mx, my) = self.to_map(at);
        Tile { x: (mx / TILE).floor() as i32, y: (my / TILE).floor() as i32 }
    }

    /// The whole map in the middle of a view of this size, with a margin.
    pub fn fit((w, h): (f32, f32)) -> Camera {
        let (map_w, map_h) = (map::W as f32 * TILE, map::H as f32 * TILE);
        let zoom = ((w - 2.0 * MARGIN) / map_w).min((h - 2.0 * MARGIN) / map_h).clamp(ZOOM_MIN, ZOOM_MAX);
        Camera { zoom, x: (map_w - w / zoom) / 2.0, y: (map_h - h / zoom) / 2.0 }
    }

    /// Multiplies the zoom by `factor`. The map point under the view point `at` stays in its place.
    pub fn zoom_at(&mut self, factor: f32, at: (f32, f32)) {
        let anchor = self.to_map(at);
        self.zoom = (self.zoom * factor).clamp(ZOOM_MIN, ZOOM_MAX);
        self.x = anchor.0 - at.0 / self.zoom;
        self.y = anchor.1 - at.1 / self.zoom;
    }

    /// Moves the map by a distance in view pixels.
    pub fn pan(&mut self, (dx, dy): (f32, f32)) {
        self.x -= dx / self.zoom;
        self.y -= dy / self.zoom;
    }

    /// Moves the view as little as possible, so that the tile and 2 tiles around it are in the view.
    pub fn keep_visible(&mut self, t: Tile, (w, h): (f32, f32)) {
        let (lo_x, lo_y) = ((t.x - 2) as f32 * TILE, (t.y - 2) as f32 * TILE);
        let (hi_x, hi_y) = ((t.x + 3) as f32 * TILE, (t.y + 3) as f32 * TILE);
        self.x = self.x.max(hi_x - w / self.zoom).min(lo_x);
        self.y = self.y.max(hi_y - h / self.zoom).min(lo_y);
    }

    /// The font size for a text that is `base` pixels at 100%: the nearest step.
    pub fn font_px(&self, base: f32) -> f32 {
        let want = base * self.zoom;
        FONT_STEPS.into_iter().min_by(|a, b| (a - want).abs().total_cmp(&(b - want).abs())).unwrap_or(base)
    }

    /// True when a block of tiles is in a view of this size, in part or as a whole.
    pub fn shows(&self, r: map::Rect, (w, h): (f32, f32)) -> bool {
        let (x0, y0) = self.to_view((r.x as f32 * TILE, r.y as f32 * TILE));
        let (x1, y1) = self.to_view(((r.x + r.w) as f32 * TILE, (r.y + r.h) as f32 * TILE));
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
    fn a_point_maps_to_the_map_and_back_at_50_100_and_250_percent() {
        for zoom in [0.5, 1.0, 2.5] {
            let cam = Camera { zoom, x: 130.0, y: -40.0 };
            for p in [(0.0, 0.0), (333.0, 17.5), (1240.0, 680.0)] {
                assert!(near(cam.to_map(cam.to_view(p)), p), "{zoom} {p:?}");
            }
            assert!(near(cam.to_view((130.0, -40.0)), (0.0, 0.0)));
            assert!(near(cam.to_view((230.0, -40.0)), (100.0 * zoom, 0.0)));
        }
        let cam = Camera { zoom: 2.5, x: 0.0, y: 0.0 };
        assert_eq!(cam.tile_at(cam.to_view(center(Tile { x: 12, y: 7 }))), Tile { x: 12, y: 7 });
        assert_eq!(cam.tile_at((-1.0, 0.0)), Tile { x: -1, y: 0 });
    }

    #[test]
    fn fit_shows_the_whole_map_with_a_margin() {
        let view = (1000.0, 640.0);
        let cam = Camera::fit(view);
        let (left, top) = cam.to_view((0.0, 0.0));
        let (right, bottom) = cam.to_view((map::W as f32 * TILE, map::H as f32 * TILE));
        assert!(left >= 23.9 && top >= 23.9 && right <= view.0 - 23.9 && bottom <= view.1 - 23.9);
        assert!(near((left, top), (view.0 - right, view.1 - bottom)));
        // A very small view does not go below the smallest zoom.
        assert_eq!(Camera::fit((200.0, 100.0)).zoom, ZOOM_MIN);
        assert_eq!(Camera::fit((9000.0, 9000.0)).zoom, ZOOM_MAX);
    }

    #[test]
    fn zoom_keeps_the_point_under_the_pointer_and_stays_in_the_limits() {
        let mut cam = Camera { zoom: 1.0, x: 50.0, y: 20.0 };
        let at = (400.0, 300.0);
        let under = cam.to_map(at);
        cam.zoom_at(1.25, at);
        assert!((cam.zoom - 1.25).abs() < 0.001);
        assert!(near(cam.to_map(at), under));
        for _ in 0..20 {
            cam.zoom_at(1.25, at);
        }
        assert_eq!(cam.zoom, ZOOM_MAX);
        assert!(near(cam.to_map(at), under));
        for _ in 0..40 {
            cam.zoom_at(0.8, at);
        }
        assert_eq!(cam.zoom, ZOOM_MIN);
    }

    #[test]
    fn pan_moves_the_map_with_the_pointer() {
        let mut cam = Camera { zoom: 2.0, x: 100.0, y: 100.0 };
        let before = cam.to_view((300.0, 300.0));
        cam.pan((30.0, -10.0));
        assert!(near(cam.to_view((300.0, 300.0)), (before.0 + 30.0, before.1 - 10.0)));
    }

    #[test]
    fn keep_visible_moves_the_view_only_when_it_must() {
        let view = (400.0, 300.0);
        let mut cam = Camera { zoom: 1.0, x: 0.0, y: 0.0 };
        cam.keep_visible(Tile { x: 5, y: 5 }, view);
        assert_eq!(cam, Camera { zoom: 1.0, x: 0.0, y: 0.0 });
        cam.keep_visible(Tile { x: 30, y: 5 }, view);
        assert!(near((cam.x, cam.y), (33.0 * TILE - 400.0, 0.0)));
        cam.keep_visible(Tile { x: 3, y: 20 }, view);
        assert!(near((cam.x, cam.y), (1.0 * TILE, 23.0 * TILE - 300.0)));
    }

    #[test]
    fn font_sizes_change_in_steps() {
        let size = |zoom| Camera { zoom, x: 0.0, y: 0.0 }.font_px(11.0);
        assert_eq!((size(0.5), size(1.0), size(1.1), size(1.5), size(2.5)), (9.0, 11.0, 13.0, 16.0, 20.0));
    }

    #[test]
    fn shows_is_false_for_a_block_outside_the_view() {
        let cam = Camera { zoom: 1.0, x: 400.0, y: 0.0 };
        let view = (300.0, 300.0);
        assert!(!cam.shows(map::Rect { x: 2, y: 1, w: 18, h: 13 }, view));
        assert!(cam.shows(map::Rect { x: 22, y: 1, w: 18, h: 13 }, view));
    }
}
