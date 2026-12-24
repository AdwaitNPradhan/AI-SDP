//! "You", the character of the user. Only the user moves it, and it stores nothing. No window, so the rules are
//! easy to test.

use sdp_core::office::map;

use super::walk::{Walkers, follow};

/// The largest distance to a person whose card shows, in map pixels.
const NEAR: f32 = 56.0;

#[derive(Default)]
pub struct You {
    /// The middle of the feet, in map pixels.
    pub at: (f32, f32),
    path: Vec<(f32, f32)>,
    /// The path is from a double click, not from the keys.
    far: bool,
    /// The person next to "You" has the ring and the card. False until "You" moves, and after Escape.
    pub looks: bool,
}

impl You {
    /// "You" at a place, with no walk.
    pub fn stand(at: (f32, f32)) -> You {
        You { at, ..Default::default() }
    }

    /// Where "You" stands after the walk.
    pub fn goal(&self) -> (f32, f32) {
        *self.path.last().unwrap_or(&self.at)
    }

    /// The block of the picture at the end of the walk, with space for the name.
    pub fn block(&self) -> map::Rect {
        let body = map::body(self.goal());
        map::Rect { h: body.h + 20.0, ..body }
    }

    /// 1 press of a move key. It ends the walk of a double click. A key that the user holds is faster than the walk, so the steps do not pile up.
    pub fn step(&mut self, dir: (f32, f32)) {
        self.looks = true;
        if std::mem::take(&mut self.far) {
            self.path.clear();
        }
        if self.path.len() < 3 {
            let from = self.goal();
            let to = map::step(from, dir);
            if to != from {
                self.path.push(to);
            }
        }
    }

    /// Walks to a point of the floor. False: "You" cannot stand there.
    pub fn go(&mut self, to: (f32, f32)) -> bool {
        let floor = map::is_floor(to);
        if floor {
            self.path = map::walk(self.at, to);
            (self.far, self.looks) = (true, true);
        }
        floor
    }

    pub fn heading(&self) -> Option<(f32, f32)> {
        self.path.first().map(|next| (next.0 - self.at.0, next.1 - self.at.1))
    }

    /// An infinite time ends the walk at once.
    pub fn advance(&mut self, seconds: f32) {
        follow(&mut self.at, &mut self.path, seconds);
    }

    /// The id of the nearest person, when "You" stands next to one.
    pub fn next_to<'a>(&self, people: &'a Walkers) -> Option<&'a str> {
        if !self.looks || !self.path.is_empty() {
            return None;
        }
        let far = |w: &super::walk::Walker| (w.at.0 - self.at.0).hypot(w.at.1 - self.at.1);
        let near = people.all().filter(|w| !w.leaving).map(|w| (far(w), w.person.id.as_str()));
        let near = near.filter(|(far, _)| *far <= NEAR);
        near.min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(b.1))).map(|(_, id)| id)
    }
}
