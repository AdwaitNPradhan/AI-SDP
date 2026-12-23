# AI-SDP — Office view: Design

Date: 2026-12-24 · Status: approved by the governor in the owner's place (the owner is away; see §8) · Builds on: [milestone 1 design](2026-12-23-engine-and-chat-design.md) ("M1 spec"), [milestone 2 design](2026-12-24-milestone-2-design.md) ("M2 spec") and the [app shell design](2026-12-24-app-shell-design.md).

## 1. Intent

The owner's first idea for this product had a live office where you see the agents work. Tonight the owner made it a must-have: "make sure to build the interactive agent visualization ui like the UI that gather (virtual office) has. to an extent please."

Gather is a virtual office: a 2D map seen from above, with rooms, desks and small characters that walk. The owner wants that feel for the agents of a project. You open the office, and you see at once who works, who waits, and who waits on you. You walk or click to an agent to see its work.

"To an extent" means the feel, not every feature. There is no video, no voice, no other people, and no map editor.

The office is a second way to see the same true state. The chats, the Summary and the Home page stay the main tools. Users: the owner alone (phase 1).

## 2. Goals

1. **A 2D office map inside the app**, seen from above. Each of the 6 stages is a room. Rooms sit along a corridor in stage order.
2. **Each agent is a character.** It has a desk in the room of its stage. It sits when it has no work. It works at its desk when a run is live. It waits at the door when its run is in the queue. It stands at the front of the room with a note when something waits on the person.
3. **Real data only.** Every character is a real agent of the project or a real run. Every move comes from a real change: a run starts, ends or fails, a stage passes, or the person acts.
4. **Rooms show the stage state**: not started, active, gate passed, locked or stale, with the score or the first missing gate check.
5. **Interactive.** Pan, zoom and fit. Hover shows a card with the agent, its state, its work, the model, the time and the cost. A click on a character opens that run in its chat. A click on a room name opens that stage.
6. **The person has a character too** ("You"). It stands in front of the room of the stage that is open. Arrow keys or W A S D make it walk. Near an agent, the card of that agent shows, and Enter opens it.
7. **A list view** of the same data for keyboard use and for small windows.
8. **Calm.** The Quiet look, small motion, a setting for reduced motion, and almost no CPU when nothing changes.
9. **Original art.** The app draws every shape itself. Nothing is copied from Gather or from the reference projects.

## 3. Non-goals

- Other people in the office, video, voice and text chat between characters.
- A map editor, furniture choices and character styling.
- One office for all projects at once. The office shows 1 project, with a switch.
- A replay of past days, and productivity charts (cycle time, estimate against actual). They come later from the same events.
- The 3D studio of the first brief.
- Sound.
- Actions on a stage from the map (lock, pass, approve). The map opens things; it does not change them.

## 4. Anti-goals (failure even if it works)

- A character moves, types, talks or changes when nothing real happened. No idle walks, no blinking, no invented speech.
- A character that is not a real agent or a real run of this project.
- A number, a time or a state on the map that differs from the chat, the Summary or the Home page.
- The map uses CPU while nothing changes, or the chat stutters because the map is open.
- The look turns loud: neon, strong shadows, many colours, pixel noise. The office must look like a calm floor plan.
- Art, maps, characters or the name copied from Gather, or code or art copied from `agents-office` or `botoffice`.
- Something that only the map can do. Every action must also exist in the normal views.
- Plan text, question text or an answer shown on the map to someone who only looks at the screen from far away. A bubble shows counts and short labels only.

## 5. Constraints

- All M1 and M2 constraints stay. GPUI through `gpui-kit = "=1.1.0"`: the map can use only what GPUI draws (fills, borders, rounded corners, paths, text).
- No new dependency. No image files for the map: every shape is drawn with the Quiet tokens, so the map is sharp at every zoom and follows light and dark.
- The scene comes from pure rules in `sdp-core`, as in the M2 spec §6. The app draws and animates.
- The view must not need a file that another builder is changing. It is built in its own worktree, from `main` with milestone 2 in it. The entry in the navigation is a few lines, added after the app shell lands.
- Licences of the reference folders (read tonight; note `office-references-study.md` in the shared notes): `agents-office` is PolyForm Noncommercial with extra terms that forbid a rebrand and forbid its use to show another agent system, so ideas only. `botoffice` has no licence file and no source, so ideas only. `pixel-office` is MIT; this design still copies no code and no art from it. None of the 3 is a map seen from above with free walking, so the map, the paths and the art here are our own.
- GPUI facts that this design depends on are in the shared notes (`gpui-facts-for-office-view.md`): shapes, paths and text can be painted in a custom element; colour emoji draw on macOS; pinch and scroll events exist; there is no scale for painted content, so the view scales its own coordinates; a frame is drawn only when the view asks for it.
- Tests use temp folders and the fake CLI. No test calls the real CLI.
- `CLAUDE.md`: no tool attribution in commits, files or PRs.

