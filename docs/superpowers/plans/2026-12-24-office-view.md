# Office View Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add the office view: a map with 6 rooms where each agent and each live run of the selected project is a character. The map shows real data only. The person can pan, zoom, hover, click to open a stage or a run, use a list and keys, and move a character "You".

**Architecture:** Pure rules in `sdp-core::office` build a `Scene` (rooms, people, counts) from plain input types. They also give the fixed floor plan and the paths. They know no milestone 2 type, no clock and no UI. `sdp-app` adds `views/office/`: a page that is its own entity, one drawn element, a camera, motion, a hover card and a list. One adapter file fills the input from the engine. There are 5 phases (A to E), and each phase ends with a usable app.

**Tech Stack:** Rust 1.100.1 (pinned), GPUI via `gpui-kit = "=1.1.0"` (gpui 0.3.0, gpui-component 1.1.0). No new dependency.

**Spec:** `docs/superpowers/specs/2026-12-24-office-view-design.md` (read it first; section numbers below refer to it). GPUI facts: `docs/research/2026-12-24-gpui-facts-for-office-view.md`.

**Base:** Phase A needs only `main`. Phases B to D build on branch `office-view` (`main` + milestone 2 commit `ab6e0ca`: Quiet tokens, `views/parts/`, `flow.rs`) and show a fixed demo input. Phase E connects the real data. It starts when milestone 2 tasks A10 to A12 and B2 are on the branch, because it needs `flow::summary`, `flow::next_steps` and the run facts in the thread entries. The spec has this work in phase B.

> **Revised on 2026-12-24 at 14:00.** The owner rejected the flat map. Read section 12 of the spec first.
> - Complete on branch `office-view`: A1 to A4, B1, and in a new form B2, B4 and B5 (commit `6e80724`). The code of these tasks in this plan is old. The code on the branch is right.
> - New file map of the page: `art.rs` (pictures and frames), `walk.rs` (positions and walks), `paint.rs`, `camera.rs`, `demo.rs`. `motion.rs` and `hues.rs` do not exist.
> - Still to build: B3 (pointer), C1 to C3, D1 and D2, E1 to E4. Their rules stay. Their code must use map pixels (`f32`) and `Walkers`, not tiles.
> - The entry (E4) is the slot of the app shell: `Page::Office`, Cmd-2.

## Global Constraints

- No new dependency. No image files: the code draws every shape.
- Real data only. No motion from a timer and no random motion. A scene with no run has nobody Working, Queued or walking (tests in Tasks A3 and B4).
- `sdp-core::office` uses no milestone 2 type, no clock and no file. Only `views/office/adapter.rs` knows milestone 2 types.
- Hues only through the token map: the rules give a `Hue`, and `views/office/hues.rs` holds the only colour values of the office. Every other colour is a field of `Tokens`.
- GPUI limits: there is no transform, so compute each position as `origin + (map point - camera offset) * zoom`. The page does its own hit test. Ask for a frame only while a walk or a ring is live. Bind every office key in the key context `"Office"` only. The page is its own `Entity`. Font sizes change in steps (9, 11, 13, 16, 20 px), not with the zoom factor.
- The map draws only names, fixed labels and counts. It never draws plan text or answer text.
- Shared files have other builders. Edit only the lines that the File Map names, in the task that it names. Tell the app shell builder before you edit.
- Tests use temp folders and the fake CLI (`crates/sdp-agents/tests/fixtures/fake-claude.sh`). Never use the real CLI, the settings folder of the owner or `~/Desktop/SDP-studio-root`.
- UI text is plain, simple English.
- Commits: plain conventional messages written by the repo owner, as the configured git user. No tool or assistant attribution in commits, comments or files (`CLAUDE.md`). Never change git identity.
- Every cargo command starts with `CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=3`. The disk is almost full, and 10 compiler jobs at the same time filled the swap. Build the app only in the `office-view` worktree.
- Each task is 1 commit. Each phase ends with the 3 checks.

## Review Focus

1. **Counts that differ from the Summary.** The top strip counts runs and rooms, never drawn characters. Tests in Task A3 (`a_full_room_gives_more_marks_and_the_counts_count_every_run`) and Task E2 (`the_counts_are_the_counts_of_the_summary`).
2. **A person that changes its id, seat or run** when its state changes or when another run ends. Tests in Task A3 (`five_runs_then_the_oldest_ends_and_nobody_else_changes`) and Task A4 (`the_id_of_a_person_does_not_change_with_its_state_and_the_scene_is_stable`).
3. **A walk through a wall.** Tests in Task A2 (`a_path_never_crosses_a_wall`) and Task B4 (`a_walk_goes_only_over_walkable_neighbour_tiles`).
4. **Frames asked for when nothing moves.** Tests in Task B5 (`no_frame_is_asked_for_when_nothing_moves`, `with_reduced_motion_no_frame_is_asked_for`).
5. **Letter keys taken from the composer.** Tests in Tasks C2 and D1 (`office_keys_do_nothing_outside_the_office`).
6. **A card or a map note that shows plan text or answer text.** Tests in Task A1 (`every_wait_kind_has_a_fixed_label`), Task A4 (`the_lead_waits_at_the_front_with_a_fixed_label`) and Task B3 (`the_card_shows_only_fixed_lines_and_run_facts`).

## File Map

| Area | Files |
|---|---|
| Core rules (phase A) | New `crates/sdp-core/src/office/mod.rs` (input and scene types), `hue.rs`, `map.rs`, `scene.rs` |
| App page (phases B to D) | New `crates/sdp-app/src/views/office/mod.rs` (page entity, keys, top strip), `camera.rs`, `hues.rs`, `paint.rs`, `card.rs`, `motion.rs`, `list.rs`, `you.rs`, `demo.rs` (only with `dev-seed`) |
| Real data (phase E) | New `crates/sdp-agents/src/engine/office.rs` (one read function), `crates/sdp-agents/tests/office_data.rs`, `crates/sdp-app/src/views/office/adapter.rs` |
| **Shared, edit last** | `crates/sdp-core/src/lib.rs`: 1 line `pub mod office;` (Task A1; phase A does not compile without it). `crates/sdp-app/src/views/mod.rs`: 1 line `pub mod office;` (Task B1). `crates/sdp-app/src/main.rs`: the demo screen behind `#[cfg(feature = "dev-seed")]` (Task B2) and 1 line for the keys (Task B3). `crates/sdp-agents/src/engine/mod.rs`: 1 line `mod office;` (Task E1). `crates/sdp-app/src/settings.rs`: 1 key `office_motion` (Task E3). `crates/sdp-app/src/views/workspace.rs`: 1 line that sends the engine updates to the page (Task E4). The entry: the app shell files, or `workspace.rs` and `header.rs` (Task E4). |

Test commands used below:
- Core: `CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=3 cargo test -p sdp-core office`
- Engine: `CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=3 cargo test -p sdp-agents --test office_data`
- App: `CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=3 cargo test -p sdp-app office`
- Phase end (the 3 checks): `CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=3 cargo fmt --check && CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=3 cargo clippy --workspace --all-targets -- -D warnings && CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=3 cargo test --workspace`
- Look check (phases B to D): `SDP_OFFICE=1 CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=3 cargo run -p sdp-app --features dev-seed`, then make a window capture.

---

## Phase A: rules

Phase A adds only files in `crates/sdp-core/src/office/` and 1 line in `lib.rs`. It uses no milestone 2 type. The app does not change.

**Phase A is built** (branch `office-view`, commits `28f77b3` to `f18d5b5`). Where the branch and the text below differ, the branch is correct. The review changed 3 things, and the code below has them: `scene` sorts the runs by `(started_at, id)`; the dots of an agent character are its ended runs, oldest first, and then its own live run as the last dot; a hex colour must have only hex digits. The review also added 11 tests that are only on the branch.

### Task A1: Types, wait labels and the hue map

**Files:**
- Create: `crates/sdp-core/src/office/mod.rs`, `crates/sdp-core/src/office/hue.rs`
- Modify: `crates/sdp-core/src/lib.rs` (1 line, shared)

**Interfaces:**
- Consumes: `StageKind` (`ALL`, `dir_name()`), `StageStatus` from `stage.rs`.
- Produces: the types of spec §9.2 (`OfficeInput`, `RoomInput`, `AgentFace`, `OfficeRun`, `Dot`, `WaitNote`, `WaitKind`, `Capacity`, `Scene`, `RoomView`, `Person`, `Place`, `PersonState`, `Open`, `Counts`), and `RunInfo`, `WaitKind::label(self) -> &'static str`, `Capacity::NO_LIMIT`, `Hue` (10 values, `Hue::ALL`), `hue(color: &str, agent_id: &str) -> Hue`.

Notes on the spec: `started_at` and `ended_at` are Unix times in milliseconds. The spec does not define `RunInfo`; this task does. The list view has no cap, so it calls `scene` with `Capacity::NO_LIMIT`. The agent files also use the colour names rose, lime, gray and fuchsia, so the hue map knows them.

- [ ] **Step 1: Add the module.** In `crates/sdp-core/src/lib.rs` add `pub mod office;` after `pub mod machine;`. Do not add `pub use office::*;`: names such as `Dot`, `Place` and `Scene` are too general.
- [ ] **Step 2: Write the failing tests.** Create `office/mod.rs` with this test module:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_wait_kind_has_a_fixed_label() {
        let labels = [
            (WaitKind::Questions, "Questions"),
            (WaitKind::WebAnswers, "Answers to check"),
            (WaitKind::Lock, "Ready to lock"),
            (WaitKind::Pass, "Ready to pass"),
            (WaitKind::Retry, "Retry"),
            (WaitKind::Rescore, "Score again"),
            (WaitKind::Other, "Needs you"),
        ];
        for (kind, label) in labels {
            assert_eq!(kind.label(), label);
        }
    }
}
```

Create `office/hue.rs` with this test module:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colour_names_of_the_agent_files_map_to_hues() {
        let names = [
            ("blue", Hue::Blue),
            ("green", Hue::Green),
            ("purple", Hue::Purple),
            ("orange", Hue::Orange),
            ("teal", Hue::Teal),
            ("indigo", Hue::Indigo),
            ("amber", Hue::Amber),
            ("red", Hue::Rose),
            ("cyan", Hue::Cyan),
            ("violet", Hue::Purple),
            ("yellow", Hue::Amber),
            ("slate", Hue::Slate),
            ("pink", Hue::Rose),
            ("navy", Hue::Indigo),
            ("gold", Hue::Amber),
            ("rose", Hue::Rose),
            ("lime", Hue::Green),
            ("gray", Hue::Slate),
            ("fuchsia", Hue::Purple),
        ];
        for (name, want) in names {
            assert_eq!(hue(name, "any-agent"), want, "{name}");
        }
        assert_eq!(hue(" \"Blue\" ", "any-agent"), Hue::Blue);
    }

    #[test]
    fn hex_values_map_to_the_nearest_hue() {
        let values = [
            ("#9333EA", Hue::Purple),
            ("#2EAD33", Hue::Green),
            ("#E67E22", Hue::Orange),
            ("#dc2626", Hue::Rose),
            ("#059669", Hue::Green),
            ("#3b82f6", Hue::Blue),
            ("#6366f1", Hue::Indigo),
            ("#14b8a6", Hue::Teal),
            ("#06b6d4", Hue::Cyan),
            ("#f59e0b", Hue::Amber),
            ("#ec4899", Hue::Rose),
            ("\"#9333EA\"", Hue::Purple),
            ("#93e", Hue::Purple),
        ];
        for (value, want) in values {
            assert_eq!(hue(value, "any-agent"), want, "{value}");
        }
    }

    #[test]
    fn grey_dark_and_light_hex_values_are_neutral() {
        for value in ["#000000", "#6b7280", "#475569", "#ffffff", "#fff"] {
            assert_eq!(hue(value, "any-agent"), Hue::Slate, "{value}");
        }
    }

    #[test]
    fn an_unknown_colour_gives_a_stable_hue_from_the_agent_id() {
        for bad in ["", "chartreuse", "#12", "#zzzzzz", "#日本"] {
            assert_eq!(hue(bad, "product-manager"), hue("", "product-manager"), "{bad}");
        }
        assert_eq!(hue("", "product-manager"), Hue::Amber);
        let ids = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l"];
        let seen: std::collections::HashSet<Hue> = ids.iter().map(|id| hue("", id)).collect();
        assert!(seen.len() >= 5, "{seen:?}");
    }
}
```

- [ ] **Step 3: Run** `CARGO_PROFILE_DEV_DEBUG=0 cargo test -p sdp-core office`. Expected: FAIL (it does not compile: `WaitKind` is not found).
- [ ] **Step 4: Write the types.** Put this above the tests in `office/mod.rs`:

```rust
//! The office view rules: which characters exist, where each one is, and in which state.
//! Pure: no files, no clock, no UI. The input types are plain, so an adapter in the app fills them.

mod hue;

pub use hue::{Hue, hue};

use crate::{StageKind, StageStatus};

/// Everything that the office shows for 1 project.
#[derive(Debug, Clone, PartialEq)]
pub struct OfficeInput {
    /// 6 rooms, in stage order.
    pub rooms: Vec<RoomInput>,
    /// Every run of the project, live and ended.
    pub runs: Vec<OfficeRun>,
    /// The stage that is open in the app. "You" starts in front of its room.
    pub open_stage: StageKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomInput {
    pub stage: StageKind,
    pub status: StageStatus,
    pub score: Option<u32>,
    /// The first missing gate check, or "".
    pub needs: String,
    /// The agents of the stage. The lead is first.
    pub agents: Vec<AgentFace>,
    /// The first next step of the stage that needs the person.
    pub wait: Option<WaitNote>,
}

/// How 1 agent looks. `color` is the raw value of the agent file. `role` is the first sentence of its description.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentFace {
    pub id: String,
    pub name: String,
    pub emoji: String,
    pub color: String,
    pub role: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OfficeRun {
    pub id: String,
    pub stage: StageKind,
    pub agent: Option<String>,
    pub chat: String,
    /// The text of the run on its run card, for example "Research: Billing".
    pub label: String,
    pub state: Dot,
    /// Unix time in milliseconds.
    pub started_at: i64,
    /// Unix time in milliseconds. Set for a run that has ended.
    pub ended_at: Option<i64>,
    pub level: Option<String>,
    pub model: Option<String>,
    pub cost_usd: Option<f64>,
    pub duration_ms: Option<u64>,
}

/// The state of 1 run: the 6 states of a run dot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dot {
    Waiting,
    Running,
    Done,
    Failed,
    Cancelled,
    Interrupted,
}

/// A next step of a stage that needs the person. `text` is the full text of the step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaitNote {
    pub kind: WaitKind,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaitKind {
    Questions,
    WebAnswers,
    Lock,
    Pass,
    Retry,
    Rescore,
    Other,
}

impl WaitKind {
    /// The fixed short text that the map draws. The map draws no other text of a step.
    pub fn label(self) -> &'static str {
        match self {
            WaitKind::Questions => "Questions",
            WaitKind::WebAnswers => "Answers to check",
            WaitKind::Lock => "Ready to lock",
            WaitKind::Pass => "Ready to pass",
            WaitKind::Retry => "Retry",
            WaitKind::Rescore => "Score again",
            WaitKind::Other => "Needs you",
        }
    }
}

/// How many people 1 room can show. The map gives `map::CAPACITY`. Each room also has 1 front spot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Capacity {
    pub desks: usize,
    pub extra: usize,
    pub queue: usize,
}

impl Capacity {
    /// For the list view: every agent and every live run gets a person.
    pub const NO_LIMIT: Capacity = Capacity { desks: usize::MAX, extra: usize::MAX, queue: usize::MAX };
}

#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    pub rooms: Vec<RoomView>,
    pub people: Vec<Person>,
    pub counts: Counts,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomView {
    pub stage: StageKind,
    pub status: StageStatus,
    pub score: Option<u32>,
    pub needs: String,
    /// The "waits on you" label, when the lead cannot stand at the front.
    pub plate_note: Option<&'static str>,
    /// Runs at work that have no seat: the "+N" mark at the back wall.
    pub more_working: u32,
    /// Runs that wait past the queue spots: the "+N" mark at the door.
    pub more_queued: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Person {
    /// `<stage>/<agent id>` for the character of an agent, `<stage>/run/<run id>` for the character of 1 run.
    pub id: String,
    pub stage: StageKind,
    /// True for the character of 1 run. False for the character of an agent.
    pub own_run: bool,
    pub name: String,
    pub emoji: String,
    pub role: String,
    pub hue: Hue,
    pub place: Place,
    pub state: PersonState,
    /// The fixed label of the "waits on you" note.
    pub note: Option<&'static str>,
    /// The full text of the step that waits. Only the hover card and the list show it.
    pub wait_text: Option<String>,
    /// Up to 5 run states, oldest first.
    pub dots: Vec<Dot>,
    pub live: Option<RunInfo>,
    pub last: Option<RunInfo>,
    pub open: Open,
}

/// The facts of 1 run for the hover card and the list. A live run has no end, no duration and no cost.
#[derive(Debug, Clone, PartialEq)]
pub struct RunInfo {
    pub run_id: String,
    pub label: String,
    pub state: Dot,
    pub level: Option<String>,
    pub model: Option<String>,
    pub started_at: i64,
    pub ended_at: Option<i64>,
    pub duration_ms: Option<u64>,
    pub cost_usd: Option<f64>,
}

/// Where a person is. The order of the values is the order of the people of a room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Place {
    Desk(usize),
    Extra(usize),
    Queue(usize),
    Front,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersonState {
    Idle,
    Queued,
    Working,
    WaitsOnYou,
    Failed,
}

/// What a click on a person opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Open {
    Run { stage: StageKind, chat: String, run_id: String },
    Stage(StageKind),
}

/// The numbers of the top strip. They count runs and rooms, never drawn characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Counts {
    pub working: u32,
    pub queued: u32,
    pub waiting_stages: u32,
}
```

- [ ] **Step 5: Write the hue map.** Put this above the tests in `office/hue.rs`:

```rust
//! Maps the colour of an agent file to 1 of 10 calm hues. The colour values of a hue are in the app.

/// The 10 hues of the office. `Slate` is the neutral hue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Hue {
    Blue,
    Green,
    Purple,
    Orange,
    Teal,
    Indigo,
    Amber,
    Rose,
    Cyan,
    Slate,
}

impl Hue {
    pub const ALL: [Hue; 10] = [
        Hue::Blue,
        Hue::Green,
        Hue::Purple,
        Hue::Orange,
        Hue::Teal,
        Hue::Indigo,
        Hue::Amber,
        Hue::Rose,
        Hue::Cyan,
        Hue::Slate,
    ];
}

/// The hue of an agent. `color` is the value of the agent file: a name or a hex value.
/// A value that is not known gives a hue from the agent id, so 1 agent always has the same hue.
pub fn hue(color: &str, agent_id: &str) -> Hue {
    let color = color.trim().trim_matches(['"', '\'']).to_ascii_lowercase();
    match color.as_str() {
        "blue" => Hue::Blue,
        "green" | "lime" => Hue::Green,
        "purple" | "violet" | "fuchsia" => Hue::Purple,
        "orange" => Hue::Orange,
        "teal" => Hue::Teal,
        "indigo" | "navy" => Hue::Indigo,
        "amber" | "yellow" | "gold" => Hue::Amber,
        // Red and pink give the calm rose. The failure red stays for failed runs only.
        "red" | "pink" | "rose" => Hue::Rose,
        "cyan" => Hue::Cyan,
        "slate" | "gray" | "grey" => Hue::Slate,
        other => from_hex(other).unwrap_or_else(|| from_id(agent_id)),
    }
}

/// `#rrggbb` or `#rgb`. A grey, a very dark or a very light value gives the neutral hue.
fn from_hex(color: &str) -> Option<Hue> {
    // `from_str_radix` also reads a leading `+`, so check each byte first.
    let hex = color.strip_prefix('#').filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit()))?;
    let hex: String = match hex.len() {
        6 => hex.to_string(),
        3 => hex.chars().flat_map(|c| [c, c]).collect(),
        _ => return None,
    };
    let channel = |i: usize| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok().map(|v| f32::from(v) / 255.0);
    let (r, g, b) = (channel(0)?, channel(2)?, channel(4)?);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let (light, delta) = ((max + min) / 2.0, max - min);
    let strength = if delta == 0.0 { 0.0 } else { delta / (1.0 - (2.0 * light - 1.0).abs()) };
    if strength < 0.2 || !(0.12..=0.92).contains(&light) {
        return Some(Hue::Slate);
    }
    let turn = if max == r {
        ((g - b) / delta).rem_euclid(6.0)
    } else if max == g {
        (b - r) / delta + 2.0
    } else {
        (r - g) / delta + 4.0
    };
    Some(match (turn * 60.0) as u32 {
        0..15 | 330.. => Hue::Rose,
        15..33 => Hue::Orange,
        33..65 => Hue::Amber,
        65..165 => Hue::Green,
        165..185 => Hue::Teal,
        185..200 => Hue::Cyan,
        200..235 => Hue::Blue,
        235..255 => Hue::Indigo,
        _ => Hue::Purple,
    })
}

/// FNV-1a over the id, so the hue of an id is the same each time the app starts.
fn from_id(agent_id: &str) -> Hue {
    let hash = agent_id.bytes().fold(0x811c_9dc5_u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193));
    Hue::ALL[hash as usize % Hue::ALL.len()]
}
```

- [ ] **Step 6: Run** the tests again. Expected: PASS (5 tests).
- [ ] **Step 7: Commit** `feat: office types and hue map`.

### Task A2: Map: floor plan, spots and paths

**Files:**
- Create: `crates/sdp-core/src/office/map.rs`
- Modify: `crates/sdp-core/src/office/mod.rs` (add `pub mod map;` after `mod hue;`)

**Interfaces:**
- Consumes: `Capacity`, `Place` (Task A1).
- Produces: `map::{W, H, CAPACITY, CORRIDOR, Tile, Rect, ThingKind, Thing}`, `room(stage) -> Rect`, `room_at(tile) -> Option<StageKind>`, `door(stage) -> Tile`, `desk(stage, i) -> Option<Rect>`, `spot(stage, place) -> Option<Tile>`, `more_spot(stage, queued: bool) -> Tile`, `you_spot(stage) -> Tile`, `plate(stage) -> Rect`, `things() -> Vec<Thing>`, `walkable(tile) -> bool`, `path(from, to) -> Vec<Tile>`, `path_avoid(from, to, blocked: &[Tile]) -> Vec<Tile>`.

The floor plan (spec §9.3 leaves the numbers to the builder):

- The grid is 62 by 34 tiles. A room is 18 by 13 tiles with its walls. The top rooms (Discuss, Feature Lock, Prototype) start at row 1 and columns 2, 22, 42. The bottom rooms (Prototype Lock, Build, Ship) start at row 20. The corridor is rows 14 to 19. The name plates are in rows 0 and 33.
- A place in a room is a column from the left wall and a depth behind the door wall. Depth 0 is the door wall, 1 to 11 are the floor, 12 is the back wall. The door is at columns 8 and 9.
- 8 desks, each 2 tiles wide, at columns 2, 6, 10, 14: desks 0 to 3 at depth 8, desks 4 to 7 at depth 4. The person sits 1 tile nearer to the door. 6 extra spots at depth 11. The front spot is at column 10, depth 1. The 4 queue spots are in the corridor row next to the door wall, at columns 7, 6, 5, 4.
- `spot` returns `Option<Tile>` (the spec says `Tile`): a place past `CAPACITY` gives `None`, not a wrong tile.
- `desk`, `plate`, `things`, `room_at` and `path_avoid` are not in the spec. The painter, the hit test and "You" need them.

- [ ] **Step 1: Write the failing tests.** Add `pub mod map;` to `office/mod.rs`. Create `office/map.rs` with this test module:

```rust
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
```

- [ ] **Step 2: Run** `CARGO_PROFILE_DEV_DEBUG=0 cargo test -p sdp-core office`. Expected: FAIL (it does not compile: `spot` is not found).
- [ ] **Step 3: Write the map.** Put this above the tests in `office/map.rs`:

```rust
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
```

- [ ] **Step 4: Run** the tests again. Expected: PASS (15 tests).
- [ ] **Step 5: Commit** `feat: office floor plan, spots and paths`.

### Task A3: Scene: people, places and counts

**Files:**
- Create: `crates/sdp-core/src/office/scene.rs`
- Modify: `crates/sdp-core/src/office/mod.rs` (add `mod scene;` after `pub mod map;` and `pub use scene::scene;` after `pub use hue::{Hue, hue};`)

**Interfaces:**
- Consumes: the types and `hue` (Task A1), `map::CAPACITY` (Task A2, tests only).
- Produces: `pub fn scene(input: &OfficeInput, cap: Capacity) -> Scene` with rules 1 to 8, 13 and 16 of spec §9.2. Task A4 adds rules 9 to 12, 14 and 15. Until then `dots` is empty, `live` and `last` are `None`, and each person opens its stage.

How this code reads the rules where the spec is not exact:

- Runs go in the order of `(started_at, id)`, so the order of the input never changes who a person is.
- A run is live at a time `t` when its `ended_at` is after `t`. A run with no `ended_at` is live only in the states Waiting and Running.
- A run with a character of its own reserves the lowest free seat at its start: first the desks that no agent has, then the extra spots. A run that found no free seat gets no seat later. While it works, it is in the "+N" mark.
- A queued person past `cap.queue` gives no person and adds 1 to `more_queued`. This is also true for an agent character.
- A run of an agent that is in no room of the input has the name "Helper" and a hue from the agent id. A run with no agent has the name "Helper" and `Hue::Slate`.
- The third count is the number of rooms with a `wait` (rule 13). Spec §8 counts rooms with a character at the front; rule 13 wins.

- [ ] **Step 1: Write the failing tests.** Add the 2 lines to `office/mod.rs`. Create `office/scene.rs` with this test module:

```rust
#[cfg(test)]
mod tests {
    use super::super::{WaitKind, WaitNote, map};
    use super::*;
    use StageKind::{Discuss, FeatureLock, Prototype};

