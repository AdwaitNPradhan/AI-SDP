//! Draws the map: the pictures of the rooms and the people, and the text on top of them.

use gpui_kit::*;
use sdp_core::office::map::{self, Rect};
use sdp_core::office::{Person, PersonState, RoomView};
use sdp_core::{StageKind, StageStatus};

use super::art::{self, ArtSet};
use super::camera::Camera;
use super::list::state_text;
use super::queue_text;
use super::walk::Walker;
use crate::theme::{MONO, Tokens};

/// The base font size of the map, in pixels at 100%.
const FONT: f32 = 11.0;
/// The most characters of a name tag and of a speech bubble. 2 desks are 112 map pixels apart.
const TAG_MAX: usize = 15;
/// Below this zoom factor, only the people who need the user keep their text.
const TEXT_ZOOM: f32 = 0.6;

/// Everything that 1 paint needs.
pub struct Frame {
    pub camera: Camera,
    pub tokens: Tokens,
    pub dark: bool,
    pub art: ArtSet,
    /// The animation time in seconds.
    pub time: f32,
    pub rooms: Vec<RoomView>,
    pub people: Vec<Walker>,
    /// The place and the frame of "You". None: there is no project.
    pub you: Option<((f32, f32), usize)>,
    /// The id of the person with the ring: under the pointer, with the keyboard focus, or next to "You".
    pub marked: Option<String>,
}

/// Draws the map in `bounds`. Returns the number of shapes: pictures, quads, paths and text lines.
pub fn paint(frame: &Frame, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) -> usize {
    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        let mut p = Painter { frame, bounds, shapes: 0, window, cx };
        for room in &frame.rooms {
            if p.shows(map::room(room.stage)) || p.shows(map::plate(room.stage)) {
                p.room(room);
            }
        }
        // Between the rooms.
        if let Some((at, _)) = frame.you
            && !StageKind::ALL.iter().any(|s| map::room(*s).contains(at))
        {
            p.you();
            p.you_tag();
        }
        p.shapes
    })
}

/// A text of at most `max` characters.
fn short(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.into();
    }
    let cut: String = text.chars().take(max - 1).collect();
    format!("{}…", cut.trim_end())
}

/// The text of the tag of a queue, or `None` when it does not show. `drawn` people stand in the queue and `more`
/// runs have no place in it. `held` of them wait for the usage limit. At a small zoom only a count that the map does not draw stays.
fn tag_text(drawn: u32, more: u32, held: u32, zoom: f32) -> Option<String> {
    (drawn > 0 && (more > 0 || zoom >= TEXT_ZOOM)).then(|| queue_text(drawn + more, held))
}

/// The place of a whole sheet of frames, when 1 of its frames is in `cell`.
fn sheet(cell: Rect, column: usize, row: usize, rows: usize) -> Rect {
    Rect {
        x: cell.x - column as f32 * cell.w,
        y: cell.y - row as f32 * cell.h,
        w: art::COLUMNS as f32 * cell.w,
        h: rows as f32 * cell.h,
    }
}

struct Painter<'a> {
    frame: &'a Frame,
    bounds: Bounds<Pixels>,
    shapes: usize,
    window: &'a mut Window,
    cx: &'a mut App,
}

