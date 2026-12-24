//! The office view: a map of the 6 stages with a character for each agent and each live run.

mod adapter;
mod art;
pub mod camera;
mod card;
#[cfg(any(test, feature = "dev-seed"))]
pub mod demo;
mod list;
mod paint;
mod walk;
mod you;

use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Disableable as _, Selectable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sdp_agents::{Engine, EngineError};
use sdp_core::office::{Capacity, Counts, Dot, OfficeInput, Open, Person, PersonState, Scene, map, scene};
use sdp_core::{RunDot, StageKind, StageStatus};

use crate::shell::actions::CloseSheet;
use crate::shell::prefs::OfficeMotion;
use crate::shell::store::SettingsStore;
use crate::theme::Tokens;
use crate::views::parts::run_dot;
use art::Art;
use camera::Camera;
use list::ListRow;
use walk::Walkers;
use you::You;

/// The key context of the page. Every office key is bound in this context only.
pub const CONTEXT: &str = "Office";

/// The widest that a row of the list gets. The list stands in the middle of the page.
const LIST_WIDTH: Pixels = px(960.0);

/// What the page asks the app to do. The page opens nothing itself.
#[derive(Debug, Clone, PartialEq)]
pub enum OfficeEvent {
    Open(Open),
    SelectProject(String),
}

actions!(
    office,
    [ZoomIn, ZoomOut, Fit, FocusNext, FocusPrev, OpenFocused, ToggleList, WalkUp, WalkDown, WalkLeft, WalkRight]
);

/// How the page shows the office.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Map,
    List,
}

/// Each office key is bound in the "Office" context only, so a text input keeps its keys.
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("=", ZoomIn, Some(CONTEXT)),
        KeyBinding::new("-", ZoomOut, Some(CONTEXT)),
        KeyBinding::new("0", Fit, Some(CONTEXT)),
        // The component library binds `tab` in its root context. This context is deeper, so it wins in the page.
        KeyBinding::new("tab", FocusNext, Some(CONTEXT)),
        KeyBinding::new("shift-tab", FocusPrev, Some(CONTEXT)),
        KeyBinding::new("enter", OpenFocused, Some(CONTEXT)),
        KeyBinding::new("l", ToggleList, Some(CONTEXT)),
        KeyBinding::new("up", WalkUp, Some(CONTEXT)),
        KeyBinding::new("w", WalkUp, Some(CONTEXT)),
        KeyBinding::new("down", WalkDown, Some(CONTEXT)),
        KeyBinding::new("s", WalkDown, Some(CONTEXT)),
        KeyBinding::new("left", WalkLeft, Some(CONTEXT)),
        KeyBinding::new("a", WalkLeft, Some(CONTEXT)),
        KeyBinding::new("right", WalkRight, Some(CONTEXT)),
        KeyBinding::new("d", WalkRight, Some(CONTEXT)),
    ]);
}

/// "2 in the queue · 1 waits for the usage limit". `held` of the `total` runs wait for the limit.
fn queue_text(total: u32, held: u32) -> String {
    let limit = format!("{held} {} for the usage limit", if held == 1 { "waits" } else { "wait" });
    match total.saturating_sub(held) {
        _ if held == 0 => format!("{total} in the queue"),
        0 => limit,
        queue => format!("{queue} in the queue · {limit}"),
    }
}

/// The 3 texts of the top strip: "2 working", "1 in the queue", "1 stage waits on you".
pub fn count_texts(c: Counts) -> [String; 3] {
    let waits = match c.waiting_stages {
        1 => "1 stage waits on you".to_string(),
        n => format!("{n} stages wait on you"),
    };
    [format!("{} working", c.working), queue_text(c.queued, c.held), waits]
}

/// The 3 counts of the top strip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CountKind {
    Working,
    Queued,
    Waits,
}

/// 1 step of a zoom key.
const ZOOM_STEP: f32 = 1.25;
/// The pointer moved more than this distance between down and up: a drag, not a click.
const DRAG_START: f32 = 4.0;

struct Drag {
    from: Point<Pixels>,
    last: Point<Pixels>,
    moved: bool,
}

/// The time between the starts of 2 reads of the same project.
const READ_PAUSE: Duration = Duration::from_millis(500);
/// A longer pause of the animation clock during a walk: the page was not on the screen.
const PAUSE: Duration = Duration::from_secs(1);
/// The time between 2 pictures while people only type or read. A walk uses each frame of the screen.
const CALM: Duration = Duration::from_millis(180);

/// What a new workspace takes over from the office of the one before.
pub struct Kept {
    project: Option<String>,
    mode: Mode,
    /// None: the page was not on the screen yet, so the camera fits the map.
    camera: Option<Camera>,
    /// The project and the place of "You".
    you: Option<(String, (f32, f32))>,
}

pub struct OfficePage {
    input: Option<OfficeInput>,
    mode: Mode,
    scene: Scene,
    /// The scene with no cap, for the list: every agent and every live run.
    full: Scene,
    /// The rows of the list, 1 for each person of `full`.
    rows: Vec<ListRow>,
    /// The names for a screen reader, 1 for each person of `scene`. A room with many agents has other people
    /// on the map than in the list.
    map_rows: Vec<ListRow>,
    list_scroll: ScrollHandle,
    /// The slug and the name of each project of the app, and the slug of the open project.
    projects: Vec<(String, String)>,
    project: Option<String>,
    /// The project that the page must show. The picture is of another one until a read of it works.
    wanted: Option<String>,
    /// The read of the wanted project and the pause after it. Without the task, its result goes away.
    reading: Option<Task<()>>,
    /// Something changed during the read or the pause: 1 more read follows.
    again: bool,
    /// What the last read could not read.
    error: Option<String>,
    menu_open: bool,
    walkers: Walkers,
    you: You,
    /// The project and the place of "You" from before a restart, until the first data.
    you_was: Option<(String, (f32, f32))>,
    art: Art,
    /// The next data is the first since the page came on the screen, so it starts no walk.
    fresh: bool,
    /// The start of the animation clock, and the time of the last frame.
    clock: Option<(Instant, Instant)>,
    /// Waits for the next picture of people who type or read.
    calm: Option<Task<()>>,
    camera: Camera,
    /// The bounds of the map area in the window. Prepaint sets it.
    view: Bounds<Pixels>,
    /// True until the first layout. Then the camera fits the map.
    fit_pending: bool,
    /// The place of the pointer on the map. The keys take it away, until the pointer moves again.
    pointer: Option<Point<Pixels>>,
    /// The id of the person under the pointer. Each render finds it again, because people and the map move.
    hover: Option<String>,
    /// The id of the person with the keyboard focus.
    focused: Option<String>,
    drag: Option<Drag>,
    /// Gives the text of a time for the card.
    clock_text: fn(i64) -> String,
    #[cfg(test)]
    pub reads: usize,
    /// How many times the scene was built.
    builds: usize,
    /// The number of shapes of the last paint.
    shapes: usize,
    pub(crate) focus: FocusHandle,
}

impl EventEmitter<OfficeEvent> for OfficePage {}