    const CAP: Capacity = map::CAPACITY;

    fn face(id: &str) -> AgentFace {
        AgentFace {
            id: id.into(),
            name: format!("Agent {id}"),
            emoji: "🧭".into(),
            color: "green".into(),
            role: format!("Role of {id}."),
        }
    }

    fn room(stage: StageKind, status: StageStatus, agents: &[&str]) -> RoomInput {
        RoomInput {
            stage,
            status,
            score: Some(72),
            needs: "answers to 3 questions".into(),
            agents: agents.iter().map(|a| face(a)).collect(),
            wait: None,
        }
    }

    /// A run in Discuss that has not ended.
    fn run(id: &str, agent: &str, state: Dot, start: i64) -> OfficeRun {
        OfficeRun {
            id: id.into(),
            stage: Discuss,
            agent: Some(agent.into()),
            chat: "main".into(),
            label: format!("Research: {id}"),
            state,
            started_at: start,
            ended_at: None,
            level: Some("balanced".into()),
            model: Some("sonnet".into()),
            cost_usd: None,
            duration_ms: None,
        }
    }

    fn ended(id: &str, agent: &str, state: Dot, start: i64, end: i64) -> OfficeRun {
        OfficeRun {
            ended_at: Some(end),
            duration_ms: Some((end - start) as u64),
            cost_usd: Some(0.18),
            ..run(id, agent, state, start)
        }
    }

    /// Discuss is active with the agents lead, b and c. The other 5 rooms are not in the input.
    fn office(runs: Vec<OfficeRun>) -> OfficeInput {
        OfficeInput { rooms: vec![room(Discuss, StageStatus::Active, &["lead", "b", "c"])], runs, open_stage: Discuss }
    }

    fn waits(mut input: OfficeInput, kind: WaitKind, text: &str) -> OfficeInput {
        input.rooms[0].wait = Some(WaitNote { kind, text: text.into() });
        input
    }

    fn who<'a>(s: &'a Scene, id: &str) -> &'a Person {
        s.people.iter().find(|p| p.id == id).unwrap_or_else(|| panic!("no person {id}"))
    }

    fn ids(s: &Scene) -> Vec<&str> {
        let mut ids: Vec<&str> = s.people.iter().map(|p| p.id.as_str()).collect();
        ids.sort();
        ids
    }

    // Rule 1
    #[test]
    fn the_scene_has_6_rooms_in_stage_order() {
        let mut input = office(vec![]);
        input.rooms.insert(0, room(Prototype, StageStatus::Locked, &["p"]));
        let s = scene(&input, CAP);
        assert_eq!(s.rooms.iter().map(|r| r.stage).collect::<Vec<_>>(), StageKind::ALL);
        assert_eq!(s.rooms[0].status, StageStatus::Active);
        assert_eq!((s.rooms[0].score, s.rooms[0].needs.as_str()), (Some(72), "answers to 3 questions"));
        assert_eq!(s.rooms[1].status, StageStatus::NotStarted);
        assert_eq!(s.rooms[2].status, StageStatus::Locked);
    }

    // Rule 2
    #[test]
    fn each_agent_of_a_started_room_has_a_desk() {
        let mut input = office(vec![]);
        input.rooms.push(room(FeatureLock, StageStatus::NotStarted, &["x"]));
        let s = scene(&input, CAP);
        assert_eq!(ids(&s), ["01-discuss/b", "01-discuss/c", "01-discuss/lead"]);
        assert_eq!(who(&s, "01-discuss/lead").place, Place::Desk(0));
        assert_eq!(who(&s, "01-discuss/c").place, Place::Desk(2));
        let b = who(&s, "01-discuss/b");
        assert_eq!((b.name.as_str(), b.emoji.as_str(), b.role.as_str()), ("Agent b", "🧭", "Role of b."));
        assert_eq!((b.hue, b.own_run, b.state), (Hue::Green, false, PersonState::Idle));
    }

    // Rule 2
    #[test]
    fn a_room_shows_at_most_cap_desks_agents() {
        let small = Capacity { desks: 2, extra: 1, queue: 1 };
        assert_eq!(ids(&scene(&office(vec![]), small)), ["01-discuss/b", "01-discuss/lead"]);
        assert_eq!(scene(&office(vec![]), Capacity::NO_LIMIT).people.len(), 3);
    }

    // Rule 3
    #[test]
    fn a_run_belongs_to_the_agent_when_its_last_run_has_ended() {
        let runs = vec![ended("r1", "b", Dot::Done, 10, 20), run("r2", "b", Dot::Running, 30)];
        let s = scene(&office(runs), CAP);
        assert_eq!(s.people.len(), 3);
        assert_eq!(who(&s, "01-discuss/b").state, PersonState::Working);
        assert_eq!(who(&s, "01-discuss/b").place, Place::Desk(1));
    }

    // Rules 3, 4 and 6
    #[test]
    fn five_runs_then_the_oldest_ends_and_nobody_else_changes() {
        let five = |first: OfficeRun| {
            let mut runs = vec![first];
            runs.extend((2..=5).map(|n| run(&format!("r{n}"), "b", Dot::Running, n)));
            scene(&office(runs), CAP)
        };
        let before = five(run("r1", "b", Dot::Running, 1));
        assert_eq!(before.people.len(), 7);
        assert_eq!(who(&before, "01-discuss/b").state, PersonState::Working);
        for (n, desk) in [(2, 3), (3, 4), (4, 5), (5, 6)] {
            let p = who(&before, &format!("01-discuss/run/r{n}"));
            assert_eq!((p.own_run, p.place, p.state), (true, Place::Desk(desk), PersonState::Working));
            assert_eq!((p.name.as_str(), p.hue), ("Agent b", Hue::Green));
        }

        let after = five(ended("r1", "b", Dot::Done, 1, 50));
        assert_eq!(who(&after, "01-discuss/b").state, PersonState::Idle);
        assert_eq!(who(&after, "01-discuss/b").place, Place::Desk(1));
        for p in before.people.iter().filter(|p| p.id != "01-discuss/b") {
            assert_eq!(who(&after, &p.id), p, "{} changed", p.id);
        }
        assert_eq!(after.people.len(), 7);
    }

    // Rules 3 and 4
    #[test]
    fn a_run_of_an_agent_with_no_desk_gets_a_character() {
        let mut input = office(vec![run("r1", "x", Dot::Running, 1), run("r2", "nobody", Dot::Running, 2)]);
        input.rooms.push(room(FeatureLock, StageStatus::NotStarted, &["x"]));
        let s = scene(&input, CAP);
        let x = who(&s, "01-discuss/run/r1");
        assert_eq!((x.name.as_str(), x.own_run, x.place), ("Agent x", true, Place::Desk(3)));
        let nobody = who(&s, "01-discuss/run/r2");
        assert_eq!((nobody.name.as_str(), nobody.emoji.as_str(), nobody.place), ("Helper", "", Place::Desk(4)));
        assert_eq!(nobody.hue, hue("", "nobody"));
    }

    // Rule 3
    #[test]
    fn a_run_in_a_stage_that_has_not_started_gets_a_character() {
        let mut input = office(vec![OfficeRun { stage: Prototype, ..run("r1", "p", Dot::Running, 1) }]);
        input.rooms.push(room(Prototype, StageStatus::NotStarted, &["p"]));
        let s = scene(&input, CAP);
        assert!(s.people.iter().all(|p| p.id != "03-prototype/p"));
        let p = who(&s, "03-prototype/run/r1");
        assert_eq!((p.place, p.state, p.name.as_str()), (Place::Desk(1), PersonState::Working, "Agent p"));
    }

    // Rule 4
    #[test]
    fn a_run_with_no_agent_is_a_helper_in_the_neutral_hue() {
        let s = scene(&office(vec![OfficeRun { agent: None, ..run("r1", "", Dot::Waiting, 1) }]), CAP);
        let p = who(&s, "01-discuss/run/r1");
        assert_eq!(
            (p.name.as_str(), p.hue, p.state, p.place),
            ("Helper", Hue::Slate, PersonState::Queued, Place::Queue(0))
        );
    }

    // Rule 5
    #[test]
    fn states_follow_the_runs() {
        let runs = vec![
            run("r1", "lead", Dot::Running, 1),
            run("r2", "b", Dot::Waiting, 2),
            ended("r3", "c", Dot::Done, 3, 4),
            ended("r4", "c", Dot::Failed, 5, 6),
        ];
        let s = scene(&office(runs), CAP);
        assert_eq!(who(&s, "01-discuss/lead").state, PersonState::Working);
        assert_eq!(who(&s, "01-discuss/b").state, PersonState::Queued);
        assert_eq!(who(&s, "01-discuss/c").state, PersonState::Failed);
        assert_eq!(who(&s, "01-discuss/c").place, Place::Desk(2));
    }

    // Rule 5
    #[test]
    fn an_interrupted_run_does_not_make_a_character_failed() {
        for state in [Dot::Interrupted, Dot::Cancelled, Dot::Done] {
            let runs = vec![ended("r1", "c", Dot::Failed, 1, 2), ended("r2", "c", state, 3, 4)];
            assert_eq!(who(&scene(&office(runs), CAP), "01-discuss/c").state, PersonState::Idle, "{state:?}");
        }
        // An interrupted run can have no end time.
        let s = scene(&office(vec![run("r1", "c", Dot::Interrupted, 1)]), CAP);
        assert_eq!(who(&s, "01-discuss/c").state, PersonState::Idle);
    }

    // Rule 6
    #[test]
    fn a_run_character_takes_the_lowest_free_seat_and_keeps_it() {
        let cap = Capacity { desks: 4, extra: 2, queue: 4 };
        let mut runs = vec![
            run("own", "b", Dot::Running, 1),
            ended("r2", "b", Dot::Done, 2, 50),
            run("r3", "b", Dot::Running, 3),
            run("r4", "b", Dot::Waiting, 4),
        ];
        let s = scene(&office(runs.clone()), cap);
        // r2 had Desk(3). r3 has the first extra spot. r4 waits, and its seat is the second extra spot.
        assert_eq!(who(&s, "01-discuss/run/r3").place, Place::Extra(0));
        assert_eq!(who(&s, "01-discuss/run/r4").place, Place::Queue(0));
        // A run that starts after r2 ended takes the seat of r2. r3 and r4 keep their seats.
        runs[3].state = Dot::Running;
        runs.push(run("r5", "b", Dot::Running, 60));
        let s = scene(&office(runs), cap);
        assert_eq!(who(&s, "01-discuss/run/r5").place, Place::Desk(3));
        assert_eq!(who(&s, "01-discuss/run/r3").place, Place::Extra(0));
        assert_eq!(who(&s, "01-discuss/run/r4").place, Place::Extra(1));
    }

    // Rule 7
    #[test]
    fn queued_people_stand_in_the_order_of_the_run_starts() {
        let runs = vec![
            run("r4", "c", Dot::Waiting, 4),
            run("r3", "lead", Dot::Waiting, 3),
            run("r1", "b", Dot::Running, 1),
            run("r2", "b", Dot::Waiting, 2),
        ];
        let s = scene(&office(runs), CAP);
        assert_eq!(who(&s, "01-discuss/run/r2").place, Place::Queue(0));
        assert_eq!(who(&s, "01-discuss/lead").place, Place::Queue(1));
        assert_eq!(who(&s, "01-discuss/c").place, Place::Queue(2));
        assert_eq!(who(&s, "01-discuss/c").state, PersonState::Queued);
    }

    // Rules 8 and 13
    #[test]
    fn a_full_room_gives_more_marks_and_the_counts_count_every_run() {
        let cap = Capacity { desks: 3, extra: 1, queue: 1 };
        let runs = vec![
            run("r1", "b", Dot::Running, 1),
            run("r2", "b", Dot::Running, 2),
            run("r3", "b", Dot::Running, 3),
            run("r4", "b", Dot::Waiting, 4),
            run("r5", "b", Dot::Waiting, 5),
            run("r6", "c", Dot::Waiting, 6),
        ];
        let s = scene(&office(runs), cap);
        assert_eq!(ids(&s), ["01-discuss/b", "01-discuss/lead", "01-discuss/run/r2", "01-discuss/run/r4"]);
        assert_eq!(who(&s, "01-discuss/run/r2").place, Place::Extra(0));
        assert_eq!((s.rooms[0].more_working, s.rooms[0].more_queued), (1, 2));
        assert_eq!(s.counts, Counts { working: 3, queued: 3, waiting_stages: 0 });
    }

    // Rule 13
    #[test]
    fn counts_count_runs_and_rooms_not_people() {
        let mut input = office(vec![
            OfficeRun { stage: StageKind::Ship, ..run("r1", "z", Dot::Running, 1) },
            OfficeRun { stage: StageKind::Ship, ..run("r2", "z", Dot::Waiting, 2) },
            ended("r3", "b", Dot::Done, 3, 4),
        ]);
        input.rooms.push(RoomInput {
            wait: Some(WaitNote { kind: WaitKind::Pass, text: "Pass to Prototype".into() }),
            ..room(FeatureLock, StageStatus::GatePassed, &[])
        });
        let none = Capacity { desks: 0, extra: 0, queue: 0 };
        let s = scene(&input, none);
        assert!(s.people.is_empty());
        assert_eq!(s.counts, Counts { working: 1, queued: 1, waiting_stages: 1 });
        assert_eq!((s.rooms[5].more_working, s.rooms[5].more_queued), (1, 1));
    }

    // Rule 16
    #[test]
    fn no_run_gives_nobody_at_work() {
        let mut input = waits(office(vec![]), WaitKind::WebAnswers, "Check 2 web answers");
        input.rooms.push(room(FeatureLock, StageStatus::Stale, &["x", "y"]));
        let s = scene(&input, CAP);
        assert_eq!(s.people.len(), 5);
        assert!(s.people.iter().all(|p| !p.own_run && p.live.is_none() && p.dots.is_empty()));
        assert!(s.people.iter().all(|p| !matches!(p.state, PersonState::Working | PersonState::Queued)));
        assert_eq!((s.counts.working, s.counts.queued), (0, 0));
        assert!(s.rooms.iter().all(|r| r.more_working == 0 && r.more_queued == 0));
    }
}
```

- [ ] **Step 2: Run** `CARGO_PROFILE_DEV_DEBUG=0 cargo test -p sdp-core office`. Expected: FAIL (it does not compile: `scene` is not found).
- [ ] **Step 3: Write the rules.** Put this above the tests in `office/scene.rs`:

```rust
//! The scene rules of the office: one pure function from the project data to rooms, people and counts.

use super::{
    AgentFace, Capacity, Counts, Dot, Hue, OfficeInput, OfficeRun, Open, Person, PersonState, Place, RoomInput,
    RoomView, Scene, hue,
};
use crate::{StageKind, StageStatus};

/// Builds everything that the map and the list show. It reads no clock and no file.
pub fn scene(input: &OfficeInput, cap: Capacity) -> Scene {
    // Runs in the order of their start, then by id: the input order never changes who a person is.
    let mut runs: Vec<&OfficeRun> = input.runs.iter().collect();
    runs.sort_by(|a, b| (a.started_at, &a.id).cmp(&(b.started_at, &b.id)));
    let count = |state: Dot| runs.iter().filter(|r| r.state == state).count() as u32;
    let counts = Counts { working: count(Dot::Running), queued: count(Dot::Waiting), waiting_stages: 0 };
    let mut out = Scene { rooms: Vec::new(), people: Vec::new(), counts };
    for stage in StageKind::ALL {
        let room = input.rooms.iter().find(|r| r.stage == stage);
        let in_stage: Vec<&OfficeRun> = runs.iter().copied().filter(|r| r.stage == stage).collect();
        out.counts.waiting_stages += u32::from(room.is_some_and(|r| r.wait.is_some()));
        let view = room_scene(stage, room, &in_stage, input, cap, &mut out.people);
        out.rooms.push(view);
    }
    out
}

/// The people of 1 room. `runs` holds the runs of this stage in the order of their start.
fn room_scene(
    stage: StageKind,
    room: Option<&RoomInput>,
    runs: &[&OfficeRun],
    input: &OfficeInput,
    cap: Capacity,
    people: &mut Vec<Person>,
) -> RoomView {
    let status = room.map_or(StageStatus::NotStarted, |r| r.status);
    let agents: &[AgentFace] = room.map_or(&[], |r| r.agents.as_slice());
    let started = status != StageStatus::NotStarted;
    let mut view = RoomView {
        stage,
        status,
        score: room.and_then(|r| r.score),
        needs: room.map_or(String::new(), |r| r.needs.clone()),
        plate_note: None,
        more_working: 0,
        more_queued: 0,
    };
    // The first `desks` agents have a desk. The desks after them, and then the extra spots, are the seats
    // of the runs that have a character of their own.
    let desks = agents.len().min(cap.desks);
    let free_desks = cap.desks - desks;
    let seats = free_desks.saturating_add(cap.extra);

    // Which run belongs to whom, in the order of the run starts.
    let mut own: Vec<Vec<&OfficeRun>> = vec![Vec::new(); desks];
    let mut solo: Vec<(&OfficeRun, Option<usize>)> = Vec::new();
    let mut held: Vec<(usize, &OfficeRun)> = Vec::new();
    for &run in runs {
        let desk =
            run.agent.as_deref().filter(|_| started).and_then(|id| agents[..desks].iter().position(|a| a.id == id));
        if let Some(i) = desk
            && own[i].last().is_none_or(|before| !live_at(before, run.started_at))
        {
            own[i].push(run);
            continue;
        }
        // The run reserves the lowest free seat at its start and keeps it until it ends.
        held.retain(|(_, holder)| live_at(holder, run.started_at));
        let seat = (0..seats).find(|n| held.iter().all(|(taken, _)| taken != n));
        if let Some(n) = seat {
            held.push((n, run));
        }
        if is_live(run.state) {
            solo.push((run, seat));
        }
    }

    // The place in the queue is the order of the run starts.
    let waiting: Vec<&str> = runs.iter().filter(|r| r.state == Dot::Waiting).map(|r| r.id.as_str()).collect();
    let queue_place =
        |run: &OfficeRun| waiting.iter().position(|id| *id == run.id).filter(|k| *k < cap.queue).map(Place::Queue);

    for (i, face) in agents[..desks].iter().enumerate().filter(|_| started) {
        let live = own[i].last().copied().filter(|r| is_live(r.state));
        let theirs: Vec<&OfficeRun> =
            runs.iter().copied().filter(|r| r.agent.as_deref() == Some(face.id.as_str())).collect();
        let last =
            theirs.iter().copied().filter(|r| !is_live(r.state)).max_by_key(|r| r.ended_at.unwrap_or(r.started_at));
        let (state, place) = match live {
            Some(r) if r.state == Dot::Running => (PersonState::Working, Place::Desk(i)),
            Some(r) => match queue_place(r) {
                Some(place) => (PersonState::Queued, place),
                None => {
                    view.more_queued += 1;
                    continue;
                }
            },
            None if last.is_some_and(|r| r.state == Dot::Failed) => (PersonState::Failed, Place::Desk(i)),
            None => (PersonState::Idle, Place::Desk(i)),
        };
        people.push(Person {
            id: format!("{}/{}", stage.dir_name(), face.id),
            stage,
            own_run: false,
            name: face.name.clone(),
            emoji: face.emoji.clone(),
            role: face.role.clone(),
            hue: hue(&face.color, &face.id),
            place,
            state,
            note: None,
            wait_text: None,
            dots: Vec::new(),
            live: None,
            last: None,
            open: Open::Stage(stage),
        });
    }

    for (run, seat) in solo {
        let place = match run.state {
            Dot::Running => {
                seat.map(|n| if n < free_desks { Place::Desk(desks + n) } else { Place::Extra(n - free_desks) })
            }
            _ => queue_place(run),
        };
        let Some(place) = place else {
            if run.state == Dot::Running {
                view.more_working += 1;
            } else {
                view.more_queued += 1;
            }
            continue;
        };
        // The look of its agent: from this room first, then from another room.
        let face = run
            .agent
            .as_deref()
            .and_then(|id| agents.iter().chain(input.rooms.iter().flat_map(|r| r.agents.iter())).find(|a| a.id == id));
        let (name, emoji, role, tint) = match (face, run.agent.as_deref()) {
            (Some(f), _) => (f.name.clone(), f.emoji.clone(), f.role.clone(), hue(&f.color, &f.id)),
            (None, Some(id)) => ("Helper".to_string(), String::new(), String::new(), hue("", id)),
            (None, None) => ("Helper".to_string(), String::new(), String::new(), Hue::Slate),
        };
        people.push(Person {
            id: format!("{}/run/{}", stage.dir_name(), run.id),
            stage,
            own_run: true,
            name,
            emoji,
            role,
            hue: tint,
            place,
            state: if run.state == Dot::Running { PersonState::Working } else { PersonState::Queued },
            note: None,
            wait_text: None,
            dots: Vec::new(),
            live: None,
            last: None,
            open: Open::Stage(stage),
        });
    }
    view
}

fn is_live(state: Dot) -> bool {
    matches!(state, Dot::Waiting | Dot::Running)
}

