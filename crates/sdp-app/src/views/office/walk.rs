//! The people on the map with their positions, and their walks. No window, so the rules are easy to test.

use std::collections::HashMap;

use sdp_core::office::map::{self, Spot};
use sdp_core::office::{Person, PersonState};

/// The speed of a walk, in map pixels for each second.
const SPEED: f32 = 230.0;

/// The time between 2 people who start at the same door, in seconds. It is more than the width of a person.
const START_GAP: f32 = 0.25;

#[derive(Debug, Clone)]
pub struct Walker {
    pub person: Person,
    /// The middle of the feet, in map pixels.
    pub at: (f32, f32),
    pub spot: Spot,
    /// The points that are still in front of the person.
    path: Vec<(f32, f32)>,
    /// The seconds before the walk starts, so people do not cover each other at the door.
    wait: f32,
    /// True on the way out. The scene does not have this person any more.
    pub leaving: bool,
}

impl Walker {
    /// The block of the picture of the person, in map pixels.
    pub fn body(&self) -> map::Rect {
        map::body(self.at)
    }

    /// A person at the point (0, 0), on the way to `to`.
    #[cfg(test)]
    pub fn test(person: Person, pose: map::Pose, to: Option<(f32, f32)>) -> Walker {
        let spot = Spot { x: 0.0, y: 0.0, pose, cover: None };
        Walker { person, at: (0.0, 0.0), spot, path: to.into_iter().collect(), wait: 0.0, leaving: false }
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
        let waited = self.wait.min(seconds);
        self.wait -= waited;
        follow(&mut self.at, &mut self.path, seconds - waited);
    }
}

/// Moves a point along its path, and takes the points that it passed out of the path.
pub fn follow(at: &mut (f32, f32), path: &mut Vec<(f32, f32)>, seconds: f32) {
    let mut left = SPEED * seconds;
    while let Some(&(x, y)) = path.first() {
        let (dx, dy) = (x - at.0, y - at.1);
        let far = dx.hypot(dy);
        if far > left {
            *at = (at.0 + dx / far * left, at.1 + dy / far * left);
            return;
        }
        left -= far;
        *at = (x, y);
        path.remove(0);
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
                walker.person.live = None;
                walker.go(map::door(walker.person.stage));
            }
        }
        for person in people {
            let Some(spot) = map::spot(person.stage, person.place) else { continue };
            let door = map::door(person.stage);
            // After the last person who still stands at this door.
            let at_door = self.0.values().filter(|w| w.at == (door.x, door.y) && !w.leaving);
            let wait = at_door.map(|w| w.wait + START_GAP).fold(0.0, f32::max);
            let walker = self.0.entry(person.id.clone()).or_insert_with(|| Walker {
                person: person.clone(),
                at: (door.x, door.y),
                spot: door,
                path: Vec::new(),
                wait,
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

    #[test]
    fn a_person_who_leaves_has_no_live_run() {
        let mut walkers = Walkers::default();
        let one: Vec<Person> = people().into_iter().filter(|p| p.live.is_some()).take(1).collect();
        walkers.update(&one, true);
        walkers.update(&[], false);
        let w = walkers.get(&one[0].id).unwrap();
        assert!(w.leaving && w.person.live.is_none());
    }

    #[test]
    fn people_who_start_together_at_the_door_do_not_cover_each_other() {
        let mut walkers = Walkers::default();
        let team: Vec<Person> = people().into_iter().filter(|p| p.id.starts_with("03-prototype/run/")).collect();
        assert!(team.len() > 2);
        // 1 more person comes while the others are still at the door.
        walkers.update(&team[1..], false);
        walkers.update(&team, false);
        walkers.advance((team.len() + 1) as f32 * START_GAP);
        // On the first part of the way, all people are on the front line of the room.
        let mut on_way: Vec<f32> = walkers.all().filter(|w| w.heading().is_some()).map(|w| w.at.0).collect();
        on_way.sort_by(f32::total_cmp);
        assert!(on_way.len() > 1);
        for pair in on_way.windows(2) {
            assert!(pair[1] - pair[0] > map::PERSON_W, "{on_way:?}");
        }
        walkers.advance(60.0);
        assert!(!walkers.moving());
    }
}
