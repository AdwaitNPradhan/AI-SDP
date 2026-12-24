//! The office view: a map of the 6 stages with a character for each agent and each live run.
// Used from the next office tasks on; remove this line when the page is wired.
#![allow(dead_code)]

mod art;
pub mod camera;
mod card;
#[cfg(any(test, feature = "dev-seed"))]
pub mod demo;
mod paint;
mod walk;

use std::time::{Duration, Instant};

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sdp_core::StageKind;
use sdp_core::office::{Dot, OfficeInput, Open, Person, PersonState, Scene, map, scene};

use crate::theme::Tokens;
use crate::views::parts::{DotState, run_dot};
use art::Art;
use camera::Camera;
use walk::Walkers;

/// The key context of the page. Every office key is bound in this context only.
pub const CONTEXT: &str = "Office";

/// What the page asks the app to do. The page opens nothing itself.
#[derive(Debug, Clone, PartialEq)]
pub enum OfficeEvent {
    Open(Open),
    SelectProject(String),
}

actions!(office, [ZoomIn, ZoomOut, Fit, FocusNext, FocusPrev, OpenFocused]);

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
    ]);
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

/// The time between 2 pictures while people only type or read. A walk uses each frame of the screen.
const CALM: Duration = Duration::from_millis(180);

pub struct OfficePage {
    input: Option<OfficeInput>,
    scene: Scene,
    walkers: Walkers,
    art: Art,
    /// The start of the animation clock, and the time of the last frame.
    clock: Option<(Instant, Instant)>,
    /// Waits for the next picture of people who type or read.
    calm: Option<Task<()>>,
    camera: Camera,
    /// The bounds of the map area in the window. Prepaint sets it.
    view: Bounds<Pixels>,
    /// True until the first layout. Then the camera fits the map.
    fit_pending: bool,
    /// The id of the person under the pointer.
    hover: Option<String>,
    /// The id of the person with the keyboard focus.
    focused: Option<String>,
    drag: Option<Drag>,
    /// Gives the text of a time for the card.
    clock_text: fn(i64) -> String,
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
            walkers: Walkers::default(),
            art: Art::default(),
            clock: None,
            calm: None,
            camera: Camera { zoom: 1.0, x: 0.0, y: 0.0 },
            view: Bounds::default(),
            fit_pending: true,
            hover: None,
            focused: None,
            drag: None,
            clock_text: card::utc_clock,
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
        // The people of the first scene are in their places. Later people come in through the door.
        let still = self.input.is_none() || cx.reduce_motion();
        self.walkers.update(&self.scene.people, still);
        if self.focused.as_ref().is_some_and(|id| !self.people().iter().any(|p| p.id == *id)) {
            self.focused = None;
        }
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

    /// The window point of the middle of a person, also while the person walks.
    pub(crate) fn person_point(&self, id: &str, _cx: &App) -> Option<Point<Pixels>> {
        let (x, y) = self.walkers.get(id)?.at;
        Some(self.window_point((x, y - map::PERSON_H / 2.0)))
    }

    /// Look checks: shows the card of a person without a pointer.
    #[cfg(feature = "dev-seed")]
    pub fn show_card(&mut self, id: String) {
        self.hover = Some(id);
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
        let body = |w: &&walk::Walker| w.body().contains(at);
        self.walkers.all().filter(body).max_by(|a, b| a.at.1.total_cmp(&b.at.1)).map(|w| &w.person)
    }

