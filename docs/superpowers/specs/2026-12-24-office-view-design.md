# AI-SDP — Office view: Design

Date: 2026-12-24 · Status: approved by the governor in the owner's place (the owner is away; see §8) · Builds on: [milestone 1 design](2026-12-23-engine-and-chat-design.md) ("M1 spec"), [milestone 2 design](2026-12-24-milestone-2-design.md) ("M2 spec") and the app shell design (`2026-12-24-app-shell-design.md`, on branch `claude/app-shell-design-8caf6c` until it lands).

> **Revised on 2026-12-24 at 14:00 by the owner.** The first map (flat shapes) was rejected: "this definitely is not what i want as a UI representation". The owner then decided: "redesign to avoid copyrights. even the sprites." So the map is now pixel art, and all of the art is our own. Section 12 has the new look. Where section 12 and an older section differ, section 12 is right.

## 1. Intent

The owner's first idea for this product had a live office where you see the agents work. Tonight the owner made it a must-have: "make sure to build the interactive agent visualization ui like the UI that gather (virtual office) has. to an extent please."

Gather is a virtual office: a 2D map seen from above, with rooms, desks and small characters that walk. The owner wants that feel for the agents of a project. You open the office, and you see at once who works, who waits, and where something waits on you. You walk or click to an agent to see its work.

"To an extent" means the feel, not every feature. There is no video, no voice, no other people, and no map editor.

The office is a second way to see the same true state. The chats, the Summary and the Home page stay the main tools. Users: the owner alone (phase 1).

## 2. Goals

1. **A 2D office map inside the app**, seen from above. Each of the 6 stages is a room. Rooms sit along a corridor in stage order.
2. **Each agent of a stage is a character** with a desk in the room of that stage. It sits when it has no work. It works at its desk when a run of it is live. A run that waits stands at the door.
3. **Every live run has a character.** When an agent has several runs at once, each further run has a character of its own.
4. **Real data only.** Every character is a real agent of the project or a real run. Every move comes from a real change: a run starts, waits, ends or fails, or the person acts.
5. **Rooms show the stage state**: not started, active, gate passed, locked or stale, with the score or the first missing gate check. When a stage waits on the person, its lead stands at the front of the room with a short note.
6. **Interactive.** Pan, zoom and fit. Hover shows a card with the agent, its state, its work, the level and the model. A click on a character opens that run in its chat. A click on a room name opens that stage.
7. **The person has a character too** ("You"). Arrow keys or W A S D make it walk. Near an agent, the card of that agent shows, and Enter opens it.
8. **A list view** of the same data, for keyboard use, small windows and screen readers.
9. **Calm.** The Quiet look, small motion, reduced motion, and almost no CPU when nothing changes.
10. **Original art.** Our own script draws every room and every character (§12). Nothing is copied from Gather or from the reference projects.

## 3. Non-goals

- Other people in the office, video, voice and text chat between characters.
- A map editor, furniture choices and character styling.
- One office for all projects at once. The office shows the project that is selected in the app.
- A replay of past days, and productivity charts (cycle time, estimate against actual). They come later from the same events.
- The 3D studio of the first brief.
- Sound.
- Actions on a stage from the map (lock, pass, approve, stop, retry). The map opens things; it does not change them.

## 4. Anti-goals (failure even if it works)

- A character moves, types, talks or changes when nothing real happened. No idle walks, no blinking, no invented speech.
- A character that is not a real agent or a real run of this project. A live run that has no character and no "+N" mark.
- A count, a time, a cost, a text or a state on the map that differs from its source in the app (§9.7).
- A character changes its identity, its desk or its work because **another** run ended.
- The map uses CPU while nothing changes, or the chat stutters because the map is open.
- The map looks like a diagram: boxes, circles and labels with no life. It must look like a real office with people in it.
- Art, maps, characters or the name copied from Gather, or code or art copied from `agents-office`, `botoffice` or `pixel-office`. This also holds for art under a free licence (owner, 14:00).
- Something that only the map can do. Every action must also exist in the normal views.
- Text from a plan, a question or an answer drawn on the map. A note on the map is one of a few fixed short labels. Longer text shows only in the hover card and in the list.

## 5. Constraints

