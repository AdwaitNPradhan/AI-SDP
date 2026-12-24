//! The fixed floor plan of the office: 6 illustrated rooms in 3 rows of 2, in stage order.
//! Map points count from the top left corner, in pixels at 100%. The app draws a picture in each room,
//! so the spots of a room are measured on its picture.

use super::{Capacity, Place};
use crate::StageKind;

/// The size of the map.
pub const W: f32 = 2.0 * ROOM_W + GAP_X;
pub const H: f32 = 3.0 * (PLATE_H + ROOM_H) + 2.0 * GAP_Y;

/// The size of a room. The pictures have the same shape.
pub const ROOM_W: f32 = 322.0 * ART;
pub const ROOM_H: f32 = 160.0 * ART;
const PLATE_H: f32 = 28.0;
const GAP_X: f32 = 24.0;
const GAP_Y: f32 = 10.0;

/// How many people 1 room can show. `scene` gets this value, so the rules and the map agree.
pub const CAPACITY: Capacity = Capacity { desks: 8, extra: 3, queue: 4 };

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn contains(&self, (x, y): (f32, f32)) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

/// How a person is drawn at a spot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pose {
    /// On a chair, with the back to the viewer.
    SitBack,
    /// Behind the table, with the face to the viewer. The table hides the legs.
    SitFront,
    Stand,
}

/// A place on the map. `x` is the middle of the person and `y` is the lowest point of the drawing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    pub x: f32,
    pub y: f32,
    pub pose: Pose,
    /// The piece of the room picture that is in front of a person who sits here: the back of the chair or
    /// the edge of the table. The painter draws it again after the person.
    pub cover: Option<Rect>,
}

/// 1 pixel of the art is 2 map pixels. The pictures are 322 by 160 art pixels.
const ART: f32 = 2.0;
/// The size of a person.
pub const PERSON_W: f32 = 20.0 * ART;
pub const PERSON_H: f32 = 32.0 * ART;

/// The block of the picture of a person with the feet at this point.
pub fn body((x, y): (f32, f32)) -> Rect {
    Rect { x: x - PERSON_W / 2.0, y: y - PERSON_H, w: PERSON_W, h: PERSON_H }
}

// The numbers below are art pixels in a room. `assets/office/make.py` of the app draws the furniture
// at the same places, so change both together.

/// The line where people walk along the front of a room.
const FLOOR: f32 = 157.0;
/// A spot above this line is behind furniture, so the way to it goes through the aisle.
const FRONT_ROW: f32 = 110.0;

use Pose::{SitBack, SitFront, Stand};

struct Plan {
    desks: [(f32, f32, Pose); 8],
    front: (f32, f32),
    /// The column between the furniture, and the row where people walk from it to the spots at the back.
    aisle: f32,
    lane: f32,
}

fn plan(stage: StageKind) -> Plan {
    if stage == StageKind::Discuss {
        // 1 long table. The first 4 people sit behind it, with the face to the viewer.
        let behind = |x| (x, 94.0, SitFront);
        let before = |x| (x, 127.0, SitBack);
        return Plan {
            desks: [
                behind(130.0),
                behind(192.0),
                behind(68.0),
                behind(254.0),
                before(130.0),
                before(192.0),
                before(68.0),
                before(254.0),
            ],
            front: (161.0, FLOOR),
            aisle: 304.0,
            lane: 84.0,
        };
    }
    // 2 rows of desks in 2 blocks. The middle of the room is free.
    let sit = |x, y| (x, y, SitBack);
    Plan {
        desks: [
            sit(88.0, 84.0),
            sit(234.0, 84.0),
            sit(32.0, 84.0),
            sit(290.0, 84.0),
            sit(88.0, 136.0),
            sit(234.0, 136.0),
            sit(32.0, 136.0),
            sit(290.0, 136.0),
        ],
        front: (161.0, 119.0),
        aisle: 161.0,
        lane: 95.0,
    }
}

/// The picture of the room.
pub fn room(stage: StageKind) -> Rect {
    let (col, row) = ((stage.index() % 2) as f32, (stage.index() / 2) as f32);
    let y = PLATE_H + row * (PLATE_H + ROOM_H + GAP_Y);
    Rect { x: col * (ROOM_W + GAP_X), y, w: ROOM_W, h: ROOM_H }
}

