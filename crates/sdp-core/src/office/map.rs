//! The fixed floor plan of the office: 6 rooms in 2 rows of 3, with a corridor between the rows.
//! Tiles count from the top left corner. A room is 18 by 13 tiles with its walls.

use std::collections::VecDeque;

use super::{Capacity, Place};
use crate::StageKind;

/// The size of the map in tiles.
pub const W: i32 = 62;
pub const H: i32 = 34;

/// How many people 1 room can show. `scene` gets this value, so the rules and the map agree.
pub const CAPACITY: Capacity = Capacity { desks: 8, extra: 6, queue: 4 };

/// The corridor between the 2 rows of rooms.
pub const CORRIDOR: Rect = Rect { x: 1, y: 14, w: 60, h: 6 };

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Tile {
    pub x: i32,
    pub y: i32,
}

/// A block of tiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn contains(&self, t: Tile) -> bool {
        t.x >= self.x && t.x < self.x + self.w && t.y >= self.y && t.y < self.y + self.h
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThingKind {
    Plant,
    Rug,
    Board,
}

/// A static thing of the layout. A plant blocks the way. A rug is on the floor. A board is on the back wall.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Thing {
    pub kind: ThingKind,
    pub at: Rect,
}

const ROOM_W: i32 = 18;
const ROOM_H: i32 = 13;
/// The first column of the first room, and the step from one room to the next.
const LEFT: i32 = 2;
const PITCH: i32 = 20;
/// The first row of the top rooms and of the bottom rooms.
const TOP: i32 = 1;
const BOTTOM: i32 = 20;
const CORRIDOR_PLANTS: [Tile; 4] =
    [Tile { x: 1, y: 14 }, Tile { x: 60, y: 14 }, Tile { x: 1, y: 19 }, Tile { x: 60, y: 19 }];

// Places in a room are given as a column from the left wall and a depth behind the door wall.
// Depth 0 is the door wall, 1 to 11 are the floor, 12 is the back wall. A depth below 0 is in the corridor.
const DOOR_COL: i32 = 8;
/// The columns of the 4 desks of a desk row. A desk is 2 tiles wide.
const DESK_COLS: [i32; 4] = [2, 6, 10, 14];
/// The depths of the 2 desk rows: desks 0 to 3 near the back wall, desks 4 to 7 near the door.
const DESK_DEPTHS: [i32; 2] = [8, 4];
/// The floor row at the back wall, with the extra spots and 2 plants.
const BACK: i32 = 11;
const EXTRA_COLS: [i32; 6] = [3, 5, 7, 10, 12, 14];
const PLANT_COLS: [i32; 2] = [1, 16];

fn index(stage: StageKind) -> i32 {
    StageKind::ALL.iter().position(|s| *s == stage).unwrap_or(0) as i32
}

/// The column of the left wall of the room.
fn left(stage: StageKind) -> i32 {
    LEFT + PITCH * (index(stage) % 3)
}

/// The row at a depth. The rooms of the top row have the door at the bottom.
fn row(stage: StageKind, depth: i32) -> i32 {
    if index(stage) < 3 { TOP + ROOM_H - 1 - depth } else { BOTTOM + depth }
}

fn at(stage: StageKind, col: i32, depth: i32) -> Tile {
    Tile { x: left(stage) + col, y: row(stage, depth) }
}

/// The room with its walls.
pub fn room(stage: StageKind) -> Rect {
    Rect { x: left(stage), y: if index(stage) < 3 { TOP } else { BOTTOM }, w: ROOM_W, h: ROOM_H }
}

/// The room that holds this tile. The walls are part of the room.
pub fn room_at(t: Tile) -> Option<StageKind> {
    let band = if (TOP..TOP + ROOM_H).contains(&t.y) {
        0
    } else if (BOTTOM..BOTTOM + ROOM_H).contains(&t.y) {
        1
    } else {
        return None;
    };
    let (n, col) = ((t.x - LEFT).div_euclid(PITCH), (t.x - LEFT).rem_euclid(PITCH));
    ((0..3).contains(&n) && col < ROOM_W).then(|| StageKind::ALL[(band * 3 + n) as usize])
}

/// The left tile of the door. The door is 2 tiles wide: this tile and the tile on its right.
/// A run character walks in and out here.
pub fn door(stage: StageKind) -> Tile {
    at(stage, DOOR_COL, 0)
}

