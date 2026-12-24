//! The pictures of the office. `assets/office/make.py` draws all of them.

use std::sync::Arc;

use gpui_kit::*;
use sdp_core::office::map::Pose;
use sdp_core::office::{Hue, PersonState};

use super::walk::Walker;

macro_rules! art {
    ($name:literal) => {
        include_bytes!(concat!("../../../assets/office/", $name, ".png"))
    };
}

/// In stage order.
const DAY: [&[u8]; 6] = [
    art!("discuss-day"),
    art!("feature-day"),
    art!("prototype-day"),
    art!("review-day"),
    art!("build-day"),
    art!("ship-day"),
];
const NIGHT: [&[u8]; 6] = [
    art!("discuss-night"),
    art!("feature-night"),
    art!("prototype-night"),
    art!("review-night"),
    art!("build-night"),
    art!("ship-night"),
];
const PEOPLE: [&[u8]; LOOKS + 1] = [
    art!("people-0"),
    art!("people-1"),
    art!("people-2"),
    art!("people-3"),
    art!("people-4"),
    art!("people-5"),
    art!("you"),
];

const LOOKS: usize = 6;
/// The sheet of "You". It has 1 row.
pub const YOU: usize = LOOKS;
/// A sheet of people has 1 column for each frame and 1 row for each hue.
pub const COLUMNS: usize = 18;
pub const ROWS: usize = 10;

pub type Pictures = Arc<Vec<Arc<RenderImage>>>;

/// The pictures of 1 look of the app.
#[derive(Clone)]
pub struct ArtSet {
    pub rooms: Pictures,
    pub people: Pictures,
}

/// Decodes the pictures at their first use, and keeps the rooms of 1 look only. In a release build the rooms
/// take 12 to 20 ms and the people 20 to 23 ms, so this is not work for the background.
#[derive(Default)]
pub struct Art {
    /// True for the night.
    rooms: Option<(bool, Pictures)>,
    people: Option<Pictures>,
}

impl Art {
    pub fn get(&mut self, dark: bool, window: &mut Window, cx: &mut App) -> ArtSet {
        if let Some((_, old)) = self.rooms.take_if(|(night, _)| *night != dark) {
            // Also from the memory of the graphics card.
            old.iter().for_each(|room| cx.drop_image(room.clone(), Some(window)));
        }
        let files = if dark { &NIGHT } else { &DAY };
        ArtSet {
            rooms: self.rooms.get_or_insert_with(|| (dark, decode(files, cx))).1.clone(),
            people: self.people.get_or_insert_with(|| decode(&PEOPLE, cx)).clone(),
        }
    }
}

fn decode(files: &[&[u8]], cx: &App) -> Pictures {
    let decode = |bytes: &&[u8]| Image::from_bytes(ImageFormat::Png, bytes.to_vec()).to_image_data(cx.svg_renderer());
    Arc::new(files.iter().map(|f| decode(f).expect("the files are part of the app, and a test decodes them")).collect())
}

/// The sheet of a person. The name gives it, so an agent looks the same in each room.
pub fn look(name: &str) -> usize {
    // The FNV-1a hash: short names that are almost the same get different sheets.
    let hash = name.bytes().fold(0x811c_9dc5_u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193));
    (hash >> 8) as usize % LOOKS
}

pub fn row(hue: Hue) -> usize {
    match hue {
        Hue::Blue => 0,
        Hue::Green => 1,
        Hue::Purple => 2,
        Hue::Orange => 3,
        Hue::Teal => 4,
        Hue::Indigo => 5,
        Hue::Amber => 6,
        Hue::Rose => 7,
        Hue::Cyan => 8,
        Hue::Slate => 9,
    }
}

fn turn(time: f32, per_second: f32, frames: &[usize]) -> usize {
    frames[(time * per_second) as usize % frames.len()]
}

/// The column of the frame for a walk in a direction.
pub fn walk_column((dx, dy): (f32, f32), time: f32) -> usize {
    let frames = match (dx.abs() >= dy.abs(), dx > 0.0, dy > 0.0) {
        (true, true, _) => [13, 12, 14, 12],
        (true, false, _) => [16, 15, 17, 15],
        (false, _, true) => [1, 0, 2, 0],
        (false, _, false) => [8, 7, 9, 7],
    };
    turn(time, 8.0, &frames)
}