## 6. Approaches considered

| | Approach | Trade-off | Result |
|---|---|---|---|
| **1** | **A map drawn by the app in GPUI, from a pure scene.** `sdp-core::office` turns the project state into rooms and people with logical places. The app lays them on a small tile grid, finds walk paths, animates and paints with shapes. | Inside the one window, in the Quiet look, no new dependency, testable rules, sharp at any zoom. The characters are simple shapes, not pixel art. | **Chosen** |
| 2 | A separate game window with a game engine (Bevy), as the M1 spec planned for the 3D studio. | Rich art and 3D are possible. But it is a second window and process, a large dependency, a second look, and far more work than one night. | Not chosen |
| 3 | A web view with one of the reference projects' approach (sprites on a canvas in a browser). | Closest to Gather's pixel look. But the app has no web view, the M1 spec chose pure native, and sprite art would have to be made or copied. | Not chosen |
| 4 | No map: only a board of rows for each stage. | Cheapest. It is the list view of this design. But it is not what the owner asked for. | Kept only as the list view |

## 7. Decisions that the owner made and that apply here

1. The office view is a must-have, in the style of Gather, to an extent (tonight).
2. Every motion comes from a real event. No decorative fake activity (first brief; M1 spec §4; M2 spec §4).
3. The look is Quiet: minimal, calm, no cyberpunk feel (M2 spec §7.8).
4. Original code and assets only (first brief, hard constraints).

## 8. Calls made by the governor (owner to check)

1. **2D, inside the app, drawn with shapes.** Not 3D, not pixel art. This fits the Quiet look and can be done tonight. Pixel art or 3D can come later on the same scene rules.
2. **One project at a time.** A switch at the top changes the project.
3. **A character is an agent in a stage.** When one agent has several live runs at once (for example 5 research runs), each further run gets a helper character with the same name. A helper walks in when its run starts and leaves when it ends. At most 8 characters for one agent; the rest is a "+N" mark.
4. **A room of a stage that has not started is empty and dim.** Its agents show when the stage becomes active.
5. **Run history shows as small dots over a character**, the same dots as the M2 runs view (waiting, running, done, failed, cancelled). So "done" and "failed" need no timer and no extra motion.
6. **"Waits on you" is a place.** When a stage has something for the person (open questions, web answers to check, a task that needs you, a lock or pass that is ready), the lead of that stage stands at the front spot of the room with a short note, for example "3 questions" or "Ready to lock". The list comes from the M2 Summary rules, so it cannot differ.
7. **The person's character is in.** It is what makes the view feel like Gather. It is built last (phase D). If the night is too short, phases A to C ship without it, and the status page says so.
8. **The map only opens things.** It has no Stop, Retry, Lock or Pass. Those stay in the chat and the header, where the person sees the full context.
9. **Named colours of the agent files map to 10 calm hues** of the app. A colour that the app does not know gets a hue from the agent's id. No agent colour is drawn raw, so a bright hex value cannot break the look.
10. **Motion:** a walk is a move along a path at a fixed speed. A character finishes its walk before it starts the next one, and then it goes to its newest place, so fast state changes do not make it run around. A working character has the same small turning ring as a running run in the chat. With reduced motion, a character jumps to its new place and the ring is a still dot. Reduced motion is on when macOS "Reduce motion" is on, or when the app setting says so.
12. **A count in the top strip is a button.** A click on "2 wait on you" moves the view to the first character that waits on you and puts the focus on it.
13. **No pulse, no wave.** The reference projects use a pulse for "needs you". Here the place and the note are the cue, which is calmer.
11. **The office is a page** in the app shell's navigation ("Office"), with a shortcut. Until the shell lands, a button in the top bar opens it.

## 9. Design

### 9.1 What the person sees