/// True when the run has not ended at the time `t`. A run with an end state and no end time counts as ended.
fn live_at(run: &OfficeRun, t: i64) -> bool {
    run.ended_at.map_or(is_live(run.state), |end| end > t)
}
```

- [ ] **Step 4: Run** the tests again. Expected: PASS (30 tests).
- [ ] **Step 5: Commit** `feat: office scene: people, places and counts`.

### Task A4: Scene: waits on you, dots, run facts and order

**Files:**
- Modify: `crates/sdp-core/src/office/scene.rs`

**Interfaces:**
- Consumes: `scene` (Task A3), `WaitKind::label` and `RunInfo` (Task A1).
- Produces: rules 9 to 12, 14 and 15. `Person.note`, `wait_text`, `dots`, `live`, `last` and `open` have their real values. `RoomView.plate_note` is set. `Scene.people` is in the order of stage, then place.

The lead "has no live run" when its own character owns no live run. The newest ended run is the run with the latest `ended_at` (the start time when a run has no end time).

- [ ] **Step 1: Write the failing tests.** Add these tests at the end of the test module of `office/scene.rs`:

```rust
    // Rule 9
    #[test]
    fn the_lead_waits_at_the_front_with_a_fixed_label() {
        let input =
            waits(office(vec![ended("r1", "lead", Dot::Failed, 1, 2)]), WaitKind::Questions, "Answer 3 questions");
        let s = scene(&input, CAP);
        let lead = who(&s, "01-discuss/lead");
        assert_eq!((lead.place, lead.state), (Place::Front, PersonState::WaitsOnYou));
        assert_eq!((lead.note, lead.wait_text.as_deref()), (Some("Questions"), Some("Answer 3 questions")));
        assert_eq!(lead.open, Open::Stage(Discuss));
        assert_eq!(s.rooms[0].plate_note, None);
        assert_eq!(s.counts.waiting_stages, 1);
        assert!(s.people.iter().filter(|p| p.id != "01-discuss/lead").all(|p| p.note.is_none()));
    }

    // Rule 9
    #[test]
    fn the_lead_at_work_sends_the_label_to_the_name_plate() {
        for state in [Dot::Running, Dot::Waiting] {
            let input = waits(office(vec![run("r1", "lead", state, 1)]), WaitKind::Lock, "Lock Discuss");
            let s = scene(&input, CAP);
            let lead = who(&s, "01-discuss/lead");
            assert_ne!(lead.place, Place::Front, "{state:?}");
            assert_eq!((lead.note, lead.wait_text.as_deref()), (None, None));
            assert_eq!(s.rooms[0].plate_note, Some("Ready to lock"));
            assert_eq!(s.counts.waiting_stages, 1);
        }
    }

    // Rule 9
    #[test]
    fn a_room_with_no_agent_character_shows_the_label_on_its_name_plate() {
        let mut input = office(vec![]);
        input.rooms[0].status = StageStatus::NotStarted;
        let s = scene(&waits(input, WaitKind::Other, "Open the stage"), CAP);
        assert!(s.people.is_empty());
        assert_eq!(s.rooms[0].plate_note, Some("Needs you"));
        assert_eq!(s.counts.waiting_stages, 1);
    }

    // Rule 10
    #[test]
    fn dots_are_the_last_5_runs_and_no_run_shows_2_times() {
        let mut runs: Vec<OfficeRun> = (1..=6).map(|n| ended(&format!("e{n}"), "b", Dot::Done, n, n)).collect();
        runs[4].state = Dot::Failed;
        runs.push(run("own", "b", Dot::Running, 10));
        runs.push(run("solo", "b", Dot::Waiting, 11));
        let s = scene(&office(runs), CAP);
        assert_eq!(who(&s, "01-discuss/b").dots, [Dot::Done, Dot::Done, Dot::Failed, Dot::Done, Dot::Running]);
        assert_eq!(who(&s, "01-discuss/run/solo").dots, [Dot::Waiting]);
        assert!(who(&s, "01-discuss/lead").dots.is_empty());
    }

    // Rules 11 and 15
    #[test]
    fn live_and_last_carry_the_run_facts_and_a_live_run_has_no_duration() {
        let live = OfficeRun { cost_usd: Some(9.0), duration_ms: Some(9), ..run("r2", "b", Dot::Running, 30) };
        let runs = vec![ended("r0", "c", Dot::Done, 1, 5), ended("r1", "c", Dot::Failed, 2, 4), live];
        let s = scene(&office(runs), CAP);
        let b = who(&s, "01-discuss/b");
        let info = b.live.as_ref().unwrap();
        assert_eq!((info.run_id.as_str(), info.label.as_str(), info.started_at), ("r2", "Research: r2", 30));
        assert_eq!((info.level.as_deref(), info.model.as_deref()), (Some("balanced"), Some("sonnet")));
        assert_eq!((info.ended_at, info.duration_ms, info.cost_usd), (None, None, None));
        assert_eq!(b.last, None);
        // The newest ended run is the run that ended last: r0.
        let c = who(&s, "01-discuss/c");
        let last = c.last.as_ref().unwrap();
        assert_eq!((last.run_id.as_str(), last.state, last.ended_at), ("r0", Dot::Done, Some(5)));
        assert_eq!((last.duration_ms, last.cost_usd, last.model.as_deref()), (Some(4), Some(0.18), Some("sonnet")));
        assert_eq!((c.live.as_ref(), c.state), (None, PersonState::Idle));
    }

    // Rule 12
    #[test]
    fn a_person_with_a_live_run_opens_that_run_and_the_others_open_the_stage() {
        let chat = |id: &str, start| OfficeRun { chat: format!("c-{id}"), ..run(id, "b", Dot::Running, start) };
        let s = scene(&office(vec![chat("r1", 1), chat("r2", 2), ended("r0", "c", Dot::Done, 0, 1)]), CAP);
        let open = |id: &str| Open::Run { stage: Discuss, chat: format!("c-{id}"), run_id: id.to_string() };
        assert_eq!(who(&s, "01-discuss/b").open, open("r1"));
        assert_eq!(who(&s, "01-discuss/run/r2").open, open("r2"));
        assert_eq!(who(&s, "01-discuss/c").open, Open::Stage(Discuss));
        assert_eq!(who(&s, "01-discuss/lead").open, Open::Stage(Discuss));
    }

    // Rule 14
    #[test]
    fn people_are_in_the_order_of_stage_then_place() {
        let mut input = waits(
            office(vec![
                run("r1", "b", Dot::Running, 1),
                run("r2", "b", Dot::Running, 2),
                run("r3", "c", Dot::Waiting, 3),
                OfficeRun { stage: FeatureLock, ..run("r4", "x", Dot::Running, 4) },
            ]),
            WaitKind::Questions,
            "Answer 3 questions",
        );
        input.rooms.insert(0, room(FeatureLock, StageStatus::Active, &["x"]));
        let s = scene(&input, CAP);
        let order: Vec<(&str, Place)> = s.people.iter().map(|p| (p.id.as_str(), p.place)).collect();
        let want = [
            ("01-discuss/b", Place::Desk(1)),
            ("01-discuss/run/r2", Place::Desk(3)),
            ("01-discuss/c", Place::Queue(0)),
            ("01-discuss/lead", Place::Front),
            ("02-feature-lock/x", Place::Desk(0)),
        ];
        assert_eq!(order, want);
    }

    // Rule 14
    #[test]
    fn the_id_of_a_person_does_not_change_with_its_state_and_the_scene_is_stable() {
        let cases = [
            office(vec![]),
            office(vec![run("r1", "lead", Dot::Waiting, 1)]),
            office(vec![run("r1", "lead", Dot::Running, 1)]),
            office(vec![ended("r1", "lead", Dot::Failed, 1, 2)]),
            waits(office(vec![]), WaitKind::Rescore, "Score the plan again"),
        ];
        let mut states = Vec::new();
        for input in &cases {
            let s = scene(input, CAP);
            assert_eq!(ids(&s), ["01-discuss/b", "01-discuss/c", "01-discuss/lead"]);
            assert_eq!(s, scene(input, CAP));
            states.push(who(&s, "01-discuss/lead").state);
        }
        use PersonState::{Failed, Idle, Queued, WaitsOnYou, Working};
        assert_eq!(states, [Idle, Queued, Working, Failed, WaitsOnYou]);
    }
```

- [ ] **Step 2: Run** `CARGO_PROFILE_DEV_DEBUG=0 cargo test -p sdp-core office`. Expected: FAIL (the 8 new tests fail, the other 30 pass).
- [ ] **Step 3: Sort the people.** In the `use super::{…}` list add `RunInfo` after `RoomView`. In `scene`, add this line above the last line `out`:

```rust
    out.people.sort_by_key(|p| (p.stage, p.place));
```

- [ ] **Step 4: Fill the agent character.** In `room_scene`, add this above the `people.push` of the agent character:

```rust
        // The ended runs of the agent, then its own live run. A live run with a character of its own is not here.
        let dots: Vec<Dot> =
            theirs.iter().filter(|r| !is_live(r.state)).copied().chain(live).map(|r| r.state).collect();
```

Each `people.push` has these 4 lines:

```rust
            dots: Vec::new(),
            live: None,
            last: None,
            open: Open::Stage(stage),
```

In the agent character, replace them with:

```rust
            dots: dots[dots.len().saturating_sub(5)..].to_vec(),
            live: live.map(info),
            last: last.filter(|_| live.is_none()).map(info),
            open: live.map_or(Open::Stage(stage), open_run),
```

- [ ] **Step 5: Fill the run character.** In the run character, replace the same 4 lines with:

```rust
            dots: vec![run.state],
            live: Some(info(run)),
            last: None,
            open: open_run(run),
```

- [ ] **Step 6: Add the "waits on you" rule.** In `room_scene`, add this above the last line `view`:

```rust
    // The lead with no live run waits at the front. If not, the label is on the name plate.
    if let Some(wait) = room.and_then(|r| r.wait.as_ref()) {
        let lead = agents.first().map(|a| format!("{}/{}", stage.dir_name(), a.id));
        match people.iter_mut().find(|p| Some(&p.id) == lead.as_ref() && p.live.is_none()) {
            Some(p) => {
                p.place = Place::Front;
                p.state = PersonState::WaitsOnYou;
                p.note = Some(wait.kind.label());
                p.wait_text = Some(wait.text.clone());
            }
            None => view.plate_note = Some(wait.kind.label()),
        }
    }
```

- [ ] **Step 7: Add the 2 helpers** below `live_at`:

```rust
/// The facts of a run. A live run has no end, no duration and no cost: the scene has no clock.
fn info(run: &OfficeRun) -> RunInfo {
    let ended = !is_live(run.state);
    RunInfo {
        run_id: run.id.clone(),
        label: run.label.clone(),
        state: run.state,
        level: run.level.clone(),
        model: run.model.clone(),
        started_at: run.started_at,
        ended_at: run.ended_at.filter(|_| ended),
        duration_ms: run.duration_ms.filter(|_| ended),
        cost_usd: run.cost_usd.filter(|_| ended),
    }
}

fn open_run(run: &OfficeRun) -> Open {
    Open::Run { stage: run.stage, chat: run.chat.clone(), run_id: run.id.clone() }
}
```

- [ ] **Step 8: Run** the tests again. Expected: PASS (38 tests).
- [ ] **Step 9: Run the 3 checks of the phase end.** Expected: no diff, no warning, all tests pass.
- [ ] **Step 10: Commit** `feat: office scene: waits on you, dots, run facts and order`.

**Phase A done:** the rules, the floor plan and the paths are in `sdp-core`, with 38 tests. The app is as before.

---

## Phase B: map

Base: branch `office-view`, with phase A built. All new files are in `crates/sdp-app/src/views/office/`. The page shows the fixed demo input of `demo.rs`. The real data comes in phase E. Build in the `office-view` worktree: its `target/debug` folder has a debug build of `sdp-app` with `--features dev-seed`, so the next build is fast.

The pure files of phases B to D (`camera.rs`, `demo.rs`, `card.rs`, `motion.rs`, `list.rs`, `you.rs`) were compiled and tested outside the app. The GPUI code and the GPUI tests below were not compiled. When the compiler reports a small API difference, fix the call. Do not change what a test asserts.

### Task B1: Camera and hue values

**Files:**
- Create: `crates/sdp-app/src/views/office/mod.rs`, `camera.rs`, `hues.rs`
- Modify: `crates/sdp-app/src/views/mod.rs` (1 line, shared)

**Interfaces:**
- Consumes: `sdp_core::office::{Hue, map}`, `crate::theme::Tokens`.
- Produces: `camera::{TILE, ZOOM_MIN, ZOOM_MAX, Camera, center}` with `Camera::{to_view, to_map, tile_at, fit, zoom_at, pan, keep_visible, font_px, shows}`; `hues::hue_color(hue: Hue, dark: bool) -> Hsla`.

The camera uses plain `f32` pairs. A "map point" is in pixels at 100%. A "view point" counts from the top left corner of the map area. GPUI has no transform: the painter turns each map point into a view point with `to_view` and adds the origin of the map area.

- [ ] **Step 1: Add the module.** In `views/mod.rs` add `pub mod office;` between `pub mod new_project;` and `pub mod right_panel;`. Create `views/office/mod.rs`:

```rust
//! The office view: a map of the 6 stages with a character for each agent and each live run.

pub mod camera;
pub mod hues;
```

The compiler warns about items that are not used until Task B2. That is expected.

- [ ] **Step 2: Write the failing tests.** Create `office/camera.rs` with this test module:

```rust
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
```

Create `office/hues.rs` with this test module:

```rust
#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use gpui_kit::Rgba;

    use super::*;
    use crate::theme::Tokens;

    fn light_of(c: Hsla) -> f32 {
        let c = Rgba::from(c);
        let part = |v: f32| if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
        0.2126 * part(c.r) + 0.7152 * part(c.g) + 0.0722 * part(c.b)
    }

    /// The WCAG contrast of 2 colours.
    fn contrast(a: Hsla, b: Hsla) -> f32 {
        let (a, b) = (light_of(a), light_of(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// The distance of 2 colours, with each part from 0 to 255.
    fn distance(a: Hsla, b: Hsla) -> f32 {
        let (a, b) = (Rgba::from(a), Rgba::from(b));
        ((a.r - b.r).powi(2) + (a.g - b.g).powi(2) + (a.b - b.b).powi(2)).sqrt() * 255.0
    }

    #[test]
    fn every_hue_is_clear_on_each_floor_and_is_not_the_failure_red() {
        for (dark, t) in [(false, Tokens::light()), (true, Tokens::dark())] {
            for hue in Hue::ALL {
                let c = hue_color(hue, dark);
                for floor in [t.bg, t.soft, t.card] {
                    assert!(contrast(c, floor) >= 3.0, "{hue:?}, dark: {dark}");
                }
                assert!(distance(c, t.danger) >= 50.0, "{hue:?}, dark: {dark}");
            }
        }
    }

    #[test]
    fn the_10_hues_have_10_values() {
        for dark in [false, true] {
            let values: HashSet<String> =
                Hue::ALL.iter().map(|h| format!("{:?}", Rgba::from(hue_color(*h, dark)))).collect();
            assert_eq!(values.len(), 10);
        }
    }
}
```

- [ ] **Step 3: Run** `CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=3 cargo test -p sdp-app office`. Expected: FAIL (it does not compile: `Camera` and `hue_color` are not found).
- [ ] **Step 4: Write the camera.** Put this above the tests in `office/camera.rs`:

```rust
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
    pub fn to_view(&self, (mx, my): (f32, f32)) -> (f32, f32) {
        ((mx - self.x) * self.zoom, (my - self.y) * self.zoom)
    }

    pub fn to_map(&self, (vx, vy): (f32, f32)) -> (f32, f32) {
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
```

- [ ] **Step 5: Write the hue values.** Put this above the tests in `office/hues.rs`. The lowest contrast of these values is 3.4 on the light floors and 6.1 on the dark floors.

```rust
//! The only colour values of the office view. Every other colour is a field of `Tokens`.

use gpui_kit::{Hsla, rgb};
use sdp_core::office::Hue;

/// The body colour of a character: calm, clear on each floor colour, and not the failure red.
pub fn hue_color(hue: Hue, dark: bool) -> Hsla {
    let (light, night) = match hue {
        Hue::Blue => (0x4A72B8, 0x86A8E0),
        Hue::Green => (0x4F8A5B, 0x86C294),
        Hue::Purple => (0x8364B8, 0xB39AE0),
        Hue::Orange => (0xB9703A, 0xE0A070),
        Hue::Teal => (0x3E8A87, 0x74C2BE),
        Hue::Indigo => (0x5B63B5, 0x969DE6),
        Hue::Amber => (0x9A7A2E, 0xD4B463),
        Hue::Rose => (0xB8627F, 0xE094AD),
        Hue::Cyan => (0x3B85A8, 0x74B9DB),
        Hue::Slate => (0x6B7480, 0xA3ACB8),
    };
    rgb(if dark { night } else { light }).into()
}
```

- [ ] **Step 6: Run** the tests again. Expected: PASS (7 camera tests, 2 hue tests).
- [ ] **Step 7: Commit** `feat: office camera and hue values`.

### Task B2: Page, painting and the demo screen

**Files:**
- Create: `crates/sdp-app/src/views/office/demo.rs`, `paint.rs`
- Modify: `crates/sdp-app/src/views/office/mod.rs`, `crates/sdp-app/src/main.rs` (the demo screen behind `dev-seed`, shared)

**Interfaces:**
- Consumes: `scene`, `map`, the scene types (phase A); `Camera`, `center`, `hue_color` (Task B1); `Tokens`, `MONO`; `parts::{DotState, dot_style, paint_arc}`.
- Produces: `demo::{T0, input() -> OfficeInput, small(waits: bool, runs: &[(&str, Dot)]) -> OfficeInput}`; `paint::Frame`, `paint::paint(frame: &Frame, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) -> usize`; `office::CONTEXT`, `OfficeEvent`, `OfficePage` with `new`, `set_input`, `scene`, `camera`, `person_point`, `window_point`.

- [ ] **Step 1: Write the demo input.** Create `office/demo.rs`. Tests and the demo screen use it, so `mod.rs` declares it with `#[cfg(any(test, feature = "dev-seed"))]`.

```rust
//! A fixed input for the look check and for the page tests. It shows each state 1 time or more.
//! Phases B to D show it. Phase E shows the real data.

use sdp_core::office::{AgentFace, Dot, OfficeInput, OfficeRun, RoomInput, WaitKind, WaitNote};
use sdp_core::{StageKind, StageStatus};

/// 24 December 2026, 10:41 UTC, in milliseconds.
pub const T0: i64 = 1_798_108_860_000;
const MINUTE: i64 = 60_000;

fn face(id: &str, name: &str, emoji: &str, color: &str, role: &str) -> AgentFace {
    AgentFace { id: id.into(), name: name.into(), emoji: emoji.into(), color: color.into(), role: role.into() }
}

fn room(stage: StageKind, status: StageStatus, score: Option<u32>, needs: &str, agents: Vec<AgentFace>) -> RoomInput {
    RoomInput { stage, status, score, needs: needs.into(), agents, wait: None }
}

/// A run that started `minute` minutes after `T0`. A negative number is before `T0`.
fn run(id: &str, stage: StageKind, agent: &str, label: &str, state: Dot, minute: i64) -> OfficeRun {
    OfficeRun {
        id: id.into(),
        stage,
        agent: Some(agent.into()),
        chat: "main".into(),
        label: label.into(),
        state,
        started_at: T0 + minute * MINUTE,
        ended_at: None,
        level: Some("balanced".into()),
        model: Some("sonnet".into()),
        cost_usd: None,
        duration_ms: None,
    }
}

fn ended(mut run: OfficeRun, duration_ms: u64, cost_usd: f64) -> OfficeRun {
    run.ended_at = Some(run.started_at + duration_ms as i64);
    run.duration_ms = Some(duration_ms);
    run.cost_usd = Some(cost_usd);
    run
}

pub fn input() -> OfficeInput {
    use StageKind::{Build, Discuss, FeatureLock, Prototype, PrototypeLock, Ship};
    let pm = || face("product-manager", "Product Manager", "🧭", "blue", "Owns the feature list.");
    let mut rooms = vec![
        room(
            Discuss,
            StageStatus::GatePassed,
            Some(86),
            "",
            vec![
                face("plan-architect", "Master Plan Architect", "🏛️", "purple", "Writes the plan."),
                face("plan-critic", "Plan Critic", "🔍", "#dc2626", "Scores the plan."),
                pm(),
            ],
        ),
        room(
            FeatureLock,
            StageStatus::Active,
            None,
            "answers to 3 questions",
            vec![pm(), face("business-analyst", "Business Analyst", "📊", "teal", "Checks the numbers.")],
        ),
        room(
            Prototype,
            StageStatus::Active,
            None,
            "a prototype",
            vec![
                face("ux-architect", "UX Architect", "📐", "indigo", "Plans the screens."),
                face("ui-designer", "UI Designer", "🎨", "orange", "Designs the screens."),
                face("frontend-developer", "Frontend Developer", "💻", "cyan", "Builds the prototype."),
            ],
        ),
        room(PrototypeLock, StageStatus::NotStarted, None, "", vec![pm()]),
        room(
            Build,
            StageStatus::NotStarted,
            None,
            "",
            vec![face("backend-architect", "Backend Architect", "🧱", "#059669", "Plans the server side.")],
        ),
        room(Ship, StageStatus::NotStarted, None, "", vec![]),
    ];
    // The lead of Discuss is at work, so the label goes to the name plate.
    rooms[0].wait = Some(WaitNote { kind: WaitKind::Lock, text: "Lock Discuss".into() });
    // The lead of Feature Lock has no live run, so it waits at the front.
    rooms[1].wait = Some(WaitNote { kind: WaitKind::Questions, text: "Answer 3 questions".into() });

    let mut runs = vec![
        ended(run("r1", Discuss, "plan-critic", "Plan review", Dot::Failed, -9), 12_000, 0.0),
        ended(run("r2", Discuss, "plan-critic", "Plan review", Dot::Done, -4), 41_000, 0.18),
        run("r3", Discuss, "plan-architect", "Chat", Dot::Running, 1),
        ended(run("r4", FeatureLock, "product-manager", "Feature list", Dot::Done, -2), 65_000, 0.42),
        ended(run("r5", Prototype, "ux-architect", "Research: Login", Dot::Failed, -3), 9_000, 0.0),
        run("r10", Prototype, "ui-designer", "Research: Login", Dot::Running, 2),
        run("r11", Prototype, "ui-designer", "Research: Search", Dot::Running, 2),
        run("r12", Prototype, "ui-designer", "Research: Billing", Dot::Running, 2),
        // A run in a stage that has not started.
        run("r20", Build, "backend-architect", "Research: Billing", Dot::Running, 3),
    ];
    // 6 runs wait for the same agent. The queue has 4 spots, so the door shows "+2".
    // A run that waits has no level and no model yet.
    runs.extend((13..19).map(|n| OfficeRun {
        level: None,
        model: None,
        ..run(&format!("r{n}"), Prototype, "frontend-developer", "Chat", Dot::Waiting, 3)
    }));
    OfficeInput { rooms, runs, open_stage: FeatureLock }
}

/// A small input for the motion tests: Discuss with the agents lead and b. `waits` puts the lead at the front.
/// Each run is a run of b.
pub fn small(waits: bool, runs: &[(&str, Dot)]) -> OfficeInput {
    let agents = vec![face("lead", "Lead", "", "blue", ""), face("b", "B", "", "green", "")];
    let mut discuss = room(StageKind::Discuss, StageStatus::Active, None, "", agents);
    discuss.wait = waits.then(|| WaitNote { kind: WaitKind::Questions, text: "Answer 3 questions".into() });
    let run = |(id, state): &(&str, Dot)| {
        let run = run(id, StageKind::Discuss, "b", "Research", *state, 0);
        if matches!(state, Dot::Waiting | Dot::Running) { run } else { ended(run, 1000, 0.0) }
    };
    OfficeInput { rooms: vec![discuss], runs: runs.iter().map(run).collect(), open_stage: StageKind::Discuss }
}
```

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use sdp_core::office::{Counts, PersonState, Place, map, scene};

    #[test]
    fn the_demo_input_shows_each_state() {
        let s = scene(&input(), map::CAPACITY);
        assert_eq!(s.counts, Counts { working: 5, queued: 6, waiting_stages: 2 });
        for state in
            [PersonState::Idle, PersonState::Queued, PersonState::Working, PersonState::WaitsOnYou, PersonState::Failed]
        {
            assert!(s.people.iter().any(|p| p.state == state), "{state:?}");
        }
        let at = |id: &str| s.people.iter().find(|p| p.id == id).map(|p| p.place);
        assert_eq!(at("01-discuss/plan-architect"), Some(Place::Desk(0)));
        assert_eq!(at("02-feature-lock/product-manager"), Some(Place::Front));
        assert_eq!(at("03-prototype/ui-designer"), Some(Place::Desk(1)));
        assert_eq!(at("03-prototype/run/r12"), Some(Place::Desk(4)));
        assert_eq!(at("03-prototype/frontend-developer"), Some(Place::Queue(0)));
        assert_eq!(at("03-prototype/run/r16"), Some(Place::Queue(3)));
        assert_eq!(at("05-build/run/r20"), Some(Place::Desk(1)));
        assert_eq!(s.rooms[0].plate_note, Some("Ready to lock"));
        assert_eq!(s.rooms[2].more_queued, 2);
        assert_eq!(s.people.len(), 14);
    }
}
```

- [ ] **Step 2: Write the failing page tests.** Put this test module at the end of `office/mod.rs`. Later tasks add tests to it and use `open`.

```rust
#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use gpui_kit::*;
    use sdp_core::office::{OfficeInput, PersonState};

    use super::*;

    type Events = Rc<RefCell<Vec<OfficeEvent>>>;

    /// Opens the page in a test window. The second value collects the events of the page.
    fn open(cx: &mut TestAppContext, input: OfficeInput) -> (Entity<OfficePage>, Events, &mut VisualTestContext) {
        cx.update(gpui_kit::init);
        let (page, cx) = cx.add_window_view(|window, cx| {
            let mut page = OfficePage::new(cx);
            page.set_input(input, cx);
            window.focus(&page.focus, cx);
            page
        });
        let events = Events::default();
        let sink = events.clone();
        cx.update(|_, cx| {
            cx.subscribe(&page, move |_, event: &OfficeEvent, _| sink.borrow_mut().push(event.clone())).detach()
        });
        cx.run_until_parked();
        (page, events, cx)
    }

    #[gpui_kit::test]
    fn the_page_opens_and_shows_a_person_for_a_running_run(cx: &mut TestAppContext) {
        let (page, _events, cx) = open(cx, demo::input());
        page.read_with(cx, |p, cx| {
            let person = p.scene().people.iter().find(|x| x.id == "03-prototype/run/r12").unwrap();
            assert_eq!(person.state, PersonState::Working);
            // The camera fits the map at the first layout, so the person is in the map area.
            let at = p.person_point("03-prototype/run/r12", cx).unwrap();
            assert!(p.view.contains(&at));
            assert!(p.shapes > 100 && p.shapes < 1000, "{} shapes", p.shapes);
        });
    }

    #[gpui_kit::test]
    fn the_scene_is_built_again_only_when_the_input_changed(cx: &mut TestAppContext) {
        let (page, _events, cx) = open(cx, demo::input());
        page.update(cx, |p, cx| p.set_input(demo::input(), cx));
        page.read_with(cx, |p, _| assert_eq!(p.builds, 1));
        page.update(cx, |p, cx| p.set_input(demo::small(false, &[]), cx));
        page.read_with(cx, |p, _| assert_eq!((p.builds, p.scene().people.len()), (2, 2)));
    }
}
```

- [ ] **Step 3: Run** `CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=3 cargo test -p sdp-app office`. Expected: FAIL (it does not compile: `OfficePage` is not found).
- [ ] **Step 4: Write the page.** Put this in `office/mod.rs` above the tests, after the module lines:

```rust
pub mod camera;
#[cfg(any(test, feature = "dev-seed"))]
pub mod demo;
pub mod hues;
mod paint;

use gpui_kit::*;
use sdp_core::StageKind;
use sdp_core::office::{OfficeInput, Open, Scene, map, scene};

use crate::theme::Tokens;
use camera::Camera;

/// The key context of the page. Every office key is bound in this context only.
pub const CONTEXT: &str = "Office";

/// What the page asks the app to do. The page opens nothing itself.
#[derive(Debug, Clone, PartialEq)]
pub enum OfficeEvent {
    Open(Open),
    SelectProject(String),
}

pub struct OfficePage {
    input: Option<OfficeInput>,
    scene: Scene,
    camera: Camera,
    /// The bounds of the map area in the window. Prepaint sets it.
    view: Bounds<Pixels>,
    /// True until the first layout. Then the camera fits the map.
    fit_pending: bool,
    /// How many times the scene was built.
    builds: usize,
    /// The number of shapes of the last paint.
    shapes: usize,
    pub(crate) focus: FocusHandle,
}

impl EventEmitter<OfficeEvent> for OfficePage {}

impl OfficePage {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let empty = OfficeInput { rooms: vec![], runs: vec![], open_stage: StageKind::Discuss };
        OfficePage {
            input: None,
            scene: scene(&empty, map::CAPACITY),
            camera: Camera { zoom: 1.0, x: 0.0, y: 0.0 },
            view: Bounds::default(),
            fit_pending: true,
            builds: 0,
            shapes: 0,
            focus: cx.focus_handle(),
        }
    }

    /// Takes the data of the project. The scene is built again only when the input changed.
    pub fn set_input(&mut self, input: OfficeInput, cx: &mut Context<Self>) {
        if self.input.as_ref() == Some(&input) {
            return;
        }
        self.scene = scene(&input, map::CAPACITY);
        self.builds += 1;
        self.input = Some(input);
        cx.notify();
    }

    pub fn scene(&self) -> &Scene {
        &self.scene
    }

    pub fn camera(&self) -> Camera {
        self.camera
    }

    /// The window point of a map point.
    pub(crate) fn window_point(&self, map_point: (f32, f32)) -> Point<Pixels> {
        let (x, y) = self.camera.to_view(map_point);
        self.view.origin + point(px(x), px(y))
    }

    /// The window point of the middle of a person. Task B5 reads the place from the walks.
    pub(crate) fn person_point(&self, id: &str, _cx: &App) -> Option<Point<Pixels>> {
        let p = self.scene.people.iter().find(|p| p.id == id)?;
        Some(self.window_point(camera::center(map::spot(p.stage, p.place)?)))
    }

    /// Runs in prepaint: keeps the bounds, fits the camera at the first layout, and gives the data to paint.
    fn frame(&mut self, bounds: Bounds<Pixels>, cx: &mut Context<Self>) -> paint::Frame {
        self.view = bounds;
        let size = (f32::from(bounds.size.width), f32::from(bounds.size.height));
        if self.fit_pending && size.0 > 0.0 {
            self.camera = Camera::fit(size);
            self.fit_pending = false;
        }
        let people = self.scene.people.iter().filter_map(|p| {
            let t = map::spot(p.stage, p.place)?;
            Some((p.clone(), (t.x as f32, t.y as f32)))
        });
        paint::Frame {
            camera: self.camera,
            tokens: Tokens::get(cx),
            dark: gpui_kit::component::Theme::global(cx).is_dark(),
            rooms: self.scene.rooms.clone(),
            people: people.collect(),
        }
    }
}