- All M1 and M2 constraints stay. GPUI through `gpui-kit = "=1.1.0"`: the map can use only what GPUI draws (fills, borders, rounded corners, paths, text).
- No new dependency in the app. The only image files are the ones that our script `crates/sdp-app/assets/office/make.py` draws. The script reads no other picture.
- The scene comes from pure rules in `sdp-core`, as in the M2 spec §6. The app draws and animates.
- **Files of other builders.** Milestone 2 and the app shell are in work in other sessions. The office view adds new files only, in its own worktree (branch `office-view`): `sdp-core/src/office/`, `sdp-agents/src/engine/office.rs`, `sdp-app/src/views/office/`. It needs 4 small edits in shared files: one `mod` line in each of the 3 crates, 1 settings key, and the entry in the navigation. The builder makes these edits last, after milestone 2 is on `main`, and tells the app shell builder first.
- The scene rules (phase A) use their own plain input types. They need no type of milestone 2, so phase A builds on today's `main`. A thin adapter fills the input from the real app data. It is written after milestone 2 is on `main`.
- Licences of the reference folders (read on 2026-12-24; see [docs/research/2026-12-24-office-references-study.md](../../research/2026-12-24-office-references-study.md)): `agents-office` is PolyForm Noncommercial with extra terms that forbid a rebrand and forbid its use to show another agent system, so ideas only. `botoffice` has no licence file and no source, so ideas only. `pixel-office` is MIT; this design still copies no code and no art from it. None of the 3 is a map seen from above with free walking, so the map, the paths and the art here are our own.
- GPUI facts that this design depends on are in [docs/research/2026-12-24-gpui-facts-for-office-view.md](../../research/2026-12-24-gpui-facts-for-office-view.md): shapes, paths and text can be painted in a custom element; colour emoji draw on macOS; pinch and scroll events exist; there is no scale for painted content, so the view scales its own coordinates; a frame is drawn only when the view asks for it.
- Tests use temp folders and the fake CLI. No test calls the real CLI.
- `CLAUDE.md`: no tool attribution in commits, files or PRs.

## 6. Approaches considered

| | Approach | Trade-off | Result |
|---|---|---|---|
| **1** | **A map drawn by the app in GPUI, from a pure scene.** `sdp-core::office` turns the project state into rooms and people with logical places. The app lays them on a small tile grid, finds walk paths, animates and paints with shapes. | Inside the one window, in the Quiet look, no new dependency, testable rules, sharp at any zoom. The characters are simple shapes, not pixel art. | **Chosen** |
| 2 | A separate game window with a game engine (Bevy), as the M1 spec planned for the 3D studio. | Rich art and 3D are possible. But it is a second window and process, a large dependency, a second look, and far more work than one night. | Not chosen |
| 3 | A web view with the approach of the reference projects (sprites on a canvas in a browser). | Closest to Gather's pixel look. But the app has no web view, the M1 spec chose pure native, and sprite art would have to be made or copied. | Not chosen |
| 4 | No map: only a board of rows for each stage. | Cheapest. It is the list view of this design. But it is not what the owner asked for. | Kept only as the list view |

## 7. Decisions that the owner made and that apply here

1. The office view is a must-have, in the style of Gather, to an extent (tonight).
2. Every motion comes from a real event. No decorative fake activity (first brief; M1 spec §4; M2 spec §4).
3. The look is Quiet: minimal, calm, no cyberpunk feel (M2 spec §7.8).
4. Original code and assets only (first brief, hard constraints).

## 8. Calls made by the governor (owner to check)