/// The column of the frame for a person at this time in seconds.
pub fn column(w: &Walker, time: f32) -> usize {
    // Each person has its own phase, so 2 people do not type in step.
    let time = time + look(&w.person.id) as f32 * 0.37;
    if let Some(heading) = w.heading() {
        return walk_column(heading, time);
    }
    let turn = |per_second: f32, frames: &[usize]| turn(time, per_second, frames);
    let works = w.person.state == PersonState::Working;
    match (w.spot.pose, works) {
        (Pose::SitBack, true) => turn(5.0, &[10, 11]),
        (Pose::SitBack, false) => 10,
        (Pose::SitFront, true) => turn(5.0, &[5, 6]),
        (Pose::SitFront, false) => 5,
        (Pose::Stand, true) => turn(1.5, &[3, 4]),
        (Pose::Stand, false) => 0,
    }
}

#[cfg(test)]
mod tests {
    // Named imports: `gpui_kit::*` also holds a `test`, which hides the `#[test]` of the language.
    use std::collections::BTreeSet;
    use std::sync::Arc;

    use gpui_kit::TestAppContext;
    use sdp_core::office::map::Pose;
    use sdp_core::office::{PersonState, map, scene};

    use super::{Art, COLUMNS, ROWS, Walker, YOU, column};
    use crate::views::office::demo;

    #[gpui_kit::test]
    fn every_picture_decodes_and_has_the_size_of_its_grid(cx: &mut TestAppContext) {
        cx.add_empty_window().update(|window, cx| {
            let mut art = Art::default();
            for dark in [false, true] {
                let set = art.get(dark, window, cx);
                for room in set.rooms.iter() {
                    assert_eq!((room.size(0).width.0, room.size(0).height.0), (322 * 4, 160 * 4));
                }
                for (i, sheet) in set.people.iter().enumerate() {
                    let size = (sheet.size(0).width.0, sheet.size(0).height.0);
                    let rows = if i == YOU { 1 } else { ROWS };
                    assert_eq!(size, (COLUMNS as i32 * 20 * 3, rows as i32 * 32 * 3));
                }
            }
        });
    }

    #[gpui_kit::test]
    fn a_change_of_the_look_drops_the_rooms_of_the_other_look(cx: &mut TestAppContext) {
        cx.add_empty_window().update(|window, cx| {
            let mut art = Art::default();
            let day = art.get(false, window, cx);
            let (rooms, people) = (Arc::downgrade(&day.rooms), day.people.clone());
            drop(day);
            assert!(Arc::ptr_eq(&rooms.upgrade().unwrap(), &art.get(false, window, cx).rooms));
            let night = art.get(true, window, cx);
            assert!(rooms.upgrade().is_none());
            assert!(Arc::ptr_eq(&people, &night.people));
        });
    }

    #[test]
    fn the_frame_of_a_person_shows_the_direction_and_the_work() {
        let mut person = scene(&demo::input(), map::CAPACITY).people.remove(0);
        let times = || (0..60).map(|i| i as f32 / 20.0);
        let frames =
            |w: &Walker| times().map(|t| column(w, t)).collect::<BTreeSet<_>>().into_iter().collect::<Vec<_>>();
        for (to, want) in
            [((9.0, 1.0), [12, 13, 14]), ((-9.0, 1.0), [15, 16, 17]), ((1.0, 9.0), [0, 1, 2]), ((1.0, -9.0), [7, 8, 9])]
        {
            assert_eq!(frames(&Walker::test(person.clone(), Pose::Stand, Some(to))), want, "{to:?}");
        }
        for (pose, work, rest) in [(Pose::SitBack, [10, 11], 10), (Pose::SitFront, [5, 6], 5), (Pose::Stand, [3, 4], 0)]
        {
            person.state = PersonState::Working;
            assert_eq!(frames(&Walker::test(person.clone(), pose, None)), work, "{pose:?}");
            person.state = PersonState::Idle;
            assert_eq!(frames(&Walker::test(person.clone(), pose, None)), [rest], "{pose:?}");
        }
    }
}