```
 Acme CRM ▾     Map │ List      3 working · 1 in the queue · 2 wait on you          −  Fit  +
┌──────────────────────────────────────────────────────────────────────────────────────────┐
│ ┌ 01 Discuss · locked · 86 ──┐ ┌ 02 Feature Lock · active ──┐ ┌ 03 Prototype ──────────┐ │
│ │  [desk] ●critic   [desk] ●pm │ │  [desk] ◐planner            │ │   (empty, dim)          │ │
│ │  [desk] ●research [desk]     │ │  [desk] ●prioritizer        │ │                         │ │
│ │                              │ │  !●architect "Ready to lock"│ │                         │ │
│ └────────────╥─────────────────┘ └────────────╥────────────────┘ └───────────╥────────────┘ │
│ ═════════════╩════════════ corridor ══════ ●You ══════════════════════════════╩════════════ │
│ ┌────────────╥─────────────────┐ ┌────────────╥────────────────┐ ┌───────────╥────────────┐ │
│ │ 04 Prototype Lock            │ │ 05 Build                    │ │ 06 Ship & Care          │ │
│ └──────────────────────────────┘ └─────────────────────────────┘ └─────────────────────────┘ │
└──────────────────────────────────────────────────────────────────────────────────────────┘
```

- **Top strip:** the project switch, `Map | List`, 3 counts, and the zoom buttons. The counts come from the same rules as the Summary.
- **Room:** a floor, walls with a door to the corridor, a name plate with the stage number, the name, the state and the score, desks, and a front spot next to the door. An active room has a light accent floor and an accent name. A locked room has a lock mark and a closed door line. A stale room has the warning tint. A room that has not started is dim.
- **Character:** a round head and a rounded body in the agent's hue, with the agent's emoji on the body (2 letters when the emoji cannot be drawn). The short name is under it when the zoom is 100% or more, or on hover. Up to 5 run dots sit over the head, newest on the right.
- **States of a character:**

  | State | Where | Mark |
  |---|---|---|
  | Idle | at its desk | dim body |
  | In the queue | at a queue spot outside the door | hollow dot |
  | Working | at its desk | small ring that turns |
  | Waits on you | at the front spot of the room | "!" note in the warning colours with a short label |
  | Last run failed | at its desk | red dot (the only red) |