1. **2D, inside the app, drawn with shapes.** Not 3D, not pixel art. This fits the Quiet look and can be done tonight. Pixel art or 3D can come later on the same scene rules.
2. **The office shows the project that is selected in the app.** It has no selection of its own. Its project menu changes the app's selection.
3. **An agent's character owns 1 run at a time. Each further run has a character of its own**, with the same look. That character belongs to its run from the start to the end of the run, and it keeps its seat. So no character changes because another run ended.
4. **A run of an agent that has no desk in that room also gets a character of its own** (for example an agent that the person called with `@`). So no live run is hidden.
5. **When a room is full, the rest shows as a "+N" mark**, at the back wall for working runs and at the door for waiting runs. The counts in the top strip count runs, not drawn characters.
6. **A room of a stage that has not started is dim.** It shows no desks in use. A run in such a stage still shows.
7. **Run history shows as small dots over a character**, with the drawn part and the colours of the M2 run dots (6 states). The map has no colour rule of its own for a run state.
8. **"Waits on you" is a place.** When a stage has a next step that needs the person, the lead of that stage stands at the front spot of the room with a short fixed label, for example "Questions" or "Ready to lock". The source is the list of next steps of milestone 2, the same list that the chat and Home use. When the lead is at work, the label is on the name plate of the room and the lead stays at its desk.
9. **The top strip says "2 working · 1 in the queue · 1 stage waits on you".** The third number is the number of rooms with a character at the front. It is not a count of questions.
10. **The person's character is in.** It is what makes the view feel like Gather. It is built last (phase D). If the night is too short, phases A to C ship without it, and the status page says so.
11. **The map only opens things.** It has no Stop, Retry, Lock or Pass. Those stay in the chat and the header, where the person sees the full context.
12. **Named colours of the agent files map to 10 calm hues** of the app. A colour that the app does not know gets a hue from the agent's id. No agent colour is drawn raw, so a bright hex value cannot break the look.
13. **Motion:** a walk is a move along a path at a fixed speed. A change of place takes effect only after it has held for 1 second, and a character finishes its walk before it starts the next one. So a state that lasts a moment does not make a character run around. A working character has the same small turning ring as a running run in the chat. With reduced motion, a character shows in its new place with no walk, and the ring is a still dot. Reduced motion is on when macOS "Reduce motion" is on, or when the app setting says so.
14. **No walk without an event.** When the page opens, when the project changes, and when the page comes back to the screen, every character is drawn at its place with no motion.
15. **A count in the top strip is a button.** A click on "1 stage waits on you" moves the view to that character and puts the focus on it.
16. **No pulse, no wave.** The reference projects use a pulse for "needs you". Here the place and the note are the cue, which is calmer.
17. **The card of a live run shows no cost and no running time.** The cost is known only when the run ends. The start time that the app stores includes the time in the queue, so a timer on the map would differ from the time in the chat. The card shows "started 10:41". The card of an ended run shows the same time and cost as its run card in the chat.
18. **The office is a page** in the app shell's navigation ("Office"), with a shortcut. Until the shell lands, a button in the top bar opens it.

## 9. Design

### 9.1 What the person sees

```
 Acme CRM ▾     Map │ List        2 working · 1 in the queue · 1 stage waits on you       −  Fit  +
┌──────────────────────────────────────────────────────────────────────────────────────────┐
│ ┌ 01 Discuss · active · 72 ─────────────┐ ┌ 02 Feature Lock ───┐ ┌ 03 Prototype ───────┐ │
│ │ [desk]                [desk] ● Product │ │                    │ │                     │ │
│ │ (lead is at the front)        Manager  │ │   not started,     │ │   not started,      │ │
│ │ [desk] ◐ Trend        [desk] ◐ Trend   │ │   dim              │ │   dim               │ │
│ │        Researcher            Researcher│ │                    │ │                     │ │
│ │ ! ● Plan Critic  "Questions"           │ │                    │ │                     │ │
│ └──────────────╥─────────────────────────┘ └─────────╥──────────┘ └──────────╥──────────┘ │
│ ═══ ○ Trend ═══╩═══════ corridor ═══════ ● You ══════╩════════════════════════╩══════════ │
│      Researcher (waits)                                                                   │
│ ┌──────────────╥───────────┐ ┌────────────╥─────────────┐ ┌──────────╥──────────────────┐ │
│ │ 04 Prototype Lock        │ │ 05 Build                 │ │ 06 Ship & Care              │ │
│ └──────────────────────────┘ └──────────────────────────┘ └─────────────────────────────┘ │
└──────────────────────────────────────────────────────────────────────────────────────────┘
```

In this example the critic asked 3 questions. 3 research runs look for answers on the web: 2 run and 1 waits for a free slot. The critic waits for the person at the front of the room.