/// The strip for the name plate, above the room.
pub fn plate(stage: StageKind) -> Rect {
    let r = room(stage);
    Rect { x: r.x, y: r.y - PLATE_H, w: r.w, h: PLATE_H }
}

/// Rooms on the right side have their door on the left, so every door is in the middle of the building.
fn door_on_left(stage: StageKind) -> bool {
    stage.index() % 2 == 1
}

fn at(stage: StageKind, (x, y): (f32, f32), pose: Pose) -> Spot {
    let r = room(stage);
    let block = |x: f32, y: f32, w: f32, h: f32| Rect { x: r.x + x * ART, y: r.y + y * ART, w: w * ART, h: h * ART };
    let cover = match pose {
        SitBack => Some(block(x - 7.0, y - 8.0, 15.0, 10.0)),
        SitFront => Some(block(x - 11.0, y - 8.0, 22.0, 9.0)),
        Stand => None,
    };
    Spot { x: r.x + x * ART, y: r.y + y * ART, pose, cover }
}

/// The spot of a place, or `None` for a place past `CAPACITY`.
pub fn spot(stage: StageKind, place: Place) -> Option<Spot> {
    let p = plan(stage);
    // A column from the door side.
    let from_door = |x: f32| if door_on_left(stage) { x } else { 322.0 - x };
    let (x, y, pose) = match place {
        Place::Desk(i) => *p.desks.get(i)?,
        Place::Extra(i) if i < CAPACITY.extra => (from_door(204.0 + 48.0 * i as f32), FLOOR, Stand),
        Place::Queue(i) if i < CAPACITY.queue => (from_door(20.0 + 20.0 * i as f32), FLOOR, Stand),
        Place::Extra(_) | Place::Queue(_) => return None,
        Place::Front => (p.front.0, p.front.1, Stand),
    };
    Some(at(stage, (x, y), pose))
}

/// The point beside the picture where people come in and go out. The painter clips people to the room.
pub fn door(stage: StageKind) -> Spot {
    at(stage, (if door_on_left(stage) { -12.0 } else { 334.0 }, FLOOR), Stand)
}

/// The points of a walk between 2 points of a room, without `from` and with `to`. The way goes along the
/// front of the room or the lane at the back, through the aisle between them, and not across the furniture.
pub fn way(stage: StageKind, from: (f32, f32), to: (f32, f32)) -> Vec<(f32, f32)> {
    if from == to {
        return Vec::new();
    }
    let p = plan(stage);
    let point = |x, y| {
        let s = at(stage, (x, y), Stand);
        (s.x, s.y)
    };
    let (aisle, lane) = point(p.aisle, p.lane);
    let (_, floor) = point(0.0, FLOOR);
    let (_, front_row) = point(0.0, FRONT_ROW);
    // The row where people walk to and from a spot.
    let row = |y: f32| if y < front_row { lane } else { floor };
    let (start, end) = (row(from.1), row(to.1));
    let mut out = vec![(from.0, start)];
    if start != end {
        out.extend([(aisle, start), (aisle, end)]);
    }
    out.extend([(to.0, end), to]);
    out.dedup();
    if out[0] == from {
        out.remove(0);
    }
    out
}

/// 1 press of a key moves "You" by this distance at most.
const STEP: f32 = 20.0;

/// The floor of a room where "You" can stand, for the middle of the feet: the front of the room, the aisle and
/// the lane at the back. The art of the other parts is furniture.
fn floor(stage: StageKind) -> [Rect; 3] {
    let r = room(stage);
    let block = |x: f32, y: f32, w: f32, h: f32| Rect { x: r.x + x * ART, y: r.y + y * ART, w: w * ART, h: h * ART };
    // A plant stands in the front corner of Discuss. The front reaches the side with the door.
    let front = if door_on_left(stage) { block(0.0, 146.0, 308.0, 12.0) } else { block(28.0, 146.0, 294.0, 12.0) };
    if stage == StageKind::Discuss {
        return [front, block(292.0, 72.0, 20.0, 86.0), block(14.0, 80.0, 298.0, 6.0)];
    }
    [front, block(124.0, 72.0, 74.0, 86.0), block(14.0, 92.0, 294.0, 6.0)]
}