- **Hover card:** emoji and name; the role (first sentence of the agent's description); the state in words ("Working for 2 m 14 s", "In the queue", "Waits on you: 3 questions", "Done at 10:42", "Failed: no reply"); the work (purpose and its subject: the feature, the question id or the task); "balanced · sonnet"; the cost so far; and "Open".
- **Click:** on a character, it opens the stage and the chat of its newest run and scrolls to the run card (the M2 action of a run circle). On a character that waits on you, it opens the thing that waits (the question cards, the task, or the stage header). On a name plate, it opens the stage.
- **You:** a character in the ink colour with the label "You". It stands in the corridor in front of the room of the stage that is open in the app. Keys move it (§9.5).

### 9.2 Scene rules (`sdp-core`, new module `office`)

One pure function builds everything that the map and the list show:

```rust
pub fn scene(input: &OfficeInput) -> Scene
pub struct OfficeInput<'a> { /* project config with the agents of each stage; the face of each agent (name, short name, emoji, colour, description); the state and gate report of each stage; every run of the project that the engine knows (id, stage, agent, purpose, subject, state as the M2 `RunDot`, start and end time, level, model, cost); the "waiting on you" items of the M2 Summary; the stage that is open */ }
pub struct Scene { pub rooms: Vec<RoomView>, pub people: Vec<Person>, pub counts: Counts }
pub struct RoomView { pub stage: StageKind, pub status: StageStatus, pub score: Option<u32>, pub note: String /* first missing gate check, or "" */ }
pub struct Person { pub id: String, pub stage: StageKind, pub agent: String, pub name: String, pub short: String, pub emoji: String, pub hue: Hue, pub place: Place, pub state: PersonState, pub note: Option<String>, pub dots: Vec<RunDot>, pub work: Option<Work>, pub open: Open }
pub enum Place { Desk(usize), Queue(usize), Front, Extra(usize) }
pub enum PersonState { Idle, Queued, Working, WaitsOnYou, Failed }
pub enum Open { Run { stage, chat, run_id }, Waiting { stage, item }, Stage(StageKind) }
```

Rules, each with a unit test:
1. A stage with status NotStarted gives a room and no people.
2. Each agent of a started stage gives 1 person with a stable id (`<stage>/<agent>`) at `Desk(i)`, where `i` is its position in the stage's agent list. The lead has desk 0.
3. The live runs of an agent (waiting or running), oldest first: the first belongs to the agent's own person. Each further run gives a helper with the id `<stage>/<agent>#<n>` at the next free desk, or at `Extra(k)` when the desks are full. More than 8 people for one agent are not made; the last one gets the note "+N".
4. A person with a running run is Working at its desk. A person whose only live run waits is Queued at `Queue(k)`.
5. A person with no live run whose newest run failed, was interrupted or was cancelled by a limit is Failed. Any other person with no live run is Idle.
6. For each stage with "waiting on you" items, the lead moves to `Front` with a note, unless the lead is Working. Then the first agent that is not Working takes the place. If all work, the note sits on the name plate. The note is a count and a short label from a fixed list ("3 questions", "2 answers to check", "1 task needs you", "Ready to lock", "Ready to pass").
7. `dots` holds the states of the agent's last 5 runs, oldest first. A helper has only the dot of its own run.
8. `work` is set for Working and Queued people: purpose label, subject, level, model, start time, cost. The purpose label comes from one function `office::purpose_label`, which has a plain text for every `RunPurpose` and a fallback for a purpose that it does not know. So a later milestone that adds a purpose cannot break the view.
9. `counts` = people Working, people Queued, and the number of "waiting on you" items. They must equal the numbers of the M2 Summary for the same input; a test checks this.
10. The order of `people` is stable: by stage, then by place. A state change never changes the id of a person.
11. The scene has no time of its own. A text such as "for 2 m 14 s" is made by the app from the start time.

**Hues.** `office::hue(colour, agent_id) -> Hue` maps the colour names of the agent files (blue, green, purple, orange, teal, indigo, amber, red, cyan, violet, yellow, slate, pink, navy, gold) and hex values to 10 hues. A value that it does not know gets a hue from a hash of the agent id. Each hue has a light and a dark token pair in `theme.rs`, all calm and all different from the failure red.

### 9.3 Map layout and paths (`sdp-core::office::map`)

- A fixed grid of tiles (about 62 by 34). 6 rooms in 2 rows of 3, with a corridor between the rows. Each room is about 18 by 13 tiles with a door of 2 tiles on the corridor side.
- Each room has 8 desk spots (2 rows of 4), 1 front spot inside next to the door, 4 queue spots in the corridor next to the door, and 6 extra spots along the back wall.
- `map::spot(stage, place) -> Tile` gives the tile of a logical place. `map::you_spot(stage) -> Tile` gives the corridor tile in front of a room.
- `map::walkable(tile) -> bool`. Walls, desks and plants block. Doors, floors and the corridor do not.
- `map::path(from, to) -> Vec<Tile>`: breadth-first search on the grid, 4 directions. The grid is small, so no cache is needed.
- Tests: rooms do not overlap; every spot is walkable and inside its room (queue spots: in the corridor); every spot can be reached from every other spot; a path never crosses a wall; a path from a tile to itself is empty.

Static things (plants, a rug, a board on a wall) are part of the layout. They never move.

### 9.4 Drawing and motion (`sdp-app`, new folder `views/office/`)

- `office/mod.rs`: the page. It holds the scene, the camera, the position of each person on the map, the hover and focus state, and the mode (`Map` or `List`). It builds the `OfficeInput` from the same app state and engine calls that the Summary uses, and it calls `scene` again on each engine update for this project.
- `office/paint.rs`: paints the map in one custom-drawn element: floor, rooms, walls, name plates, desks, static things, people, notes, the focus ring. It paints only what is inside the visible area.
- `office/camera.rs`: zoom from 50% to 250% and an offset. "Fit" shows the whole map with a margin. It turns a window point into a map point and back.
- `office/motion.rs`: when the place of a person changes, it gets a walk: the path from the old tile to the new tile, at 6 tiles each second. A new person walks in from the door of its room. A helper that ends walks to the door and is removed. While any walk or any working ring is live, the view asks for the next frame. When nothing moves, it asks for nothing.
- `office/card.rs`: the hover card, placed next to the character and kept inside the window.
- `office/list.rs`: the list view (§9.6).
- **Reduced motion** (`cx.reduce_motion()` from macOS, or the app setting "Office motion: Full or Reduced"): no walks (the character shows in the new place) and a still dot for Working. The view then asks for no frames at all.
- The office page is its own view entity, so a frame of the map does not render the chat. The builder measures a full office (60 people, 20 walking) inside the app window before the paint code is final.
- Text sizes follow the zoom in a few fixed steps, because each new size makes new glyph images.
- The ring of a Working person turns at the same speed as the M2 run ring.
- The map is not painted when the page is not on screen, so it costs nothing then.

### 9.5 Input

| Input | Effect |
|---|---|
| Drag with the mouse, or scroll with 2 fingers | Pan |
| Pinch, scroll with Cmd held, the `−` `+` buttons, or the keys `-` `=` | Zoom around the pointer |
| `0` or "Fit" | Fit the map |
| Hover on a character | Card |
| Click on a character | Open (§9.1) |
| Click on a name plate | Open the stage |
| `Tab`, `Shift+Tab` | Move the focus ring from person to person, in scene order. The card shows for the focused person. |
| `Enter` | Open the focused person, or the person next to "You" |
| Arrow keys, `W` `A` `S` `D` | "You" walks 1 tile. It cannot walk through walls, desks or people. The camera keeps "You" on screen. |
| Double click on the floor | "You" walks there along a path |
| `L` | Switch between Map and List |

The letter keys are bound only in the office's own key context, so they never take letters from a text box. When "You" is within 2 tiles of a person, that person gets the focus ring and its card. When the person opens another stage in the app, "You" walks to the front of that room.

### 9.6 List view

The same scene as rows, for keyboard use, for a narrow window, and for a screen reader. Rows are real elements with a role and a label (GPUI supports this). The map wrapper also gives each character a name for the screen reader:

```
01 Discuss · locked · 86
  🧭 Plan critic          Idle                          ● ● ●
  🔎 Trend researcher     Working · research: Billing   balanced · sonnet · 2 m 14 s
02 Feature Lock · active · Needs: size for 1 of 4 features
  📋 Senior PM            Waits on you · Ready to lock
```

Rows use the normal list parts of the app. `Enter` opens a row.

### 9.7 Counts and truth

The top strip, each note and each card read from the scene, and the scene reads from the same engine data as the Summary and the run cards. No value is stored by the office view. A test builds one project state and checks that the Summary and the scene give the same counts.

### 9.8 Performance

- `scene` runs only on an engine update for the shown project, never for each frame.
- A frame paints fewer than 1,000 shapes for a full office. The view asks for frames only while something moves.
- Target on the M4: 60 frames each second with 60 people while 20 walk; 0% CPU from the view when nothing moves; no dropped frame in the chat while the office page is not on screen.

### 9.9 Testing

- **`sdp-core`:** each scene rule of §9.2 (11 rules), the hue map, `purpose_label` for every purpose, and every layout and path test of §9.3.
- **`sdp-app`:** GPUI tests: the page opens and shows a person for a seeded running run; a click on a person sends the open action with the right stage and run; `Tab` and `Enter` do the same; a state change starts a walk and the walk ends at the right spot; with reduced motion no frame is asked for; the list view shows the same people as the map; the camera maps a point to the map and back at 50%, 100% and 250%.
- **By hand**, with the dev seed and a scratch HOME, in light and dark: the map next to the Quiet reference, a walk, the card, the list, the keys, and the CPU use when nothing moves.

### 9.10 Phases

Each phase ends with a usable app and its own commits.

| Phase | Content |
|---|---|
| **A: rules** | `office::scene`, hues, `purpose_label`, the map layout and paths, with all tests. |
| **B: map** | The page and its entry, painting, camera (fit, pan, zoom), hover card, click to open, live updates, walks, the working ring, reduced motion. |
| **C: list and keys** | List view, focus ring with `Tab` and `Enter`, the top strip with counts and the project switch. |
| **D: you** | The person's character: keys, walls, camera follow, near-person card, double click to walk, and the walk to the room of the open stage. |

Phases A to C are the must-have. Phase D completes the Gather feel.

## 10. Left to the builder

- The exact tile numbers of the layout, the static things and the shape details of a character, within the Quiet tokens.
- The 10 hue values for light and dark, with a contrast check against the room floor.
- How the page reads the runs of a project from the engine (the same source as the M2 Summary and run circles).
- The shortcut that opens the office.

## 11. Later (not built here)

- Task names on the characters of the build stages, when milestone 3 lands (one new text in `purpose_label` and the subject of the run).
- A carry effect at Pass (the lead walks a paper to the next room).
- An office for all projects (one floor for each project), a small overview map, and a replay of a day from the events.
- Productivity numbers from the events: cycle time for each stage, estimate against actual, time that agents wait, time that work waits on the person.
- Pixel art or a 3D studio on the same scene rules.