impl Render for OfficePage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Tokens::get(cx);
        let (page, painted) = (cx.entity(), cx.entity());
        // The page draws the map in 1 canvas. `canvas` has no clip and no cache of its own.
        let map_area = canvas(
            move |bounds, _, cx| page.update(cx, |p, cx| p.frame(bounds, cx)),
            move |bounds, frame, window, cx| {
                let shapes = paint::paint(&frame, bounds, window, cx);
                painted.update(cx, |p, _| p.shapes = shapes);
            },
        );
        div().id("office").size_full().bg(t.bg).track_focus(&self.focus).key_context(CONTEXT).child(map_area.size_full())
    }
}
```

- [ ] **Step 5: Write the painter.** Create `office/paint.rs` with `Frame` and `paint`. `paint` returns the number of shapes that it drew (quads, paths and text lines).

```rust
pub struct Frame {
    pub camera: Camera,
    pub tokens: Tokens,
    pub dark: bool,
    pub rooms: Vec<RoomView>,
    /// Each person with its place in tiles.
    pub people: Vec<(Person, (f32, f32))>,
}

pub fn paint(frame: &Frame, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) -> usize
```

  Rules for the painter:
  - Clip all shapes to the map area: `window.with_content_mask(Some(ContentMask { bounds }), |window| …)`.
  - A block of tiles `r` is at `bounds.origin + camera.to_view((r.x as f32 * TILE, r.y as f32 * TILE))` with the size `r.w as f32 * TILE * camera.zoom`. Skip a block when `camera.shows(r, size)` is false.
  - Shapes: `window.paint_quad(fill(b, colour))` and `window.paint_quad(quad(b, radius, fill, border_width, border_colour, BorderStyle::Solid))`. A circle is a quad whose radius is half of its side. Do not use `paint_layer`.
  - Text: `let mut run = window.text_style().to_run(text.len()); run.color = colour;` then `window.text_system().shape_line(text.into(), px(camera.font_px(11.0)), &[run], None)` and `line.paint(origin, line_height, TextAlign::Left, None, window, cx)`. Use `line.width()` to put a text in the middle. Never use a font size that is not from `font_px`.
  - Order: corridor (`t.side`); rooms from `map::room` (floor `t.card`, or `t.soft` for `StageStatus::NotStarted`; wall 2 px `t.line`; the 2 door tiles in the floor colour); `map::things()` (rug `t.wash`, board `t.line`, plant `t.accent`); desks from `map::desk` (`t.soft` with a `t.line` border); the name plate in `map::plate` (`stage.label()`, the score in `MONO`, and `plate_note` in `t.warn` on `t.warn_bg`); the people, sorted by their row; the "+N" marks at `map::more_spot` in `MONO` and `t.mute`.
  - A person (spec §9.1): a round head and a rounded body in `hue_color(p.hue, frame.dark)`; the emoji on the body, or the first 2 letters of the name when the emoji is empty; the name below, cut to 16 characters, only when `camera.zoom >= 1.0`; the run dots in the order of `p.dots`, from left to right, with `dot_style` (map `Dot` to `DotState` value for value). The scene gives 5 dots at most, and the live run is the last dot. `Queued`: the body at 60% opacity. `Failed`: a small `t.danger` dot at the head. `WaitsOnYou`: `p.note` in `t.warn` on `t.warn_bg` above the head. `Working`: a still `t.accent` dot at the head (Task B5 makes it a ring).
  - The map draws `p.note` and `plate_note` only. It never draws `p.wait_text`.

- [ ] **Step 6: Add the demo screen.** In `main.rs`, all behind `#[cfg(feature = "dev-seed")]`: add the variant `Office(Entity<views::office::OfficePage>)` to `Screen`. At the start of `AppRoot::new`, when `std::env::var("SDP_OFFICE").is_ok_and(|v| v == "1")`, return an `AppRoot` whose screen is `Screen::Office` with a page that got `views::office::demo::input()`. In `render`, add the arm `Screen::Office(v) => (Some("Office · demo data".to_string()), v.clone().into_any_element())`.
- [ ] **Step 7: Run** the tests again. Expected: PASS.
- [ ] **Step 8: Check the look.** Run `SDP_OFFICE=1 CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=3 cargo run -p sdp-app --features dev-seed`. Make a window capture in the light look and with `SDP_THEME=dark`. The map shows 6 rooms, 14 people, the label "Ready to lock" on the name plate of Discuss, the note "Questions" in Feature Lock and "+2" at the door of Prototype.
- [ ] **Step 9: Commit** `feat: office page with a painted map and a demo screen`.

### Task B3: Pointer: hover card, click to open, pan and zoom

**Files:**
- Create: `crates/sdp-app/src/views/office/card.rs`
- Modify: `crates/sdp-app/src/views/office/mod.rs`, `crates/sdp-app/src/main.rs` (1 line, shared)

**Interfaces:**
- Consumes: the page (Task B2), `Camera::{zoom_at, pan, fit, tile_at}`.
- Produces: `card::{CardText, card_text(p: &Person, clock: fn(i64) -> String) -> CardText, utc_clock}`; actions `ZoomIn`, `ZoomOut`, `Fit`; `office::bind_keys(cx: &mut App)`; page fields `hover: Option<String>`, `drag`, `clock: fn(i64) -> String` (starts as `card::utc_clock`).

- [ ] **Step 1: Write the card text.** Create `office/card.rs` and add `mod card;` to `mod.rs`:

```rust
//! The text of the hover card. Pure. It holds fixed words, run facts and the text of a next step.
//! It never holds plan text or answer text.

use sdp_core::office::{Dot, Person, RunInfo};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardText {
    /// The emoji and the name.
    pub title: String,
    pub role: String,
    pub lines: Vec<String>,
    /// The last line. A click on the person does the same.
    pub action: &'static str,
}

/// "10:41" in UTC.
/// shortcut: no local time zone, the adapter gives the local clock in Task E2.
pub fn utc_clock(ms: i64) -> String {
    let minutes = ms.div_euclid(60_000).rem_euclid(24 * 60);
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

pub fn card_text(p: &Person, clock: fn(i64) -> String) -> CardText {
    let mut lines = Vec::new();
    if let Some(run) = &p.live {
        // A live run shows no cost and no running time: the card has no clock that ticks.
        lines.push(if run.state == Dot::Running { "Working" } else { "In the queue" }.to_string());
        lines.push(run.label.clone());
        let how: Vec<&str> = [run.level.as_deref(), run.model.as_deref()].into_iter().flatten().collect();
        if !how.is_empty() {
            lines.push(how.join(" · "));
        }
        lines.push(format!("started {}", clock(run.started_at)));
    } else {
        match &p.wait_text {
            Some(step) => lines.extend(["Waits on you".to_string(), step.clone()]),
            None => lines.push("Idle".to_string()),
        }
        lines.extend(p.last.as_ref().map(|run| last_line(run, clock)));
    }
    let title = format!("{} {}", p.emoji, p.name).trim().to_string();
    CardText { title, role: p.role.clone(), lines, action: "Open" }
}

/// "Plan review · done at 10:42 · 41 s · $0.18": the label and the numbers of the run card.
fn last_line(run: &RunInfo, clock: fn(i64) -> String) -> String {
    let result = match run.state {
        Dot::Done => "done",
        Dot::Failed => "failed",
        Dot::Cancelled => "cancelled",
        Dot::Interrupted => "interrupted",
        Dot::Waiting | Dot::Running => "started",
    };
    let mut parts = vec![run.label.clone(), format!("{result} at {}", clock(run.ended_at.unwrap_or(run.started_at)))];
    if let Some(ms) = run.duration_ms {
        let secs = ms / 1000;
        parts.push(if secs < 60 { format!("{secs} s") } else { format!("{} min {} s", secs / 60, secs % 60) });
    }
    parts.extend(run.cost_usd.filter(|c| *c > 0.0).map(|c| format!("${c:.2}")));
    parts.join(" · ")
}
```

```rust
#[cfg(test)]
mod tests {
    use super::super::demo;
    use super::*;
    use sdp_core::office::{Scene, map, scene};

    fn card(s: &Scene, id: &str) -> CardText {
        card_text(s.people.iter().find(|p| p.id == id).unwrap(), utc_clock)
    }

    #[test]
    fn the_clock_gives_hours_and_minutes() {
        assert_eq!(utc_clock(demo::T0), "10:41");
        assert_eq!(utc_clock(0), "00:00");
        assert_eq!(utc_clock(-60_000), "23:59");
    }

    #[test]
    fn the_card_shows_only_fixed_lines_and_run_facts() {
        let s = scene(&demo::input(), map::CAPACITY);
        let working = card(&s, "03-prototype/run/r12");
        assert_eq!(working.title, "🎨 UI Designer");
        assert_eq!(working.role, "Designs the screens.");
        assert_eq!(working.lines, ["Working", "Research: Billing", "balanced · sonnet", "started 10:43"]);
        assert_eq!(working.action, "Open");

        assert_eq!(card(&s, "03-prototype/frontend-developer").lines, ["In the queue", "Chat", "started 10:44"]);
        assert_eq!(
            card(&s, "02-feature-lock/product-manager").lines,
            ["Waits on you", "Answer 3 questions", "Feature list · done at 10:40 · 1 min 5 s · $0.42"]
        );
        assert_eq!(card(&s, "03-prototype/ux-architect").lines, ["Idle", "Research: Login · failed at 10:38 · 9 s"]);
        assert_eq!(card(&s, "01-discuss/plan-critic").lines, ["Idle", "Plan review · done at 10:37 · 41 s · $0.18"]);
        assert_eq!(card(&s, "01-discuss/product-manager").lines, ["Idle"]);
    }

    #[test]
    fn a_live_run_shows_no_cost_and_no_running_time() {
        let mut input = demo::input();
        for run in &mut input.runs {
            run.cost_usd = Some(9.99);
            run.duration_ms = Some(125_000);
        }
        let s = scene(&input, map::CAPACITY);
        let live: Vec<_> = s.people.iter().filter(|p| p.live.is_some()).collect();
        assert_eq!(live.len(), 9);
        for p in live {
            let lines = card_text(p, utc_clock).lines;
            assert!(lines[lines.len() - 1].starts_with("started "), "{lines:?}");
            assert!(lines.iter().all(|l| !l.contains('$') && !l.contains("min") && !l.ends_with(" s")), "{lines:?}");
        }
    }
}
```

- [ ] **Step 2: Write the failing page tests.** In `open`, replace `cx.update(gpui_kit::init);` with `cx.update(|cx| { gpui_kit::init(cx); bind_keys(cx); });`. Add these tests to the test module of `mod.rs` (and `use sdp_core::office::map::{self, Tile};`, `use sdp_core::office::Open;`, `use sdp_core::StageKind;`):

```rust
    #[gpui_kit::test]
    fn a_click_on_a_person_sends_the_open_event_with_its_stage_and_run(cx: &mut TestAppContext) {
        let (page, events, cx) = open(cx, demo::input());
        let at = page.read_with(cx, |p, cx| p.person_point("03-prototype/run/r12", cx).unwrap());
        cx.simulate_click(at, Modifiers::none());
        let run = Open::Run { stage: StageKind::Prototype, chat: "main".into(), run_id: "r12".into() };
        assert_eq!(*events.borrow(), [OfficeEvent::Open(run)]);
        // A person with no live run opens its stage.
        let at = page.read_with(cx, |p, cx| p.person_point("01-discuss/plan-critic", cx).unwrap());
        cx.simulate_click(at, Modifiers::none());
        assert_eq!(events.borrow()[1], OfficeEvent::Open(Open::Stage(StageKind::Discuss)));
    }

    #[gpui_kit::test]
    fn a_click_on_a_name_plate_opens_the_stage(cx: &mut TestAppContext) {
        let (page, events, cx) = open(cx, demo::input());
        let plate = map::plate(StageKind::Build);
        let tile = Tile { x: plate.x + 2, y: plate.y };
        let at = page.read_with(cx, |p, _| p.window_point(camera::center(tile)));
        cx.simulate_click(at, Modifiers::none());
        assert_eq!(*events.borrow(), [OfficeEvent::Open(Open::Stage(StageKind::Build))]);
    }

    #[gpui_kit::test]
    fn hover_shows_the_card_of_the_person_under_the_pointer(cx: &mut TestAppContext) {
        let (page, _events, cx) = open(cx, demo::input());
        let id = "02-feature-lock/product-manager";
        let at = page.read_with(cx, |p, cx| p.person_point(id, cx).unwrap());
        cx.simulate_mouse_move(at, None, Modifiers::none());
        page.read_with(cx, |p, _| assert_eq!(p.hover.as_deref(), Some(id)));
        // A corridor tile with nobody on it.
        let floor = page.read_with(cx, |p, _| p.window_point(camera::center(Tile { x: 40, y: 17 })));
        cx.simulate_mouse_move(floor, None, Modifiers::none());
        page.read_with(cx, |p, _| assert_eq!(p.hover, None));
    }

    #[gpui_kit::test]
    fn a_drag_pans_the_map_and_sends_no_open_event(cx: &mut TestAppContext) {
        let (page, events, cx) = open(cx, demo::input());
        let (at, before) =
            page.read_with(cx, |p, cx| (p.person_point("01-discuss/plan-critic", cx).unwrap(), p.camera()));
        let to = at + point(px(40.), px(10.));
        cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
        assert!(events.borrow().is_empty());
        page.read_with(cx, |p, _| {
            let after = p.camera();
            assert!((after.x - (before.x - 40.0 / before.zoom)).abs() < 0.01);
            assert!((after.y - (before.y - 10.0 / before.zoom)).abs() < 0.01);
        });
    }

    #[gpui_kit::test]
    fn pinch_and_keys_zoom_and_0_fits(cx: &mut TestAppContext) {
        let (page, _events, cx) = open(cx, demo::input());
        let id = "03-prototype/run/r12";
        let (at, fit) = page.read_with(cx, |p, cx| (p.person_point(id, cx).unwrap(), p.camera()));
        cx.simulate_event(PinchEvent { position: at, delta: 0.5, ..Default::default() });
        page.read_with(cx, |p, cx| {
            assert!((p.camera().zoom - (fit.zoom * 1.5).min(camera::ZOOM_MAX)).abs() < 0.001);
            // The person stays under the pointer.
            let now = p.person_point(id, cx).unwrap();
            assert!(f32::from(now.x - at.x).abs() < 0.5 && f32::from(now.y - at.y).abs() < 0.5);
        });
        cx.simulate_keystrokes("0");
        page.read_with(cx, |p, _| assert_eq!(p.camera(), fit));
        cx.simulate_keystrokes("-");
        let small = page.read_with(cx, |p, _| p.camera().zoom);
        assert!(small < fit.zoom);
        cx.simulate_keystrokes("= =");
        page.read_with(cx, |p, _| assert!(p.camera().zoom > fit.zoom));
    }
```

- [ ] **Step 3: Run** `CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=3 cargo test -p sdp-app office`. Expected: FAIL (it does not compile: `bind_keys` and `hover` are not found).
- [ ] **Step 4: Add the keys.** In `mod.rs`:

```rust
actions!(office, [ZoomIn, ZoomOut, Fit]);

/// Each office key is bound in the "Office" context only, so a text input keeps its keys.
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("=", ZoomIn, Some(CONTEXT)),
        KeyBinding::new("-", ZoomOut, Some(CONTEXT)),
        KeyBinding::new("0", Fit, Some(CONTEXT)),
    ]);
}
```

In `main.rs` add `views::office::bind_keys(cx);` after `views::workspace::bind_keys(cx);`.

- [ ] **Step 5: Add the pointer code** to `OfficePage`. Signatures and rules:

```rust
/// One step of a zoom key or a zoom button.
const ZOOM_STEP: f32 = 1.25;
/// The pointer moved more than this distance between down and up: a drag, not a click.
const DRAG_START: f32 = 4.0;

struct Drag {
    from: Point<Pixels>,
    last: Point<Pixels>,
    moved: bool,
}

fn view_point(&self, at: Point<Pixels>) -> (f32, f32)          // `at - self.view.origin` as 2 numbers
fn person_at(&self, at: Point<Pixels>, cx: &App) -> Option<String>
fn plate_at(&self, at: Point<Pixels>) -> Option<StageKind>
fn open_at(&self, at: Point<Pixels>, cx: &App) -> Option<Open>
fn mouse_down(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>)
fn mouse_move(&mut self, e: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>)
fn mouse_up(&mut self, e: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>)
fn scrolled(&mut self, e: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>)
fn pinched(&mut self, e: &PinchEvent, window: &mut Window, cx: &mut Context<Self>)
fn zoom_key(&mut self, factor: f32, window: &mut Window, cx: &mut Context<Self>)
fn fit(&mut self, cx: &mut Context<Self>)
fn card(&self, t: Tokens, cx: &App) -> Option<AnyElement>
```

  - The page does its own hit test. `person_at` gives the person whose middle (`person_point`) is nearest to the pointer and less than `0.6 * TILE * zoom` away. `plate_at` gives the stage whose `map::plate` holds `camera.tile_at(view_point(at))`. `open_at` gives `person.open`, or `Open::Stage` for a name plate.
  - `mouse_down`: `window.focus(&self.focus, cx)` and start a `Drag`. `mouse_move`: when a drag is live and `e.dragging()`, call `camera.pan` with the distance from `drag.last`, and set `moved` when the distance from `drag.from` is more than `DRAG_START`. When no drag is live, set `hover` from `person_at`, and call `cx.notify()` only when it changed. `mouse_up`: when the drag did not move and `open_at` gives a value, `cx.emit(OfficeEvent::Open(open))`.
  - `scrolled`: `let d = e.delta.pixel_delta(window.line_height());`. With `e.modifiers.platform` (Cmd), `camera.zoom_at(1.0 + f32::from(d.y) * 0.01, view_point(e.position))`. If not, `camera.pan((f32::from(d.x), f32::from(d.y)))`.
  - `pinched`: `camera.zoom_at(1.0 + e.delta, view_point(e.position))`.
  - `zoom_key`: zoom around `window.mouse_position()` when it is in `self.view`, and around the middle of the view when it is not. `fit`: `Camera::fit` with the view size.
  - `card`: for the `hover` person, `card::card_text(person, self.clock)` in a floating element: `deferred(anchored().position(person_point + point(px(12.), px(12.))).snap_to_window_with_margin(px(8.)).child(…)).with_priority(1)`. The card is a `v_flex` on `t.card` with a `t.line` border and `t.radius_card`: the title (semibold), the role (`t.mute`), each line, and the action line (`t.accent`). `Popover` and `HoverCard` of gpui-component need a trigger element, so they do not fit a painted person.
  - In `render`, add to the root `div`: `.on_action(cx.listener(|this, _: &ZoomIn, window, cx| this.zoom_key(ZOOM_STEP, window, cx)))`, the same for `ZoomOut` (`1.0 / ZOOM_STEP`) and `Fit`; `.on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))`, `.on_mouse_move(cx.listener(Self::mouse_move))`, `.on_mouse_up(MouseButton::Left, cx.listener(Self::mouse_up))`, `.on_scroll(cx.listener(Self::scrolled))`, `.on_pinch(cx.listener(Self::pinched))`, and `.children(self.card(t, cx))`.
  - `div.on_mouse_move` fires only while the pointer is over the element. That is enough here: a drag that leaves the map area stops.

- [ ] **Step 6: Run** the tests again. Expected: PASS.
- [ ] **Step 7: Commit** `feat: office hover card, click to open, pan and zoom`.

### Task B4: Motion rules

**Files:**
- Create: `crates/sdp-app/src/views/office/motion.rs`
- Modify: `crates/sdp-app/src/views/office/mod.rs` (add `mod motion;`)

**Interfaces:**
- Consumes: `Scene`, `Person`, `map::{spot, door, path, walkable}` (phase A), `demo::small` (Task B2, tests only).
- Produces: `motion::{SPEED, HOLD, along(tiles: &[Tile], time: Duration) -> ((f32, f32), bool), Walkers}` with `Walkers::{default, set_scene(&mut self, scene: &Scene, now: Instant, walk: bool), tick(&mut self, now: Instant), position(&self, id: &str, now: Instant) -> Option<(f32, f32)>, people(&self) -> impl Iterator<Item = &Person>, walking(&self) -> bool, next_start(&self) -> Option<Instant>, route(&self, id: &str) -> Option<&[Tile]>}`.

The rules (spec §8 and §9.4): a place change takes effect after it held for 1 second. A walk has 6 tiles for each second and ends before the next walk starts. A run character that is new while the page shows walks in from the door, and it walks out to the door when its run ends. With `walk` false, nobody walks. The file has no timer: the caller gives the time.

- [ ] **Step 1: Write the failing tests.** Add `mod motion;` to `mod.rs`. Create `office/motion.rs` with this test module:

```rust
#[cfg(test)]
mod tests {
    use super::super::demo;
    use super::*;
    use sdp_core::StageKind;
    use sdp_core::office::{Dot, Place, scene};

    const LEAD: &str = "01-discuss/lead";
    const RUN: &str = "01-discuss/run/r2";

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    fn office(waits: bool, runs: &[(&str, Dot)]) -> Scene {
        scene(&demo::small(waits, runs), map::CAPACITY)
    }

    fn spot(place: Place) -> (f32, f32) {
        let t = map::spot(StageKind::Discuss, place).unwrap();
        (t.x as f32, t.y as f32)
    }

    fn assert_walkable_steps(tiles: &[Tile]) {
        assert!(tiles.len() >= 2);
        for pair in tiles.windows(2) {
            assert_eq!((pair[0].x - pair[1].x).abs() + (pair[0].y - pair[1].y).abs(), 1, "{pair:?}");
            assert!(map::walkable(pair[0]) && map::walkable(pair[1]), "{pair:?}");
        }
    }

    #[test]
    fn the_first_scene_starts_no_walk() {
        let t0 = Instant::now();
        let mut w = Walkers::default();
        w.set_scene(&office(true, &[("r1", Dot::Running), ("r2", Dot::Running)]), t0, false);
        assert!(!w.walking());
        assert_eq!(w.next_start(), None);
        assert_eq!(w.position(LEAD, t0), Some(spot(Place::Front)));
        assert_eq!(w.position(RUN, t0), Some(spot(Place::Desk(2))));
        assert_eq!(w.people().count(), 3);
    }

    #[test]
    fn a_place_change_that_holds_for_1_second_starts_a_walk_that_ends_at_the_right_spot() {
        let t0 = Instant::now();
        let mut w = Walkers::default();
        w.set_scene(&office(false, &[]), t0, false);
        w.set_scene(&office(true, &[]), t0, true);
        assert!(!w.walking());
        assert_eq!(w.next_start(), Some(t0 + HOLD));
        w.tick(t0 + ms(999));
        assert!(!w.walking());
        assert_eq!(w.position(LEAD, t0 + ms(999)), Some(spot(Place::Desk(0))));
        w.tick(t0 + HOLD);
        assert!(w.walking());
        let tiles = w.route(LEAD).unwrap().to_vec();
        assert_walkable_steps(&tiles);
        // After half a second the person is 3 tiles along its way.
        let (x, y) = w.position(LEAD, t0 + ms(1500)).unwrap();
        assert!((x - tiles[3].x as f32).abs() < 0.01 && (y - tiles[3].y as f32).abs() < 0.01);
        let end = t0 + HOLD + Duration::from_secs_f32(tiles.len() as f32 / SPEED);
        w.tick(end);
        assert!(!w.walking());
        assert_eq!(w.position(LEAD, end), Some(spot(Place::Front)));
        assert_eq!(w.next_start(), None);
    }

    #[test]
    fn a_place_change_that_goes_back_within_1_second_starts_no_walk() {
        let t0 = Instant::now();
        let mut w = Walkers::default();
        w.set_scene(&office(false, &[]), t0, false);
        w.set_scene(&office(true, &[]), t0, true);
        w.set_scene(&office(false, &[]), t0 + ms(500), true);
        assert_eq!(w.next_start(), None);
        w.tick(t0 + ms(3000));
        assert!(!w.walking());
        assert_eq!(w.position(LEAD, t0 + ms(3000)), Some(spot(Place::Desk(0))));
    }

    #[test]
    fn a_new_run_character_walks_in_from_the_door_and_walks_out_when_its_run_ends() {
        let t0 = Instant::now();
        let mut w = Walkers::default();
        w.set_scene(&office(false, &[("r1", Dot::Running)]), t0, false);
        w.set_scene(&office(false, &[("r1", Dot::Running), ("r2", Dot::Running)]), t0, true);
        let door = map::door(StageKind::Discuss);
        let tiles = w.route(RUN).unwrap().to_vec();
        assert_eq!(tiles[0], door);
        assert_walkable_steps(&tiles);
        let seated = t0 + Duration::from_secs(10);
        w.tick(seated);
        assert_eq!(w.position(RUN, seated), Some(spot(Place::Desk(2))));

        w.set_scene(&office(false, &[("r1", Dot::Running), ("r2", Dot::Done)]), seated, true);
        let out = w.route(RUN).unwrap().to_vec();
        assert_eq!(out[out.len() - 1], door);
        assert_walkable_steps(&out);
        let gone = w.people().find(|p| p.id == RUN).unwrap();
        assert_eq!((gone.state, gone.dots.len(), gone.live.is_none()), (PersonState::Idle, 0, true));
        w.tick(seated + Duration::from_secs(10));
        assert_eq!(w.position(RUN, seated + Duration::from_secs(10)), None);
        assert_eq!(w.people().count(), 2);
    }

    #[test]
    fn a_walk_goes_only_over_walkable_neighbour_tiles() {
        let t0 = Instant::now();
        let mut w = Walkers::default();
        // The demo office with no run and no wait, then the full demo office.
        let mut quiet = demo::input();
        quiet.runs.clear();
        quiet.rooms.iter_mut().for_each(|room| room.wait = None);
        w.set_scene(&scene(&quiet, map::CAPACITY), t0, false);
        w.set_scene(&scene(&demo::input(), map::CAPACITY), t0, true);
        // At the start 6 new run characters walk in. After the hold time 2 agents go to a new place.
        let mut walks = Vec::new();
        for now in [t0, t0 + HOLD] {
            w.tick(now);
            let ids: Vec<String> = w.people().map(|p| p.id.clone()).collect();
            let routes: Vec<&[Tile]> = ids.iter().filter_map(|id| w.route(id)).collect();
            routes.iter().for_each(|tiles| assert_walkable_steps(tiles));
            walks.push(routes.len());
        }
        assert_eq!(walks, [6, 5]);
    }

    #[test]
    fn a_walk_ends_before_the_next_walk_starts() {
        let t0 = Instant::now();
        let mut w = Walkers::default();
        w.set_scene(&office(false, &[]), t0, false);
        w.set_scene(&office(true, &[]), t0, true);
        w.tick(t0 + HOLD);
        let first = w.route(LEAD).unwrap().to_vec();
        // The lead goes back to its desk while it walks to the front.
        w.set_scene(&office(false, &[]), t0 + ms(1200), true);
        w.tick(t0 + ms(2300));
        assert_eq!(w.route(LEAD), Some(first.as_slice()));
        let later = t0 + Duration::from_secs(20);
        w.tick(later);
        assert_eq!(w.route(LEAD).unwrap()[0], first[first.len() - 1]);
        w.tick(later + Duration::from_secs(20));
        assert_eq!(w.position(LEAD, later + Duration::from_secs(20)), Some(spot(Place::Desk(0))));
    }

    #[test]
    fn a_scene_with_no_run_has_nobody_walking() {
        let t0 = Instant::now();
        let mut w = Walkers::default();
        w.set_scene(&office(false, &[]), t0, false);
        for n in 1..5 {
            w.set_scene(&office(false, &[]), t0 + ms(700 * n), true);
            assert!(!w.walking());
            assert_eq!(w.next_start(), None);
        }
    }

    #[test]
    fn without_walks_a_change_shows_at_once() {
        let t0 = Instant::now();
        let mut w = Walkers::default();
        w.set_scene(&office(false, &[("r1", Dot::Running)]), t0, false);
        w.set_scene(&office(true, &[("r1", Dot::Done), ("r2", Dot::Running)]), t0, false);
        assert!(!w.walking());
        assert_eq!(w.next_start(), None);
        assert_eq!(w.position(LEAD, t0), Some(spot(Place::Front)));
        assert_eq!(w.position(RUN, t0), Some(spot(Place::Desk(2))));
    }
}
```

- [ ] **Step 2: Run** `CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=3 cargo test -p sdp-app office`. Expected: FAIL (it does not compile: `Walkers` is not found).
- [ ] **Step 3: Write the rules.** Put this above the tests in `office/motion.rs`:

```rust
//! Where each person is on the map at a time. A person moves only after the scene changed its place.
//! Pure: the caller gives the time, so the tests need no window and no real clock.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use sdp_core::office::map::{self, Tile};
use sdp_core::office::{Person, PersonState, Scene};

/// The speed of a walk in tiles for each second.
pub const SPEED: f32 = 6.0;
/// A place change takes effect after it held for this time.
pub const HOLD: Duration = Duration::from_secs(1);

/// The place on a walk after a time, in tiles, and true when the walk is done. `tiles` has 2 tiles or more.
pub fn along(tiles: &[Tile], time: Duration) -> ((f32, f32), bool) {
    let last = tiles.len() - 1;
    let done = (time.as_secs_f32() * SPEED).min(last as f32);
    let i = (done as usize).min(last - 1);
    let (a, b, part) = (tiles[i], tiles[i + 1], done - i as f32);
    ((a.x as f32 + (b.x - a.x) as f32 * part, a.y as f32 + (b.y - a.y) as f32 * part), done >= last as f32)
}

struct Walker {
    /// The look of the person. For a character that walks out, the look of its last scene.
    person: Person,
    /// The tile where the person stands, or where its walk started.
    at: Tile,
    /// The tile of its place in the newest scene. The door for a character that walks out.
    goal: Tile,
    /// The time from which a walk to `goal` can start.
    ready: Instant,
    /// The tiles of the live walk with the start tile, and the start time.
    walk: Option<(Vec<Tile>, Instant)>,
    leaving: bool,
}

#[derive(Default)]
pub struct Walkers {
    list: BTreeMap<String, Walker>,
}

impl Walkers {
    /// Takes a new scene. With `walk` false, each person is at its place at once. Use false for the first
    /// scene after the page opens, after a project change, when the page comes back, and with reduced motion.
    pub fn set_scene(&mut self, scene: &Scene, now: Instant, walk: bool) {
        if !walk {
            self.list.clear();
        }
        let mut seen = Vec::new();
        for p in &scene.people {
            let Some(tile) = map::spot(p.stage, p.place) else { continue };
            seen.push(p.id.as_str());
            if let Some(w) = self.list.get_mut(&p.id) {
                w.person = p.clone();
                if w.goal != tile {
                    w.goal = tile;
                    w.ready = now + HOLD;
                }
                continue;
            }
            // A run character that is new while the page shows walks in from the door, with no hold time.
            let at = if walk && p.own_run { map::door(p.stage) } else { tile };
            let walker = Walker { person: p.clone(), at, goal: tile, ready: now, walk: None, leaving: false };
            self.list.insert(p.id.clone(), walker);
        }
        // A run character whose run ended walks out to the door. An agent that left the scene goes at once.
        self.list.retain(|id, w| seen.contains(&id.as_str()) || w.person.own_run);
        for (id, w) in &mut self.list {
            if !w.leaving && !seen.contains(&id.as_str()) {
                w.leaving = true;
                w.goal = map::door(w.person.stage);
                w.ready = now;
                w.person.state = PersonState::Idle;
                w.person.dots.clear();
                w.person.live = None;
            }
        }
        self.tick(now);
    }

    /// Ends the walks that are done and starts the walks that are due. Call it before you read a position.
    pub fn tick(&mut self, now: Instant) {
        for w in self.list.values_mut() {
            if let Some((tiles, start)) = &w.walk
                && along(tiles, now.duration_since(*start)).1
            {
                w.at = tiles[tiles.len() - 1];
                w.walk = None;
            }
            // A new walk starts only after the live walk ended.
            if w.walk.is_none() && w.at != w.goal && w.ready <= now {
                let way = map::path(w.at, w.goal);
                if way.is_empty() {
                    w.at = w.goal;
                } else {
                    let mut tiles = vec![w.at];
                    tiles.extend(way);
                    w.walk = Some((tiles, now));
                }
            }
        }
        self.list.retain(|_, w| !(w.leaving && w.walk.is_none() && w.at == w.goal));
    }

    /// The place of a person in tiles. It is between 2 tiles while the person walks.
    pub fn position(&self, id: &str, now: Instant) -> Option<(f32, f32)> {
        let w = self.list.get(id)?;
        let Some((tiles, start)) = &w.walk else { return Some((w.at.x as f32, w.at.y as f32)) };
        Some(along(tiles, now.duration_since(*start)).0)
    }

    /// The people to draw: the people of the scene, and the run characters that walk out.
    pub fn people(&self) -> impl Iterator<Item = &Person> {
        self.list.values().map(|w| &w.person)
    }

    pub fn walking(&self) -> bool {
        self.list.values().any(|w| w.walk.is_some())
    }

    /// The start time of the next walk that waits for its hold time. The page sets 1 timer for it.
    pub fn next_start(&self) -> Option<Instant> {
        self.list.values().filter(|w| w.walk.is_none() && w.at != w.goal).map(|w| w.ready).min()
    }

    /// The tiles of the live walk of a person, with the start tile.
    pub fn route(&self, id: &str) -> Option<&[Tile]> {
        self.list.get(id)?.walk.as_ref().map(|(tiles, _)| tiles.as_slice())
    }
}
```

- [ ] **Step 4: Run** the tests again. Expected: PASS (8 motion tests).
- [ ] **Step 5: Commit** `feat: office motion rules`.

### Task B5: Walks, ring and reduced motion in the page

**Files:**
- Modify: `crates/sdp-app/src/views/office/mod.rs`, `paint.rs`

**Interfaces:**
- Consumes: `Walkers`, `HOLD` (Task B4), `parts::paint_arc`, `cx.reduce_motion()`.
- Produces: page fields `walkers: Walkers`, `fresh: bool`, `reduced: bool`, `frames_asked: usize`, `timer: Option<Task<()>>`, `epoch: Instant`; `OfficePage::{resume(&mut self), set_reduced(&mut self, on: bool, cx: &mut Context<Self>), walking(&self) -> bool}`; `Frame.turn: Option<f32>`.

- [ ] **Step 1: Write the failing tests.** Add to the test module of `mod.rs` (and `use std::time::Duration;`, `use sdp_core::office::{Dot, Place};`):

```rust
    const LEAD: &str = "01-discuss/lead";

    /// Moves the test clock and gives the window 1 frame.
    fn tick(cx: &mut VisualTestContext, ms: u64) {
        cx.executor().advance_clock(Duration::from_millis(ms));
        cx.run_until_parked();
        cx.update(|window, cx| window.simulate_next_frame(cx));
        cx.run_until_parked();
    }

    fn lead_is_at(page: &Entity<OfficePage>, place: Place, cx: &mut VisualTestContext) -> bool {
        let tile = map::spot(StageKind::Discuss, place).unwrap();
        page.read_with(cx, |p, cx| p.person_point(LEAD, cx) == Some(p.window_point(camera::center(tile))))
    }

    #[gpui_kit::test]
    fn the_first_scene_after_the_page_opens_starts_no_walk(cx: &mut TestAppContext) {
        let (page, _events, cx) = open(cx, demo::small(true, &[("r1", Dot::Running), ("r2", Dot::Running)]));
        page.read_with(cx, |p, _| assert!(!p.walking()));
        assert!(lead_is_at(&page, Place::Front, cx));
        // The same is true when the page comes back on the screen.
        page.update(cx, |p, cx| {
            p.resume();
            p.set_input(demo::small(false, &[("r1", Dot::Running)]), cx);
        });
        tick(cx, 2000);
        page.read_with(cx, |p, _| assert!(!p.walking()));
        assert!(lead_is_at(&page, Place::Desk(0), cx));
    }

    #[gpui_kit::test]
    fn a_place_change_that_holds_for_1_second_starts_a_walk_that_ends_at_the_right_spot(cx: &mut TestAppContext) {
        let (page, _events, cx) = open(cx, demo::small(false, &[]));
        page.update(cx, |p, cx| p.set_input(demo::small(true, &[]), cx));
        tick(cx, 900);
        page.read_with(cx, |p, _| assert!(!p.walking()));
        tick(cx, 100);
        let asked = page.read_with(cx, |p, _| {
            assert!(p.walking());
            p.frames_asked
        });
        tick(cx, 100);
        page.read_with(cx, |p, _| assert!(p.frames_asked > asked));
        assert!(!lead_is_at(&page, Place::Desk(0), cx) && !lead_is_at(&page, Place::Front, cx));
        tick(cx, 5000);
        page.read_with(cx, |p, _| assert!(!p.walking()));
        assert!(lead_is_at(&page, Place::Front, cx));
    }

    #[gpui_kit::test]
    fn a_place_change_that_goes_back_within_1_second_starts_no_walk(cx: &mut TestAppContext) {
        let (page, _events, cx) = open(cx, demo::small(false, &[]));
        page.update(cx, |p, cx| p.set_input(demo::small(true, &[]), cx));
        tick(cx, 500);
        page.update(cx, |p, cx| p.set_input(demo::small(false, &[]), cx));
        tick(cx, 3000);
        page.read_with(cx, |p, _| assert_eq!((p.walking(), p.frames_asked), (false, 0)));
        assert!(lead_is_at(&page, Place::Desk(0), cx));
    }

    #[gpui_kit::test]
    fn no_frame_is_asked_for_when_nothing_moves(cx: &mut TestAppContext) {
        let (page, _events, cx) = open(cx, demo::small(true, &[("r1", Dot::Done)]));
        for _ in 0..3 {
            tick(cx, 500);
            page.update(cx, |_, cx| cx.notify());
        }
        cx.run_until_parked();
        page.read_with(cx, |p, _| assert_eq!(p.frames_asked, 0));
    }

    #[gpui_kit::test]
    fn frames_are_asked_for_only_while_a_person_works(cx: &mut TestAppContext) {
        let (page, _events, cx) = open(cx, demo::small(false, &[("r1", Dot::Running)]));
        tick(cx, 16);
        page.read_with(cx, |p, _| assert!(p.frames_asked >= 2));
        // The run ends: the ring stops and the frames stop.
        page.update(cx, |p, cx| p.set_input(demo::small(false, &[("r1", Dot::Done)]), cx));
        cx.run_until_parked();
        let asked = page.read_with(cx, |p, _| p.frames_asked);
        tick(cx, 16);
        tick(cx, 16);
        page.read_with(cx, |p, _| assert_eq!(p.frames_asked, asked));
    }

    #[gpui_kit::test]
    fn with_reduced_motion_no_frame_is_asked_for(cx: &mut TestAppContext) {
        let (page, _events, cx) = open(cx, demo::small(false, &[("r1", Dot::Running)]));
        // The system setting.
        cx.update(|_, cx| cx.set_reduce_motion(true));
        cx.run_until_parked();
        let asked = page.read_with(cx, |p, _| p.frames_asked);
        // A place change shows at once, with no walk.
        page.update(cx, |p, cx| p.set_input(demo::small(true, &[("r1", Dot::Running), ("r2", Dot::Running)]), cx));
        tick(cx, 2000);
        page.read_with(cx, |p, _| assert_eq!((p.walking(), p.frames_asked), (false, asked)));
        assert!(lead_is_at(&page, Place::Front, cx));
        // The setting of the app does the same.
        cx.update(|_, cx| cx.set_reduce_motion(false));
        page.update(cx, |p, cx| p.set_reduced(true, cx));
        cx.run_until_parked();
        let asked = page.read_with(cx, |p, _| p.frames_asked);
        page.update(cx, |p, cx| p.set_input(demo::small(false, &[("r1", Dot::Running)]), cx));
        tick(cx, 2000);
        page.read_with(cx, |p, _| assert_eq!((p.walking(), p.frames_asked), (false, asked)));
    }
```