/// The way between the doors, in the middle of the building. It starts at the back of the front of the first room.
fn hall() -> Rect {
    let (top, end) = (floor(StageKind::Discuss)[0].y, front_door(StageKind::Ship).1);
    Rect { x: ROOM_W, y: top, w: GAP_X, h: end - top + ART }
}

/// The point of the hall at the door of a room.
pub fn front_door(stage: StageKind) -> (f32, f32) {
    (ROOM_W + GAP_X / 2.0, room(stage).y + FLOOR * ART)
}

/// True for a point where "You" can stand.
pub fn is_floor(at: (f32, f32)) -> bool {
    hall().contains(at) || StageKind::ALL.into_iter().flat_map(floor).any(|r| r.contains(at))
}

/// The room at a point.
fn room_of(at: (f32, f32)) -> Option<StageKind> {
    StageKind::ALL.into_iter().find(|s| room(*s).contains(at))
}

/// Where 1 step in a direction ends: at furniture and at a wall it is shorter, or it stays at `from`. A step up or
/// down also ends on the lane at the back, because the lane is not as deep as a step.
pub fn step(from: (f32, f32), (dx, dy): (f32, f32)) -> (f32, f32) {
    let at = |far: f32| (from.0 + dx * far, from.1 + dy * far);
    let free = (1..=STEP as usize).map(|n| n as f32).take_while(|far| is_floor(at(*far))).last().unwrap_or(0.0);
    let lane = room_of(from).map(|s| (room(s).y + plan(s).lane * ART - from.1) * dy);
    at(lane.filter(|far| (1.0..free).contains(far)).unwrap_or(free))
}