/// The desk of desk spot `i`: 2 tiles that block the way.
pub fn desk(stage: StageKind, i: usize) -> Option<Rect> {
    if i >= CAPACITY.desks {
        return None;
    }
    let t = at(stage, DESK_COLS[i % 4], DESK_DEPTHS[i / 4]);
    Some(Rect { x: t.x, y: t.y, w: 2, h: 1 })
}

/// The tile of a place, or `None` for a place past `CAPACITY`. A person at a desk sits on the door side of it.
pub fn spot(stage: StageKind, place: Place) -> Option<Tile> {
    match place {
        Place::Desk(i) if i < CAPACITY.desks => Some(at(stage, DESK_COLS[i % 4], DESK_DEPTHS[i / 4] - 1)),
        Place::Extra(i) if i < CAPACITY.extra => Some(at(stage, EXTRA_COLS[i], BACK)),
        Place::Queue(i) if i < CAPACITY.queue => Some(at(stage, DOOR_COL - 1 - i as i32, -1)),
        Place::Front => Some(at(stage, DOOR_COL + 2, 1)),
        _ => None,
    }
}

/// The tile of a "+N" mark: at the back wall for runs at work, at the end of the queue for runs that wait.
pub fn more_spot(stage: StageKind, queued: bool) -> Tile {
    if queued { at(stage, DOOR_COL - 1 - CAPACITY.queue as i32, -1) } else { at(stage, 15, BACK) }
}

/// The corridor tile in front of a room. "You" stands here when the page opens.
pub fn you_spot(stage: StageKind) -> Tile {
    at(stage, DOOR_COL + 2, -2)
}

/// The strip for the name plate: 1 row outside the back wall.
pub fn plate(stage: StageKind) -> Rect {
    Rect { x: left(stage), y: row(stage, ROOM_H), w: ROOM_W, h: 1 }
}

/// The static things: 2 plants, a rug and a board in each room, and 4 plants in the corridor.
pub fn things() -> Vec<Thing> {
    let one = |kind, t: Tile| Thing { kind, at: Rect { x: t.x, y: t.y, w: 1, h: 1 } };
    let mut out: Vec<Thing> = CORRIDOR_PLANTS.iter().map(|t| one(ThingKind::Plant, *t)).collect();
    for stage in StageKind::ALL {
        out.extend(PLANT_COLS.map(|col| one(ThingKind::Plant, at(stage, col, BACK))));
        // The rug is in front of the door, under the front spot.
        let rug = Rect { x: left(stage) + 6, y: row(stage, 1).min(row(stage, 2)), w: 6, h: 2 };
        out.push(Thing { kind: ThingKind::Rug, at: rug });
        let board = Rect { x: left(stage) + 7, y: row(stage, ROOM_H - 1), w: 4, h: 1 };
        out.push(Thing { kind: ThingKind::Board, at: board });
    }
    out
}

/// Walls, desks and plants block. Doors, floors and the corridor do not.
pub fn walkable(t: Tile) -> bool {
    if CORRIDOR.contains(t) {
        return !CORRIDOR_PLANTS.contains(&t);
    }
    let Some(stage) = room_at(t) else { return false };
    let (col, depth) = (t.x - left(stage), (t.y - row(stage, 0)).abs());
    if depth == 0 {
        return col == DOOR_COL || col == DOOR_COL + 1;
    }
    let desk = DESK_DEPTHS.contains(&depth) && DESK_COLS.iter().any(|c| col == *c || col == c + 1);
    let plant = depth == BACK && PLANT_COLS.contains(&col);
    (1..ROOM_H - 1).contains(&depth) && (1..ROOM_W - 1).contains(&col) && !desk && !plant
}

/// The shortest way from `from` to `to` in steps of 1 tile, without `from` and with `to`.
/// It is empty when the 2 tiles are the same, and when there is no way.
pub fn path(from: Tile, to: Tile) -> Vec<Tile> {
    path_avoid(from, to, &[])
}

