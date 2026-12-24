//! The people on the map with their positions, and their walks. No window, so the rules are easy to test.

use std::collections::HashMap;

use sdp_core::office::map::{self, Spot};
use sdp_core::office::{Person, PersonState};

/// The speed of a walk, in map pixels for each second.
const SPEED: f32 = 230.0;

#[derive(Debug, Clone)]
pub struct Walker {
    pub person: Person,
    /// The middle of the feet, in map pixels.
    pub at: (f32, f32),
    pub spot: Spot,
    /// The points that are still in front of the person.
    path: Vec<(f32, f32)>,
    leaving: bool,
}

impl Walker {
    /// The block of the picture of the person, in map pixels.
    pub fn body(&self) -> map::Rect {
        let (x, y) = (self.at.0 - map::PERSON_W / 2.0, self.at.1 - map::PERSON_H);
        map::Rect { x, y, w: map::PERSON_W, h: map::PERSON_H }
    }

    /// The direction of the walk, or `None` when the person is at its spot.
    pub fn heading(&self) -> Option<(f32, f32)> {
        self.path.first().map(|next| (next.0 - self.at.0, next.1 - self.at.1))
    }

    fn go(&mut self, spot: Spot) {
        self.path = map::way(self.person.stage, self.at, (spot.x, spot.y));
        self.spot = spot;
    }

    fn advance(&mut self, seconds: f32) {
        let mut left = SPEED * seconds;
        while let Some(&(x, y)) = self.path.first() {
            let (dx, dy) = (x - self.at.0, y - self.at.1);
            let far = dx.hypot(dy);
            if far > left {
                self.at = (self.at.0 + dx / far * left, self.at.1 + dy / far * left);
                return;
            }
            left -= far;
            self.at = (x, y);
            self.path.remove(0);
        }
    }
}

#[derive(Default)]
pub struct Walkers(HashMap<String, Walker>);

impl Walkers {
    pub fn get(&self, id: &str) -> Option<&Walker> {
        self.0.get(id)
    }

    pub fn all(&self) -> impl Iterator<Item = &Walker> {
        self.0.values()
    }

    pub fn moving(&self) -> bool {
        self.0.values().any(|w| !w.path.is_empty())
    }

    /// Takes the people of a new scene. New people start at the door and gone people walk to it.
    /// `still` puts each person at its spot at once.
    pub fn update(&mut self, people: &[Person], still: bool) {
        for walker in self.0.values_mut() {
            if !walker.leaving && !people.iter().any(|p| p.id == walker.person.id) {
                walker.leaving = true;
                // A person who leaves does no work and asks nothing.
                walker.person.state = PersonState::Idle;
                walker.person.note = None;
                walker.go(map::door(walker.person.stage));
            }
        }
        for person in people {
            let Some(spot) = map::spot(person.stage, person.place) else { continue };
            let door = map::door(person.stage);
            let walker = self.0.entry(person.id.clone()).or_insert_with(|| Walker {
                person: person.clone(),
                at: (door.x, door.y),
                spot: door,
                path: Vec::new(),
                leaving: false,
            });
            walker.person = person.clone();
            walker.leaving = false;
            if walker.spot != spot {
                walker.go(spot);
            }
        }
        if still {
            self.settle();
        }
    }

    /// Ends each walk at once.
    pub fn settle(&mut self) {
        self.advance(f32::INFINITY);
    }

    pub fn advance(&mut self, seconds: f32) {
        self.0.values_mut().for_each(|w| w.advance(seconds));
        self.0.retain(|_, w| !w.leaving || !w.path.is_empty());
    }
}

#[cfg(test)]
mod tests {
    use sdp_core::office::scene;

    use super::*;
    use crate::views::office::demo;

    fn people() -> Vec<Person> {
        scene(&demo::input(), map::CAPACITY).people
    }

    #[test]
    fn a_still_update_puts_each_person_at_its_spot() {
        let mut walkers = Walkers::default();
        walkers.update(&people(), true);
        assert_eq!(walkers.all().count(), people().len());
        for w in walkers.all() {
            assert_eq!((w.at, w.heading()), ((w.spot.x, w.spot.y), None), "{}", w.person.id);
        }
        walkers.update(&[], true);
        assert_eq!(walkers.all().count(), 0);
    }

    #[test]
    fn a_walk_takes_time_and_a_person_who_comes_back_turns_around() {
        let mut walkers = Walkers::default();
        let one = &people()[..1];
        walkers.update(one, false);
        let start = walkers.get(&one[0].id).unwrap().at;
        walkers.advance(0.1);
        let w = walkers.get(&one[0].id).unwrap();
        let moved = (w.at.0 - start.0).abs() + (w.at.1 - start.1).abs();
        assert!((moved - SPEED * 0.1).abs() < 0.01 && w.heading().is_some(), "{moved}");
        walkers.update(&[], false);
        walkers.update(one, false);
        walkers.advance(60.0);
        let w = walkers.get(&one[0].id).unwrap();
        assert_eq!(w.at, (w.spot.x, w.spot.y));
        assert!(!walkers.moving());
    }
}