- **Top strip:** the project menu, `Map | List`, 3 counts, and the zoom buttons.
- **Room:** a floor, walls with a door to the corridor, a name plate with the stage number, the name, the state and the score, desks, and a front spot next to the door. An active room has a light accent floor and an accent name. A locked room has a lock mark and a closed door line. A stale room has the warning tint. A room that has not started is dim.
- **Character:** a round head and a rounded body in the agent's hue, with the agent's emoji on the body (the first 2 letters of the name when the emoji cannot be drawn). The agent's name is under it when the zoom is 100% or more, cut to 16 characters. Up to 5 run dots sit over the head, newest on the right.
- **States of a character:**

  | State | Where | Mark |
  |---|---|---|
  | Idle | at its desk | dim body |
  | In the queue | at a queue spot outside the door | hollow dot |
  | Working | at its desk; a run with a character of its own sits at a free desk or at the back wall | small ring that turns |
  | Waits on you (the lead only) | at the front spot of the room | "!" note in the warning colours with a short label |
  | Last run failed | at its desk | red dot in its run dots (the only red on the map) |

- **Hover card:** emoji and name; the role (first sentence of the agent's description); and 1 of these blocks:
  - a live run: "Working", "In the queue" or "Waits for the usage limit", the label of the run as on its run card ("Research: Billing"), the level and the model when they are known ("balanced · sonnet"), and "started 10:41", or "waits since 10:41" in the queue;
  - no live run: "Idle", and the last run with its result as on its run card ("Plan review · done at 10:42 · 41 s · $0.18", or "Research: Billing · failed at 10:44");
  - waits on you: the full text of the next step ("Answer 3 questions").
  The card ends with "Open".
- **Click:** on a character with a live run, it opens the stage and the chat of that run and scrolls to the run card (the M2 action of a run circle). On any other character, and on a name plate, it opens the stage. The next steps of that stage are in its chat.
- **You:** a character in the ink colour with the label "You". When the page opens, it stands at a door. Keys move it (§9.5). The rules are in §12.

### 9.2 Scene rules (`sdp-core`, new module `office`)

One pure function builds everything that the map and the list show:

```rust
pub fn scene(input: &OfficeInput, cap: Capacity) -> Scene

pub struct OfficeInput { pub rooms: Vec<RoomInput> /* 6, in stage order */, pub runs: Vec<OfficeRun> /* every run of the project, live and ended */ }
pub struct RoomInput { pub stage: StageKind, pub status: StageStatus, pub score: Option<u32>, pub needs: String, pub agents: Vec<AgentFace> /* lead first */, pub wait: Option<WaitNote> }
pub struct AgentFace { pub id: String, pub name: String, pub emoji: String, pub color: String, pub role: String }
pub struct OfficeRun { pub id: String, pub stage: StageKind, pub agent: Option<String>, pub chat: Option<String> /* None is Main */, pub label: String, pub state: Dot,
                       pub started_at: i64, pub ended_at: Option<i64>, pub level: Option<String>, pub model: Option<String>, pub cost_usd: Option<f64>, pub duration_ms: Option<u64> }
pub enum Dot { Waiting, Running, Done, Failed, Cancelled, Interrupted }            // the 6 states of the M2 run dot
pub struct WaitNote { pub kind: WaitKind, pub text: String }                       // the first next step of the stage that needs the person
pub enum WaitKind { Questions, WebAnswers, Lock, Pass, Retry, Rescore, Other }
pub struct Capacity { pub desks: usize, pub extra: usize, pub queue: usize }       // from the map (§9.3)

pub struct Scene { pub rooms: Vec<RoomView>, pub people: Vec<Person>, pub counts: Counts }
pub struct RoomView { pub stage: StageKind, pub status: StageStatus, pub score: Option<u32>, pub needs: String,
                      pub plate_note: Option<&'static str>, pub more_working: u32, pub more_queued: u32, pub held: u32 }
pub struct Person { pub id: String, pub stage: StageKind, pub own_run: bool, pub name: String, pub emoji: String, pub role: String, pub hue: Hue,
                    pub place: Place, pub state: PersonState, pub note: Option<&'static str>, pub wait_text: Option<String>,
                    pub dots: Vec<Dot>, pub live: Option<RunInfo>, pub last: Option<RunInfo>, pub open: Open }
pub enum Place { Desk(usize), Extra(usize), Queue(usize), Front }
pub enum PersonState { Idle, Queued, Working, WaitsOnYou, Failed }
pub enum Open { Run { stage: StageKind, chat: Option<String>, run_id: String }, Stage(StageKind) }
pub struct Counts { pub working: u32, pub queued: u32, pub held: u32, pub waiting_stages: u32 }
```

Rules, each with a unit test:
1. **Rooms.** The scene has 6 rooms, in stage order.
2. **Agent characters.** Each agent of a room whose stage has started gives 1 person with the id `<stage>/<agent id>`. Its desk is its position in the list; the lead has desk 0. A room shows at most `cap.desks` agents; the list view shows all.
3. **Which run belongs to whom.** For each agent of a room, take its runs in that stage in the order of their start (runs with the same start time: in the order of their run ids, so that the order of the input never matters). A run belongs to the agent's own character when that character owns no run that is still live at the start of this run. Every other run is a run with a character of its own. A run of an agent that has no desk in the room, a run with no agent, and a run in a stage that has not started are always runs with a character of their own.
4. **Run characters.** Each live run with a character of its own gives 1 person with the id `<stage>/run/<run id>` and the look of its agent. A run with no agent has the name "Helper" and a neutral hue. The person is in the scene as long as the run is live.
5. **States.** A person whose run is Running is Working. A person whose run is Waiting is Queued. An agent character with no live run is Failed when the newest ended run of that agent in this stage is Failed. If not, it is Idle. A cancelled or interrupted run does not make a character Failed.
6. **Seats.** An agent character is at its own desk when it is Idle, Failed or Working. Each run with a character of its own reserves the lowest free seat at its start and keeps it until it ends. The seats are the desks that no agent has, and then the extra spots. So a character never changes its seat because another run ended. A Working run character sits at its seat.
7. **Queue.** A Queued person stands at `Queue(k)`, in the order of the run starts.
8. **Full rooms.** A Working run with no free seat, and a Queued run past `cap.queue`, give no person. They add 1 to `more_working` or `more_queued` of the room.
9. **Waits on you.** When a room has a `wait` and its lead has no live run, the lead is at `Front` with the state WaitsOnYou, `note` is the fixed label of the kind (Questions → "Questions", WebAnswers → "Answers to check", Lock → "Ready to lock", Pass → "Ready to pass", Retry → "Retry", Rescore → "Score again", Other → "Needs you"), and `wait_text` is the text of the step. When the lead has a live run, or the room has no agent character, the label goes to `plate_note` of the room.
10. **Dots.** An agent character has at most 5 dots: the ended runs of that agent in this stage, oldest first, and then its own live run as the last dot when it has one. When there are more than 5, the oldest ended runs drop out. A run character has only the dot of its run. So no run is drawn 2 times, and a person at work always shows the dot of its live run.
11. **Run facts.** `live` is set for a Working or Queued person: the label, the level, the model and the start time of its run. `last` is set for an agent character with no live run: the newest ended run of that agent in this stage, with its state, end time, duration, cost and model.
12. **Open.** A person with a live run opens that run. Every other person opens its stage.
13. **Counts.** `working` is the number of Running runs in the input. `queued` is the number of Waiting runs, and `held` is how many of them wait for the usage limit. Such a run is not "in the queue": the strip, the tag of the queue, the card and the list say "waits for the usage limit". `waiting_stages` is the number of rooms with a `wait`. They count runs and rooms, never drawn characters.
14. **Stable.** The order of `people` is by stage, then by place. The id of a person never changes with its state. With the same input, `scene` gives the same output.
15. **No time.** The scene does not know the current time, and it gives no duration for a live run.
16. **Nothing from nothing.** With no run in the input, nobody is Working or Queued, and no run character exists.

**Hues.** `office::hue(color, agent_id) -> Hue` maps the colour names of the agent files (blue, green, purple, orange, teal, indigo, amber, red, cyan, violet, yellow, slate, pink, navy, gold) and hex values to 1 of 10 hues. A value that it does not know gets a hue from a hash of the agent id. The colour values of each hue, for light and dark, are in the app (`views/office/hues.rs`). They are calm, and all differ from the failure red.

### 9.3 Map layout and paths (`sdp-core::office::map`)

- A fixed grid of tiles (about 62 by 34). 6 rooms in 2 rows of 3, with a corridor between the rows. Each room is about 18 by 13 tiles with a door of 2 tiles on the corridor side.
- `map::CAPACITY`: each room has 8 desk spots (2 rows of 4), 6 extra spots along the back wall, 4 queue spots in the corridor next to the door, and 1 front spot inside next to the door. `scene` gets this value, so the rules and the map cannot disagree.
- `map::spot(stage, place) -> Tile` gives the tile of a place. `map::more_spot(stage, queued: bool) -> Tile` gives the tile of a "+N" mark. `map::you_spot(stage) -> Tile` gives the corridor tile in front of a room. `map::door(stage) -> Tile`.
- `map::walkable(tile) -> bool`. Walls, desks and plants block. Doors, floors and the corridor do not.
- `map::path(from, to) -> Vec<Tile>`: breadth-first search on the grid, 4 directions. The grid is small, so no cache is needed.
- Tests: rooms do not overlap; every place that `scene` can give within `CAPACITY` has a tile; every spot is walkable and inside its room (queue spots: in the corridor); every spot can be reached from every other spot; a path never crosses a wall; a path from a tile to itself is empty.

Static things (plants, a rug, a board on a wall) are part of the layout. They never move.

### 9.4 Drawing and motion (`sdp-app`, new folder `views/office/`)

- `office/mod.rs`: the page, as its own view entity. It holds the scene, the camera, the position of each person on the map, the hover and focus state, and the mode (`Map` or `List`).
- `office/adapter.rs`: fills `OfficeInput` from the real app data (§9.7). It is the only code of the office that knows types of milestone 2.
- **Updates.** The page reads the data again when the app gets an engine update for the selected project, as the other views do. The engine gets no second update channel. The page builds the scene again only when the input changed, and it draws again only when the scene changed or something moves. An update counts when it names the project of the office, changes the project list, or changes the usage limit. 2 reads of the same project start at least 500 ms apart, and the last update is always read.
- `office/paint.rs`: paints the map in one custom-drawn element: floor, rooms, walls, name plates, desks, static things, people, notes, "+N" marks, the focus ring. It paints only what is inside the visible area. Run dots use the style of the M2 drawn part `run_dots`.
- `office/camera.rs`: zoom from 50% to 250% and an offset. "Fit" shows the whole map with a margin. It turns a window point into a map point and back.
- `office/motion.rs`:
  - A change of place takes effect after it has held for 1 second. Then the person walks: the path from the old tile to the new tile, at 6 tiles each second. A person finishes its walk before the next one starts, and then it goes to its newest place.
  - A run character that appears while the page shows this project walks in from the door of its room. When its run ends, it walks to the door and is removed.
  - On the first scene after the page opens, after a project change, and after the page comes back to the screen, every person is at its place with no walk.
  - While any walk or any working ring is live, the view asks for the next frame. When nothing moves, it asks for nothing.
- `office/hues.rs`: the 10 hues for light and dark.
- `office/card.rs`: the hover card, placed next to the character and kept inside the window.
- `office/list.rs`: the list view (§9.6).
- **Reduced motion** (`cx.reduce_motion()` from macOS, or the setting `office_motion`: system, reduced or full): no walks (the character shows in the new place) and a still dot for Working. The view then asks for no frames at all.
- The office page is its own view entity, so a frame of the map does not render the chat. The builder measures a full office (60 people, 20 walking) inside the app window before the paint code is final.
- Text sizes follow the zoom in a few fixed steps, because each new size makes new glyph images.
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
| Click on a count in the top strip | Move the view to the first such character and put the focus on it |
| `Tab`, `Shift+Tab` | Move the focus ring from person to person, in scene order. The card shows for the focused person. Past the last person, the focus goes through the buttons of the window, and then it comes back to the people. |
| `Enter` | Open the focused person, or the person next to "You" |
| Arrow keys, `W` `A` `S` `D` | "You" walks 1 step. It cannot walk through walls or furniture. The camera keeps "You" on screen. |
| Double click on the floor | "You" walks there along a path |
| `L` | Switch between Map and List |

The letter keys are bound only in the office's own key context, so they never take letters from a text box. When "You" stands next to a person, that person gets the focus ring and its card. "You" moves only when the person moves it.

### 9.6 List view

The same scene as rows, for keyboard use, for a narrow window, and for a screen reader. Rows are real elements with a role and a label (GPUI supports this). The map wrapper also gives each character a name for the screen reader:

```
01 Discuss · active · 72 · Needs: answers to 3 questions
  🧭 Plan Critic         Waits on you · Answer 3 questions
  🔎 Trend Researcher    Working · Research: Billing        balanced · sonnet · started 10:41
  🔎 Trend Researcher    Working · Research: Tax rules      balanced · sonnet · started 10:41
  🔎 Trend Researcher    In the queue · Research: Exports
  📋 Product Manager     Idle · Plan review · done at 10:38 · 52 s · $0.21
02 Feature Lock · not started
```

Rows use the normal list parts of the app. `Enter` opens a row. The list has no cap: it shows every agent and every live run.

### 9.7 Sources of truth

The office stores no value. Each thing that it shows has 1 source, and the adapter reads it from there.

| Shown | Source |
|---|---|
| The runs that work and that wait, and the first 2 counts | The run lists of the M2 Summary (`flow::summary`). A run that the Summary does not list as waiting is not shown as waiting. |
| The note "waits on you", its text, and the third count | The first next step of each stage that has an action for the person (`flow::next_steps`). This is the list behind the chips in the chat and behind the count on Home. |
| State, score and "Needs" text of a room | The gate report of the stage (`flow::gate`) |
| The label of a run | The app's existing `purpose_label`, which the run cards use |
| The colours of the run dots | The M2 drawn part `run_dots` |
| Level, model, end time, duration and cost of a run | The `RunStarted` and `RunEnded` entries of the chat, which the run cards use |
| Start time of a run | The time in the run id. The app makes the id when it makes the run, so the time stays the same while the run waits, works and ends. |
| A run that waits for the usage limit | The held runs of the engine |
| A chat that cannot be read | 1 line at the bottom of the page with the name of the chat. The rest of the office stays. |
| Name, emoji, colour and role of an agent | The agent file |

Tests in the app build one project state and check: the 2 run counts of the scene equal the lengths of the Summary's run lists; a room has a wait note exactly when its next steps hold a step with an action; and the label of a run equals the text on its run card.

### 9.8 Performance

- `scene` runs only when the input changed, never for each frame.
- A frame paints fewer than 1,000 shapes for a full office. The view asks for frames only while something moves.
- Target on the M4: 60 frames each second with 60 people while 20 walk; 0% CPU from the view when nothing moves; no dropped frame in the chat while the office page is not on screen.

### 9.9 Testing

- **`sdp-core`:** each scene rule of §9.2 (16 rules), with these cases by name: 5 runs of 1 agent, then the oldest ends, and no other person changes its id, its seat or its run; a run of an agent with no desk gets a character; a run in a stage that has not started gets a character; a full room gives "+N" and the counts still count every run; the lead at work sends the label to the name plate; an interrupted run does not make a character Failed; no run gives nobody at work. Also the hue map, and every layout and path test of §9.3.
- **`sdp-app`:** the 3 source tests of §9.7. GPUI tests: the page opens and shows a person for a seeded running run; a click on a person sends the open action with the right stage and run; `Tab` and `Enter` do the same; a place change that holds for 1 second starts a walk and the walk ends at the right spot; a place change that goes back within 1 second starts no walk; the first scene after the page opens starts no walk; with reduced motion no frame is asked for; the list view shows the same people as the map; the camera maps a point to the map and back at 50%, 100% and 250%.
- **By hand**, with the dev seed and a scratch HOME, in light and dark: the map next to the Quiet reference, a walk, the card, the list, the keys, and the CPU use when nothing moves.

### 9.10 Phases

Each phase ends with a usable app and its own commits.

| Phase | Content | Can start |
|---|---|---|
| **A: rules** | `office::scene` with its own input types, seats, hues, the map layout and paths, with all tests. New files only. | Now, on `main` |
| **B: map** | The adapter and its source tests. The page, painting, camera (fit, pan, zoom), hover card, click to open, live updates, walks, the working ring, reduced motion. Last task: the entry in the navigation and the setting. | When milestone 2 is on `main` |
| **C: list and keys** | List view, focus ring with `Tab` and `Enter`, the top strip with counts and the project menu. | After B |
| **D: you** | The person's character: keys, walls, camera follow, near-person card, double click to walk. | After C |

Phases A to C are the must-have. Phase D completes the Gather feel.

## 10. Left to the builder

- The exact tile numbers of the layout, the static things and the shape details of a character, within the Quiet tokens.
- The 10 hue values for light and dark, with a contrast check against the room floor.
- How the adapter reads each source of §9.7 from the code of milestone 2 as it landed. If a source is missing there (for example a list of every run of a project, or the action of a next step), the builder adds a read function in `engine/office.rs`, not a change to the rules of milestone 2.
- How the page gets its updates without a second channel in the engine.
- The shortcut that opens the office.

## 11. Later (not built here)

- Task names on the characters of the build stages, when milestone 3 lands. Its runs come through the same adapter, and its "Needs you" tasks come through the next steps.
- A carry effect at Pass (the lead walks a paper to the next room).
- An office for all projects (one floor for each project), a small overview map, and a replay of a day from the events.
- Productivity numbers from the events: cycle time for each stage, estimate against actual, time that agents wait, time that work waits on the person.
- A 3D studio on the same scene rules.

## 12. The look (owner's revision, 14:00)

**Art.** `crates/sdp-app/assets/office/make.py` draws all pictures from code: 6 rooms by day, the same 6 rooms by night, and 6 people. Each person has 10 shirt colours (1 for each hue) and 18 frames: stand, walk in 4 directions, read, sit with the back or the face to the viewer, type. To change the art, change the script and run it. No picture from another project is in the repository.

**Rooms.** The rooms are in 3 rows of 2, in stage order. There is no corridor. Each room has its own furniture that tells what the stage does:

| Stage | Room |
|---|---|
| Discuss | A long meeting table, a wall with notes |
| Feature Lock | Desks, a board with lanes of feature cards, a lock poster, a book shelf |
| Prototype | A bright studio, colour samples, design screens |
| Prototype Lock | A screening room with the prototype on a large screen |
| Build | Server racks, a wall screen with code, 2 screens on each desk |
| Ship & Care | A control room with a rocket behind the window |

The light look shows the day pictures. The dark look shows the night pictures. A room that has not started is dim, unless somebody works in it.

**Places.** 8 desks, 3 extra spots, 4 queue spots and 1 front spot in each room. Every door is in the middle of the building. People walk along the front of the room and through the aisle, not across the furniture. The way is a short list of straight lines (`map::way`); the tile grid and the path search are gone.

**People.** The name of an agent selects 1 of the 6 people, and its colour selects the shirt. So an agent looks the same in each room. A working person types at the desk, or reads when the person has no desk. An idle person sits still.

**Text.** A name tag is under each person. A speech bubble shows real data only: the label of the live run, the fixed "waits on you" label, or "Failed". The people of a queue share 1 tag with the count. The run dots are not on the map; the hover card and the list show them. The emoji of an agent shows in the hover card and in the list.

**Motion.** As in §8.13 and §8.14: every walk has a real cause, and no person walks when the page opens. A change of place starts at once; the wait of 1 second is not built. While people only type, the map draws a new picture 5 to 6 times each second. During a walk it draws each frame. When nobody works or walks, it draws nothing.

**Character of the owner ("You", §8.10).** Without a corridor, "You" walks inside the rooms and between the doors. This is the rule:

- Its floor in each room is the front of the room, the aisle and the lane at the back, and between the rooms the hall in the middle of the building (`map::is_floor`). A walk to another room goes through the doors and the hall (`map::walk`).
- 1 press of a move key is 1 step of 20 map pixels. At furniture or a wall the step is shorter, or "You" stays. A step up or down ends on the lane at the back, so the keys reach it. A move key ends the walk of a double click.
- "You" can pass a person. The queue stands at the door, so people who block would shut "You" in.
- "You" starts at the door of the newest stage with work in it. After that, only the user moves it. It keeps its place when new data comes, on the way back to the page, and after a restart of the engine.
- "You" takes no hover and no click: these go to the person or the name plate at that point. The ring, the texts of the people and the cards are drawn above it.
- The person at 56 map pixels or nearer has the ring and the card after "You" stops, and Enter opens it. A person under the pointer or with the keyboard focus comes first. Escape or a click on the floor takes the card away, until the next step.
- The move keys work on the map only, not in the list and not below the list of the projects.
- With Reduced motion, "You" changes place with no walk.
- `make.py` draws it: a red cap and a shirt in the ink colour, so it looks like none of the agents.