/// As `path`, but the way does not use the tiles in `blocked`: the people that "You" cannot walk through.
pub fn path_avoid(from: Tile, to: Tile, blocked: &[Tile]) -> Vec<Tile> {
    let free = |t: Tile| walkable(t) && !blocked.contains(&t);
    if from == to || !walkable(from) || !free(to) {
        return Vec::new();
    }
    // Breadth-first search in 4 directions. `prev` holds the tile from which the search reached a tile.
    let index = |t: Tile| (t.y * W + t.x) as usize;
    let mut prev: Vec<Option<Tile>> = vec![None; (W * H) as usize];
    prev[index(from)] = Some(from);
    let mut queue = VecDeque::from([from]);
    while let Some(t) = queue.pop_front() {
        if t == to {
            break;
        }
        for (dx, dy) in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
            let next = Tile { x: t.x + dx, y: t.y + dy };
            if free(next) && prev[index(next)].is_none() {
                prev[index(next)] = Some(t);
                queue.push_back(next);
            }
        }
    }
    let mut way = Vec::new();
    let mut t = to;
    while t != from {
        let Some(before) = prev[index(t)] else { return Vec::new() };
        way.push(t);
        t = before;
    }
    way.reverse();
    way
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

    /// Every tile where a person or "You" can stand at the start.
    fn spots() -> Vec<Tile> {
        let mut out = Vec::new();
        for s in StageKind::ALL {
            out.extend(places().into_iter().map(|p| spot(s, p).unwrap()));
            out.push(you_spot(s));
        }
        out
    }

    fn floor(s: StageKind) -> Rect {
        let r = room(s);
        Rect { x: r.x + 1, y: r.y + 1, w: r.w - 2, h: r.h - 2 }
    }

    #[test]
    fn rooms_do_not_overlap_and_are_on_the_grid() {
        for a in StageKind::ALL {
            let r = room(a);
            assert!(r.x >= 0 && r.y >= 0 && r.x + r.w <= W && r.y + r.h <= H, "{a:?}");
            assert_eq!((r.w, r.h), (18, 13));
            for b in StageKind::ALL {
                let o = room(b);
                let apart = r.x + r.w <= o.x || o.x + o.w <= r.x || r.y + r.h <= o.y || o.y + o.h <= r.y;
                assert!(a == b || apart, "{a:?} and {b:?}");
            }
        }
        assert_eq!(room(StageKind::Discuss), Rect { x: 2, y: 1, w: 18, h: 13 });
        assert_eq!(room(StageKind::Prototype), Rect { x: 42, y: 1, w: 18, h: 13 });
        assert_eq!(room(StageKind::PrototypeLock), Rect { x: 2, y: 20, w: 18, h: 13 });
        assert_eq!(room(StageKind::Ship), Rect { x: 42, y: 20, w: 18, h: 13 });
    }

    #[test]
    fn every_place_within_capacity_has_a_tile() {
        assert_eq!((DESK_COLS.len() * 2, EXTRA_COLS.len()), (CAPACITY.desks, CAPACITY.extra));
        for s in StageKind::ALL {
            for p in places() {
                assert!(spot(s, p).is_some(), "{s:?} {p:?}");
            }
            assert_eq!(spot(s, Place::Desk(CAPACITY.desks)), None);
            assert_eq!(spot(s, Place::Extra(CAPACITY.extra)), None);
            assert_eq!(spot(s, Place::Queue(CAPACITY.queue)), None);
        }
        assert_eq!(spot(StageKind::Discuss, Place::Desk(0)), Some(Tile { x: 4, y: 6 }));
        assert_eq!(spot(StageKind::Discuss, Place::Front), Some(Tile { x: 12, y: 12 }));
        assert_eq!(spot(StageKind::Discuss, Place::Queue(0)), Some(Tile { x: 9, y: 14 }));
        assert_eq!(spot(StageKind::Build, Place::Desk(0)), Some(Tile { x: 24, y: 27 }));
        assert_eq!(spot(StageKind::Build, Place::Queue(0)), Some(Tile { x: 29, y: 19 }));
    }

    #[test]
    fn no_2_spots_share_a_tile() {
        let mut all = spots();
        for s in StageKind::ALL {
            all.extend([more_spot(s, false), more_spot(s, true)]);
        }
        assert_eq!(all.len(), 6 * (8 + 6 + 4 + 1 + 1 + 2));
        let mut unique = all.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), all.len());
    }

    #[test]
    fn every_spot_is_walkable_and_in_its_room_or_in_the_corridor() {
        for s in StageKind::ALL {
            for p in places() {
                let t = spot(s, p).unwrap();
                assert!(walkable(t), "{s:?} {p:?}");
                let in_corridor = CORRIDOR.contains(t) && room_at(t).is_none();
                assert_eq!(in_corridor, matches!(p, Place::Queue(_)), "{s:?} {p:?}");
                assert_eq!(floor(s).contains(t), !matches!(p, Place::Queue(_)), "{s:?} {p:?}");
            }
            for t in [you_spot(s), more_spot(s, true)] {
                assert!(walkable(t) && CORRIDOR.contains(t), "{s:?} {t:?}");
            }
            assert!(walkable(more_spot(s, false)) && floor(s).contains(more_spot(s, false)), "{s:?}");
            assert!(walkable(door(s)) && walkable(Tile { x: door(s).x + 1, y: door(s).y }), "{s:?}");
        }
    }

    #[test]
    fn walls_desks_and_plants_block() {
        let s = StageKind::Discuss;
        assert!(!walkable(Tile { x: room(s).x, y: room(s).y }));
        assert!(!walkable(Tile { x: door(s).x - 1, y: door(s).y }));
        for i in 0..CAPACITY.desks {
            let d = desk(s, i).unwrap();
            assert!(!walkable(Tile { x: d.x, y: d.y }) && !walkable(Tile { x: d.x + 1, y: d.y }), "desk {i}");
        }
        assert_eq!(desk(s, CAPACITY.desks), None);
        for thing in things() {
            let t = Tile { x: thing.at.x, y: thing.at.y };
            assert_eq!(walkable(t), thing.kind == ThingKind::Rug, "{thing:?}");
        }
        assert_eq!(things().len(), 4 + 6 * 4);
        assert!(!walkable(Tile { x: -1, y: 15 }) && !walkable(Tile { x: W, y: 15 }) && !walkable(Tile { x: 0, y: 0 }));
        assert!(walkable(Tile { x: 30, y: 16 }));
    }

    #[test]
    fn only_the_door_opens_the_wall_of_a_room() {
        for s in StageKind::ALL {
            let (r, d) = (room(s), door(s));
            let across = (r.x..r.x + r.w).flat_map(|x| [Tile { x, y: r.y }, Tile { x, y: r.y + r.h - 1 }]);
            let down = (r.y..r.y + r.h).flat_map(|y| [Tile { x: r.x, y }, Tile { x: r.x + r.w - 1, y }]);
            for t in across.chain(down) {
                // The door is 2 tiles wide: `door` and the tile on its right.
                let is_door = t.y == d.y && (t.x == d.x || t.x == d.x + 1);
                assert_eq!(walkable(t), is_door, "{s:?} {t:?}");
            }
        }
    }

    #[test]
    fn every_spot_can_be_reached_from_every_other_spot() {
        // A way from A to B is also a way from B to A. So a way to and from the first spot proves every pair.
        let all = spots();
        for t in &all[1..] {
            assert!(!path(all[0], *t).is_empty(), "to {t:?}");
            assert!(!path(*t, all[0]).is_empty(), "from {t:?}");
        }
    }

    #[test]
    fn a_path_never_crosses_a_wall() {
        let all = spots();
        for (i, from) in all.iter().enumerate() {
            let to = all[(i * 7 + 13) % all.len()];
            let mut at = *from;
            for step in path(*from, to) {
                assert!(walkable(step), "{step:?} blocks the way from {from:?} to {to:?}");
                assert_eq!((step.x - at.x).abs() + (step.y - at.y).abs(), 1, "jump from {at:?} to {step:?}");
                at = step;
            }
            assert_eq!(at, to);
        }
    }

    #[test]
    fn the_way_between_2_rooms_goes_through_both_doors() {
        let (a, b) = (StageKind::Discuss, StageKind::FeatureLock);
        let (from, to) = (spot(a, Place::Desk(0)).unwrap(), spot(b, Place::Desk(0)).unwrap());
        let way = path(from, to);
        let in_door = |s: StageKind| way.iter().any(|t| t.y == door(s).y && (t.x == door(s).x || t.x == door(s).x + 1));
        assert!(in_door(a) && in_door(b));
        assert!(way.len() as i32 > (to.x - from.x).abs() + (to.y - from.y).abs());
    }

    #[test]
    fn a_path_from_a_tile_to_itself_is_empty() {
        let t = you_spot(StageKind::Build);
        assert!(path(t, t).is_empty());
    }

    #[test]
    fn a_path_to_a_blocked_tile_is_empty_and_blocked_tiles_are_avoided() {
        let s = StageKind::Discuss;
        assert!(path(you_spot(s), Tile { x: room(s).x, y: room(s).y }).is_empty());
        let (from, to, d) = (you_spot(s), spot(s, Place::Front).unwrap(), door(s));
        let way = path_avoid(from, to, &[d]);
        assert!(!way.is_empty() && !way.contains(&d));
        assert!(path_avoid(from, to, &[d, Tile { x: d.x + 1, y: d.y }]).is_empty());
    }
}