    /// What a click at a window point opens: the work of a person, or the stage of a name plate.
    fn open_at(&self, at: Point<Pixels>) -> Option<Open> {
        if let Some(person) = self.person_at(at) {
            return Some(person.open.clone());
        }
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
                    self.hover = None;
                    cx.notify();
                }
            }
            _ => {
                // The button went up outside the map.
                self.drag = None;
                let hover = self.person_at(e.position).map(|p| p.id.clone());
                if self.hover != hover {
                    self.hover = hover;
                    cx.notify();
                }
            }
        }
    }

    fn mouse_up(&mut self, e: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.drag.take().is_some_and(|d| !d.moved)
            && let Some(open) = self.open_at(e.position)
        {
            cx.emit(OfficeEvent::Open(open));
        }
    }

    fn scrolled(&mut self, e: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        let d = e.delta.pixel_delta(window.line_height());
        if e.modifiers.platform {
            self.camera.zoom_at((f32::from(d.y) * 0.01).exp(), self.view_point(e.position));
        } else {
            self.camera.pan((f32::from(d.x), f32::from(d.y)), self.view_size());
        }
        self.hover = None;
        cx.notify();
    }

    fn pinched(&mut self, e: &PinchEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.camera.zoom_at(1.0 + e.delta, self.view_point(e.position));
        cx.notify();
    }

    /// Zooms around the pointer, or around the middle when the pointer is not on the map.
    fn zoom_key(&mut self, factor: f32, window: &mut Window, cx: &mut Context<Self>) {
        let at = window.mouse_position();
        let at = if self.view.contains(&at) { at } else { self.view.center() };
        self.camera.zoom_at(factor, self.view_point(at));
        cx.notify();
    }

    fn fit(&mut self, cx: &mut Context<Self>) {
        self.camera = Camera::fit(self.view_size());
        cx.notify();
    }

    /// The people that the focus keys go through, in scene order.
    fn people(&self) -> &[Person] {
        &self.scene.people
    }

    /// The person with the ring and the card: under the pointer, or else with the keyboard focus.
    fn marked(&self) -> Option<&str> {
        self.hover.as_deref().or(self.focused.as_deref())
    }

    /// Moves the focus to the next or the last person. The ring goes around.
    fn step_focus(&mut self, forward: bool, cx: &mut Context<Self>) {
        let people = self.people();
        let n = people.len();
        if n == 0 {
            return;
        }
        let at = self.focused.as_ref().and_then(|id| people.iter().position(|p| p.id == *id));
        let next = match (at, forward) {
            (Some(i), true) => (i + 1) % n,
            (Some(i), false) => (i + n - 1) % n,
            (None, true) => 0,
            (None, false) => n - 1,
        };
        self.set_focus(people[next].id.clone(), cx);
    }

    /// Puts the focus on a person and moves the camera when the person is outside the view.
    fn set_focus(&mut self, id: String, cx: &mut Context<Self>) {
        // The keys now say who has the ring, not a pointer that rests on the map.
        self.hover = None;
        if let Some(w) = self.walkers.get(&id) {
            // With space for the speech bubble and the name tag.
            let b = w.body();
            let block = map::Rect { x: b.x - b.w / 2.0, y: b.y - 24.0, w: b.w * 2.0, h: b.h + 44.0 };
            self.camera.keep_visible(block, self.view_size());
        }
        self.focused = Some(id);
        cx.notify();
    }

    fn open_focused(&mut self, cx: &mut Context<Self>) {
        let open = self.focused.as_ref().and_then(|id| self.people().iter().find(|p| p.id == *id));
        if let Some(open) = open.map(|p| p.open.clone()) {
            cx.emit(OfficeEvent::Open(open));
        }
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
        let dark = gpui_kit::component::Theme::global(cx).is_dark();
        paint::Frame {
            camera: self.camera,
            tokens: Tokens::get(cx),
            dark,
            art: self.art.get(dark, cx),
            time,
            rooms: self.scene.rooms.clone(),
            people: self.walkers.all().cloned().collect(),
            marked: self.marked().map(str::to_string),
        }
    }

    /// Moves the people and asks for the next frame when 1 is necessary. Returns the animation time in seconds.
    fn tick(&mut self, window: &mut Window, cx: &mut Context<Self>) -> f32 {
        if cx.reduce_motion() {
            self.walkers.settle();
            return 0.0;
        }
        let now = cx.background_executor().now();
        let (start, last) = *self.clock.get_or_insert((now, now));
        self.clock = Some((start, now));
        // After a pause of the page, people continue from where they were.
        let step = now.duration_since(last).as_secs_f32().min(0.1);
        self.walkers.advance(step);
        if self.walkers.moving() {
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

fn dot_state(dot: Dot) -> DotState {
    match dot {
        Dot::Waiting => DotState::Waiting,
        Dot::Running => DotState::Running,
        Dot::Done => DotState::Done,
        Dot::Failed => DotState::Failed,
        Dot::Cancelled => DotState::Cancelled,
        Dot::Interrupted => DotState::Interrupted,
    }
}

impl Render for OfficePage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Tokens::get(cx);
        let (page, painted) = (cx.entity(), cx.entity());
        // The page draws the map in 1 canvas. `canvas` has no clip and no cache of its own.
        let map_area = canvas(
            move |bounds, window, cx| page.update(cx, |p, cx| p.frame(bounds, window, cx)),
            move |bounds, frame, window, cx| {
                let shapes = paint::paint(&frame, bounds, window, cx);
                painted.update(cx, |p, _| p.shapes = shapes);
            },
        );
        div()
            .id("office")
            .size_full()
            .bg(t.bg)
            .track_focus(&self.focus)
            .key_context(CONTEXT)
            .when(self.hover.is_some(), |d| d.cursor_pointer())
            .on_action(cx.listener(|this, _: &ZoomIn, window, cx| this.zoom_key(ZOOM_STEP, window, cx)))
            .on_action(cx.listener(|this, _: &ZoomOut, window, cx| this.zoom_key(1.0 / ZOOM_STEP, window, cx)))
            .on_action(cx.listener(|this, _: &Fit, _, cx| this.fit(cx)))
            .on_action(cx.listener(|this, _: &FocusNext, _, cx| this.step_focus(true, cx)))
            .on_action(cx.listener(|this, _: &FocusPrev, _, cx| this.step_focus(false, cx)))
            .on_action(cx.listener(|this, _: &OpenFocused, _, cx| this.open_focused(cx)))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
            .on_mouse_move(cx.listener(Self::mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::mouse_up))
            .on_scroll(cx.listener(Self::scrolled))
            .on_pinch(cx.listener(Self::pinched))
            .child(map_area.size_full())
            .children(self.card(t))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    // Named imports: `gpui_kit::*` also holds a `test`, which hides the `#[test]` of the language.
    use gpui_kit::{Entity, Modifiers, MouseButton, PinchEvent, TestAppContext, VisualTestContext, point, px};
    use sdp_core::StageKind;
    use sdp_core::office::{OfficeInput, Open, PersonState, map};

    use super::{OfficeEvent, OfficePage, bind_keys, camera, demo};

    type Events = Rc<RefCell<Vec<OfficeEvent>>>;

    /// Opens the page in a test window. The second value collects the events of the page.
    fn open(cx: &mut TestAppContext, input: OfficeInput) -> (Entity<OfficePage>, Events, &mut VisualTestContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            bind_keys(cx);
        });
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
            assert!(p.shapes > 50 && p.shapes < 500, "{} shapes", p.shapes);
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

    #[gpui_kit::test]
    fn a_new_person_walks_in_from_the_door_and_a_gone_person_walks_out(cx: &mut TestAppContext) {
        let (page, _events, cx) = open(cx, demo::small(false, &[]));
        let before = page.read_with(cx, |p, _| p.walkers.all().count());
        page.update(cx, |p, cx| p.set_input(demo::input(), cx));
        let id = "03-prototype/run/r12";
        page.read_with(cx, |p, _| {
            assert!(p.walkers.moving());
            assert!(p.walkers.all().count() > before);
            let door = sdp_core::office::map::door(sdp_core::StageKind::Prototype);
            assert_eq!(p.walkers.get(id).unwrap().at, (door.x, door.y));
        });
        page.update(cx, |p, _| p.walkers.advance(60.0));
        page.update(cx, |p, cx| p.set_input(demo::small(false, &[]), cx));
        page.read_with(cx, |p, _| assert!(p.walkers.get(id).is_some(), "still on the way out"));
        page.update(cx, |p, _| p.walkers.advance(60.0));
        page.read_with(cx, |p, _| assert!(p.walkers.get(id).is_none() && !p.walkers.moving()));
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
        page.update(cx, |p, cx| p.set_input(quiet, cx));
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
        let at = page.read_with(cx, |p, _| p.window_point((plate.x + 10.0, plate.y + plate.h / 2.0)));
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
        // The floor beside the rug, with nobody on it.
        let room = map::room(StageKind::FeatureLock);
        let floor = page.read_with(cx, |p, _| p.window_point((room.x + room.w / 2.0, room.y + room.h * 0.45)));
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
        // A person who is no longer in the office loses the focus.
        page.update(cx, |p, cx| p.set_input(demo::small(false, &[]), cx));
        assert_eq!(focused(cx), None);
    }

    #[gpui_kit::test]
    fn the_camera_moves_to_a_focused_person_outside_the_view(cx: &mut TestAppContext) {
        let (page, _events, cx) = open(cx, demo::input());
        let id = "05-build/run/r20";
        // Zoom in at the top left corner: the Build room leaves the view.
        page.update(cx, |p, _| p.camera.zoom_at(camera::ZOOM_MAX, (0.0, 0.0)));
        page.read_with(cx, |p, cx| assert!(!p.view.contains(&p.person_point(id, cx).unwrap())));
        cx.simulate_keystrokes("shift-tab");
        page.read_with(cx, |p, cx| {
            assert_eq!(p.focused.as_deref(), Some(id));
            assert_eq!(p.marked(), Some(id));
            assert!(p.view.contains(&p.person_point(id, cx).unwrap()));
        });
    }
}