impl Painter<'_> {
    /// The window bounds of a block in map pixels.
    fn area(&self, r: Rect) -> Bounds<Pixels> {
        let (vx, vy) = self.frame.camera.to_view((r.x, r.y));
        let zoom = self.frame.camera.zoom;
        Bounds::new(self.bounds.origin + point(px(vx), px(vy)), size(px(r.w * zoom), px(r.h * zoom)))
    }

    fn at(&self, x: f32, y: f32) -> Point<Pixels> {
        self.area(Rect { x, y, w: 0.0, h: 0.0 }).origin
    }

    fn shows(&self, r: Rect) -> bool {
        let size = self.bounds.size;
        self.frame.camera.shows(r, (f32::from(size.width), f32::from(size.height)))
    }

    fn quad(&mut self, b: Bounds<Pixels>, radius: Pixels, color: Hsla, border: f32, line: Hsla) {
        self.window.paint_quad(quad(b, radius, color, px(border), line, BorderStyle::Solid));
        self.shapes += 1;
    }

    /// Draws the part of a picture that is in `part`. `whole` is the place of the whole picture.
    fn picture(&mut self, set: &art::Pictures, i: usize, whole: Bounds<Pixels>, part: Bounds<Pixels>) {
        // A picture that cannot be drawn is not a reason to stop the paint of the map.
        let _ = self.window.paint_image(part, whole, Corners::default(), set[i].clone(), 0, false);
        self.shapes += 1;
    }

    fn line(&self, text: impl Into<SharedString>, color: Hsla, mono: bool) -> ShapedLine {
        let text = text.into();
        let mut run = self.window.text_style().to_run(text.len());
        run.color = color;
        if mono {
            run.font.family = MONO.into();
        }
        self.window.text_system().shape_line(text, px(self.frame.camera.font_px(FONT)), &[run], None)
    }

    fn line_height(&self) -> Pixels {
        px(self.frame.camera.font_px(FONT) * 1.35)
    }

    fn text(&mut self, line: &ShapedLine, at: Point<Pixels>) {
        let height = self.line_height();
        let _ = line.paint(at, height, TextAlign::Left, None, self.window, self.cx);
        self.shapes += 1;
    }

    /// A text on a rounded label. `mid` is the middle of the top edge. Returns the bounds of the label.
    fn label(&mut self, line: &ShapedLine, mid: Point<Pixels>, color: Hsla, border: Hsla) -> Bounds<Pixels> {
        let (pad, height) = (self.line_height() * 0.4, self.line_height());
        let width = line.width() + pad * 2.0;
        let b = Bounds::new(point(mid.x - width / 2.0, mid.y), size(width, height));
        self.quad(b, pad, color, 1.0, border);
        self.text(line, point(b.origin.x + pad, b.origin.y));
        b
    }

    fn room(&mut self, room: &RoomView) {
        let frame = self.frame;
        let t = frame.tokens;
        let block = self.area(map::room(room.stage));
        let index = room.stage.index();
        let edge = block.dilate(px(3.0));
        let wall = if frame.dark { t.line } else { t.ink.opacity(0.85) };
        self.quad(edge, px(5.0), wall, 0.0, wall);
        self.picture(&frame.art.rooms, index, block, block);

        // From the back to the front, so a person in front covers a person behind.
        let mut people: Vec<&Walker> = frame.people.iter().filter(|w| w.person.stage == room.stage).collect();
        people.sort_by(|a, b| a.at.1.total_cmp(&b.at.1).then(a.at.0.total_cmp(&b.at.0)));
        let you = frame.you.map(|(at, _)| at).filter(|at| map::room(room.stage).contains(*at));
        let behind = people.partition_point(|w| you.is_none_or(|you| w.at.1 <= you.1));
        for w in &people[..behind] {
            self.person(w, block, index);
        }
        if you.is_some() {
            self.you();
        }
        for w in &people[behind..] {
            self.person(w, block, index);
        }
        let asleep = people.iter().all(|w| w.person.state == PersonState::Idle);
        if room.status == StageStatus::NotStarted && asleep {
            // The lights are off in a room that waits for the stages before it.
            self.quad(block, px(0.0), t.bg.opacity(0.5), 0.0, t.bg);
        }
        if you.is_some() {
            // Below the ring and the texts of the people.
            self.you_tag();
        }
        if let Some(w) = people.iter().find(|w| Some(&w.person.id) == frame.marked.as_ref()) {
            self.ring(w);
        }
        self.queue_tag(room, &people);
        for w in &people {
            self.tag(&w.person, w);
        }
        for w in &people {
            self.bubble(&w.person, w);
        }
        if room.more_working > 0 {
            let more = self.line(format!("+{} at work", room.more_working), t.ink, false);
            let r = map::room(room.stage);
            self.label(&more, self.at(r.x + r.w / 2.0, r.y + r.h * 0.6), t.card, t.line);
        }
        self.plate(room);
    }

    fn person(&mut self, w: &Walker, room: Bounds<Pixels>, index: usize) {
        let frame = self.frame;
        let sheet = sheet(w.body(), art::column(w, frame.time), art::row(w.person.hue), art::ROWS);
        // A person at the door is outside the room in part. That part is not visible.
        let part = self.area(w.body()).intersect(&room);
        self.picture(&frame.art.people, art::look(&w.person.name), self.area(sheet), part);
        if let (None, Some(cover)) = (w.heading(), w.spot.cover) {
            self.picture(&frame.art.rooms, index, room, self.area(cover));
        }
    }

    fn you(&mut self) {
        let frame = self.frame;
        let Some((at, column)) = frame.you else { return };
        let body = map::body(at);
        self.picture(&frame.art.people, art::YOU, self.area(sheet(body, column, 0, 1)), self.area(body));
    }

    /// The name of "You". It shows at each zoom, so the user finds the character.
    fn you_tag(&mut self) {
        let t = self.frame.tokens;
        let Some(((x, y), _)) = self.frame.you else { return };
        let name = self.line("You", t.bg, false);
        self.label(&name, self.at(x, y + 2.0), t.ink, t.ink);
    }

    /// The ring of the marked person. The accent line has a line in the card colour on each side,
    /// so it shows on each floor, by day and by night.
    fn ring(&mut self, w: &Walker) {
        let t = self.frame.tokens;
        let b = self.area(w.body()).dilate(px(6.0));
        let clear = t.card.opacity(0.0);
        self.quad(b.dilate(px(2.0)), px(10.0), clear, 7.0, t.card);
        self.quad(b, px(8.0), clear, 3.0, t.accent);
    }

    /// The name under a person, with a dot for its state.
    fn tag(&mut self, p: &Person, w: &Walker) {
        let t = self.frame.tokens;
        if p.state == PersonState::Queued || w.heading().is_some() || self.frame.camera.zoom < TEXT_ZOOM {
            return;
        }
        let idle = p.state == PersonState::Idle;
        let marked = self.frame.marked.as_ref() == Some(&p.id);
        let ink = if marked {
            t.on_accent
        } else if idle {
            t.mute
        } else {
            t.ink
        };
        let name = self.line(short(&p.name, TAG_MAX), ink, false);
        // A person at the front line has no space below, so the tag covers the feet.
        let r = map::room(p.stage);
        let height = f32::from(self.line_height()) / self.frame.camera.zoom;
        let y = (w.at.1 + 2.0).min(r.y + r.h - height - 1.0);
        if marked {
            // The name tag of the marked person has the accent colour, as the ring.
            self.label(&name, self.at(w.at.0, y), t.accent, t.accent);
            return;
        }
        let line = if p.state == PersonState::Failed { t.danger } else { t.line };
        self.label(&name, self.at(w.at.0, y), t.card.opacity(if idle { 0.78 } else { 0.96 }), line);
    }

    /// 1 tag for the whole queue: the names of a close line of people do not fit.
    fn queue_tag(&mut self, room: &RoomView, people: &[&Walker]) {
        let t = self.frame.tokens;
        let queue: Vec<_> = people.iter().filter(|w| w.person.state == PersonState::Queued).collect();
        let text = tag_text(queue.len() as u32, room.more_queued, room.held, self.frame.camera.zoom);
        let Some(text) = text else { return };
        let middle = queue.iter().map(|w| w.spot.x).sum::<f32>() / queue.len() as f32;
        let text = self.line(text, t.ink, false);
        let r = map::room(room.stage);
        let half = f32::from(text.width() / 2.0 + self.line_height()) / self.frame.camera.zoom;
        // At a small zoom the text can be wider than the room.
        let half = half.min(r.w / 2.0);
        let x = middle.clamp(r.x + half, r.x + r.w - half);
        let height = f32::from(self.line_height()) / self.frame.camera.zoom;
        self.label(&text, self.at(x, r.y + r.h - height - 1.0), t.card.opacity(0.96), t.line);
    }

    /// The speech bubble: the work of a run, the question for the user, or the failure.
    fn bubble(&mut self, p: &Person, w: &Walker) {
        let t = self.frame.tokens;
        let working = p.state == PersonState::Working && self.frame.camera.zoom >= TEXT_ZOOM;
        let (text, ink, fill, border) = match (p.state, p.note, &p.live) {
            _ if w.heading().is_some() => return,
            (PersonState::Failed, ..) => ("Failed".to_string(), t.on_accent, t.danger, t.danger),
            (_, Some(note), _) => (note.to_string(), t.warn, t.warn_bg, t.warn),
            (_, None, Some(run)) if working => (short(&run.label, TAG_MAX), t.ink, t.card, t.accent),
            _ => return,
        };
        let line = self.line(text, ink, false);
        let seated = if w.spot.cover.is_some() { 12.0 } else { 2.0 };
        let head = self.at(w.at.0, w.at.1 - map::PERSON_H + seated);
        let point_h = px(4.0);
        let top = point(head.x, head.y - point_h - self.line_height());
        let b = self.label(&line, top, fill, border);
        let (x, y) = (head.x, b.bottom() - px(1.0));
        let mut tip = PathBuilder::fill();
        tip.move_to(point(x - point_h, y));
        tip.line_to(point(x + point_h, y));
        tip.line_to(point(x, y + point_h));
        tip.close();
        if let Ok(tip) = tip.build() {
            self.window.paint_path(tip, border);
        }
        self.shapes += 1;
    }

    /// The name of the stage above the room, with the score and the state.
    fn plate(&mut self, room: &RoomView) {
        let t = self.frame.tokens;
        let b = self.area(map::plate(room.stage));
        let gap = self.line_height() * 0.6;
        // At a small zoom the line is higher than the plate. Then the text stands on the wall of its room.
        let on_wall = b.bottom() - px(3.0) - self.line_height();
        let top = (b.center().y - self.line_height() / 2.0).min(on_wall);
        let mut x = b.origin.x;
        // The note says what the stage waits for.
        let state = if room.plate_note.is_some() { "" } else { state_text(room.status) };
        let score = room.score.map(|s| s.to_string());
        let parts =
            [(room.stage.label(), t.ink, false), (score.as_deref().unwrap_or(""), t.ink, true), (state, t.mute, false)];
        for (text, color, mono) in parts {
            if !text.is_empty() {
                let line = self.line(text.to_string(), color, mono);
                self.text(&line, point(x, top));
                x += line.width() + gap;
            }
        }
        if let Some(note) = room.plate_note {
            let note = self.line(note, t.warn, false);
            let mid = x + (note.width() + self.line_height() * 0.8) / 2.0;
            self.label(&note, point(mid, top), t.warn_bg, t.warn_bg);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{TEXT_ZOOM, short, tag_text};

    #[test]
    fn the_queue_tag_counts_each_run_and_stays_at_a_small_zoom_when_runs_are_not_drawn() {
        let small = TEXT_ZOOM - 0.1;
        assert_eq!(tag_text(4, 2, 0, 1.0).as_deref(), Some("6 in the queue"));
        assert_eq!(tag_text(4, 2, 0, small).as_deref(), Some("6 in the queue"));
        assert_eq!(tag_text(2, 0, 0, 1.0).as_deref(), Some("2 in the queue"));
        assert_eq!(tag_text(2, 0, 2, 1.0).as_deref(), Some("2 wait for the usage limit"));
        assert_eq!(tag_text(2, 0, 0, small), None);
        assert_eq!(tag_text(0, 0, 0, 1.0), None);
    }

    #[test]
    fn a_long_text_is_cut_with_an_ellipsis() {
        assert_eq!(short("UI Designer", 15), "UI Designer");
        assert_eq!(short("Frontend Developer", 10), "Frontend…");
        assert_eq!(short("ééééé", 5), "ééééé");
    }
}