- [ ] **Step 2: Run** `CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=3 cargo test -p sdp-app office`. Expected: FAIL (it does not compile: `resume`, `walking` and `frames_asked` are not found).
- [ ] **Step 3: Use the walks in the page.**
  - The time is `cx.background_executor().now()` in every place. The test clock moves it. Do not call `Instant::now()`.
  - `new`: `walkers: Walkers::default()`, `fresh: true`, `reduced: false`, `frames_asked: 0`, `timer: None`, `epoch: cx.background_executor().now()`.
  - `fn is_reduced(&self, cx: &App) -> bool { self.reduced || cx.reduce_motion() }`. `set_reduced` sets the field and calls `cx.notify()`.
  - `pub fn resume(&mut self) { self.fresh = true; }`. The app calls it when the page comes back on the screen and when the project changes.
  - `set_input`: return early only when the input is the same and `fresh` is false. After the scene is built: `let walk = !self.fresh && !self.is_reduced(cx); self.walkers.set_scene(&self.scene, now, walk); self.fresh = false; self.arm_timer(now, cx);`.
  - `arm_timer` sets 1 timer for the next walk start. It is a delay of a real change, not motion from a timer:

```rust
    fn arm_timer(&mut self, now: Instant, cx: &mut Context<Self>) {
        self.timer = self.walkers.next_start().map(|at| {
            let wait = at.saturating_duration_since(now);
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(wait).await;
                this.update(cx, |page, cx| {
                    let now = cx.background_executor().now();
                    page.walkers.tick(now);
                    page.arm_timer(now, cx);
                    cx.notify();
                })
                .ok();
            })
        });
    }
```

  - `render` starts with:

```rust
        let now = cx.background_executor().now();
        self.walkers.tick(now);
        // A frame is asked for only while a walk or a ring is live. No call means no frames.
        if self.motion_live(cx) {
            window.request_animation_frame();
            self.frames_asked += 1;
        }
```

  - `fn motion_live(&self, cx: &App) -> bool`: false with `is_reduced(cx)`. If not, true when `self.walkers.walking()`, or when a person has the state `Working` (its ring turns).
  - `walking()` gives `self.walkers.walking()`.
  - `frame`, `person_point` and `person_at` take the people from `self.walkers.people()` and each place from `self.walkers.position(id, now)`. A run character that walks out is in this list, and not in the scene. The middle of a place `(x, y)` is the map point `((x + 0.5) * TILE, (y + 0.5) * TILE)`, the same formula as `camera::center`.
  - `request_animation_frame` does not obey the reduced motion setting. That is why `motion_live` checks it.
- [ ] **Step 4: Draw the ring.** Add `pub turn: Option<f32>` to `Frame`: `None` with reduced motion, and `Some(((now - self.epoch).as_secs_f32() % 1.0) * 360.0)` if not. For a `Working` person with `Some(turn)`, the painter draws the ring of the run dots around the head: `paint_arc(b, 2.0, 0.0, 360.0, t.line, window)` and `paint_arc(b, 2.0, turn, 120.0, t.accent, window)`. With `None` it draws the still dot of Task B2.
- [ ] **Step 5: Run** the tests again. Expected: PASS.
- [ ] **Step 6: Measure by hand.** In a change that you do not commit, give the page an input with 60 people and move 20 of them at the same time. In a release build the map must stay smooth (16 ms or less for each frame). If it does not, tell the owner before you go on.
- [ ] **Step 7: Run the 3 checks of the phase end** and the look check. Expected: no diff, no warning, all tests pass.
- [ ] **Step 8: Commit** `feat: office walks, working ring and reduced motion`.

**Phase B done:** `SDP_OFFICE=1` with `--features dev-seed` shows the map. The person can pan, zoom, hover and click. People walk only when the data changes.

---

## Phase C: list and keys

### Task C1: Focus ring with Tab and Enter

**Files:**
- Modify: `crates/sdp-app/src/views/office/mod.rs`, `paint.rs`

**Interfaces:**
- Consumes: the page (phase B), `Camera::keep_visible`.
- Produces: actions `FocusNext`, `FocusPrev`, `OpenFocused` (keys `tab`, `shift-tab`, `enter`); page field `focused: Option<String>`; `fn marked(&self) -> Option<String>`; `Frame.marked: Option<String>`.

- [ ] **Step 1: Write the failing test.** Add to the test module of `mod.rs`:

```rust
    #[gpui_kit::test]
    fn tab_and_enter_open_the_same_thing_as_a_click(cx: &mut TestAppContext) {
        let (page, events, cx) = open(cx, demo::input());
        let focused = |cx: &mut VisualTestContext| page.read_with(cx, |p, _| p.focused.clone());
        cx.simulate_keystrokes("enter");
        assert!(events.borrow().is_empty());
        cx.simulate_keystrokes("tab");
        assert_eq!(focused(cx).as_deref(), Some("01-discuss/plan-architect"));
        cx.simulate_keystrokes("enter");
        let run = Open::Run { stage: StageKind::Discuss, chat: "main".into(), run_id: "r3".into() };
        assert_eq!(*events.borrow(), [OfficeEvent::Open(run)]);
        cx.simulate_keystrokes("tab tab shift-tab enter");
        assert_eq!(focused(cx).as_deref(), Some("01-discuss/plan-critic"));
        assert_eq!(events.borrow()[1], OfficeEvent::Open(Open::Stage(StageKind::Discuss)));
        // The ring goes around: Shift+Tab from the first person gives the last person.
        cx.simulate_keystrokes("shift-tab shift-tab");
        assert_eq!(focused(cx).as_deref(), Some("05-build/run/r20"));
        cx.simulate_keystrokes("tab");
        assert_eq!(focused(cx).as_deref(), Some("01-discuss/plan-architect"));
    }
```

- [ ] **Step 2: Run** `CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=3 cargo test -p sdp-app office`. Expected: FAIL (it does not compile: `focused` is not found).
- [ ] **Step 3: Implement.**
  - Add `FocusNext`, `FocusPrev`, `OpenFocused` to `actions!`. In `bind_keys` add `KeyBinding::new("tab", FocusNext, Some(CONTEXT))`, `"shift-tab"` for `FocusPrev` and `"enter"` for `OpenFocused`. gpui-component binds `tab` in its `Root` context. The "Office" context is deeper, so its binding wins in the page.
  - `fn step_focus(&mut self, forward: bool, cx: &mut Context<Self>)`: the order is the order of `self.scene.people` (stage, then place). From no focus, forward gives the first person and backward gives the last person. The ring goes around. Then call `camera.keep_visible` with the tile of the person and `cx.notify()`.
  - `fn open_focused(&mut self, cx: &mut Context<Self>)`: emit `OfficeEvent::Open` with the `open` value of the focused person. With no focused person, do nothing.
  - `fn marked(&self) -> Option<String>`: the `hover` person, or else the `focused` person. The card shows for `marked()`. `frame` gives it to the painter as `Frame.marked`, and the painter draws a 2 px `t.accent` ring around that person.
  - `set_input` clears `focused` when that person is not in the new scene.
  - In `render` add the 3 `.on_action` lines.
- [ ] **Step 4: Run** the tests again. Expected: PASS.
- [ ] **Step 5: Commit** `feat: office focus ring with Tab and Enter`.

### Task C2: List view and the `L` key

**Files:**
- Create: `crates/sdp-app/src/views/office/list.rs`
- Modify: `crates/sdp-app/src/views/office/mod.rs`

**Interfaces:**
- Consumes: `card_text` (Task B3), `scene` with `Capacity::NO_LIMIT` (phase A), the focus keys (Task C1).
- Produces: `list::{ListRow { id, stage, title, detail, open }, ListRow::label(&self) -> String, list_rows(scene: &Scene, clock: fn(i64) -> String) -> Vec<ListRow>}`; `Mode { Map, List }`; action `ToggleList` (key `l`); page fields `mode: Mode`, `rows: Vec<ListRow>`; `OfficePage::mode(&self) -> Mode`.

The list has no cap (spec §9.6). So the page builds a second scene with `Capacity::NO_LIMIT` for the rows.

- [ ] **Step 1: Write the rows.** Create `office/list.rs` and add `mod list;` to `mod.rs`:

```rust
//! The rows of the list view. Pure. A row has the same text as the hover card of its person.

use sdp_core::StageKind;
use sdp_core::office::{Open, Scene};

use super::card::card_text;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListRow {
    pub id: String,
    pub stage: StageKind,
    /// The emoji and the name.
    pub title: String,
    /// The state and the run facts in 1 line.
    pub detail: String,
    pub open: Open,
}

impl ListRow {
    /// The name of the row for a screen reader.
    pub fn label(&self) -> String {
        format!("{}, {}, {}", self.title, self.stage.label(), self.detail)
    }
}

/// One row for each person, in the order of the scene. Give it a scene with `Capacity::NO_LIMIT`.
pub fn list_rows(scene: &Scene, clock: fn(i64) -> String) -> Vec<ListRow> {
    let row = |p| {
        let text = card_text(p, clock);
        ListRow {
            id: p.id.clone(),
            stage: p.stage,
            title: text.title,
            detail: text.lines.join(" · "),
            open: p.open.clone(),
        }
    };
    scene.people.iter().map(row).collect()
}
```

```rust
#[cfg(test)]
mod tests {
    use super::super::card::utc_clock;
    use super::super::demo;
    use super::*;
    use sdp_core::office::{Capacity, map, scene};

    #[test]
    fn the_list_shows_the_same_people_as_the_map_and_has_no_cap() {
        let input = demo::input();
        let on_map = scene(&input, map::CAPACITY);
        let rows = list_rows(&scene(&input, Capacity::NO_LIMIT), utc_clock);
        for p in &on_map.people {
            let row = rows.iter().find(|r| r.id == p.id).unwrap_or_else(|| panic!("no row for {}", p.id));
            assert_eq!((&row.open, row.stage), (&p.open, p.stage));
        }
        // The map shows 4 of the 6 runs that wait. The list shows all 6.
        assert_eq!(rows.len(), on_map.people.len() + 2);
        assert!(rows.iter().any(|r| r.id == "03-prototype/run/r18"));
    }

    #[test]
    fn a_row_has_a_name_for_a_screen_reader() {
        let rows = list_rows(&scene(&demo::input(), Capacity::NO_LIMIT), utc_clock);
        let row = rows.iter().find(|r| r.id == "03-prototype/run/r12").unwrap();
        assert_eq!(
            row.label(),
            "🎨 UI Designer, Prototype, Working · Research: Billing · balanced · sonnet · started 10:43"
        );
    }
}
```

- [ ] **Step 2: Write the failing page tests.** Add to the test module of `mod.rs`:

```rust
    #[gpui_kit::test]
    fn the_list_view_shows_the_same_people_as_the_map(cx: &mut TestAppContext) {
        let (page, events, cx) = open(cx, demo::input());
        cx.simulate_keystrokes("l");
        page.read_with(cx, |p, _| {
            assert_eq!(p.mode(), Mode::List);
            for person in &p.scene().people {
                assert!(p.rows.iter().any(|r| r.id == person.id), "{}", person.id);
            }
            // The list has no cap: it also shows the 2 runs behind "+2".
            assert_eq!(p.rows.len(), p.scene().people.len() + 2);
        });
        // Tab and Enter work on the rows.
        cx.simulate_keystrokes("tab tab enter");
        assert_eq!(*events.borrow(), [OfficeEvent::Open(Open::Stage(StageKind::Discuss))]);
        // The list asks for no frames.
        let asked = page.read_with(cx, |p, _| p.frames_asked);
        tick(cx, 100);
        tick(cx, 100);
        page.read_with(cx, |p, _| assert_eq!(p.frames_asked, asked));
        cx.simulate_keystrokes("l");
        page.read_with(cx, |p, _| assert_eq!(p.mode(), Mode::Map));
    }

    /// A window with the office page and a second focus target that stands for the composer.
    struct TwoParts {
        page: Entity<OfficePage>,
        other: FocusHandle,
    }

    impl Render for TwoParts {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let other = div().id("other").h(px(40.)).track_focus(&self.other).key_context("Composer");
            div().size_full().flex().flex_col().child(other).child(div().flex_1().child(self.page.clone()))
        }
    }

    #[gpui_kit::test]
    fn office_keys_do_nothing_outside_the_office(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            bind_keys(cx);
        });
        let (root, cx) = cx.add_window_view(|window, cx| {
            let page = cx.new(|cx| {
                let mut page = OfficePage::new(cx);
                page.set_input(demo::input(), cx);
                page
            });
            let other = cx.focus_handle();
            window.focus(&other, cx);
            TwoParts { page, other }
        });
        cx.run_until_parked();
        let page = root.read_with(cx, |r, _| r.page.clone());
        let state = |cx: &mut VisualTestContext| page.read_with(cx, |p, _| (p.mode(), p.camera(), p.focused.clone()));
        let before = state(cx);
        cx.simulate_keystrokes("l = - 0 tab enter");
        assert_eq!(state(cx), before);
        // With the focus in the office, the same key works.
        cx.update(|window, cx| {
            let handle = page.read(cx).focus.clone();
            window.focus(&handle, cx);
        });
        cx.simulate_keystrokes("l");
        assert_eq!(state(cx).0, Mode::List);
    }
```

- [ ] **Step 3: Run** `CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=3 cargo test -p sdp-app office`. Expected: FAIL (it does not compile: `Mode` is not found).
- [ ] **Step 4: Implement.**
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum Mode { Map, List }`. Add `ToggleList` to `actions!` and `KeyBinding::new("l", ToggleList, Some(CONTEXT))` to `bind_keys`. The key context "Office" is only on the root element of the page. Never put it on an element that holds a text input.
  - `set_input` also sets `self.rows = list::list_rows(&scene(&input, Capacity::NO_LIMIT), self.clock)`.
  - In `Mode::List`, `step_focus` and `open_focused` use `self.rows` in place of the people of the map scene.
  - `motion_live` is false in `Mode::List`.
  - In `Mode::List`, `render` shows real elements in place of the canvas: a `v_flex().id("office-list").size_full().overflow_y_scroll().role(Role::List).aria_label("People of the office")`. For each stage with rows it has a heading (`stage.label()`, `t.mute`) and then the rows. A row is `h_flex().id(SharedString::from(row.id.clone())).role(Role::ListItem).aria_label(row.label())` with the title and the detail (`t.mute`), `.bg(t.wash)` when it is the focused row, and `.on_click(cx.listener(move |_, _, _, cx| cx.emit(OfficeEvent::Open(open.clone()))))`. `Role` is `gpui_kit::Role`.
  - In `Mode::Map`, give each person a name for a screen reader. Painted shapes have none, and the app cannot build a node of the accessibility tree itself (that type is not exported). So the map area is a `div().relative()` with the canvas and, for each person that the map shows, 1 empty element above the person: `div().id(SharedString::from(id)).absolute().left(x).top(y).size(side).role(Role::ListItem).aria_label(label)`. The label is `row.label()` of that person. These elements have no listener, so the pointer code of the page does not change. Give the map area `.role(Role::List).aria_label("Office map")`.
- [ ] **Step 5: Run** the tests again. Expected: PASS.
- [ ] **Step 6: Commit** `feat: office list view and the L key`.

### Task C3: Top strip: project, Map or List, counts and zoom

**Files:**
- Modify: `crates/sdp-app/src/views/office/mod.rs`

**Interfaces:**
- Consumes: `Counts` (phase A), the actions of Tasks B3 and C2, `Button` of gpui-component (used as in `views/header.rs`).
- Produces: `count_texts(c: Counts) -> [String; 3]`; `CountKind { Working, Queued, Waits }`; `OfficePage::{set_projects(&mut self, projects: Vec<(String, String)>, selected: Option<String>, cx: &mut Context<Self>), focus_count(&mut self, kind: CountKind, cx: &mut Context<Self>)}`; page fields `projects`, `project`, `menu_open: bool`.

The strip is 1 row above the map area: the project name (a button that opens a list of the projects), `Map | List`, the 3 counts (each is a button), and `−`, `Fit`, `+`. The page does not change the selected project of the app. It sends `OfficeEvent::SelectProject(slug)`, and the app selects the project (spec §8).

- [ ] **Step 1: Write the failing tests.** Add to the test module of `mod.rs` (and `use sdp_core::office::Counts;`):

```rust
    #[test]
    fn the_strip_texts_use_the_counts() {
        let texts = count_texts(Counts { working: 2, queued: 1, waiting_stages: 1 });
        assert_eq!(texts, ["2 working", "1 in the queue", "1 stage waits on you"]);
        assert_eq!(count_texts(Counts { working: 0, queued: 0, waiting_stages: 2 })[2], "2 stages wait on you");
    }

    #[gpui_kit::test]
    fn a_click_on_a_count_moves_the_focus_to_the_next_person_in_that_state(cx: &mut TestAppContext) {
        let (page, _events, cx) = open(cx, demo::input());
        let next = |kind: CountKind, cx: &mut VisualTestContext| {
            page.update(cx, |p, cx| p.focus_count(kind, cx));
            page.read_with(cx, |p, _| p.focused.clone().unwrap())
        };
        let working: Vec<String> = (0..6).map(|_| next(CountKind::Working, cx)).collect();
        let want = [
            "01-discuss/plan-architect",
            "03-prototype/ui-designer",
            "03-prototype/run/r11",
            "03-prototype/run/r12",
            "05-build/run/r20",
            "01-discuss/plan-architect",
        ];
        assert_eq!(working, want);
        // Feature Lock waits with its lead at the front. Discuss waits with the label on its name plate.
        assert_eq!(next(CountKind::Waits, cx), "02-feature-lock/product-manager");
        assert_eq!(next(CountKind::Waits, cx), "01-discuss/plan-architect");
    }

    #[gpui_kit::test]
    fn the_strip_buttons_do_their_work(cx: &mut TestAppContext) {
        let (page, events, cx) = open(cx, demo::input());
        let projects = vec![("acme-crm".to_string(), "Acme CRM".to_string()), ("beta".to_string(), "Beta".to_string())];
        page.update(cx, |p, cx| p.set_projects(projects, Some("acme-crm".into()), cx));
        cx.run_until_parked();
        let click = |what: &'static str, cx: &mut VisualTestContext| {
            let at = cx.debug_bounds(what).unwrap().center();
            cx.simulate_click(at, Modifiers::none());
            cx.run_until_parked();
        };
        click("office-count-queued", cx);
        page.read_with(cx, |p, _| assert_eq!(p.focused.as_deref(), Some("03-prototype/frontend-developer")));
        let fit = page.read_with(cx, |p, _| p.camera());
        click("office-zoom-in", cx);
        page.read_with(cx, |p, _| assert!(p.camera().zoom > fit.zoom));
        click("office-fit", cx);
        page.read_with(cx, |p, _| assert_eq!(p.camera(), fit));
        click("office-mode-list", cx);
        page.read_with(cx, |p, _| assert_eq!(p.mode(), Mode::List));
        click("office-project", cx);
        click("office-project-beta", cx);
        assert_eq!(events.borrow().last(), Some(&OfficeEvent::SelectProject("beta".into())));
    }