/// The points of a walk of "You" between 2 points of the floor, without `from`. Another room is behind the hall.
pub fn walk(from: (f32, f32), to: (f32, f32)) -> Vec<(f32, f32)> {
    let (a, b) = (room_of(from), room_of(to));
    if let (Some(a), true) = (a, a == b) {
        return way(a, from, to);
    }
    let middle = ROOM_W + GAP_X / 2.0;
    // The way out of the room, or to the middle of the hall. Then along the hall, and the same at the other end.
    let mut out = a.map_or(vec![(middle, from.1)], |a| way(a, from, front_door(a)));
    match b {
        Some(b) => {
            out.push(front_door(b));
            out.extend(way(b, front_door(b), to));
        }
        None => out.extend([(middle, to.1), to]),
    }
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places() -> Vec<Place> {
        let c = CAPACITY;
        (0..c.desks)
            .map(Place::Desk)
            .chain((0..c.extra).map(Place::Extra))
            .chain((0..c.queue).map(Place::Queue))
            .chain([Place::Front])
            .collect()
    }

    #[test]
    fn rooms_and_plates_are_on_the_map_and_do_not_overlap() {
        let blocks: Vec<Rect> = StageKind::ALL.into_iter().flat_map(|s| [room(s), plate(s)]).collect();
        for (i, a) in blocks.iter().enumerate() {
            assert!(a.x >= 0.0 && a.y >= 0.0 && a.x + a.w <= W && a.y + a.h <= H, "{a:?}");
            for b in &blocks[i + 1..] {
                let apart = a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
                assert!(apart, "{a:?} and {b:?}");
            }
        }
    }

    #[test]
    fn every_place_within_capacity_has_its_own_spot_in_its_room() {
        for s in StageKind::ALL {
            let spots: Vec<Spot> = places().into_iter().map(|p| spot(s, p).unwrap()).collect();
            for (i, a) in spots.iter().enumerate() {
                assert!(room(s).contains((a.x, a.y)), "{s:?} {:?}", places()[i]);
                for (k, b) in spots.iter().enumerate().skip(i + 1) {
                    // 2 people can be close in front of each other, but no face covers another face.
                    let far = (a.x - b.x).abs() >= PERSON_W * 0.9 || (a.y - b.y).abs() >= PERSON_H * 0.5;
                    assert!(far, "{s:?} {:?} and {:?}", places()[i], places()[k]);
                }
            }
            assert_eq!(spot(s, Place::Desk(CAPACITY.desks)), None);
            assert_eq!(spot(s, Place::Extra(CAPACITY.extra)), None);
            assert_eq!(spot(s, Place::Queue(CAPACITY.queue)), None);
        }
    }

    #[test]
    fn a_way_ends_at_its_target_and_goes_through_the_aisle() {
        for s in StageKind::ALL {
            let d = door(s);
            assert!(!room(s).contains((d.x, d.y)));
            for p in places() {
                let to = spot(s, p).unwrap();
                let there = way(s, (d.x, d.y), (to.x, to.y));
                assert_eq!(there.last(), Some(&(to.x, to.y)), "{s:?} {p:?}");
                let back = way(s, (to.x, to.y), (d.x, d.y));
                assert_eq!(back.last(), Some(&(d.x, d.y)), "{s:?} {p:?}");
                // Each part of a way is a straight line along 1 direction.
                let mut at = (d.x, d.y);
                for next in there {
                    assert!(at.0 == next.0 || at.1 == next.1, "{s:?} {p:?} {at:?} {next:?}");
                    at = next;
                }
            }
            let desk = spot(s, Place::Desk(0)).unwrap();
            assert!(way(s, (desk.x, desk.y), (desk.x, desk.y)).is_empty());
            assert!(way(s, (d.x, d.y), (desk.x, desk.y)).len() >= 3, "{s:?}");
        }
    }

    #[test]
    fn a_way_between_2_desks_at_the_back_goes_along_the_lane() {
        for s in StageKind::ALL {
            let lane = room(s).y + plan(s).lane * ART;
            for (i, k) in [(0, 1), (2, 0), (3, 1)] {
                let (a, b) = (spot(s, Place::Desk(i)).unwrap(), spot(s, Place::Desk(k)).unwrap());
                assert_eq!(way(s, (a.x, a.y), (b.x, b.y)), [(a.x, lane), (b.x, lane), (b.x, b.y)], "{s:?} {i} {k}");
            }
        }
    }

    /// The desks or the table, in art pixels, as `make.py` draws them. The people behind the table have their feet
    /// at its back edge.
    fn furniture(stage: StageKind) -> Vec<(f32, f32, f32, f32)> {
        if stage == StageKind::Discuss {
            return vec![(40.0, 95.0, 242.0, 20.0)];
        }
        [58.0, 110.0].iter().flat_map(|y| [32.0, 88.0, 234.0, 290.0].map(|x| (x - 25.0, *y, 50.0, 19.0))).collect()
    }

    #[test]
    fn no_way_crosses_a_desk_or_the_table() {
        for s in StageKind::ALL {
            let r = room(s);
            let blocks = furniture(s);
            let mut stops: Vec<Spot> = places().into_iter().map(|p| spot(s, p).unwrap()).collect();
            stops.push(door(s));
            for (from, to) in stops.iter().flat_map(|a| stops.iter().map(move |b| (a, b))) {
                let mut at = (from.x, from.y);
                for next in way(s, at, (to.x, to.y)) {
                    for &(x, y, w, h) in &blocks {
                        let (x, y) = (r.x + x * ART, r.y + y * ART);
                        let apart = at.0.max(next.0) <= x
                            || at.0.min(next.0) >= x + w * ART
                            || at.1.max(next.1) <= y
                            || at.1.min(next.1) >= y + h * ART;
                        assert!(apart, "{s:?} {at:?} to {next:?} crosses ({x}, {y})");
                    }
                    at = next;
                }
            }
        }
    }

    /// Points of the floor, 1 for each 9 map pixels in both directions, and the doors.
    fn floor_points() -> Vec<(f32, f32)> {
        let grid = |to: f32| (0..(to / 9.0) as usize).map(|n| n as f32 * 9.0);
        let doors = StageKind::ALL.into_iter().map(front_door);
        grid(W).flat_map(|x| grid(H).map(move |y| (x, y))).filter(|p| is_floor(*p)).chain(doors).collect()
    }

    #[test]
    fn the_floor_of_you_is_free_of_furniture() {
        let points = floor_points();
        for s in StageKind::ALL {
            let r = room(s);
            assert!(is_floor(front_door(s)));
            for (x, y, w, h) in furniture(s) {
                let block = Rect { x: r.x + x * ART, y: r.y + y * ART, w: w * ART, h: h * ART };
                assert!(!points.iter().any(|p| block.contains(*p)), "{s:?} {block:?}");
            }
            let wall = Rect { h: 60.0 * ART, ..r };
            assert!(!points.iter().any(|p| wall.contains(*p)), "{s:?}");
        }
    }

    /// Presses a key until "You" does not move, or until the test of the place is true.
    fn hold(mut at: (f32, f32), dir: (f32, f32), stop: impl Fn((f32, f32)) -> bool) -> (f32, f32) {
        for _ in 0..200 {
            let next = step(at, dir);
            if stop(at) || next == at {
                return at;
            }
            at = next;
        }
        panic!("no end at {at:?}");
    }

    #[test]
    fn the_keys_reach_the_front_the_aisle_and_the_lane_of_each_room() {
        let (up, down, left, right) = ((0.0, -1.0), (0.0, 1.0), (-1.0, 0.0), (1.0, 0.0));
        let end = |_| false;
        for s in StageKind::ALL {
            let [front, aisle, lane] = floor(s);
            let into = if door_on_left(s) { right } else { left };
            // From each height of the front, in the hall.
            for y in 0..front.h as usize {
                let at = hold((front_door(s).0, front.y + y as f32), into, |p| aisle.contains(p));
                assert!(aisle.contains(at) && front.contains(at), "{s:?} {y}: {at:?}");
                let below = hold(at, up, |p| lane.contains(p));
                let top = hold(below, up, end);
                assert!(top.1 < lane.y, "{s:?} {y}: {top:?}");
                let above = hold(top, down, |p| lane.contains(p));
                for at in [below, above] {
                    assert!(lane.contains(at), "{s:?} {y}: {at:?}");
                    let (a, b) = (hold(at, left, end).0, hold(at, right, end).0);
                    assert!(a < lane.x + 1.0 && b >= lane.x + lane.w - 1.0, "{s:?} {y}: {a} to {b}");
                }
                // And back to the door.
                let back = hold(hold(above, down, |p| front.contains(p)), (-into.0, 0.0), |p| hall().contains(p));
                assert!(hall().contains(back), "{s:?} {y}: {back:?}");
            }
        }
    }

    #[test]
    fn a_step_stops_at_a_wall_and_goes_on_through_a_door() {
        let mut at = front_door(StageKind::Discuss);
        let top = hold(at, (0.0, -1.0), |_| false).1;
        assert!((top - floor(StageKind::Discuss)[0].y).abs() < 1.0, "the wall at the end of the hall: {top}");
        for _ in 0..200 {
            at = step(at, (-1.0, 0.0));
        }
        let plant = room(StageKind::Discuss).x + 28.0 * ART;
        assert_eq!(at, (plant, front_door(StageKind::Discuss).1));
        // A key that a person holds goes through both rooms of a row.
        for _ in 0..200 {
            at = step(at, (1.0, 0.0));
        }
        assert!(room(StageKind::FeatureLock).contains(at), "{at:?}");
        // Down the hall, to the last row.
        let mut at = front_door(StageKind::Discuss);
        for _ in 0..200 {
            at = step(at, (0.0, 1.0));
        }
        let last = front_door(StageKind::Build).1;
        assert!(at.1 >= last && at.1 < last + ART, "{at:?}");
    }

    #[test]
    fn a_walk_of_you_stays_on_the_floor_between_all_points() {
        let points: Vec<_> = floor_points().into_iter().step_by(13).chain(StageKind::ALL.map(front_door)).collect();
        for (from, to) in points.iter().flat_map(|a| points.iter().map(move |b| (*a, *b))) {
            let mut at = from;
            for next in walk(from, to) {
                assert!(at.0 == next.0 || at.1 == next.1, "{from:?} to {to:?}: {at:?} {next:?}");
                for n in 0..=20 {
                    let k = n as f32 / 20.0;
                    let p = (at.0 + (next.0 - at.0) * k, at.1 + (next.1 - at.1) * k);
                    assert!(is_floor(p), "{from:?} to {to:?} at {p:?}");
                }
                at = next;
            }
            assert_eq!(at, to, "from {from:?}");
        }
    }
}