impl OfficePage {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let empty = OfficeInput { rooms: vec![], runs: vec![] };
        OfficePage {
            input: None,
            mode: Mode::Map,
            scene: scene(&empty, map::CAPACITY),
            full: scene(&empty, Capacity::NO_LIMIT),
            rows: Vec::new(),
            map_rows: Vec::new(),
            list_scroll: ScrollHandle::new(),
            projects: Vec::new(),
            project: None,
            wanted: None,
            reading: None,
            again: false,
            error: None,
            menu_open: false,
            walkers: Walkers::default(),
            you: You::default(),
            you_was: None,
            art: Art::default(),
            fresh: true,
            clock: None,
            calm: None,
            camera: Camera { zoom: 1.0, x: 0.0, y: 0.0 },
            view: Bounds::default(),
            fit_pending: true,
            pointer: None,
            hover: None,
            focused: None,
            drag: None,
            clock_text: card::utc_clock,
            #[cfg(test)]
            reads: 0,
            builds: 0,
            shapes: 0,
            focus: cx.focus_handle().tab_stop(true),
        }
    }

    /// The project of the page, also when it cannot be read.
    pub fn project(&self) -> Option<&str> {
        self.wanted.as_deref().or(self.shown_project())
    }

    pub fn keep(&self) -> Kept {
        let camera = (!self.fit_pending).then_some(self.camera);
        Kept {
            project: self.project().map(str::to_string),
            mode: self.mode,
            camera,
            you: self.project.clone().map(|project| (project, self.you.goal())).or(self.you_was.clone()),
        }
    }

    pub fn restore(&mut self, kept: Kept) {
        (self.wanted, self.mode, self.fit_pending) = (kept.project, kept.mode, kept.camera.is_none());
        self.camera = kept.camera.unwrap_or(self.camera);
        self.you_was = kept.you;
    }

    /// The project of the picture.
    pub fn shown_project(&self) -> Option<&str> {
        self.project.as_deref()
    }

    /// Reads a project off the UI thread and shows it. The same project again waits for the pause.
    pub fn load(&mut self, engine: Arc<Engine>, project: String, cx: &mut Context<Self>) {
        if self.reading.is_some() && self.wanted.as_ref() == Some(&project) {
            self.again = true;
            return;
        }
        #[cfg(test)]
        {
            self.reads += 1;
        }
        self.clock_text = adapter::local_clock;
        self.again = false;
        let (reader, slug) = (engine.clone(), project.clone());
        let read = cx.background_spawn(async move {
            reader.office(&slug).map(|data| (adapter::to_input(&data), adapter::broken_line(&data.broken)))
        });
        let pause = cx.background_executor().timer(READ_PAUSE);
        self.wanted = Some(project.clone());
        self.reading = Some(cx.spawn(async move |page, cx| {
            let read = read.await;
            // When the page is gone, there is nothing to show.
            let _ = page.update(cx, |page, cx| page.take(&project, read, cx));
            pause.await;
            let _ = page.update(cx, |page, cx| {
                page.reading = None;
                if page.again {
                    page.load(engine, project, cx);
                }
            });
        }));
    }

    /// The data comes with a line about the chats that are not in it.
    fn take(
        &mut self,
        project: &str,
        read: Result<(OfficeInput, Option<String>), EngineError>,
        cx: &mut Context<Self>,
    ) {
        match read {
            Ok((input, broken)) => {
                self.error = broken;
                self.set_input(project, input, cx);
            }
            // The picture of before stays.
            Err(e) => self.error = Some(read_error(project, &e.to_string())),
        }
        cx.notify();
    }

    /// Takes the slug and the data of the project. The scene is built again only when 1 of them changed.
    pub fn set_input(&mut self, project: &str, input: OfficeInput, cx: &mut Context<Self>) {
        let new_project = self.project.as_deref() != Some(project);
        let fresh = std::mem::take(&mut self.fresh);
        if !new_project && self.input.as_ref() == Some(&input) {
            return;
        }
        self.scene = scene(&input, map::CAPACITY);
        self.full = scene(&input, Capacity::NO_LIMIT);
        self.rows = list::list_rows(&self.full, self.clock_text);
        self.map_rows = list::list_rows(&self.scene, self.clock_text);
        self.wake(cx);
        // The people of a new project, and of the first picture, are in their places. Later people come in
        // through the door.
        let still = new_project || fresh || self.clock.is_none() || reduced(cx);
        self.walkers.update(&self.scene.people, still);
        self.project = Some(project.to_string());
        if new_project {
            self.focused = None;
            // At the door of the newest stage with work in it.
            let open = input.rooms.iter().rev().find(|r| r.status != StageStatus::NotStarted);
            let door = map::front_door(open.map_or(StageKind::Discuss, |r| r.stage));
            let was = self.you_was.take().filter(|(of, _)| of == project);
            self.you = You::stand(was.map_or(door, |(_, at)| at));
        }
        self.drop_lost_focus();
        self.builds += 1;
        self.input = Some(input);
        cx.notify();
    }

    /// Before a walk starts. A quiet office draws nothing, and that is not a pause of the walks that start now.
    fn wake(&mut self, cx: &App) {
        let now = cx.background_executor().now();
        if let Some((_, last)) = &mut self.clock {
            if now.duration_since(*last) > PAUSE {
                self.walkers.settle();
                self.you.advance(f32::INFINITY);
            }
            *last = now;
        }
    }

    /// The person goes to another page. The project, the mode and the camera stay for the way back.
    pub fn hidden(&mut self) {
        self.fresh = true;
        self.clock = None;
        self.walkers.settle();
        self.you.advance(f32::INFINITY);
        self.you.looks = false;
        self.calm = None;
        self.pointer = None;
        self.drag = None;
        self.menu_open = false;
        // The page reads again when it comes back.
        self.reading = None;
    }

    #[cfg(test)]
    pub fn scene(&self) -> &Scene {
        &self.scene
    }

    /// Takes the projects of the app as (slug, name), for the project menu. `set_input` says which 1 is open.
    /// The page never selects a project itself: it sends `OfficeEvent::SelectProject`.
    pub fn set_projects(&mut self, projects: Vec<(String, String)>, cx: &mut Context<Self>) {
        self.projects = projects;
        cx.notify();
    }

    #[cfg(test)]
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Somebody walks.
    #[cfg(test)]
    pub fn moving(&self) -> bool {
        self.walkers.moving()
    }

    #[cfg(test)]
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Where "You" goes or stands.
    #[cfg(test)]
    pub fn you(&self) -> (f32, f32) {
        self.you.goal()
    }

    #[cfg(test)]
    pub fn camera(&self) -> Camera {
        self.camera
    }

    /// The window point of a map point.
    pub(crate) fn window_point(&self, map_point: (f32, f32)) -> Point<Pixels> {
        let (x, y) = self.camera.to_view(map_point);
        self.view.origin + point(px(x), px(y))
    }

    /// The window point of the middle of a person, also while the person walks.
    #[cfg(test)]
    pub(crate) fn person_point(&self, id: &str) -> Option<Point<Pixels>> {
        let (x, y) = self.walkers.get(id)?.at;
        Some(self.window_point((x, y - map::PERSON_H / 2.0)))
    }

    /// Look checks: "list" shows the list, "list:<id>" also puts the focus on a row, and the id of a person
    /// shows its ring and its card on the map.
    #[cfg(feature = "dev-seed")]
    pub fn look(&mut self, what: &str) {
        match what.strip_prefix("list") {
            Some(id) => {
                self.mode = Mode::List;
                self.focused = id.strip_prefix(':').map(str::to_string);
            }
            None if what == "menu" => self.menu_open = true,
            None => self.focused = Some(what.to_string()),
        }
        let names = [("acme-crm", "Acme CRM"), ("north", "Northwind field service portal for partners")];
        self.projects = names.map(|(slug, name)| (slug.to_string(), name.to_string())).to_vec();
        self.project = Some(if what == "long" { "north" } else { "acme-crm" }.to_string());
    }

    fn view_size(&self) -> (f32, f32) {
        (f32::from(self.view.size.width), f32::from(self.view.size.height))
    }

    fn view_point(&self, at: Point<Pixels>) -> (f32, f32) {
        let d = at - self.view.origin;
        (f32::from(d.x), f32::from(d.y))
    }

    /// The person under a window point. When 2 people overlap, it is the one in front.
    fn person_at(&self, at: Point<Pixels>) -> Option<&Person> {
        let at = self.camera.to_map(self.view_point(at));
        let body = |w: &&walk::Walker| !w.leaving && w.body().contains(at);
        self.walkers.all().filter(body).max_by(|a, b| a.at.1.total_cmp(&b.at.1)).map(|w| &w.person)
    }

    /// The id of the person under the pointer.
    fn under_pointer(&self) -> Option<String> {
        Some(self.person_at(self.pointer?)?.id.clone())
    }

    /// What a click at a window point opens: the work of a person, or the stage of a name plate.
    fn open_at(&self, at: Point<Pixels>) -> Option<Open> {
        if let Some(person) = self.person_at(at) {
            return Some(person.open.clone());
        }
        // No rooms: there is no project to open.
        self.has_rooms().then_some(())?;
        let at = self.camera.to_map(self.view_point(at));
        StageKind::ALL.into_iter().find(|s| map::plate(*s).contains(at)).map(Open::Stage)
    }

    fn mouse_down(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        self.drag = Some(Drag { from: e.position, last: e.position, moved: false });
    }

    fn mouse_move(&mut self, e: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        let size = self.view_size();
        match &mut self.drag {
            Some(drag) if e.dragging() => {
                let total = e.position - drag.from;
                drag.moved |= f32::from(total.x).hypot(f32::from(total.y)) > DRAG_START;
                if drag.moved {
                    let step = e.position - drag.last;
                    drag.last = e.position;
                    self.camera.pan((f32::from(step.x), f32::from(step.y)), size);
                    self.pointer = None;
                    cx.notify();
                }
            }
            _ => {
                // The button went up outside the map.
                self.drag = None;
                self.pointer = Some(e.position);
                if self.hover != self.under_pointer() {
                    cx.notify();
                }
            }
        }
    }

    fn mouse_up(&mut self, e: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.drag.take().is_none_or(|d| d.moved) {
            return;
        }
        if let Some(open) = self.open_at(e.position) {
            cx.emit(OfficeEvent::Open(open));
        } else {
            self.focused = None;
            // A third click belongs to the double click, and a click during a walk leaves the card for its end.
            self.you.looks &= e.click_count > 2 || self.you.heading().is_some();
            self.wake(cx);
            let floor = self.camera.to_map(self.view_point(e.position));
            if e.click_count == 2 && self.has_rooms() && self.you.go(floor) {
                // The card is for the person next to "You", not for a pointer that rests on the map.
                self.pointer = None;
                self.jump(cx);
            }
            cx.notify();
        }
    }

    /// With Reduced motion, "You" is at its new place before the next picture, so that picture has the card.
    fn jump(&mut self, cx: &App) {
        if reduced(cx) {
            self.you.advance(f32::INFINITY);
        }
    }

    /// A move key: "You" walks 1 step, and the camera shows where it goes.
    fn walk(&mut self, dir: (f32, f32), window: &mut Window, cx: &mut Context<Self>) {
        if self.mode == Mode::List || self.menu_open || !self.has_rooms() {
            return cx.propagate();
        }
        // Enter is then for the person next to "You".
        window.focus(&self.focus, cx);
        (self.focused, self.pointer) = (None, None);
        if self.you.heading().is_none() {
            self.wake(cx);
        }
        self.you.step(dir);
        self.jump(cx);
        self.camera.keep_visible(self.you.block(), self.view_size());
        cx.notify();
    }

    fn scrolled(&mut self, e: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        let d = e.delta.pixel_delta(window.line_height());
        if e.modifiers.platform {
            self.camera.zoom_at((f32::from(d.y) * 0.01).exp(), self.view_point(e.position), self.view_size());
        } else {
            self.camera.pan((f32::from(d.x), f32::from(d.y)), self.view_size());
        }
        self.pointer = Some(e.position);
        cx.notify();
    }

    fn pinched(&mut self, e: &PinchEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.camera.zoom_at(1.0 + e.delta, self.view_point(e.position), self.view_size());
        cx.notify();
    }

    /// Zooms around the pointer, or around the middle when the pointer is not on the map.
    fn zoom_key(&mut self, factor: f32, window: &mut Window, cx: &mut Context<Self>) {
        if self.mode == Mode::List {
            return;
        }
        let at = window.mouse_position();
        let at = if self.view.contains(&at) { at } else { self.view.center() };
        self.camera.zoom_at(factor, self.view_point(at), self.view_size());
        cx.notify();
    }

    fn fit(&mut self, cx: &mut Context<Self>) {
        if self.mode == Mode::List {
            return;
        }
        self.camera = Camera::fit(self.view_size());
        cx.notify();
    }

    fn has_rooms(&self) -> bool {
        self.input.as_ref().is_some_and(|input| !input.rooms.is_empty())
    }

    /// The ids that the focus keys go through: the people of the map, or the lines of the list in their order.
    /// The id of a heading is the folder name of its stage.
    fn stops(&self) -> Vec<String> {
        if self.mode == Mode::Map {
            return self.scene.people.iter().map(|p| p.id.clone()).collect();
        }
        let rooms = self.full.rooms.iter().filter(|_| self.has_rooms());
        let lines = rooms.flat_map(|room| {
            let people = self.rows.iter().filter(|r| r.stage == room.stage).map(|r| r.id.clone());
            std::iter::once(room.stage.dir_name().to_string()).chain(people)
        });
        lines.collect()
    }

    /// The focus is only on something that the page shows.
    fn drop_lost_focus(&mut self) {
        if self.focused.as_ref().is_some_and(|id| !self.stops().contains(id)) {
            self.focused = None;
        }
    }

    fn toggle_list(&mut self, cx: &mut Context<Self>) {
        self.set_mode(if self.mode == Mode::Map { Mode::List } else { Mode::Map }, cx);
    }

    fn set_mode(&mut self, mode: Mode, cx: &mut Context<Self>) {
        self.mode = mode;
        self.pointer = None;
        self.drag = None;
        self.drop_lost_focus();
        if let Some(id) = self.focused.clone() {
            self.set_focus(id, cx);
        }
        cx.notify();
    }

    /// Moves the focus to the next person in a state, after the focused person. It goes around.
    /// A stage that waits with the label on its name plate gives its heading in the list. On the map it gives
    /// the first person of its room, or the plate when nobody is there.
    pub fn focus_count(&mut self, kind: CountKind, cx: &mut Context<Self>) {
        let scene = if self.mode == Mode::Map { &self.scene } else { &self.full };
        let mut stops: Vec<(String, bool)> = Vec::new();
        for room in &scene.rooms {
            let mut plate = kind == CountKind::Waits && room.plate_note.is_some();
            let people: Vec<&Person> = scene.people.iter().filter(|p| p.stage == room.stage).collect();
            if self.mode == Mode::List || people.is_empty() {
                stops.push((room.stage.dir_name().to_string(), std::mem::take(&mut plate)));
            }
            for p in people {
                let hit = match kind {
                    CountKind::Working => p.state == PersonState::Working,
                    CountKind::Queued => p.state == PersonState::Queued,
                    CountKind::Waits => p.state == PersonState::WaitsOnYou || std::mem::take(&mut plate),
                };
                stops.push((p.id.clone(), hit));
            }
        }
        let from = self.focused.as_ref().and_then(|id| stops.iter().position(|(s, _)| s == id)).map_or(0, |i| i + 1);
        let (before, after) = stops.split_at(from);
        if let Some((id, _)) = after.iter().chain(before).find(|(_, hit)| *hit) {
            self.set_focus(id.clone(), cx);
        }
    }

    /// A button of the top strip. After a click, the focus is on the page again, so the keys of the office work.
    fn strip_button(
        id: &'static str,
        label: impl Into<SharedString>,
        tip: &'static str,
        cx: &mut Context<Self>,
        on: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Button {
        Button::new(id).small().ghost().label(label).tooltip(tip).on_click(cx.listener(move |this, _, window, cx| {
            window.focus(&this.focus, cx);
            on(this, window, cx);
        }))
    }

    /// The top strip: the project, Map or List, the 3 counts, and the zoom buttons.
    fn strip(&self, t: Tokens, cx: &mut Context<Self>) -> Div {
        let slot = |id: &'static str, button: Button| div().flex_none().debug_selector(|| id.into()).child(button);
        let name = self.project.as_ref().and_then(|slug| self.projects.iter().find(|(s, _)| s == slug));
        let name = name.map_or("No project".to_string(), |(_, name)| name.clone());
        let project = Self::strip_button("office-project", name, "Change the project", cx, |this, _, cx| {
            this.menu_open = !this.menu_open;
            cx.notify();
        });
        let project = div()
            .relative()
            .min_w_0()
            .debug_selector(|| "office-project".into())
            .child(project.max_w(px(240.0)).child(div().flex_none().text_color(t.mute).child("▾")))
            .children(self.menu_open.then(|| div().absolute().left_0().top(px(32.0)).child(self.menu(t, cx))));

        let mode = |id, label: &'static str, mode: Mode, cx: &mut Context<Self>| {
            let button =
                Self::strip_button(id, label, "Map or list (L)", cx, move |this, _, cx| this.set_mode(mode, cx));
            slot(id, button.selected(self.mode == mode))
        };
        let modes = h_flex().flex_none().gap_0p5().child(mode("office-mode-map", "Map", Mode::Map, cx)).child(mode(
            "office-mode-list",
            "List",
            Mode::List,
            cx,
        ));

        let [working, queued, waits] = count_texts(self.scene.counts);
        let count = |id, text: String, tip, kind, cx: &mut Context<Self>| {
            let button = Self::strip_button(id, text, tip, cx, move |this, _, cx| this.focus_count(kind, cx));
            // In a narrow strip the end of the text goes. The number is at the start.
            slot(id, button).flex_shrink(1.0).min_w_0()
        };
        let counts = h_flex()
            .flex_1()
            .min_w_0()
            .justify_center()
            .gap_1()
            .child(count("office-count-working", working, "Go to the next person at work", CountKind::Working, cx))
            .child(count("office-count-queued", queued, "Go to the next person who waits", CountKind::Queued, cx))
            .child(count("office-count-waits", waits, "Go to the next stage that waits on you", CountKind::Waits, cx));

        // The list has no camera.
        let off = self.mode == Mode::List;
        let zoom = |id, label: &'static str, tip, name: &'static str, factor: f32, cx: &mut Context<Self>| {
            let button = Self::strip_button(id, label, tip, cx, move |this, window, cx| match factor {
                0.0 => this.fit(cx),
                factor => this.zoom_key(factor, window, cx),
            });
            slot(id, button.accessibility_label(name).disabled(off))
        };
        let zooms = h_flex()
            .flex_none()
            .gap_0p5()
            .child(zoom("office-zoom-out", "−", "Zoom out (-)", "Zoom out", 1.0 / ZOOM_STEP, cx))
            .child(zoom("office-fit", "Fit", "Fit (0)", "Fit the map", 0.0, cx))
            .child(zoom("office-zoom-in", "+", "Zoom in (=)", "Zoom in", ZOOM_STEP, cx));

        h_flex()
            .flex_none()
            .h(px(40.0))
            .px_3()
            .gap_3()
            .border_b_1()
            .border_color(t.line)
            .child(project)
            .child(modes)
            .child(counts)
            .child(zooms)
    }

    /// The list of the projects, under the project button. It uses no menu component.
    fn menu(&self, t: Tokens, cx: &mut Context<Self>) -> AnyElement {
        let item = |(slug, name): &(String, String)| {
            let (selector, send) = (format!("office-project-{slug}"), slug.clone());
            let button = Button::new(SharedString::from(selector.clone())).small().ghost().label(name.clone());
            let button = button.selected(self.project.as_ref() == Some(slug)).max_w(px(304.0));
            div().debug_selector(|| selector).child(button.on_click(cx.listener(move |this, _, window, cx| {
                window.focus(&this.focus, cx);
                this.menu_open = false;
                cx.emit(OfficeEvent::SelectProject(send.clone()));
                cx.notify();
            })))
        };
        let body = v_flex()
            .id("office-menu")
            .debug_selector(|| "office-menu".into())
            .occlude()
            .max_h(px(320.0))
            .overflow_y_scroll()
            .min_w(px(180.0))
            .p_1()
            .gap_0p5()
            .items_start()
            .bg(t.card)
            .border_1()
            .border_color(t.line)
            .rounded(t.radius_card)
            .shadow_md()
            .children(self.projects.iter().map(item));
        deferred(anchored().snap_to_window_with_margin(px(8.0)).child(body)).with_priority(3).into_any_element()
    }

    /// The Escape key of the app closes the list of the projects first, and then the card on the map.
    /// With none of them, the key is for the app.
    fn escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.menu_open {
            self.menu_open = false;
            window.focus(&self.focus, cx);
        } else {
            let card = self.mode == Mode::Map && self.marked().is_some();
            // Below the card that shows, there can be another one.
            (self.pointer, self.hover, self.you.looks) = (None, None, false);
            if self.focused.take().is_none() && !card {
                return cx.propagate();
            }
        }
        cx.notify();
    }

    /// Covers the page while the list of the projects is open. A click on it only closes the list.
    fn menu_back(&self, cx: &mut Context<Self>) -> AnyElement {
        let close = cx.listener(|this, _: &MouseDownEvent, _, cx| {
            this.menu_open = false;
            cx.notify();
        });
        let back = div().id("office-menu-back").absolute().inset_0().occlude().on_mouse_down(MouseButton::Left, close);
        deferred(back).with_priority(2).into_any_element()
    }

    /// The person with the ring and the card on the map: under the pointer, or else with the keyboard focus, or
    /// else next to "You".
    fn marked(&self) -> Option<&str> {
        let near = || self.you.next_to(&self.walkers);
        self.hover.as_deref().or(self.focused.as_deref()).or_else(near)
    }

    /// Moves the focus to the next person or to the person before. Past the last person it goes through the
    /// buttons of the window, and then it comes back to the people.
    fn step_focus(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let stops = self.stops();
        let at = self.focused.as_ref().and_then(|id| stops.iter().position(|s| s == id));
        let on_people = self.focus.is_focused(window) && !self.menu_open;
        let next = match (at, forward) {
            (Some(i), true) => stops.get(i + 1),
            (Some(i), false) => i.checked_sub(1).map(|i| &stops[i]),
            (None, true) => stops.first(),
            (None, false) => stops.last(),
        };
        if let Some(next) = next.filter(|_| on_people) {
            return self.set_focus(next.clone(), cx);
        }
        if forward {
            window.focus_next(cx);
        } else {
            window.focus_prev(cx);
        }
        self.focused = None;
        let end = if forward { stops.first() } else { stops.last() };
        if let Some(id) = end.filter(|_| self.focus.is_focused(window)) {
            self.set_focus(id.clone(), cx);
        }
        cx.notify();
    }

    /// Puts the focus on a person or a stage, and moves the camera or the list when it is outside the view.
    fn set_focus(&mut self, id: String, cx: &mut Context<Self>) {
        // The keys now say who has the ring, not a pointer that rests on the map.
        self.pointer = None;
        if self.mode == Mode::List {
            // Each stop is 1 child of the list.
            if let Some(at) = self.stops().iter().position(|s| *s == id) {
                self.list_scroll.scroll_to_item(at);
            }
        } else {
            // Where the person is going, with space for the speech bubble and the name tag.
            let block = self.walkers.get(&id).map(|w| map::Rect {
                x: w.spot.x - map::PERSON_W,
                y: w.spot.y - map::PERSON_H - 24.0,
                w: map::PERSON_W * 2.0,
                h: map::PERSON_H + 44.0,
            });
            if let Some(block) = block.or_else(|| stage_of(&id).map(map::plate)) {
                self.camera.keep_visible(block, self.view_size());
            }
        }
        self.focused = Some(id);
        cx.notify();
    }

    fn open_focused(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.menu_open || !self.focus.is_focused(window) {
            // The key is for the button with the focus.
            return cx.propagate();
        }
        // On the map, the person with the ring.
        let (id, scene) = match self.mode {
            Mode::Map => (self.marked(), &self.scene),
            Mode::List => (self.focused.as_deref(), &self.full),
        };
        let Some(id) = id else { return };
        let person = scene.people.iter().find(|p| p.id == id).map(|p| p.open.clone());
        if let Some(open) = person.or_else(|| stage_of(id).map(Open::Stage)) {
            cx.emit(OfficeEvent::Open(open));
        }
    }

    /// The list view: a heading for each stage, and 1 row for each person.
    fn list(&self, t: Tokens, cx: &mut Context<Self>) -> AnyElement {
        let list = v_flex()
            .id("office-list")
            .track_focus(&self.focus)
            .flex_1()
            .min_h_0()
            .items_center()
            .overflow_y_scroll()
            .track_scroll(&self.list_scroll)
            .role(Role::List)
            .aria_label("People of the office")
            .px_6()
            .pb_4()
            .text_sm();
        if !self.has_rooms() {
            return list.child(div().pt_4().text_color(t.mute).child("Nobody is in the office.")).into_any_element();
        }
        let mut lines = Vec::new();
        for room in &self.full.rooms {
            let text = list::heading(room);
            let note = room.plate_note.map(|note| format!("Waits on you: {note}"));
            let label = [Some(text.clone()), note.clone()].into_iter().flatten().collect::<Vec<_>>().join(", ");
            let id = room.stage.dir_name();
            let heading = self.line(id.to_string(), format!("office-room-{id}"), Open::Stage(room.stage), t, cx);
            lines.push(
                heading
                    .aria_label(label)
                    .mt_3()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(div().min_w_0().truncate().text_color(t.mute).child(text))
                    .children(note.map(|note| div().flex_none().text_color(t.warn).child(note))),
            );
            for row in self.rows.iter().filter(|r| r.stage == room.stage) {
                let dots = h_flex().flex_none().gap_1().children(row.dots.iter().map(|d| run_dot(dot_state(*d), t)));
                let line = self.line(row.id.clone(), format!("office-row-{}", row.id), row.open.clone(), t, cx);
                lines.push(
                    line.aria_label(row.label())
                        .child(div().w(px(220.0)).flex_none().truncate().text_color(t.ink).child(row.title.clone()))
                        .child(div().flex_1().min_w_0().truncate().text_color(t.mute).child(row.detail.clone()))
                        .child(dots),
                );
            }
        }
        list.children(lines).into_any_element()
    }

    /// 1 line of the list. A click on it gives it the focus and opens its work.
    fn line(&self, id: String, selector: String, open: Open, t: Tokens, cx: &mut Context<Self>) -> Stateful<Div> {
        h_flex()
            .id(SharedString::from(id.clone()))
            .debug_selector(|| selector)
            .role(Role::ListItem)
            .flex_none()
            .h(px(32.0))
            .w_full()
            .max_w(LIST_WIDTH)
            .px_2()
            .gap_3()
            .rounded(t.radius_btn)
            .cursor_pointer()
            .hover(|s| s.bg(t.soft))
            .when(self.focused.as_ref() == Some(&id), |d| d.bg(t.wash))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.focused = Some(id.clone());
                cx.emit(OfficeEvent::Open(open.clone()));
                cx.notify();
            }))
    }

    /// 1 line at the bottom of the page: why there is no data, or what a new project is waiting for.
    fn note(&self, t: Tokens) -> Option<AnyElement> {
        let quiet = self.input.as_ref().is_some_and(|input| self.has_rooms() && input.runs.is_empty());
        let (text, color) = match &self.error {
            Some(error) => (error.clone(), t.warn),
            None if quiet => ("Nobody works yet. Agents show here at work when a chat runs.".to_string(), t.mute),
            None => return None,
        };
        let text =
            div().px_3().py_1().rounded(t.radius_btn).bg(t.card).text_sm().text_color(color).child(text).min_w_0();
        let line = h_flex().debug_selector(|| "office-note".into()).absolute().bottom_3().left_0().right_0();
        Some(line.justify_center().child(text).into_any_element())
    }

    /// The map: 1 canvas, and above it 1 empty element for each person, so a screen reader has their names.
    fn map_area(&self, t: Tokens, cx: &mut Context<Self>) -> AnyElement {
        let (page, painted) = (cx.entity(), cx.entity());
        // The page draws the map in 1 canvas. `canvas` has no clip and no cache of its own.
        let picture = canvas(
            move |bounds, window, cx| page.update(cx, |p, cx| p.frame(bounds, window, cx)),
            move |bounds, frame, window, cx| {
                let shapes = paint::paint(&frame, bounds, window, cx);
                painted.update(cx, |p, _| p.shapes = shapes);
            },
        );
        let zoom = self.camera.zoom;
        let name = |row: &ListRow| {
            let b = self.walkers.get(&row.id)?.body();
            let (x, y) = self.camera.to_view((b.x, b.y));
            let spot = div().id(SharedString::from(row.id.clone())).absolute().left(px(x)).top(px(y));
            Some(spot.w(px(b.w * zoom)).h(px(b.h * zoom)).role(Role::ListItem).aria_label(row.label()))
        };
        div()
            .id("office-map")
            .track_focus(&self.focus)
            .relative()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .role(Role::List)
            .aria_label("Office map")
            .when(self.hover.is_some(), |d| d.cursor_pointer())
            .on_hover(cx.listener(|this, inside: &bool, _, cx| {
                if !inside {
                    this.pointer = None;
                    cx.notify();
                }
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
            .on_mouse_move(cx.listener(Self::mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::mouse_up))
            .on_scroll(cx.listener(Self::scrolled))
            .on_pinch(cx.listener(Self::pinched))
            .child(picture.size_full())
            .children(self.map_rows.iter().filter_map(name))
            .children(self.has_rooms().then(|| {
                let b = map::body(self.you.at);
                let (x, y) = self.camera.to_view((b.x, b.y));
                let spot = div().id("office-you").absolute().left(px(x)).top(px(y));
                spot.w(px(b.w * zoom)).h(px(b.h * zoom)).role(Role::ListItem).aria_label("You")
            }))
            .children(self.card(t))
            .into_any_element()
    }

    /// The card of the marked person.
    fn card(&self, t: Tokens) -> Option<AnyElement> {
        let walker = self.walkers.get(self.marked()?)?;
        let text = card::card_text(&walker.person, self.clock_text);
        let (x, y) = walker.at;
        // To the right of the ring.
        let at = self.window_point((x + map::PERSON_W / 2.0, y - map::PERSON_H * 0.8)) + point(px(22.0), px(0.0));
        let dots = walker.person.dots.iter().map(|d| run_dot(dot_state(*d), t));
        let body = v_flex()
            .max_w(px(320.0))
            .p_3()
            .gap_1()
            .text_sm()
            .text_color(t.ink)
            .bg(t.card)
            .border_1()
            .border_color(t.line)
            .rounded(t.radius_card)
            .shadow_md()
            .debug_selector(|| "office-card".into())
            .child(div().font_weight(FontWeight::SEMIBOLD).child(text.title))
            .children((!text.role.is_empty()).then(|| div().text_color(t.mute).child(text.role)))
            .children(text.lines.into_iter().map(|line| div().child(line)))
            .children((!walker.person.dots.is_empty()).then(|| h_flex().gap_1().children(dots)))
            .child(div().text_color(t.accent).child("Click to open"));
        let place = anchored().position(at).snap_to_window_with_margin(px(8.0)).child(body);
        Some(deferred(place).with_priority(1).into_any_element())
    }

    /// Runs in prepaint: keeps the bounds, fits the camera at the first layout, moves the people, and gives
    /// the data to paint.
    fn frame(&mut self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut Context<Self>) -> paint::Frame {
        self.view = bounds;
        let size = (f32::from(bounds.size.width), f32::from(bounds.size.height));
        if self.fit_pending && size.0 > 0.0 {
            self.camera = Camera::fit(size);
            self.fit_pending = false;
        }
        let time = self.tick(window, cx);
        let column = self.you.heading().map_or(0, |heading| art::walk_column(heading, time));
        let dark = gpui_kit::component::Theme::global(cx).is_dark();
        paint::Frame {
            camera: self.camera,
            tokens: Tokens::get(cx),
            dark,
            art: self.art.get(dark, window, cx),
            time,
            rooms: self.scene.rooms.clone(),
            people: self.walkers.all().cloned().collect(),
            you: self.has_rooms().then_some((self.you.at, column)),
            marked: self.marked().map(str::to_string),
        }
    }

    /// Moves the people and asks for the next frame when 1 is necessary. Returns the animation time in seconds.
    fn tick(&mut self, window: &mut Window, cx: &mut Context<Self>) -> f32 {
        if reduced(cx) {
            self.walkers.settle();
            self.you.advance(f32::INFINITY);
            return 0.0;
        }
        let now = cx.background_executor().now();
        let (start, last) = *self.clock.get_or_insert((now, now));
        self.clock = Some((start, now));
        let step = now.duration_since(last);
        // The card of a person shows in the picture after the end of a walk, so that picture follows too.
        let moving = self.walkers.moving() || self.you.heading().is_some();
        if step > PAUSE {
            self.walkers.settle();
            self.you.advance(f32::INFINITY);
        } else {
            // After a slow frame, people continue from where they were.
            let step = step.as_secs_f32().min(0.1);
            self.walkers.advance(step);
            self.you.advance(step);
        }
        if moving {
            window.request_animation_frame();
        } else if self.scene.people.iter().any(|p| p.state == PersonState::Working) {
            let timer = cx.background_executor().timer(CALM);
            self.calm = Some(cx.spawn(async move |page, cx| {
                timer.await;
                // The page is gone: there is nothing to draw.
                let _ = page.update(cx, |_, cx| cx.notify());
            }));
        }
        now.duration_since(start).as_secs_f32()
    }
}

/// 1 line about a project that cannot be read.
fn read_error(project: &str, why: &str) -> String {
    let why = why.lines().next().unwrap_or_default().trim_end_matches('.');
    format!("Could not read the project {project}: {why}. Check the studio folder.")
}

/// True for no walks and no typing: the setting of the app, or else of the computer.
fn reduced(cx: &App) -> bool {
    let choice = cx.try_global::<SettingsStore>().map(|store| store.settings.prefs.office_motion);
    match choice.unwrap_or_default() {
        OfficeMotion::System => cx.reduce_motion(),
        OfficeMotion::Reduced => true,
        OfficeMotion::Full => false,
    }
}

/// The stage of the id of a heading.
fn stage_of(id: &str) -> Option<StageKind> {
    StageKind::ALL.into_iter().find(|s| s.dir_name() == id)
}

fn dot_state(dot: Dot) -> RunDot {
    match dot {
        Dot::Waiting => RunDot::Waiting,
        Dot::Running => RunDot::Running,
        Dot::Done => RunDot::Done,
        Dot::Failed => RunDot::Failed,
        Dot::Cancelled => RunDot::Cancelled,
        Dot::Interrupted => RunDot::Interrupted,
    }
}

impl Render for OfficePage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Tokens::get(cx);
        self.hover = self.under_pointer();
        let body = match self.mode {
            Mode::Map => self.map_area(t, cx),
            Mode::List => self.list(t, cx),
        };
        // The key context is on this element only. It holds no text input, so the letter keys take nothing away.
        v_flex()
            .id("office")
            .relative()
            .size_full()
            .bg(t.bg)
            .key_context(CONTEXT)
            .on_action(cx.listener(|this, _: &ZoomIn, window, cx| this.zoom_key(ZOOM_STEP, window, cx)))
            .on_action(cx.listener(|this, _: &ZoomOut, window, cx| this.zoom_key(1.0 / ZOOM_STEP, window, cx)))
            .on_action(cx.listener(|this, _: &Fit, _, cx| this.fit(cx)))
            .on_action(cx.listener(|this, _: &FocusNext, window, cx| this.step_focus(true, window, cx)))
            .on_action(cx.listener(|this, _: &FocusPrev, window, cx| this.step_focus(false, window, cx)))
            .on_action(cx.listener(|this, _: &OpenFocused, window, cx| this.open_focused(window, cx)))
            .on_action(cx.listener(|this, _: &CloseSheet, window, cx| this.escape(window, cx)))
            .on_action(cx.listener(|this, _: &ToggleList, _, cx| this.toggle_list(cx)))
            .on_action(cx.listener(|this, _: &WalkUp, window, cx| this.walk((0.0, -1.0), window, cx)))
            .on_action(cx.listener(|this, _: &WalkDown, window, cx| this.walk((0.0, 1.0), window, cx)))
            .on_action(cx.listener(|this, _: &WalkLeft, window, cx| this.walk((-1.0, 0.0), window, cx)))
            .on_action(cx.listener(|this, _: &WalkRight, window, cx| this.walk((1.0, 0.0), window, cx)))
            .child(self.strip(t, cx))
            .child(body)
            .children(self.note(t))
            .children(self.menu_open.then(|| self.menu_back(cx)))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    // Named imports: `gpui_kit::*` also holds a `test`, which hides the `#[test]` of the language.
    use gpui_kit::{
        AppContext as _, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement, KeyUpEvent, Keystroke,
        Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, ParentElement as _, PinchEvent, Render, ScrollDelta,
        ScrollEvent, Styled as _, TestAppContext, VisualTestContext, Window, div, point, px, size,
    };
    use sdp_core::office::{AgentFace, Counts, Dot, OfficeInput, OfficeRun, Open, PersonState, Place, map};
    use sdp_core::{ProjectConfig, StageKind, Track};

    use super::{
        CloseSheet, CountKind, Mode, OfficeEvent, OfficeMotion, OfficePage, SettingsStore, Walkers, bind_keys, camera,
        count_texts, demo, read_error,
    };

    type Events = Rc<RefCell<Vec<OfficeEvent>>>;

    /// Opens the page in a test window. The second value collects the events of the page.
    fn open(cx: &mut TestAppContext, input: OfficeInput) -> (Entity<OfficePage>, Events, &mut VisualTestContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            bind_keys(cx);
        });
        let (page, cx) = cx.add_window_view(|window, cx| {
            let mut page = OfficePage::new(cx);
            page.set_input("acme-crm", input, cx);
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
        page.read_with(cx, |p, _| {
            let person = p.scene().people.iter().find(|x| x.id == "03-prototype/run/r12").unwrap();
            assert_eq!(person.state, PersonState::Working);
            // The camera fits the map at the first layout, so the person is in the map area.
            let at = p.person_point("03-prototype/run/r12").unwrap();
            assert!(p.view.contains(&at));
            assert!(p.shapes > 50 && p.shapes < 500, "{} shapes", p.shapes);
        });
    }

    #[gpui_kit::test]
    fn the_scene_is_built_again_only_when_the_input_changed(cx: &mut TestAppContext) {
        let (page, _events, cx) = open(cx, demo::input());
        page.update(cx, |p, cx| p.set_input("acme-crm", demo::input(), cx));
        page.read_with(cx, |p, _| assert_eq!(p.builds, 1));
        page.update(cx, |p, cx| p.set_input("acme-crm", demo::small(false, &[]), cx));
        page.read_with(cx, |p, _| assert_eq!((p.builds, p.scene().people.len()), (2, 2)));
    }

    #[gpui_kit::test]
    fn a_new_person_walks_in_from_the_door_and_a_gone_person_walks_out(cx: &mut TestAppContext) {
        let (page, _events, cx) = open(cx, demo::small(false, &[]));
        let before = page.read_with(cx, |p, _| p.walkers.all().count());
        page.update(cx, |p, cx| p.set_input("acme-crm", demo::input(), cx));
        let id = "03-prototype/run/r12";
        page.read_with(cx, |p, _| {
            assert!(p.walkers.moving());
            assert!(p.walkers.all().count() > before);
            let door = sdp_core::office::map::door(sdp_core::StageKind::Prototype);
            assert_eq!(p.walkers.get(id).unwrap().at, (door.x, door.y));
        });
        page.update(cx, |p, _| p.walkers.advance(60.0));
        page.update(cx, |p, cx| p.set_input("acme-crm", demo::small(false, &[]), cx));
        page.read_with(cx, |p, _| assert!(p.walkers.get(id).is_some(), "still on the way out"));
        page.update(cx, |p, _| p.walkers.advance(60.0));
        page.read_with(cx, |p, _| assert!(p.walkers.get(id).is_none() && !p.walkers.moving()));
    }

    #[gpui_kit::test]
    fn a_new_project_shows_its_people_in_their_places(cx: &mut TestAppContext) {
        let (page, _events, cx) = open(cx, demo::small(false, &[]));
        page.update(cx, |p, cx| p.set_input("beta", demo::input(), cx));
        page.read_with(cx, |p, _| {
            assert!(!p.walkers.moving());
            assert_eq!(p.walkers.all().count(), p.scene().people.len());
        });
    }

    #[gpui_kit::test]
    fn a_page_that_comes_back_to_the_screen_shows_no_old_walk(cx: &mut TestAppContext) {
        let (page, _events, cx) = open(cx, demo::small(false, &[]));
        let moving = |cx: &mut VisualTestContext| page.read_with(cx, |p, _| p.walkers.moving());
        // Nobody works, so the page draws nothing for a long time. It is on the screen, so a new person walks.
        cx.executor().advance_clock(super::PAUSE * 10);
        page.update(cx, |p, cx| p.set_input("acme-crm", demo::input(), cx));
        cx.run_until_parked();
        assert!(moving(cx));
        // The person goes to another page and comes back: the data of now shows with no walk.
        page.update(cx, |p, _| p.hidden());
        page.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        page.update(cx, |p, cx| p.set_input("acme-crm", demo::small(false, &[]), cx));
        assert!(!moving(cx));
        page.update(cx, |p, cx| p.set_input("acme-crm", demo::input(), cx));
        cx.run_until_parked();
        assert!(moving(cx));
        // No frame for a long time in a walk: another window covered the app.
        cx.executor().advance_clock(super::PAUSE * 2);
        page.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        assert!(!moving(cx));
        // The same when new data comes before the first frame.
        page.update(cx, |p, cx| p.set_input("acme-crm", demo::small(false, &[]), cx));
        cx.run_until_parked();
        assert!(moving(cx));
        cx.executor().advance_clock(super::PAUSE * 2);
        page.update(cx, |p, cx| p.set_input("acme-crm", demo::small(true, &[]), cx));
        let out = page.read_with(cx, |p, _| p.walkers.get("03-prototype/run/r12").is_some());
        assert!(!out, "the walk to the door is over");
    }

    #[gpui_kit::test]
    fn a_page_that_is_left_forgets_the_pointer_and_closes_its_menu(cx: &mut TestAppContext) {
        let (page, _events, cx) = open(cx, demo::input());
        let at = page.read_with(cx, |p, _| p.person_point("02-feature-lock/product-manager").unwrap());
        cx.simulate_mouse_move(at, None, Modifiers::none());
        page.update(cx, |p, _| {
            assert!(p.hover.is_some());
            p.menu_open = true;
            p.hidden();
        });
        page.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        page.read_with(cx, |p, _| assert_eq!((p.hover.clone(), p.menu_open), (None, false)));
    }

    #[gpui_kit::test]
    fn the_card_of_the_focus_goes_with_a_click_escape_or_another_project(cx: &mut TestAppContext) {
        let (page, events, cx) = open(cx, demo::input());
        let app_keys = Rc::new(Cell::new(0));
        let count = app_keys.clone();
        cx.update(|_, cx| {
            crate::shell::actions::bind_keys(cx);
            cx.on_action(move |_: &CloseSheet, _| count.set(count.get() + 1));
        });
        let focused = |cx: &mut VisualTestContext| page.read_with(cx, |p, _| p.focused.is_some());
        let room = map::room(StageKind::FeatureLock);
        let floor = page.read_with(cx, |p, _| p.window_point((room.x + room.w / 2.0, room.y + room.h * 0.45)));
        cx.simulate_keystrokes("tab");
        assert!(focused(cx));
        cx.simulate_click(floor, Modifiers::none());
        assert!(!focused(cx) && events.borrow().is_empty());
        cx.simulate_keystrokes("tab escape");
        assert_eq!((focused(cx), app_keys.get()), (false, 0));
        cx.simulate_keystrokes("escape");
        assert_eq!(app_keys.get(), 1);
        // The next project has the same agent.
        cx.simulate_keystrokes("tab");
        page.update(cx, |p, cx| p.set_input("beta", demo::input(), cx));
        assert!(!focused(cx));
    }

    #[gpui_kit::test]
    fn enter_opens_the_person_with_the_ring(cx: &mut TestAppContext) {
        let (page, events, cx) = open(cx, demo::input());
        cx.simulate_keystrokes("tab");
        // Not while the list of the projects covers the page.
        page.update(cx, |p, _| p.menu_open = true);
        cx.simulate_keystrokes("enter");
        assert!(events.borrow().is_empty());
        page.update(cx, |p, _| p.menu_open = false);
        let at = page.read_with(cx, |p, _| p.person_point("03-prototype/run/r12").unwrap());
        cx.simulate_mouse_move(at, None, Modifiers::none());
        page.read_with(cx, |p, _| assert_eq!(p.marked(), Some("03-prototype/run/r12")));
        cx.simulate_keystrokes("enter");
        let run = Open::Run { stage: StageKind::Prototype, chat: None, run_id: "r12".into() };
        assert_eq!(*events.borrow(), [OfficeEvent::Open(run)]);
    }

    #[gpui_kit::test]
    fn the_camera_shows_where_a_walking_person_goes(cx: &mut TestAppContext) {
        let (page, _events, cx) = open(cx, demo::small(false, &[]));
        cx.simulate_resize(size(px(500.0), px(300.0)));
        page.update(cx, |p, cx| {
            p.set_input("acme-crm", demo::input(), cx);
            p.camera.zoom_at(camera::ZOOM_MAX, (0.0, 0.0), p.view_size());
            let id = "03-prototype/run/r12";
            p.set_focus(id.into(), cx);
            let walker = p.walkers.get(id).unwrap();
            assert!(walker.heading().is_some());
            assert!(p.view.contains(&p.window_point((walker.spot.x, walker.spot.y - map::PERSON_H / 2.0))));
        });
    }

    #[gpui_kit::test]
    fn each_person_on_the_map_has_a_name_for_a_screen_reader(cx: &mut TestAppContext) {
        let mut input = demo::small(false, &[]);
        let last = input.rooms[0].agents[1].clone();
        input.rooms[0].agents.extend((0..8).map(|i| AgentFace { id: format!("more-{i}"), ..last.clone() }));
        let mut run = demo::input().runs.remove(0);
        (run.stage, run.agent) = (StageKind::Discuss, Some("more-7".into()));
        input.runs = vec![OfficeRun { state: Dot::Running, ended_at: None, ..run }];
        let (page, _events, cx) = open(cx, input);
        page.read_with(cx, |p, _| {
            assert!(p.scene.people.iter().any(|x| x.own_run), "agent 10 has no desk on the map");
            for person in &p.scene.people {
                assert!(p.map_rows.iter().any(|r| r.id == person.id), "{}", person.id);
            }
        });
    }

    #[gpui_kit::test]
    fn the_list_has_a_heading_for_each_stage(cx: &mut TestAppContext) {
        let mut input = demo::input();
        // Ship waits and has nobody.
        let wait = input.rooms[1].wait.clone();
        input.rooms[5].agents.clear();
        input.rooms[5].wait = wait;
        let (page, events, cx) = open(cx, input);
        cx.simulate_resize(size(px(1100.0), px(500.0)));
        cx.simulate_keystrokes("l");
        cx.run_until_parked();
        for stage in StageKind::ALL {
            assert!(cx.debug_bounds(selector(stage)).is_some(), "{stage:?}");
        }
        // The count goes to the stages that wait: a heading, or the lead who waits.
        let next = |cx: &mut VisualTestContext| {
            page.update(cx, |p, cx| p.focus_count(CountKind::Waits, cx));
            cx.run_until_parked();
            page.read_with(cx, |p, _| p.focused.clone().unwrap())
        };
        assert_eq!([next(cx), next(cx), next(cx)], ["01-discuss", "02-feature-lock/product-manager", "06-ship"]);
        let heading = cx.debug_bounds(selector(StageKind::Ship)).unwrap();
        assert!(heading.top() > px(40.0) && heading.bottom() <= px(500.0), "{heading:?}");
        cx.simulate_keystrokes("enter");
        cx.simulate_click(heading.center(), Modifiers::none());
        let ship = OfficeEvent::Open(Open::Stage(StageKind::Ship));
        assert_eq!(*events.borrow(), [ship.clone(), ship]);
    }

    fn selector(stage: StageKind) -> &'static str {
        match stage {
            StageKind::Discuss => "office-room-01-discuss",
            StageKind::FeatureLock => "office-room-02-feature-lock",
            StageKind::Prototype => "office-room-03-prototype",
            StageKind::PrototypeLock => "office-room-04-prototype-lock",
            StageKind::Build => "office-room-05-build",
            StageKind::Ship => "office-room-06-ship",
        }
    }

    #[gpui_kit::test]
    fn the_zoom_keys_do_nothing_in_the_list(cx: &mut TestAppContext) {
        let (page, _events, cx) = open(cx, demo::input());
        cx.simulate_keystrokes("=");
        let before = page.read_with(cx, |p, _| p.camera());
        cx.simulate_keystrokes("l = 0 - l");
        page.read_with(cx, |p, _| assert_eq!(p.camera(), before));
    }

    #[gpui_kit::test]
    fn a_long_list_of_projects_stays_in_the_window(cx: &mut TestAppContext) {
        let (page, _events, cx) = open(cx, demo::input());
        cx.simulate_resize(size(px(1000.0), px(600.0)));
        let projects = (0..22).map(|i| (format!("p{i}"), format!("Project {i}"))).collect();
        page.update(cx, |p, cx| {
            p.menu_open = true;
            p.set_projects(projects, cx);
        });
        cx.run_until_parked();
        let menu = cx.debug_bounds("office-menu").unwrap();
        assert!(menu.top() > px(30.0) && menu.bottom() <= px(600.0), "{menu:?}");
        let last = |cx: &mut VisualTestContext| cx.debug_bounds("office-project-p21").unwrap();
        assert!(last(cx).top() > menu.bottom());
        cx.simulate_event(ScrollEvent {
            position: menu.center(),
            delta: ScrollDelta::Pixels(point(px(0.), px(-900.))),
            ..Default::default()
        });
        cx.run_until_parked();
        assert!(last(cx).bottom() <= menu.bottom());
    }

    #[gpui_kit::test]
    fn the_first_picture_of_the_page_has_no_walk(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let (page, cx) = cx.add_window_view(|_, cx| {
            let mut page = OfficePage::new(cx);
            page.set_input("acme-crm", demo::small(false, &[]), cx);
            page.set_input("acme-crm", demo::input(), cx);
            page
        });
        cx.run_until_parked();
        page.read_with(cx, |p, _| assert!(!p.walkers.moving()));
    }

    #[gpui_kit::test]
    fn people_at_work_get_new_pictures_and_a_quiet_office_does_not(cx: &mut TestAppContext) {
        let (page, _events, cx) = open(cx, demo::input());
        let time = |cx: &mut VisualTestContext| page.read_with(cx, |p, _| p.clock.map(|(start, last)| last - start));
        let first = time(cx);
        cx.executor().advance_clock(super::CALM * 2);
        cx.run_until_parked();
        let second = time(cx);
        assert!(second > first, "{first:?} {second:?}");

        let mut quiet = demo::input();
        quiet.runs.clear();
        page.update(cx, |p, cx| p.set_input("acme-crm", quiet, cx));
        page.update(cx, |p, _| p.walkers.settle());
        cx.executor().advance_clock(super::CALM * 4);
        cx.run_until_parked();
        let rest = time(cx);
        cx.executor().advance_clock(super::CALM * 4);
        cx.run_until_parked();
        assert_eq!(time(cx), rest);
    }

    #[gpui_kit::test]
    fn a_click_on_a_person_sends_the_open_event_with_its_stage_and_run(cx: &mut TestAppContext) {
        let (page, events, cx) = open(cx, demo::input());
        let at = page.read_with(cx, |p, _| p.person_point("03-prototype/run/r12").unwrap());
        cx.simulate_click(at, Modifiers::none());
        let run = Open::Run { stage: StageKind::Prototype, chat: None, run_id: "r12".into() };
        assert_eq!(*events.borrow(), [OfficeEvent::Open(run)]);
        // A person with no live run opens its stage.
        let at = page.read_with(cx, |p, _| p.person_point("01-discuss/plan-critic").unwrap());
        cx.simulate_click(at, Modifiers::none());
        assert_eq!(events.borrow()[1], OfficeEvent::Open(Open::Stage(StageKind::Discuss)));
    }

    #[gpui_kit::test]
    fn a_click_on_a_name_plate_opens_the_stage(cx: &mut TestAppContext) {
        let (page, events, cx) = open(cx, demo::input());
        let plate = map::plate(StageKind::Build);
        let at = page.read_with(cx, |p, _| p.window_point((plate.x + 10.0, plate.y + plate.h / 2.0)));
        cx.simulate_click(at, Modifiers::none());
        assert_eq!(*events.borrow(), [OfficeEvent::Open(Open::Stage(StageKind::Build))]);
    }

    #[gpui_kit::test]
    fn an_office_with_no_rooms_opens_nothing(cx: &mut TestAppContext) {
        let mut empty = demo::input();
        empty.rooms.clear();
        let (page, events, cx) = open(cx, empty);
        for stage in StageKind::ALL {
            let plate = map::plate(stage);
            let at = page.read_with(cx, |p, _| p.window_point((plate.x + 10.0, plate.y + plate.h / 2.0)));
            cx.simulate_click(at, Modifiers::none());
        }
        assert!(events.borrow().is_empty());
    }

    #[gpui_kit::test]
    fn the_person_in_front_gets_the_click_when_2_people_overlap(cx: &mut TestAppContext) {
        let (page, _events, cx) = open(cx, demo::input());
        page.update(cx, |p, _| {
            let find = |id: &str| p.scene.people.iter().find(|x| x.id == id).unwrap().clone();
            let mut people = [find("03-prototype/ux-architect"), find("03-prototype/run/r12")];
            people[0].place = Place::Desk(5);
            people[1].place = Place::Desk(0);
            // The second person walks along the front of the room, past the first person at its desk.
            p.walkers = Walkers::default();
            p.walkers.update(&people[..1], true);
            p.walkers.update(&people, false);
            p.walkers.advance(200.0 / 230.0);
            let [back, front] = [0, 1].map(|i| p.walkers.get(&people[i].id).unwrap().body());
            assert!(front.y > back.y && front.y < back.y + back.h && (front.x - back.x).abs() < 5.0);
            let at = p.window_point((back.x + back.w / 2.0, back.y + back.h - 4.0));
            assert_eq!(p.person_at(at).map(|x| &x.id), Some(&people[1].id));
        });
    }

    #[gpui_kit::test]
    fn a_scroll_pans_the_map_and_cmd_scroll_zooms_at_the_pointer(cx: &mut TestAppContext) {
        let (page, _events, cx) = open(cx, demo::input());
        let id = "03-prototype/run/r12";
        let (at, before) = page.read_with(cx, |p, _| (p.person_point(id).unwrap(), p.camera()));
        let scroll = |x: f32, y: f32, modifiers| ScrollEvent {
            position: at,
            delta: ScrollDelta::Pixels(point(px(x), px(y))),
            modifiers,
            ..Default::default()
        };
        cx.simulate_event(scroll(-30.0, 20.0, Modifiers::none()));
        page.read_with(cx, |p, _| {
            let after = p.camera();
            assert_eq!(after.zoom, before.zoom);
            assert!((after.x - (before.x + 30.0 / before.zoom)).abs() < 0.01);
            assert!((after.y - (before.y - 20.0 / before.zoom)).abs() < 0.01);
        });
        cx.simulate_event(scroll(30.0, -20.0, Modifiers::none()));
        cx.simulate_event(scroll(0.0, 20.0, Modifiers::command()));
        page.read_with(cx, |p, _| {
            assert!(p.camera().zoom > before.zoom);
            let now = p.person_point(id).unwrap();
            assert!(f32::from(now.x - at.x).abs() < 0.5 && f32::from(now.y - at.y).abs() < 0.5);
        });
    }

    #[gpui_kit::test]
    fn the_hover_follows_a_scroll_and_a_change_of_the_scene(cx: &mut TestAppContext) {
        let (page, _events, cx) = open(cx, demo::input());
        let id = "02-feature-lock/product-manager";
        let hover = |cx: &mut VisualTestContext| page.read_with(cx, |p, _| p.hover.clone());
        let at = page.read_with(cx, |p, _| p.person_point(id).unwrap());
        cx.simulate_mouse_move(at, None, Modifiers::none());
        assert_eq!(hover(cx).as_deref(), Some(id));
        // The scroll moves the person away from the pointer, and then back.
        let scroll = |y: f32| ScrollEvent {
            position: at,
            delta: ScrollDelta::Pixels(point(px(0.), px(y))),
            ..Default::default()
        };
        cx.simulate_event(scroll(70.0));
        assert_eq!(hover(cx), None);
        cx.simulate_event(scroll(-70.0));
        assert_eq!(hover(cx).as_deref(), Some(id));
        // The person goes: the way out starts under the pointer, but there is no card.
        page.update(cx, |p, cx| p.set_input("acme-crm", demo::small(false, &[]), cx));
        cx.run_until_parked();
        assert!(page.read_with(cx, |p, _| p.walkers.get(id).is_some()));
        assert_eq!(hover(cx), None);
        // The pointer leaves the map.
        page.update(cx, |p, cx| p.set_input("beta", demo::input(), cx));
        cx.run_until_parked();
        assert_eq!(hover(cx).as_deref(), Some(id));
        cx.simulate_mouse_move(point(px(4.), px(4.)), None, Modifiers::none());
        assert_eq!(hover(cx), None);
    }

    #[gpui_kit::test]
    fn a_read_shows_local_times_and_a_failed_read_keeps_the_picture(cx: &mut TestAppContext) {
        let te = crate::test_util::test_engine();
        te.engine.create_project(ProjectConfig::new("Acme CRM", "Acme", Track::Fixed)).unwrap();
        let (page, _events, cx) = open(cx, demo::input());
        let load = |slug: &str, cx: &mut VisualTestContext| {
            page.update(cx, |p, cx| p.load(te.engine.clone(), slug.into(), cx));
            page.read_with(cx, |p, _| assert_eq!(p.project(), Some(slug)));
            cx.run_until_parked();
        };
        load("gone", cx);
        page.read_with(cx, |p, _| {
            let error = p.error.as_ref().unwrap();
            assert!(error.starts_with("Could not read the project gone: ") && !error.contains(".."), "{error}");
            assert_eq!((p.shown_project(), p.scene().counts.working > 0), (Some("acme-crm"), true));
        });
        assert!(cx.debug_bounds("office-note").is_some());
        // The answer for a project that the person left again does not show.
        page.update(cx, |p, cx| p.load(te.engine.clone(), "gone".into(), cx));
        load("acme-crm", cx);
        page.read_with(cx, |p, _| {
            assert_eq!((p.error.clone(), p.scene().counts.working), (None, 0));
            assert_eq!((p.clock_text)(demo::T0), super::adapter::local_clock(demo::T0));
        });
        // A damaged chat leaves the rest of the office on the screen.
        let studio = sdp_core::Studio::open(&te.dir.path().join("studio")).unwrap();
        let chat = studio.create_chat("acme-crm", StageKind::Discuss, "Pricing", sdp_core::Memory::Shared).unwrap();
        let folder = studio.stage_dir("acme-crm", StageKind::Discuss).join("chats").join(&chat.id);
        std::fs::write(folder.join("thread.jsonl"), "<<<<<<< HEAD\n{}\n").unwrap();
        cx.executor().advance_clock(super::READ_PAUSE);
        load("acme-crm", cx);
        page.read_with(cx, |p, _| {
            assert!(p.error.as_ref().unwrap().contains("the chat Pricing (Discuss)"));
            assert_eq!(p.scene().rooms.len(), 6);
        });
        // An error that ends with a period, or has more lines.
        assert_eq!(read_error("a", "Not here."), "Could not read the project a: Not here. Check the studio folder.");
        assert_eq!(read_error("a", "bad\n | 1"), "Could not read the project a: bad. Check the studio folder.");
    }

    #[gpui_kit::test]
    fn reduced_motion_asks_for_no_picture(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_reduce_motion(true));
        let (page, _events, cx) = open(cx, demo::small(false, &[]));
        page.update(cx, |p, cx| p.set_input("acme-crm", demo::input(), cx));
        cx.run_until_parked();
        page.read_with(cx, |p, _| {
            assert!(!p.walkers.moving() && p.scene().counts.working > 0);
            assert!(p.calm.is_none() && p.clock.is_none());
        });
    }

    #[gpui_kit::test]
    fn the_setting_of_the_app_wins_over_the_motion_of_the_system(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.toml");
        cx.update(|cx| cx.set_global(SettingsStore::open(file).0));
        let (page, _events, cx) = open(cx, demo::small(false, &[]));
        for (choice, system, walks) in [
            (OfficeMotion::System, false, true),
            (OfficeMotion::System, true, false),
            (OfficeMotion::Reduced, false, false),
            (OfficeMotion::Full, true, true),
        ] {
            cx.update(|_, cx| {
                cx.set_reduce_motion(system);
                SettingsStore::change(cx, |s| s.prefs.office_motion = choice).unwrap();
            });
            page.update(cx, |p, cx| p.set_input("acme-crm", demo::small(false, &[]), cx));
            page.update(cx, |p, _| p.walkers.settle());
            cx.run_until_parked();
            page.update(cx, |p, cx| p.set_input("acme-crm", demo::input(), cx));
            page.read_with(cx, |p, _| assert_eq!(p.walkers.moving(), walks, "{choice:?}, system {system}"));
        }
    }

    #[gpui_kit::test]
    fn hover_shows_the_card_of_the_person_under_the_pointer(cx: &mut TestAppContext) {
        let (page, _events, cx) = open(cx, demo::input());
        let id = "02-feature-lock/product-manager";
        let at = page.read_with(cx, |p, _| p.person_point(id).unwrap());
        cx.simulate_mouse_move(at, None, Modifiers::none());
        page.read_with(cx, |p, _| assert_eq!(p.hover.as_deref(), Some(id)));
        // The floor beside the rug, with nobody on it.
        let room = map::room(StageKind::FeatureLock);
        let floor = page.read_with(cx, |p, _| p.window_point((room.x + room.w / 2.0, room.y + room.h * 0.45)));
        cx.simulate_mouse_move(floor, None, Modifiers::none());
        page.read_with(cx, |p, _| assert_eq!(p.hover, None));
    }

    #[gpui_kit::test]
    fn a_drag_pans_the_map_and_sends_no_open_event(cx: &mut TestAppContext) {
        let (page, events, cx) = open(cx, demo::input());
        let (at, before) = page.read_with(cx, |p, _| (p.person_point("01-discuss/plan-critic").unwrap(), p.camera()));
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
        let (at, fit) = page.read_with(cx, |p, _| (p.person_point(id).unwrap(), p.camera()));
        cx.simulate_event(PinchEvent { position: at, delta: 0.5, ..Default::default() });
        page.read_with(cx, |p, _| {
            assert!((p.camera().zoom - (fit.zoom * 1.5).min(camera::ZOOM_MAX)).abs() < 0.001);
            // The person stays under the pointer.
            let now = p.person_point(id).unwrap();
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

    #[gpui_kit::test]
    fn tab_and_enter_open_the_same_thing_as_a_click(cx: &mut TestAppContext) {
        let (page, events, cx) = open(cx, demo::input());
        let focused = |cx: &mut VisualTestContext| page.read_with(cx, |p, _| p.focused.clone());
        cx.simulate_keystrokes("enter");
        assert!(events.borrow().is_empty());
        cx.simulate_keystrokes("tab");
        assert_eq!(focused(cx).as_deref(), Some("01-discuss/plan-architect"));
        cx.simulate_keystrokes("enter");
        let run = Open::Run { stage: StageKind::Discuss, chat: None, run_id: "r3".into() };
        assert_eq!(*events.borrow(), [OfficeEvent::Open(run)]);
        cx.simulate_keystrokes("tab tab shift-tab enter");
        assert_eq!(focused(cx).as_deref(), Some("01-discuss/plan-critic"));
        assert_eq!(events.borrow()[1], OfficeEvent::Open(Open::Stage(StageKind::Discuss)));
        // Shift+Tab from the first person goes to the last button of the strip, and Tab comes back.
        cx.simulate_keystrokes("shift-tab shift-tab");
        assert_eq!(focused(cx), None);
        cx.simulate_keystrokes("tab");
        assert_eq!(focused(cx).as_deref(), Some("01-discuss/plan-architect"));
        // Tab from the last person goes through the 9 buttons of the strip to the first person.
        cx.simulate_keystrokes("shift-tab");
        page.update(cx, |p, cx| p.set_focus("05-build/run/r20".into(), cx));
        cx.update(|window, cx| {
            let handle = page.read(cx).focus.clone();
            window.focus(&handle, cx);
        });
        cx.simulate_keystrokes("tab tab tab tab tab tab tab tab tab");
        assert_eq!(focused(cx), None);
        cx.simulate_keystrokes("tab");
        assert_eq!(focused(cx).as_deref(), Some("01-discuss/plan-architect"));
        // A person who is no longer in the office loses the focus.
        page.update(cx, |p, cx| p.set_input("acme-crm", demo::small(false, &[]), cx));
        assert_eq!(focused(cx), None);
    }

    #[gpui_kit::test]
    fn the_camera_moves_to_a_focused_person_outside_the_view(cx: &mut TestAppContext) {
        let (page, _events, cx) = open(cx, demo::input());
        let id = "05-build/run/r20";
        // Zoom in at the top left corner: the Build room leaves the view.
        page.update(cx, |p, _| p.camera.zoom_at(camera::ZOOM_MAX, (0.0, 0.0), p.view_size()));
        page.read_with(cx, |p, _| assert!(!p.view.contains(&p.person_point(id).unwrap())));
        cx.simulate_keystrokes("shift-tab");
        page.read_with(cx, |p, _| {
            assert_eq!(p.focused.as_deref(), Some(id));
            assert_eq!(p.marked(), Some(id));
            assert!(p.view.contains(&p.person_point(id).unwrap()));
        });
    }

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
        cx.simulate_keystrokes("tab tab tab enter");
        assert_eq!(*events.borrow(), [OfficeEvent::Open(Open::Stage(StageKind::Discuss))]);
        // A click on a row opens it.
        let row = cx.debug_bounds("office-row-03-prototype/run/r12").unwrap();
        let page_width = cx.update(|window, _| window.viewport_size().width);
        assert!((row.center().x - page_width / 2.0).abs() < px(1.0), "the list is in the middle: {row:?}");
        assert!(row.size.width <= super::LIST_WIDTH && row.left() > px(0.0));
        let at = row.center();
        cx.simulate_click(at, Modifiers::none());
        let run = Open::Run { stage: StageKind::Prototype, chat: None, run_id: "r12".into() };
        assert_eq!(events.borrow()[1..], [OfficeEvent::Open(run)]);
        // The list does not draw the map, so the clock of the map stands still.
        let time = |cx: &mut VisualTestContext| page.read_with(cx, |p, _| p.clock);
        cx.executor().advance_clock(super::CALM * 2);
        cx.run_until_parked();
        let rest = time(cx);
        cx.executor().advance_clock(super::CALM * 4);
        cx.run_until_parked();
        assert_eq!(time(cx), rest);
        // The focus goes through the rows that the map does not show, and it does not stay on 1 of them.
        cx.simulate_keystrokes("tab tab tab tab tab tab");
        page.read_with(cx, |p, _| assert_eq!(p.focused.as_deref(), Some("03-prototype/run/r18")));
        cx.simulate_keystrokes("l");
        page.read_with(cx, |p, _| assert_eq!((p.mode(), p.focused.clone()), (Mode::Map, None)));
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
                page.set_input("acme-crm", demo::input(), cx);
                page
            });
            let other = cx.focus_handle();
            window.focus(&other, cx);
            TwoParts { page, other }
        });
        cx.run_until_parked();
        let page = root.read_with(cx, |r, _| r.page.clone());
        let state =
            |cx: &mut VisualTestContext| page.read_with(cx, |p, _| (p.mode(), p.camera(), p.focused.clone(), p.you()));
        let before = state(cx);
        cx.simulate_keystrokes("l = - 0 tab enter w a s d up down left right");
        assert_eq!(state(cx), before);
        // With the focus in the office, the same key works.
        cx.update(|window, cx| {
            let handle = page.read(cx).focus.clone();
            window.focus(&handle, cx);
        });
        cx.simulate_keystrokes("l");
        assert_eq!(state(cx).0, Mode::List);
    }

    #[test]
    fn the_strip_texts_use_the_counts() {
        let texts = count_texts(Counts { working: 2, queued: 1, held: 0, waiting_stages: 1 });
        assert_eq!(texts, ["2 working", "1 in the queue", "1 stage waits on you"]);
        let queue = |queued, held| count_texts(Counts { queued, held, ..Default::default() })[1].clone();
        assert_eq!(queue(1, 1), "1 waits for the usage limit");
        assert_eq!(queue(3, 3), "3 wait for the usage limit");
        assert_eq!(queue(3, 1), "2 in the queue · 1 waits for the usage limit");
        assert_eq!(
            count_texts(Counts { working: 0, queued: 0, held: 0, waiting_stages: 2 })[2],
            "2 stages wait on you"
        );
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
        // With nobody in that state, the focus stays.
        page.update(cx, |p, cx| p.set_input("acme-crm", demo::small(false, &[]), cx));
        page.update(cx, |p, cx| p.focus_count(CountKind::Queued, cx));
        page.read_with(cx, |p, _| assert_eq!(p.focused, None));
    }

    /// Goes `n` steps back from the first person, to a button of the strip, and presses Enter.
    fn press_strip(page: &Entity<OfficePage>, n: usize, cx: &mut VisualTestContext) {
        page.update(cx, |p, _| p.focused = None);
        cx.simulate_keystrokes(&format!("tab{}", " shift-tab".repeat(n)));
        press_enter(cx);
    }

    /// A button does its work when the key goes up.
    fn press_enter(cx: &mut VisualTestContext) {
        cx.simulate_keystrokes("enter");
        cx.simulate_event(KeyUpEvent { keystroke: Keystroke::parse("enter").unwrap() });
        cx.run_until_parked();
    }

    #[gpui_kit::test]
    fn the_keys_reach_the_buttons_of_the_strip(cx: &mut TestAppContext) {
        let (page, events, cx) = open(cx, demo::input());
        page.update(cx, |p, cx| p.set_projects(vec![("beta".into(), "Beta".into())], cx));
        cx.run_until_parked();
        let fit = page.read_with(cx, |p, _| p.camera());
        press_strip(&page, 1, cx);
        page.read_with(cx, |p, _| assert!(p.camera().zoom > fit.zoom));
        press_strip(&page, 5, cx);
        page.read_with(cx, |p, _| assert_eq!(p.focused.as_deref(), Some("03-prototype/frontend-developer")));
        assert!(events.borrow().is_empty(), "Enter on a button opens no person");
        // The project button is the first. Its list is reachable too.
        press_strip(&page, 9, cx);
        page.read_with(cx, |p, _| assert!(p.menu_open));
        cx.simulate_keystrokes("tab");
        press_enter(cx);
        assert_eq!(*events.borrow(), [OfficeEvent::SelectProject("beta".into())]);
    }

    /// 10 pictures for each second.
    fn pictures(page: &Entity<OfficePage>, count: usize, cx: &mut VisualTestContext) {
        for _ in 0..count {
            cx.executor().advance_clock(std::time::Duration::from_millis(100));
            page.update(cx, |_, cx| cx.notify());
            cx.run_until_parked();
        }
    }

    fn double_click(page: &Entity<OfficePage>, at: (f32, f32), cx: &mut VisualTestContext) {
        let position = page.read_with(cx, |p, _| p.window_point(at));
        let (button, modifiers) = (MouseButton::Left, Modifiers::none());
        for click_count in [1, 2] {
            cx.simulate_event(MouseDownEvent { button, position, modifiers, click_count, first_mouse: false });
            cx.simulate_event(MouseUpEvent { button, position, modifiers, click_count });
        }
        cx.run_until_parked();
    }

    #[gpui_kit::test]
    fn the_arrows_and_wasd_walk_you_and_nothing_else_does(cx: &mut TestAppContext) {
        let (page, events, cx) = open(cx, demo::input());
        let you = |cx: &mut VisualTestContext| page.read_with(cx, |p, _| p.you());
        let start = map::front_door(StageKind::Prototype);
        assert_eq!(you(cx), start, "the newest stage with work in it");
        cx.simulate_keystrokes("right d");
        page.read_with(cx, |p, _| {
            assert_eq!(p.you(), (start.0 + 40.0, start.1));
            assert!(p.you.at.0 < p.you().0 && p.you.heading().is_some());
        });
        pictures(&page, 4, cx);
        page.read_with(cx, |p, _| assert_eq!((p.you.at, p.you.heading()), (p.you(), None)));
        for (keys, dx, dy) in [("up w", 0.0, -20.0), ("down s", 0.0, 20.0), ("left a", -40.0, 0.0)] {
            let before = you(cx);
            cx.simulate_keystrokes(keys);
            pictures(&page, 4, cx);
            let after = you(cx);
            // The front of the room is 12 art pixels deep.
            assert_eq!(after.0 - before.0, dx, "{keys}");
            assert!((after.1 - before.1) * dy >= 0.0 && ((after.1 - before.1).abs() > 0.0) == (dy != 0.0), "{keys}");
        }
        let there = you(cx);
        page.update(cx, |p, cx| p.set_input("acme-crm", demo::small(true, &[]), cx));
        cx.simulate_keystrokes("l up down left right");
        assert_eq!(you(cx), there, "not in the list");
        cx.simulate_keystrokes("l");
        page.update(cx, |p, _| p.menu_open = true);
        cx.simulate_keystrokes("left");
        assert_eq!(you(cx), there, "not below the list of the projects");
        assert!(events.borrow().is_empty());
        page.update(cx, |p, cx| p.set_input("north", demo::small(true, &[]), cx));
        assert_eq!(you(cx), map::front_door(StageKind::Discuss), "another project");
    }

    #[gpui_kit::test]
    fn the_person_next_to_you_has_the_card_and_opens_with_enter(cx: &mut TestAppContext) {
        let (page, events, cx) = open(cx, demo::input());
        cx.update(|_, cx| crate::shell::actions::bind_keys(cx));
        let marked = |cx: &mut VisualTestContext| page.read_with(cx, |p, _| p.marked().map(str::to_string));
        cx.simulate_keystrokes("enter");
        assert!(events.borrow().is_empty() && marked(cx).is_none());
        // The lead of Feature Lock waits in the free part of its room. "You" stands on the same place.
        let lead = "02-feature-lock/product-manager";
        let spot = map::spot(StageKind::FeatureLock, Place::Front).unwrap();
        page.update(cx, |p, _| assert!(p.you.go((spot.x + 40.0, spot.y))));
        assert_eq!(marked(cx), None, "not on the way");
        pictures(&page, 100, cx);
        assert_eq!(marked(cx).as_deref(), Some(lead));
        cx.simulate_keystrokes("enter");
        let open_lead = OfficeEvent::Open(Open::Stage(StageKind::FeatureLock));
        assert_eq!(*events.borrow(), std::slice::from_ref(&open_lead));
        // Escape takes the card away, and the next step brings it back.
        cx.simulate_keystrokes("escape");
        assert_eq!(marked(cx), None);
        cx.simulate_keystrokes("left left");
        pictures(&page, 4, cx);
        assert_eq!(marked(cx).as_deref(), Some(lead));
        // "You" is now in front of the lead. A click is for the lead, and the pointer of another person wins.
        page.read_with(cx, |p, _| assert_eq!(p.you.at.0, spot.x));
        let click = page.read_with(cx, |p, _| p.person_point(lead).unwrap());
        cx.simulate_click(click, Modifiers::none());
        assert_eq!(*events.borrow(), [open_lead.clone(), open_lead]);
        let other = page.read_with(cx, |p, _| p.person_point("03-prototype/run/r12").unwrap());
        cx.simulate_mouse_move(other, None, Modifiers::none());
        assert_eq!(marked(cx).as_deref(), Some("03-prototype/run/r12"));
        page.update(cx, |p, _| p.hidden());
        page.update(cx, |_, cx| cx.notify());
        assert_eq!(marked(cx), None);
    }

    #[gpui_kit::test]
    fn a_double_click_on_the_floor_walks_you_there(cx: &mut TestAppContext) {
        let (page, events, cx) = open(cx, demo::input());
        let start = page.read_with(cx, |p, _| p.you());
        let room = map::room(StageKind::Build);
        // A window on the wall.
        double_click(&page, (room.x + 300.0, room.y + 40.0), cx);
        page.read_with(cx, |p, _| assert_eq!((p.you(), p.you.heading()), (start, None)));
        // The rug of Build, where nobody stands.
        let rug = (room.x + 322.0, room.y + 260.0);
        double_click(&page, rug, cx);
        page.read_with(cx, |p, _| assert!(p.you.heading().is_some()));
        pictures(&page, 100, cx);
        page.read_with(cx, |p, _| {
            let far = (p.you.at.0 - rug.0).abs().max((p.you.at.1 - rug.1).abs());
            assert!(far < 1.0 && p.you.heading().is_none(), "{:?}", p.you.at);
        });
        assert!(events.borrow().is_empty());
    }

    #[gpui_kit::test]
    fn the_first_step_in_a_quiet_office_is_a_walk(cx: &mut TestAppContext) {
        let (page, _events, cx) = open(cx, demo::small(true, &[]));
        for _ in 0..2 {
            cx.simulate_keystrokes("right");
            page.read_with(cx, |p, _| assert!(p.you.heading().is_some()));
            pictures(&page, 4, cx);
            cx.executor().advance_clock(super::PAUSE * 10);
        }
        let (x, y) = page.read_with(cx, |p, _| p.you());
        double_click(&page, (x + 100.0, y), cx);
        page.read_with(cx, |p, _| assert!(p.you.heading().is_some()));
    }

    #[gpui_kit::test]
    fn with_reduced_motion_you_changes_place_with_no_walk(cx: &mut TestAppContext) {
        let (page, _events, cx) = open(cx, demo::input());
        cx.update(|_, cx| {
            crate::shell::actions::bind_keys(cx);
            cx.set_reduce_motion(true);
        });
        let start = page.read_with(cx, |p, _| p.you.at);
        cx.simulate_keystrokes("right");
        page.read_with(cx, |p, _| assert_eq!((p.you.at, p.you.heading()), ((start.0 + 20.0, start.1), None)));
        // The card shows at once, with no other picture.
        assert!(cx.debug_bounds("office-card").is_none());
        let spot = map::spot(StageKind::FeatureLock, Place::Front).unwrap();
        double_click(&page, (spot.x + 40.0, spot.y), cx);
        assert!(cx.debug_bounds("office-card").is_some());
        cx.simulate_keystrokes("escape");
        assert!(cx.debug_bounds("office-card").is_none());
        cx.simulate_keystrokes("left");
        assert!(cx.debug_bounds("office-card").is_some());
    }

    #[gpui_kit::test]
    fn a_move_key_ends_a_long_walk_and_the_camera_shows_you(cx: &mut TestAppContext) {
        let (page, _events, cx) = open(cx, demo::input());
        cx.simulate_resize(size(px(500.0), px(400.0)));
        cx.simulate_keystrokes("= = = =");
        let room = map::room(StageKind::Discuss);
        page.update(cx, |p, cx| {
            assert!(p.you.go((room.x + 100.0, room.y + 168.0)));
            cx.notify();
        });
        pictures(&page, 5, cx);
        let at = page.read_with(cx, |p, _| p.you.at);
        cx.simulate_keystrokes("down");
        page.read_with(cx, |p, _| {
            let goal = p.you();
            assert!(goal.0 == at.0 && goal.1 > at.1 && goal.1 <= at.1 + 20.0, "{at:?} to {goal:?}");
            let ((x, y), (w, h)) = (p.camera.to_view(goal), p.view_size());
            assert!(x > 0.0 && x < w && y > 0.0 && y < h, "({x}, {y})");
        });
    }

    #[gpui_kit::test]
    fn a_third_click_keeps_the_card_for_the_end_of_the_walk(cx: &mut TestAppContext) {
        let (page, _events, cx) = open(cx, demo::input());
        let spot = map::spot(StageKind::FeatureLock, Place::Front).unwrap();
        let floor = (spot.x + 60.0, spot.y + 40.0);
        let (button, modifiers) = (MouseButton::Left, Modifiers::none());
        let third = |cx: &mut VisualTestContext| {
            let position = page.read_with(cx, |p, _| p.window_point(floor));
            cx.simulate_event(MouseDownEvent { button, position, modifiers, click_count: 3, first_mouse: false });
            cx.simulate_event(MouseUpEvent { button, position, modifiers, click_count: 3 });
        };
        page.update(cx, |p, _| assert!(p.you.go((spot.x + 40.0, spot.y))));
        third(cx);
        pictures(&page, 100, cx);
        page.read_with(cx, |p, _| assert!(p.you.heading().is_none() && p.marked().is_some()));
        // Also when the walk was short.
        third(cx);
        page.read_with(cx, |p, _| assert!(p.marked().is_some()));
    }

    #[gpui_kit::test]
    fn one_escape_closes_the_card_that_shows(cx: &mut TestAppContext) {
        let (page, _events, cx) = open(cx, demo::input());
        cx.update(|_, cx| crate::shell::actions::bind_keys(cx));
        let spot = map::spot(StageKind::FeatureLock, Place::Front).unwrap();
        page.update(cx, |p, _| assert!(p.you.go((spot.x + 40.0, spot.y))));
        pictures(&page, 100, cx);
        // A key press ends a hover, but a scroll after it brings the person under the pointer.
        cx.simulate_keystrokes("=");
        let position = page.read_with(cx, |p, _| p.person_point("03-prototype/run/r12").unwrap());
        let delta = ScrollDelta::Pixels(point(px(0.0), px(0.0)));
        cx.simulate_event(ScrollEvent { position, delta, ..Default::default() });
        page.read_with(cx, |p, _| assert_eq!(p.marked(), Some("03-prototype/run/r12")));
        assert!(cx.debug_bounds("office-card").is_some());
        cx.simulate_keystrokes("escape");
        page.read_with(cx, |p, _| assert_eq!(p.marked(), None));
        assert!(cx.debug_bounds("office-card").is_none());
    }

    #[gpui_kit::test]
    fn the_place_from_before_a_restart_is_for_its_project_only(cx: &mut TestAppContext) {
        let (page, _events, cx) = open(cx, demo::input());
        cx.simulate_keystrokes("right");
        let there = page.read_with(cx, |p, _| p.you());
        for (project, want) in [("acme-crm", there), ("north", map::front_door(StageKind::Prototype))] {
            let kept = page.read_with(cx, |p, _| p.keep());
            let next = cx.update(|_, cx| cx.new(OfficePage::new));
            next.update(cx, |p, cx| {
                p.restore(kept);
                p.set_input(project, demo::input(), cx);
                assert_eq!(p.you(), want, "{project}");
            });
        }
    }

    #[gpui_kit::test]
    fn the_camera_keeps_you_in_the_view(cx: &mut TestAppContext) {
        let (page, _events, cx) = open(cx, demo::input());
        cx.simulate_resize(size(px(500.0), px(400.0)));
        cx.simulate_keystrokes("= = = =");
        for _ in 0..40 {
            cx.simulate_keystrokes("up");
            pictures(&page, 1, cx);
            page.read_with(cx, |p, _| {
                let (x, y) = p.camera.to_view(p.you());
                let (w, h) = p.view_size();
                assert!(x > 0.0 && x < w && y > 0.0 && y < h, "({x}, {y})");
            });
        }
        page.read_with(cx, |p, _| assert!(p.you().1 <= map::front_door(StageKind::Discuss).1));
    }

    #[gpui_kit::test]
    fn escape_closes_the_project_menu(cx: &mut TestAppContext) {
        let (page, events, cx) = open(cx, demo::input());
        let app_keys = Rc::new(Cell::new(0));
        let count = app_keys.clone();
        cx.update(|_, cx| {
            crate::shell::actions::bind_keys(cx);
            cx.on_action(move |_: &CloseSheet, _| count.set(count.get() + 1));
        });
        let state = |cx: &mut VisualTestContext| page.read_with(cx, |p, _| (p.menu_open, app_keys.get()));
        press_strip(&page, 9, cx);
        assert_eq!(state(cx), (true, 0));
        cx.simulate_keystrokes("escape");
        assert_eq!(state(cx), (false, 0));
        assert!(events.borrow().is_empty());
        // With no menu, Escape goes on to the app.
        cx.simulate_keystrokes("escape");
        assert_eq!(state(cx), (false, 1));
    }

    #[gpui_kit::test]
    fn a_narrow_strip_keeps_its_zoom_buttons(cx: &mut TestAppContext) {
        let (page, _events, cx) = open(cx, demo::input());
        let long = "Northwind field service portal for partners".to_string();
        page.update(cx, |p, cx| p.set_projects(vec![("acme-crm".into(), long)], cx));
        // The smallest window of the app gives the page 752 px.
        for width in [900.0, 752.0, 600.0, 480.0] {
            cx.simulate_resize(size(px(width), px(500.0)));
            cx.run_until_parked();
            let mut left = px(0.0);
            let counts = ["office-count-working", "office-count-queued", "office-count-waits"];
            // The numbers have no place below 600 px.
            let counts = counts.into_iter().filter(|_| width >= 600.0);
            let zoom = ["office-zoom-out", "office-fit"];
            for id in ["office-project", "office-mode-map", "office-mode-list"].into_iter().chain(counts).chain(zoom) {
                let b = cx.debug_bounds(id).unwrap();
                assert!(b.left() >= left && b.size.width > px(20.0), "{id} at {width}: {b:?}");
                left = b.right();
            }
            let last = cx.debug_bounds("office-zoom-in").unwrap();
            assert!(last.left() >= left && last.right() <= px(width), "at {width}: {last:?}");
        }
    }

    #[gpui_kit::test]
    fn the_strip_buttons_do_their_work(cx: &mut TestAppContext) {
        let (page, events, cx) = open(cx, demo::input());
        let projects = vec![("acme-crm".to_string(), "Acme CRM".to_string()), ("beta".to_string(), "Beta".to_string())];
        page.update(cx, |p, cx| p.set_projects(projects, cx));
        cx.run_until_parked();
        let click = |what: &'static str, cx: &mut VisualTestContext| {
            let at = cx.debug_bounds(what).unwrap().center();
            cx.simulate_click(at, Modifiers::none());
            cx.run_until_parked();
        };
        click("office-count-queued", cx);
        page.read_with(cx, |p, _| assert_eq!(p.focused.as_deref(), Some("03-prototype/frontend-developer")));
        // After a click on the strip, the keys of the office still work.
        cx.simulate_keystrokes("enter");
        let run = Open::Run { stage: StageKind::Prototype, chat: None, run_id: "r13".into() };
        assert_eq!(*events.borrow(), [OfficeEvent::Open(run)]);
        let fit = page.read_with(cx, |p, _| p.camera());
        click("office-zoom-in", cx);
        page.read_with(cx, |p, _| assert!(p.camera().zoom > fit.zoom));
        click("office-zoom-out", cx);
        click("office-zoom-out", cx);
        page.read_with(cx, |p, _| assert!(p.camera().zoom < fit.zoom));
        click("office-fit", cx);
        page.read_with(cx, |p, _| assert_eq!(p.camera(), fit));
        click("office-mode-list", cx);
        page.read_with(cx, |p, _| assert_eq!(p.mode(), Mode::List));
        click("office-mode-map", cx);
        page.read_with(cx, |p, _| assert_eq!(p.mode(), Mode::Map));
        // The list of the projects opens, and a click outside closes it with no other effect.
        click("office-project", cx);
        page.read_with(cx, |p, _| assert!(p.menu_open));
        click("office-fit", cx);
        page.read_with(cx, |p, _| assert!(!p.menu_open));
        assert_eq!(events.borrow().len(), 1);
        click("office-project", cx);
        click("office-project-beta", cx);
        assert_eq!(events.borrow().last(), Some(&OfficeEvent::SelectProject("beta".into())));
        page.read_with(cx, |p, _| assert!(!p.menu_open));
    }
}