```

- [ ] **Step 2: Run** `CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=3 cargo test -p sdp-app office`. Expected: FAIL (it does not compile: `count_texts` is not found).
- [ ] **Step 3: Implement.**

```rust
/// The 3 texts of the top strip: "2 working", "1 in the queue", "1 stage waits on you".
pub fn count_texts(c: Counts) -> [String; 3] {
    let waits = match c.waiting_stages {
        1 => "1 stage waits on you".to_string(),
        n => format!("{n} stages wait on you"),
    };
    [format!("{} working", c.working), format!("{} in the queue", c.queued), waits]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CountKind {
    Working,
    Queued,
    Waits,
}
```

  - `focus_count`: the targets are people in scene order. For `Working` and `Queued`: each person in that state. For `Waits`: each person in the state `WaitsOnYou`, and the first person of each room that has a `plate_note`. The focus goes to the next target after the focused person and goes around. Then call `camera.keep_visible` and `cx.notify()`.
  - The texts come from `self.scene.counts`. They count runs and rooms, never the people that the map draws.
  - The strip: an `h_flex` with a height of 40 px and a `t.line` border below. Each control is a small ghost `Button` in a `div` with a debug selector, for example `div().debug_selector(|| "office-count-working".into()).child(Button::new("office-count-working").small().ghost().label(texts[0].clone()).on_click(cx.listener(|this, _, _, cx| this.focus_count(CountKind::Working, cx))))`. The selectors are `office-project`, `office-mode-map`, `office-mode-list`, `office-count-working`, `office-count-queued`, `office-count-waits`, `office-zoom-out`, `office-fit`, `office-zoom-in`. The zoom buttons call `zoom_key` and `fit`, the same code as the keys.
  - The project list uses no menu component. `office-project` toggles `menu_open`. When it is true, a floating `v_flex` (the same `deferred(anchored()…)` call as the card) shows 1 ghost button for each project, with the selector `format!("office-project-{slug}")`. A click closes the list and emits `OfficeEvent::SelectProject(slug)`.
  - The root of the page becomes a `v_flex` with the strip and then the map area or the list. Keep `track_focus`, `key_context` and the action handlers on the root.
  - Each button has a tooltip with its key: "Zoom in (=)", "Zoom out (-)", "Fit (0)", "Map or list (L)".
- [ ] **Step 4: Run** the tests again. Expected: PASS.
- [ ] **Step 5: Run the 3 checks of the phase end** and the look check. Expected: no diff, no warning, all tests pass.
- [ ] **Step 6: Commit** `feat: office top strip with project, counts and zoom`.

**Phase C done:** the person can use the office with the keyboard only and with a screen reader.

---

## Phase D: you

### Task D1: "You": keys, walls and camera

**Files:**
- Create: `crates/sdp-app/src/views/office/you.rs`
- Modify: `crates/sdp-app/src/views/office/mod.rs`, `paint.rs`

**Interfaces:**
- Consumes: `map::{walkable, you_spot, spot}` (phase A), `Camera::keep_visible`.
- Produces: `you::{step(from: Tile, dir: (i32, i32), people: &[Tile]) -> Tile, near(you: Tile, people: &[(String, Tile)]) -> Option<&str>}`; actions `MoveUp`, `MoveDown`, `MoveLeft`, `MoveRight` (arrow keys and `w`, `a`, `s`, `d`); page field `you: Tile`; `OfficePage::you(&self) -> Tile`; `Frame.you: (f32, f32)`.

"You" is placed in front of the room of the open stage when the page gets its first input, and after `resume`. After that only the person moves it.

- [ ] **Step 1: Write the rules.** Create `office/you.rs` and add `mod you;` to `mod.rs`:

```rust
//! The rules for "You", the character of the person. Pure.

use sdp_core::office::map::{self, Tile};

/// The tile after 1 step. "You" stays when a wall, a desk, a plant or a person is in the way.
pub fn step(from: Tile, (dx, dy): (i32, i32), people: &[Tile]) -> Tile {
    let to = Tile { x: from.x + dx, y: from.y + dy };
    if map::walkable(to) && !people.contains(&to) { to } else { from }
}

/// The nearest person that is 2 tiles or less from "You" in each direction.
pub fn near(you: Tile, people: &[(String, Tile)]) -> Option<&str> {
    let far = |t: &Tile| (t.x - you.x).abs().max((t.y - you.y).abs());
    people.iter().filter(|(_, t)| far(t) <= 2).min_by_key(|(id, t)| (far(t), id.as_str())).map(|(id, _)| id.as_str())
}
```

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use sdp_core::StageKind;
    use sdp_core::office::Place;

    #[test]
    fn you_does_not_walk_through_walls_desks_or_people() {
        let start = map::you_spot(StageKind::Discuss);
        assert_eq!(step(start, (1, 0), &[]), Tile { x: start.x + 1, y: start.y });
        // A person is in the way.
        assert_eq!(step(start, (1, 0), &[Tile { x: start.x + 1, y: start.y }]), start);
        // The wall next to the door.
        let door = map::door(StageKind::Discuss);
        let below_wall = Tile { x: door.x - 1, y: door.y + 1 };
        assert_eq!(step(below_wall, (0, -1), &[]), below_wall);
        assert_eq!(step(Tile { x: door.x, y: door.y + 1 }, (0, -1), &[]), door);
        // The desk behind a seat.
        let seat = map::spot(StageKind::Discuss, Place::Desk(0)).unwrap();
        assert_eq!(step(seat, (0, -1), &[]), seat);
    }

    #[test]
    fn near_gives_the_nearest_person_within_2_tiles() {
        let you = Tile { x: 10, y: 10 };
        let people = vec![
            ("far".to_string(), Tile { x: 13, y: 10 }),
            ("b".to_string(), Tile { x: 12, y: 12 }),
            ("a".to_string(), Tile { x: 10, y: 11 }),
        ];
        assert_eq!(near(you, &people), Some("a"));
        assert_eq!(near(you, &people[..2]), Some("b"));
        assert_eq!(near(you, &people[..1]), None);
    }
}
```

- [ ] **Step 2: Write the failing page tests.** Add to the test module of `mod.rs`:

```rust
    #[gpui_kit::test]
    fn arrow_keys_and_wasd_move_you_by_1_tile(cx: &mut TestAppContext) {
        let (page, _events, cx) = open(cx, demo::input());
        let you = |cx: &mut VisualTestContext| page.read_with(cx, |p, _| p.you());
        let start = map::you_spot(StageKind::FeatureLock);
        assert_eq!(you(cx), start);
        cx.simulate_keystrokes("right d");
        assert_eq!(you(cx), Tile { x: start.x + 2, y: start.y });
        cx.simulate_keystrokes("down s left a up w");
        assert_eq!(you(cx), start);
        // The wall of the room is 2 tiles above. "You" stops in front of it.
        cx.simulate_keystrokes("up up up");
        assert_eq!(you(cx), Tile { x: start.x, y: start.y - 1 });
    }

    #[gpui_kit::test]
    fn you_moves_only_when_the_person_moves_it(cx: &mut TestAppContext) {
        let (page, _events, cx) = open(cx, demo::input());
        let start = page.read_with(cx, |p, _| p.you());
        let mut next = demo::input();
        next.open_stage = StageKind::Ship;
        next.runs.pop();
        page.update(cx, |p, cx| p.set_input(next, cx));
        tick(cx, 3000);
        page.read_with(cx, |p, _| assert_eq!(p.you(), start));
    }
```

In `office_keys_do_nothing_outside_the_office`, add `p.you()` to the tuple of `state` and send `"l = - 0 tab enter w a s d up down left right"`.

- [ ] **Step 3: Run** `CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=3 cargo test -p sdp-app office`. Expected: FAIL (it does not compile: `you` is not found on the page).
- [ ] **Step 4: Implement.**
  - Add the 4 actions to `actions!`. In `bind_keys` bind `up` and `w` to `MoveUp`, `down` and `s` to `MoveDown`, `left` and `a` to `MoveLeft`, `right` and `d` to `MoveRight`, each with `Some(CONTEXT)`.
  - `set_input` sets `self.you = map::you_spot(input.open_stage)` only when `fresh` is true.
  - `fn move_you(&mut self, dir: (i32, i32), cx: &mut Context<Self>)`: `self.you = you::step(self.you, dir, &tiles)`, where `tiles` holds `map::spot(p.stage, p.place)` of each person. Then `camera.keep_visible(self.you, size)` and `cx.notify()`. The keys work in `Mode::Map` only.
  - The painter draws "You" as a character in `t.ink` with the label "You" below it.
- [ ] **Step 5: Run** the tests again. Expected: PASS.
- [ ] **Step 6: Commit** `feat: office character You with keys`.

### Task D2: The person next to "You" and the walk with a double click

**Files:**
- Modify: `crates/sdp-app/src/views/office/mod.rs`

**Interfaces:**
- Consumes: `you::near` (Task D1), `map::path_avoid` (phase A), `motion::{along, SPEED}` (Task B4).
- Produces: page field `you_walk: Option<(Vec<Tile>, Instant)>`; `marked()` also gives the person next to "You"; `walking()` is also true while "You" walks.

- [ ] **Step 1: Write the failing tests.** Add to the test module of `mod.rs`:

```rust
    #[gpui_kit::test]
    fn enter_opens_the_person_next_to_you(cx: &mut TestAppContext) {
        let (page, events, cx) = open(cx, demo::input());
        // "You" starts in front of Feature Lock. Its lead waits at the front, 3 tiles away.
        page.read_with(cx, |p, _| assert_eq!(p.marked(), None));
        cx.simulate_keystrokes("enter");
        assert!(events.borrow().is_empty());
        cx.simulate_keystrokes("up");
        page.read_with(cx, |p, _| assert_eq!(p.marked().as_deref(), Some("02-feature-lock/product-manager")));
        cx.simulate_keystrokes("enter");
        assert_eq!(*events.borrow(), [OfficeEvent::Open(Open::Stage(StageKind::FeatureLock))]);
    }

    #[gpui_kit::test]
    fn a_double_click_on_the_floor_walks_you_there(cx: &mut TestAppContext) {
        let (page, events, cx) = open(cx, demo::input());
        let double_click = |tile: Tile, cx: &mut VisualTestContext| {
            let position = page.read_with(cx, |p, _| p.window_point(camera::center(tile)));
            let (button, modifiers) = (MouseButton::Left, Modifiers::none());
            cx.simulate_event(MouseDownEvent { button, position, modifiers, click_count: 2, first_mouse: false });
            cx.simulate_event(MouseUpEvent { button, position, modifiers, click_count: 2 });
            cx.run_until_parked();
        };
        let start = page.read_with(cx, |p, _| p.you());
        // A wall tile of Discuss: nothing happens.
        double_click(Tile { x: 2, y: 1 }, cx);
        page.read_with(cx, |p, _| assert_eq!((p.walking(), p.you()), (false, start)));
        // A corridor tile, 10 steps away.
        let goal = Tile { x: 40, y: 17 };
        double_click(goal, cx);
        page.read_with(cx, |p, _| assert!(p.walking()));
        tick(cx, 5000);
        page.read_with(cx, |p, _| assert_eq!((p.walking(), p.you()), (false, goal)));
        assert!(events.borrow().is_empty());
    }
```

- [ ] **Step 2: Run** `CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=3 cargo test -p sdp-app office`. Expected: FAIL (the 2 new tests fail).
- [ ] **Step 3: Implement.**
  - `marked()`: the `hover` person, or else the `focused` person, or else `you::near(self.you, &people)` in `Mode::Map`. `open_focused` opens the `focused` person, or else the person next to "You".
  - `mouse_down` with `e.click_count == 2`: when `open_at` gives nothing and the tile under the pointer is walkable, take `map::path_avoid(self.you, tile, &people_tiles)`. When the path is not empty, set `you_walk = Some((tiles, now))` with `self.you` as the first tile. With reduced motion, set `self.you = tile` at once.
  - `render`: while `you_walk` is set, the place of "You" is `motion::along(&tiles, now - start).0`. When `along` says that the walk is done, set `self.you` to the last tile and clear `you_walk`. A move key also clears `you_walk`.
  - `motion_live` and `walking()` are also true while `you_walk` is set. This walk comes from the person, so it does not break the rule "real data only".
- [ ] **Step 4: Run** the tests again. Expected: PASS.
- [ ] **Step 5: Run the 3 checks of the phase end** and the look check. Expected: no diff, no warning, all tests pass.
- [ ] **Step 6: Commit** `feat: office card next to You and walk with a double click`.

**Phase D done:** the demo screen has the full office: map, list, keys and "You".

---

## Phase E: real data and the entry

Start phase E when milestone 2 tasks A10 to A12 are on the branch `office-view`. The names below are from milestone 2 at commit `85e91a8`: `Engine::{summary, next_steps, stage_view, flow_data, cost_today, limit}`, `sdp_core::{Summary, StageLine, Step, StepAction, RunBrief, RunDot, RunUsage, Level}`, `state::{purpose_label, readout}`, `Workspace::{select, show_run}`. Check each name again after the merge. The code of this phase was not compiled.

Rules for the data (spec §9.7): the office stores no value. 1 engine read gives all values, so the counts, the wait notes and the runs agree with each other. The start time of a run is the same value while the run waits and while it works. A live run has no end time. A run with no agent sends `agent: None`, never `Some("")`. The agent ids in 1 room are unique.

### Task E1: The engine read

**Files:**
- Create: `crates/sdp-agents/src/engine/office.rs`, `crates/sdp-agents/tests/office_data.rs`
- Modify: `crates/sdp-agents/src/engine/mod.rs` (1 line, shared)

**Interfaces:**
- Consumes: `Engine::flow_data`, `cost_today`, the fields `studio`, `library` and `cfg` of `Engine`; `sdp_core::{summary, next_steps, active_stage}`; the thread entries `RunStarted` and `RunEnded`.
- Produces: `sdp_agents::office::{OfficeAgent, OfficeRunData, OfficeData}` and `Engine::office_data(&self, project: &str) -> Result<OfficeData, EngineError>`.

Milestone 2 has no read that gives these 3 things: the emoji and the colour of an agent (`AgentDef` keeps only the name and the description), the end time of a run, and the chat of a run. This task adds them in a new file and changes no milestone 2 type.

- [ ] **Step 1: Add the module.** In `engine/mod.rs` add `pub mod office;` after `mod discuss;`.
- [ ] **Step 2: Write the failing test.** Create `crates/sdp-agents/tests/office_data.rs`:

```rust
//! The office read against the fake CLI: no tokens spent.

use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use sdp_agents::{Engine, EngineConfig, PersonMessage};
use sdp_core::{ModelChoice, ProjectConfig, RunDot, StageKind, StepAction, Track};

const SLUG: &str = "acme-crm";

/// An engine on a temp studio with 1 project. Each run of the fake CLI prints `low.jsonl`, 1 line each 0.3 s.
fn engine(dir: &Path) -> Arc<Engine> {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let studio = dir.join("studio");
    std::fs::create_dir_all(&studio).unwrap();
    let setup: [&[&str]; 4] = [
        &["init", "-q"],
        &["config", "user.name", "Test Person"],
        &["config", "user.email", "test@example.invalid"],
        &["config", "commit.gpgsign", "false"],
    ];
    for args in setup {
        assert!(Command::new("git").arg("-C").arg(&studio).args(args).status().unwrap().success());
    }
    let agents = dir.join("agents");
    std::fs::create_dir_all(&agents).unwrap();
    for a in ProjectConfig::new("x", "y", Track::Fixed).agents.values().flatten() {
        let id = &a.agent;
        let front = format!("name: Agent {id}\ndescription: Plans the work. Then more.\ncolor: purple\nemoji: 🏛️");
        std::fs::write(agents.join(format!("{id}.md")), format!("---\n{front}\n---\nYou are {id}.\n")).unwrap();
    }
    let wrapper = dir.join("claude");
    let script = format!(
        "#!/bin/sh\nexport FAKE_FIXTURE='{}'\nexport FAKE_DELAY=0.3\nexec '{}' \"$@\"\n",
        fixtures.join("claude/low.jsonl").display(),
        fixtures.join("fake-claude.sh").display()
    );
    std::fs::write(&wrapper, script).unwrap();
    assert!(Command::new("chmod").arg("+x").arg(&wrapper).status().unwrap().success());
    let cfg = EngineConfig {
        studio_root: studio,
        agents_dir: agents,
        max_parallel: 4,
        default_model: ModelChoice::Auto,
        purpose_levels: Default::default(),
        claude_program: wrapper,
        run_timeout: Duration::from_secs(20),
        rt: tokio::runtime::Handle::current(),
    };
    let engine = Engine::new(cfg, tokio::sync::mpsc::unbounded_channel().0).unwrap();
    engine.create_project(ProjectConfig::new("Acme CRM", "Acme", Track::Fixed)).unwrap();
    engine
}

async fn eventually(mut check: impl FnMut() -> bool) {
    for _ in 0..200 {
        if check() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("condition not met in 10 s");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_office_read_agrees_with_the_summary_and_the_run_cards() {
    let dir = tempfile::tempdir().unwrap();
    let engine = engine(dir.path());
    let msg = PersonMessage { text: "plan".into(), attachments: vec![], model: None };
    engine.send_message(SLUG, StageKind::Discuss, msg).unwrap();

    // While the review run is live: the run list of the Summary holds the same run.
    let during = engine.office_data(SLUG).unwrap();
    assert_eq!(during.runs.len(), 1);
    let run = &during.runs[0];
    assert!(matches!(run.brief.state, RunDot::Waiting | RunDot::Running));
    assert_eq!(during.summary.runs, [run.brief.clone()]);
    assert_eq!((run.chat.as_str(), run.ended, &run.usage), ("main", None, &None));
    let started = run.started;

    // The agents of Discuss with the values of their files. The lead is first, and no id is there 2 times.
    let (stage, agents) = &during.agents[0];
    assert_eq!(*stage, StageKind::Discuss);
    let roster = ProjectConfig::new("x", "y", Track::Fixed).agents;
    let lead = &roster[StageKind::Discuss.dir_name()][0].agent;
    assert_eq!(&agents[0].id, lead);
    assert_eq!(agents[0].name, format!("Agent {lead}"));
    assert_eq!((agents[0].emoji.as_str(), agents[0].color.as_str()), ("🏛️", "purple"));
    assert_eq!(agents[0].description, "Plans the work. Then more.");
    let mut ids: Vec<&str> = agents.iter().map(|a| a.id.as_str()).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), agents.len());

    // After the run: the same start time, an end time, and a step that waits on the person.
    eventually(|| engine.next_steps(SLUG, StageKind::Discuss).unwrap().iter().any(|s| s.action.waits_on_person()))
        .await;
    let after = engine.office_data(SLUG).unwrap();
    assert_eq!(after.runs[0].started, started);
    assert!(after.runs[0].ended.is_some_and(|end| end >= started));
    assert_eq!(after.summary, engine.summary(SLUG).unwrap());
    assert!(after.summary.runs.is_empty());
    assert_eq!(after.steps[0].0, StageKind::Discuss);
    assert_eq!(after.steps[0].1, engine.next_steps(SLUG, StageKind::Discuss).unwrap());
    assert_eq!(after.steps[0].1[0].action, StepAction::AnswerQuestions);
}
```

- [ ] **Step 3: Run** `CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=3 cargo test -p sdp-agents --test office_data`. Expected: FAIL (it does not compile: `office_data` is not found).
- [ ] **Step 4: Write the read.** Create `engine/office.rs`:

```rust
//! One read for the office page of the app. Each value comes from the reads behind the Summary and the run cards.

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};
use sdp_core::{Level, ProjectConfig, RunBrief, RunUsage, StageKind, Step, Summary, ThreadEntry, active_stage};

use super::{Engine, EngineError};

/// An agent of a stage, with the values of its agent file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfficeAgent {
    pub id: String,
    pub name: String,
    pub description: String,
    pub emoji: String,
    pub color: String,
}

/// A run with the facts that its run card shows.
#[derive(Debug, Clone)]
pub struct OfficeRunData {
    pub brief: RunBrief,
    /// The chat that started the run. "main": the main chat.
    pub chat: String,
    /// The same value while the run waits, while it works and after its end.
    pub started: DateTime<Utc>,
    pub ended: Option<DateTime<Utc>>,
    pub level: Option<Level>,
    pub model: Option<String>,
    pub usage: Option<RunUsage>,
}

#[derive(Debug, Clone)]
pub struct OfficeData {
    /// The value that `Engine::summary` gives, from the same read as the other fields.
    pub summary: Summary,
    /// The next steps of each stage, in stage order.
    pub steps: Vec<(StageKind, Vec<Step>)>,
    /// The agents of each stage, in stage order. The lead is first.
    pub agents: Vec<(StageKind, Vec<OfficeAgent>)>,
    /// Every run of the project, in the order of the Summary.
    pub runs: Vec<OfficeRunData>,
}

/// What the thread entries say about 1 run.
struct Facts {
    started: DateTime<Utc>,
    ended: Option<DateTime<Utc>>,
    chat: Option<String>,
    level: Option<Level>,
    model: Option<String>,
    usage: Option<RunUsage>,
}

impl Engine {
    pub fn office_data(&self, project: &str) -> Result<OfficeData, EngineError> {
        // 1 read of the project, so the counts, the steps and the runs agree with each other.
        let flow = self.flow_data(project)?;
        let input = flow.input();
        let summary = sdp_core::summary(&input, active_stage(&flow.stages), self.cost_today(project)?);
        let steps = StageKind::ALL.into_iter().map(|s| (s, sdp_core::next_steps(s, &input))).collect();
        let agents = StageKind::ALL.into_iter().map(|s| (s, self.office_agents(&flow.cfg, s))).collect();

        // The start and the end of each run, from the entries that the run cards use.
        let mut facts: HashMap<String, Facts> = HashMap::new();
        for stage in StageKind::ALL {
            for entry in self.studio.read_thread(project, stage)? {
                match entry {
                    ThreadEntry::RunStarted { ts, run_id, level, model, chat, .. } => {
                        facts.insert(run_id, Facts { started: ts, ended: None, chat, level, model, usage: None });
                    }
                    ThreadEntry::RunEnded { ts, run_id, model, usage, .. } => {
                        if let Some(f) = facts.get_mut(&run_id) {
                            f.ended = Some(ts);
                            // The model that the CLI reported, or else the model that the app asked for.
                            f.model = model.or(f.model.take());
                            f.usage = usage;
                        }
                    }
                    _ => {}
                }
            }
        }
        // A run that waits for the usage limit has no entry yet. It starts when the limit resets.
        let held_start = flow.limit.as_ref().and_then(|l| l.resets_at).unwrap_or(DateTime::<Utc>::MAX_UTC);
        let runs = flow
            .runs
            .iter()
            .map(|brief| {
                let f = facts.remove(&brief.run_id);
                OfficeRunData {
                    brief: brief.clone(),
                    chat: f.as_ref().and_then(|f| f.chat.clone()).unwrap_or_else(|| "main".to_string()),
                    started: f.as_ref().map_or(held_start, |f| f.started),
                    ended: f.as_ref().and_then(|f| f.ended),
                    level: f.as_ref().and_then(|f| f.level),
                    model: f.as_ref().and_then(|f| f.model.clone()),
                    usage: f.and_then(|f| f.usage),
                }
            })
            .collect();
        Ok(OfficeData { summary, steps, agents, runs })
    }

    /// The agents of a stage in the order of the project file. An id that is there 2 times shows 1 time.
    fn office_agents(&self, cfg: &ProjectConfig, stage: StageKind) -> Vec<OfficeAgent> {
        let mut seen = HashSet::new();
        let refs = cfg.agents.get(stage.dir_name()).into_iter().flatten().filter(|r| seen.insert(r.agent.clone()));
        refs.map(|r| {
            let def = self.library.get(&r.agent);
            // `AgentDef` keeps no emoji and no colour, so this function reads them from the agent file.
            let file = std::fs::read_to_string(self.cfg.agents_dir.join(format!("{}.md", r.agent))).unwrap_or_default();
            OfficeAgent {
                id: r.agent.clone(),
                name: def.map_or_else(|| r.agent.clone(), |d| d.name.clone()),
                description: def.map_or_else(String::new, |d| d.description.clone()),
                emoji: front_value(&file, "emoji"),
                color: front_value(&file, "color"),
            }
        })
        .collect()
    }
}

/// The value of a `key: value` line in the front matter of an agent file, or "".
fn front_value(text: &str, key: &str) -> String {
    let front = text.strip_prefix("---\n").and_then(|rest| rest.split("\n---\n").next()).unwrap_or("");
    let value = front.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(':')).unwrap_or("").trim();
    value.strip_prefix('"').and_then(|v| v.strip_suffix('"')).unwrap_or(value).to_string()
}

#[cfg(test)]
mod tests {
    use super::front_value;

    #[test]
    fn front_value_reads_a_key_of_the_front_matter() {
        let text = "---\nname: Plan Critic\ncolor: \"#dc2626\"\nemoji: 🔍\n---\ncolor: blue\n";
        assert_eq!(front_value(text, "color"), "#dc2626");
        assert_eq!(front_value(text, "emoji"), "🔍");
        assert_eq!(front_value(text, "vibe"), "");
        assert_eq!(front_value("no front matter\ncolor: blue\n", "color"), "");
    }
}
```

- [ ] **Step 5: Run** the test again, and `CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=3 cargo test -p sdp-agents office`. Expected: PASS.
- [ ] **Step 6: Commit** `feat: engine read for the office view`.

### Task E2: The adapter and the 3 source tests

**Files:**
- Create: `crates/sdp-app/src/views/office/adapter.rs`
- Modify: `crates/sdp-app/src/views/office/mod.rs` (add `mod adapter;` and `OfficePage::load`)

**Interfaces:**
- Consumes: `Engine::office_data` (Task E1), `state::{purpose_label, readout}`, `test_util::test_engine` (tests), the fake CLI of the engine tests.
- Produces: `adapter::{office_input(engine: &Engine, project: &str, open_stage: StageKind) -> Result<OfficeInput, EngineError>, local_clock(ms: i64) -> String}`; `OfficePage::load(&mut self, engine: &Engine, project: &str, open_stage: StageKind, cx: &mut Context<Self>) -> Result<(), EngineError>`.

This is the only file of the office view that knows milestone 2 types. A room has a wait note exactly when a next step of its stage has an action for which `StepAction::waits_on_person()` is true. That is the rule behind the count on Home.

- [ ] **Step 1: Write the failing tests.** Create `office/adapter.rs` with this test module, and add `mod adapter;` to `mod.rs`:

```rust
#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;
    use std::time::Duration;

    use sdp_agents::{EngineConfig, PersonMessage};
    use sdp_core::office::{map, scene};
    use sdp_core::{Level, ProjectConfig, RunBrief, RunPurpose, RunUsage, ThreadItem, Track};

    use super::super::card;
    use super::*;
    use crate::test_util::{TestEngine, test_engine};

    const SLUG: &str = "acme-crm";

    /// An engine on a temp studio whose CLI is the fake CLI of the engine tests. Never the real CLI.
    /// Each run prints `low.jsonl`, and waits `delay` seconds after each line.
    fn fake_engine(delay: &str) -> TestEngine {
        let mut t = test_engine();
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../sdp-agents/tests/fixtures");
        let wrapper = t.dir.path().join("claude");
        let script = format!(
            "#!/bin/sh\nexport FAKE_FIXTURE='{}'\nexport FAKE_DELAY={delay}\nexec '{}' \"$@\"\n",
            fixtures.join("claude/low.jsonl").display(),
            fixtures.join("fake-claude.sh").display()
        );
        std::fs::write(&wrapper, script).unwrap();
        std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).unwrap();
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        let cfg = EngineConfig {
            studio_root: t.dir.path().join("studio"),
            agents_dir: t.dir.path().join("agents"),
            max_parallel: 1,
            default_model: sdp_core::ModelChoice::Auto,
            purpose_levels: Default::default(),
            claude_program: wrapper,
            run_timeout: Duration::from_secs(20),
            rt: t._rt.handle().clone(),
        };
        t.engine = Engine::new(cfg, tx).unwrap();
        t._rx = rx;
        t.engine.create_project(ProjectConfig::new("Acme CRM", "Acme", Track::Fixed)).unwrap();
        let msg = PersonMessage { text: "plan".into(), attachments: vec![], model: None };
        t.engine.send_message(SLUG, StageKind::Discuss, msg).unwrap();
        t
    }

    fn eventually(mut check: impl FnMut() -> bool) {
        for _ in 0..200 {
            if check() {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        panic!("condition not met in 10 s");
    }

    fn count(data: &OfficeData, state: RunDot) -> u32 {
        data.summary.runs.iter().filter(|r| r.state == state).count() as u32
    }

    // Source test 1 of spec §9.7.
    #[test]
    fn the_counts_are_the_counts_of_the_summary() {
        let t = fake_engine("0.3");
        // While the review run is live.
        let data = t.engine.office_data(SLUG).unwrap();
        let counts = scene(&to_input(&data, StageKind::Discuss), map::CAPACITY).counts;
        assert_eq!(counts.working + counts.queued, 1);
        assert_eq!((counts.working, counts.queued), (count(&data, RunDot::Running), count(&data, RunDot::Waiting)));
        // After the run.
        eventually(|| t.engine.summary(SLUG).unwrap().runs.is_empty());
        let data = t.engine.office_data(SLUG).unwrap();
        let counts = scene(&to_input(&data, StageKind::Discuss), map::CAPACITY).counts;
        assert_eq!((counts.working, counts.queued), (0, 0));
    }

    // Source test 2 of spec §9.7.
    #[test]
    fn a_room_waits_exactly_when_a_next_step_waits_on_the_person() {
        let t = fake_engine("0");
        let waits = |stage| t.engine.next_steps(SLUG, stage).unwrap().into_iter().find(|s| s.action.waits_on_person());
        // The review asks questions, so Discuss then waits on the person.
        eventually(|| waits(StageKind::Discuss).is_some());
        let data = t.engine.office_data(SLUG).unwrap();
        let input = to_input(&data, StageKind::Discuss);
        for room in &input.rooms {
            let step = waits(room.stage);
            assert_eq!(room.wait.as_ref().map(|w| &w.text), step.as_ref().map(|s| &s.label), "{:?}", room.stage);
        }
        assert_eq!(input.rooms[0].wait.as_ref().map(|w| w.kind), Some(WaitKind::Questions));
        let counts = scene(&input, map::CAPACITY).counts;
        assert_eq!(counts.waiting_stages, 1);
        assert_eq!(counts.waiting_stages as usize, data.summary.waiting_on_you.len());
    }

    // Source test 3 of spec §9.7.
    #[test]
    fn the_label_of_a_run_is_the_text_of_its_run_card() {
        let t = fake_engine("0.3");
        let input = office_input(&t.engine, SLUG, StageKind::Discuss).unwrap();
        // The run cards of the chat get their text from the same function.
        let view = t.engine.stage_view(SLUG, StageKind::Discuss).unwrap();
        let cards = view.thread.iter().filter_map(|item| match item {
            ThreadItem::Run(run) => Some((run.run_id.clone(), purpose_label(&run.purpose))),
            _ => None,
        });
        let labels: Vec<(String, String)> = input.runs.iter().map(|r| (r.id.clone(), r.label.clone())).collect();
        assert_eq!(labels, cards.collect::<Vec<_>>());
        assert_eq!(labels[0].1, "Plan review");
        // A live run has no end, and its start does not change when it ends.
        let live = &input.runs[0];
        assert_eq!((live.ended_at, live.cost_usd, live.duration_ms), (None, None, None));
        assert!(live.agent.as_deref().is_some_and(|a| !a.is_empty()));
        eventually(|| t.engine.summary(SLUG).unwrap().runs.is_empty());
        let after = office_input(&t.engine, SLUG, StageKind::Discuss).unwrap();
        assert_eq!(after.runs[0].started_at, live.started_at);
        assert!(after.runs[0].ended_at.is_some_and(|end| end >= live.started_at));
    }

    #[test]
    fn the_numbers_of_a_run_are_the_numbers_of_its_run_card() {
        let usage = RunUsage { tokens: 0, cost_usd: Some(0.18), duration_ms: 65_000 };
        let (level, model) = (Level::Balanced, "claude-sonnet-5-6-20260301");
        let started = chrono::DateTime::from_timestamp_millis(card_time()).unwrap();
        let brief = RunBrief {
            run_id: "r1".into(),
            stage: StageKind::Discuss,
            agent: "lead".into(),
            purpose: RunPurpose::Score,
            state: RunDot::Done,
        };
        let data = OfficeRunData {
            brief,
            chat: "main".into(),
            started,
            ended: Some(started + chrono::Duration::seconds(65)),
            level: Some(level),
            model: Some(model.into()),
            usage: Some(usage.clone()),
        };
        let run = run(&data);
        let how = format!("{} · {}", run.level.clone().unwrap(), run.model.clone().unwrap());
        assert_eq!(how, readout(Some(level), Some(model), None));

        // The same run on the hover card of its agent.
        let lead = AgentFace {
            id: "lead".into(),
            name: "Lead".into(),
            emoji: String::new(),
            color: String::new(),
            role: String::new(),
        };
        let room = RoomInput {
            stage: StageKind::Discuss,
            status: StageStatus::Active,
            score: None,
            needs: String::new(),
            agents: vec![lead],
            wait: None,
        };
        let input = OfficeInput { rooms: vec![room], runs: vec![run], open_stage: StageKind::Discuss };
        let text = card::card_text(&scene(&input, map::CAPACITY).people[0], card::utc_clock);
        let last = text.lines.last().unwrap();
        assert!(last.ends_with(&readout(None, None, Some(&usage))), "{last}");
        assert_eq!(last, "Plan review · done at 10:42 · 1 min 5 s · $0.18");
    }

    /// 24 Dec 2026 10:41 UTC.
    fn card_time() -> i64 {
        1_798_108_860_000
    }

    #[test]
    fn the_role_is_the_first_sentence_of_the_description() {
        let agent = |description: &str| OfficeAgent {
            id: "a".into(),
            name: "A".into(),
            description: description.into(),
            emoji: String::new(),
            color: String::new(),
        };
        assert_eq!(face(&agent("Designs the screens. Use for UI work.")).role, "Designs the screens.");
        assert_eq!(face(&agent("")).role, "");
    }
}
```

- [ ] **Step 2: Run** `CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=3 cargo test -p sdp-app office`. Expected: FAIL (it does not compile: `to_input` is not found).
- [ ] **Step 3: Write the adapter.** Put this above the tests in `office/adapter.rs`:

```rust
//! The only file of the office view that knows milestone 2 types.
//! It fills the input of the rules from 1 engine read. It stores no value.

use chrono::{DateTime, Local, Utc};
use sdp_agents::office::{OfficeAgent, OfficeData, OfficeRunData};
use sdp_agents::{Engine, EngineError};
use sdp_core::office::{AgentFace, Dot, OfficeInput, OfficeRun, RoomInput, WaitKind, WaitNote};
use sdp_core::{RunDot, StageKind, StageStatus, Step, StepAction};

use crate::state::{purpose_label, readout};

pub fn office_input(engine: &Engine, project: &str, open_stage: StageKind) -> Result<OfficeInput, EngineError> {
    Ok(to_input(&engine.office_data(project)?, open_stage))
}

fn to_input(data: &OfficeData, open_stage: StageKind) -> OfficeInput {
    let rooms = StageKind::ALL.into_iter().map(|stage| {
        // State, score and "Needs" text: the stage line of the Summary, which comes from the gate report.
        let line = data.summary.stages.iter().find(|l| l.stage == stage);
        let steps = data.steps.iter().find(|(s, _)| *s == stage).map_or(&[][..], |(_, steps)| steps.as_slice());
        let agents = data.agents.iter().find(|(s, _)| *s == stage).map_or(&[][..], |(_, a)| a.as_slice());
        RoomInput {
            stage,
            status: line.map_or(StageStatus::NotStarted, |l| l.status),
            score: line.and_then(|l| l.score).map(u32::from),
            needs: line.and_then(|l| l.first_missing.clone()).unwrap_or_default(),
            agents: agents.iter().map(face).collect(),
            // The first next step that only the person can do.
            wait: steps.iter().find(|s| s.action.waits_on_person()).map(wait_note),
        }
    });
    OfficeInput { rooms: rooms.collect(), runs: data.runs.iter().map(run).collect(), open_stage }
}

fn face(a: &OfficeAgent) -> AgentFace {
    let role = a.description.split_inclusive('.').next().unwrap_or("").trim().to_string();
    AgentFace { id: a.id.clone(), name: a.name.clone(), emoji: a.emoji.clone(), color: a.color.clone(), role }
}

fn wait_note(step: &Step) -> WaitNote {
    let kind = match step.action {
        StepAction::AnswerQuestions => WaitKind::Questions,
        StepAction::CheckWebAnswers => WaitKind::WebAnswers,
        StepAction::Lock(_) => WaitKind::Lock,
        StepAction::Pass(_) => WaitKind::Pass,
        StepAction::RetryRun(_) => WaitKind::Retry,
        StepAction::Rescore => WaitKind::Rescore,
        StepAction::OpenStage(_) | StepAction::None => WaitKind::Other,
    };
    WaitNote { kind, text: step.label.clone() }
}

fn run(r: &OfficeRunData) -> OfficeRun {
    let state = match r.brief.state {
        RunDot::Waiting => Dot::Waiting,
        RunDot::Running => Dot::Running,
        RunDot::Done => Dot::Done,
        RunDot::Failed => Dot::Failed,
        RunDot::Cancelled => Dot::Cancelled,
        RunDot::Interrupted => Dot::Interrupted,
    };
    // A live run has no end, no duration and no cost.
    let live = matches!(state, Dot::Waiting | Dot::Running);
    let usage = r.usage.as_ref().filter(|_| !live);
    OfficeRun {
        id: r.brief.run_id.clone(),
        stage: r.brief.stage,
        // A run with no agent sends None, never an empty id.
        agent: Some(r.brief.agent.clone()).filter(|a| !a.is_empty()),
        chat: r.chat.clone(),
        label: purpose_label(&r.brief.purpose),
        state,
        started_at: r.started.timestamp_millis(),
        ended_at: r.ended.filter(|_| !live).map(|t| t.timestamp_millis()),
        // The words of the run card: the level, and the model name without the vendor and the date.
        level: r.level.map(|l| l.as_str().to_string()),
        model: r.model.as_deref().map(|m| readout(None, Some(m), None)),
        cost_usd: usage.and_then(|u| u.cost_usd),
        duration_ms: usage.map(|u| u.duration_ms),
    }
}

/// "10:41" in the time zone of this computer.
pub fn local_clock(ms: i64) -> String {
    let time = DateTime::<Utc>::from_timestamp_millis(ms);
    time.map_or_else(String::new, |t| t.with_timezone(&Local).format("%H:%M").to_string())
}
```

- [ ] **Step 4: Add `load` to the page** in `office/mod.rs`:

```rust
    /// Reads the project from the engine and shows it. The page keeps its scene when the read fails.
    pub fn load(
        &mut self,
        engine: &Engine,
        project: &str,
        open_stage: StageKind,
        cx: &mut Context<Self>,
    ) -> Result<(), EngineError> {
        self.clock = adapter::local_clock;
        self.set_input(adapter::office_input(engine, project, open_stage)?, cx);
        Ok(())
    }
```

- [ ] **Step 5: Run** the tests again. Expected: PASS.
- [ ] **Step 6: Commit** `feat: office adapter with source tests`.

### Task E3: The motion setting

**Files:**
- Modify: `crates/sdp-app/src/views/office/mod.rs`, `crates/sdp-app/src/settings.rs` (1 key, shared)

**Interfaces:**
- Consumes: `OfficePage::set_reduced` (Task B5), `Settings::{new, save_to, load_from}`.
- Produces: `office::Motion { Full, Reduced }`; `Settings.office_motion: Motion`.

The app has no settings screen at this time. So the setting is the key `office_motion = "reduced"` in `settings.toml`. The app shell adds the control "Office motion: Full or Reduced" to its settings page later. The macOS setting "Reduce motion" works without this key.

- [ ] **Step 1: Write the failing test.** Add to the test module of `office/mod.rs`:

```rust
    #[test]
    fn the_motion_setting_is_full_when_the_file_has_no_key() {
        use crate::settings::Settings;
        // A temp folder. Never the settings folder of the owner.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        let mut settings = Settings::new(dir.path().join("studio"));
        assert_eq!(settings.office_motion, Motion::Full);
        settings.office_motion = Motion::Reduced;
        settings.save_to(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("office_motion = \"reduced\""), "{text}");
        assert_eq!(Settings::load_from(&path).unwrap().office_motion, Motion::Reduced);
        // A file of an older version has no key.
        std::fs::write(&path, text.replace("office_motion = \"reduced\"\n", "")).unwrap();
        assert_eq!(Settings::load_from(&path).unwrap().office_motion, Motion::Full);
    }
```

- [ ] **Step 2: Run** `CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=3 cargo test -p sdp-app office`. Expected: FAIL (it does not compile: `Motion` is not found).
- [ ] **Step 3: Implement.** In `office/mod.rs`:

```rust
/// The app setting "Office motion". `Reduced`: no walks and a still dot for a person at work.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Motion {
    #[default]
    Full,
    Reduced,
}
```

In `settings.rs` add the field `#[serde(default)] pub office_motion: crate::views::office::Motion,` to `Settings`, before the field `purpose_levels` (in a TOML file a plain value comes before a table). Add `office_motion: Default::default(),` to `Settings::new`. Change nothing else in that file.

- [ ] **Step 4: Run** the tests again. Expected: PASS.
- [ ] **Step 5: Commit** `feat: office motion setting`.

### Task E4: The entry

**Files:**
- Create: `crates/sdp-app/src/views/office/entry.rs`
- Modify (shared, small): variant (a): the routing file, the sidebar file and the shortcut table of the app shell. Variant (b): `crates/sdp-app/src/views/workspace.rs`, `crates/sdp-app/src/views/header.rs`. Both variants: `crates/sdp-app/src/main.rs` (1 line).

**Interfaces:**
- Consumes: `OfficePage::{load, resume, set_projects, set_reduced}`, `OfficeEvent`, `Workspace::{select, show_run}`, `Settings.office_motion`.
- Produces: the office is a page of the app with the shortcut `cmd-3`. Variant (b): `Workspace.office: Entity<OfficePage>`, `Workspace.show_office: bool`, action `ToggleOffice`, `Workspace::{toggle_office, load_office, on_office_event}`.

Tell the builder of the app shell and the builder of milestone 2 before you edit their files. Use variant (a) when the app shell is on the branch. If it is not, use variant (b).

The office does these things in each variant:
1. When the page comes on the screen: `page.resume()`, then `page.set_projects(…)` and `page.load(&engine, &slug, stage, cx)` with the selected project and stage of the app, then give the focus to `page.focus`. After `resume` the next scene starts no walk and "You" stands in front of the room of the open stage.
2. When engine updates arrive for the selected project while the page is on the screen: `page.load(…)` again. The scene is built again only when the input changed.
3. `OfficeEvent::Open(Open::Stage(stage))`: show the chat of that stage. `OfficeEvent::Open(Open::Run { stage, run_id, .. })`: show the chat of that stage and scroll to the run card (`Workspace::show_run`). The field `chat` is for milestone 2 task B2 (chats); do not use it before that task is on the branch.
4. `OfficeEvent::SelectProject(slug)`: select that project in the app, then do item 1 again. The office stays on the screen.
5. At the start of the app: `page.set_reduced(settings.office_motion == Motion::Reduced, cx)`.
6. While the page is not on the screen, the app does not render it. So it paints nothing and asks for no frames.

**Variant (a): the app shell is on the branch.** Add the page "Office" to the page list of the shell, 1 row "Office" to its sidebar, and `cmd-3` to its shortcut table. The shell owns the `Entity<OfficePage>` and calls the 6 items above from its own routing code. Do not create `entry.rs`. Write the test of Step 1 against the shell: open the page with the shortcut, and assert items 1, 3 and 4.

**Variant (b): the app shell is not on the branch.**

- [ ] **Step 1: Write the failing tests.** Create `office/entry.rs` with this test module, and add `mod entry;` to `office/mod.rs`:

```rust
#[cfg(test)]
mod tests {
    use gpui_kit::*;
    use sdp_agents::EngineUpdate;
    use sdp_core::office::Open;
    use sdp_core::{ProjectConfig, StageKind, Track};

    use super::super::OfficeEvent;
    use crate::test_util::{TestEngine, test_engine};
    use crate::views::workspace::{ToggleOffice, Workspace};

    /// A workspace on a temp studio with the project "acme-crm". Never the real CLI.
    fn workspace(cx: &mut TestAppContext) -> (TestEngine, Entity<Workspace>, &mut VisualTestContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::views::workspace::bind_keys(cx);
            crate::views::office::bind_keys(cx);
        });
        let t = test_engine();
        t.engine.create_project(ProjectConfig::new("Acme CRM", "Acme", Track::Fixed)).unwrap();
        let engine = t.engine.clone();
        let (ws, cx) = cx.add_window_view(|window, cx| Workspace::new(engine, window, cx));
        cx.run_until_parked();
        (t, ws, cx)
    }

    #[gpui_kit::test]
    fn the_shortcut_opens_the_office_with_the_selected_project(cx: &mut TestAppContext) {
        let (_t, ws, cx) = workspace(cx);
        cx.dispatch_action(ToggleOffice);
        let page = ws.read_with(cx, |ws, _| {
            assert!(ws.show_office);
            ws.office.clone()
        });
        page.read_with(cx, |p, _| {
            // The agents of the project sit in their rooms, and nobody works.
            assert!(!p.scene().people.is_empty());
            assert_eq!((p.scene().counts.working, p.scene().counts.queued), (0, 0));
            assert!(!p.walking());
        });
        // The letter keys of the office work now, because the page has the focus.
        cx.simulate_keystrokes("l");
        page.read_with(cx, |p, _| assert_eq!(p.mode(), super::super::Mode::List));
        cx.dispatch_action(ToggleOffice);
        ws.read_with(cx, |ws, _| assert!(!ws.show_office));
    }

    #[gpui_kit::test]
    fn an_open_event_shows_the_chat_of_that_stage(cx: &mut TestAppContext) {
        let (_t, ws, cx) = workspace(cx);
        cx.dispatch_action(ToggleOffice);
        let page = ws.read_with(cx, |ws, _| ws.office.clone());
        page.update(cx, |_, cx| cx.emit(OfficeEvent::Open(Open::Stage(StageKind::FeatureLock))));
        cx.run_until_parked();
        ws.read_with(cx, |ws, _| {
            assert!(!ws.show_office);
            assert_eq!(ws.selected, Some(("acme-crm".to_string(), StageKind::FeatureLock)));
        });
    }

    #[gpui_kit::test]
    fn a_project_change_in_the_office_keeps_the_office_on_the_screen(cx: &mut TestAppContext) {
        let (t, ws, cx) = workspace(cx);
        t.engine.create_project(ProjectConfig::new("Beta", "Beta", Track::Fixed)).unwrap();
        // A test has no update pump, so it gives the update to the workspace itself.
        ws.update(cx, |ws, cx| ws.apply_updates(vec![EngineUpdate::ProjectsChanged], cx));
        cx.dispatch_action(ToggleOffice);
        let page = ws.read_with(cx, |ws, _| ws.office.clone());
        page.update(cx, |_, cx| cx.emit(OfficeEvent::SelectProject("beta".into())));
        cx.run_until_parked();
        ws.read_with(cx, |ws, _| {
            assert!(ws.show_office);
            assert_eq!(ws.selected.as_ref().map(|(slug, _)| slug.as_str()), Some("beta"));
        });
    }
}
```

- [ ] **Step 2: Run** `CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=3 cargo test -p sdp-app office`. Expected: FAIL (it does not compile: `ToggleOffice` is not found).
- [ ] **Step 3: Write the glue in the office folder.** Put this above the tests in `office/entry.rs`:

```rust
//! The office as a part of the workspace, until the app shell has its own navigation.
//! The code is here, so `workspace.rs` gets only a small number of lines.

use gpui_kit::*;
use sdp_core::StageStatus;
use sdp_core::office::Open;

use super::OfficeEvent;
use crate::views::workspace::Workspace;

impl Workspace {
    /// Reads the selected project again and shows it in the office.
    pub(crate) fn load_office(&mut self, cx: &mut Context<Self>) {
        let Some((slug, stage)) = self.selected.clone() else { return };
        let projects = self.projects.iter().map(|p| (p.config.slug.clone(), p.config.name.clone())).collect();
        let engine = self.engine.clone();
        let result = self.office.update(cx, |page, cx| {
            page.set_projects(projects, Some(slug.clone()), cx);
            page.load(&engine, &slug, stage, cx)
        });
        if let Err(e) = result {
            self.notice = Some(format!("Could not read the project for the office: {e}"));
        }
    }

    pub(crate) fn on_office_event(&mut self, event: &OfficeEvent, cx: &mut Context<Self>) {
        let Some((slug, _)) = self.selected.clone() else { return };
        match event {
            // `select` and `show_run` show the chat, so the office goes off the screen.
            OfficeEvent::Open(Open::Stage(stage)) => self.select(slug, *stage, cx),
            OfficeEvent::Open(Open::Run { stage, run_id, .. }) => self.show_run(&slug, *stage, run_id, cx),
            OfficeEvent::SelectProject(next) => {
                // The first stage of the project that is not locked.
                let Some(project) = self.projects.iter().find(|p| p.config.slug == *next) else { return };
                let open = project.stages.iter().find(|(_, state)| state.status != StageStatus::Locked);
                let stage = open.or(project.stages.last()).map(|(kind, _)| *kind);
                let Some(stage) = stage else { return };
                self.select(next.clone(), stage, cx);
                self.show_office = true;
                self.office.update(cx, |page, _| page.resume());
                self.load_office(cx);
            }
        }
        cx.notify();
    }
}
```

- [ ] **Step 4: Edit `workspace.rs`** (shared). Make only these edits:
  1. Add `ToggleOffice` to `actions!`, and `KeyBinding::new("cmd-3", ToggleOffice, None)` to `bind_keys`.
  2. Add the fields `pub office: Entity<OfficePage>` and `pub show_office: bool` to `Workspace`. In `new`: `let office = cx.new(OfficePage::new);`, the value `show_office: false`, and 1 more subscription in `_subs`: `cx.subscribe(&office, |this, _, event: &OfficeEvent, cx| this.on_office_event(event, cx))`.
  3. Add this method. It is in this file because the field `focus` is private:

```rust
    pub fn toggle_office(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_office = !self.show_office && self.selected.is_some();
        if self.show_office {
            // The next scene starts no walk, and "You" stands in front of the open stage.
            self.office.update(cx, |page, _| page.resume());
            self.load_office(cx);
            let focus = self.office.read(cx).focus.clone();
            window.focus(&focus, cx);
        } else {
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }
```

  4. In `render`: `.on_action(cx.listener(|this, _: &ToggleOffice, window, cx| this.toggle_office(window, cx)))`.
  5. In `select` and in `go_to` (the function that `show_run` uses): `self.show_office = false;`. A click on a stage in the sidebar then shows the chat.
  6. In `apply_updates`, after the loop: `if self.show_office && (reload || refresh || steps) { self.load_office(cx); }`. These 3 flags are true for each update that can change the office. Text that an agent streams does not set them.
  7. In `render_main`, after the line `let (slug, stage) = (slug.clone(), *stage);`:

```rust
        if self.show_office {
            let office = div().flex_1().min_h_0().child(self.office.clone());
            return v_flex()
                .size_full()
                .child(render_header(self, &slug, stage, t, cx))
                .child(office)
                .into_any_element();
        }
```

- [ ] **Step 5: Edit `header.rs`** (shared). Add 1 button before the button "Files": `Button::new("office").small().ghost().label("Office").tooltip("Office (⌘3)").on_click(cx.listener(|this, _, window, cx| this.toggle_office(window, cx)))`. The header stays above the office, so the same button goes back to the chat.
- [ ] **Step 6: Edit `main.rs`** (shared). In `start`, after the line that creates `ws`: `ws.read(cx).office.clone().update(cx, |page, cx| page.set_reduced(s.office_motion == views::office::Motion::Reduced, cx));`.
- [ ] **Step 7: Run** the tests again. Expected: PASS.
- [ ] **Step 8: Run the 3 checks of the phase end.** Expected: no diff, no warning, all tests pass.
- [ ] **Step 9: Check by hand** with a test studio, never with `~/Desktop/SDP-studio-root`: open the office with `cmd-3`, start a run in the chat, and see the character go to work when the run starts. Click the character: the chat shows the run card.
- [ ] **Step 10: Commit** `feat: office entry in the top bar with a shortcut`.

**Phase E done:** the office shows the selected project of the app with real data, and the person opens it from the top bar or with `cmd-3`.
