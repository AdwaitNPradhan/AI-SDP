//! The office view: a map of the 6 stages with a character for each agent and each live run.
// Used from the next office tasks on; remove this line when the page is wired.
#![allow(dead_code)]

mod art;
pub mod camera;
#[cfg(any(test, feature = "dev-seed"))]
pub mod demo;
mod paint;
mod walk;

use std::time::{Duration, Instant};

use gpui_kit::*;
use sdp_core::StageKind;
use sdp_core::office::{OfficeInput, Open, PersonState, Scene, map, scene};

use crate::theme::Tokens;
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
            .child(map_area.size_full())
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    // Named imports: `gpui_kit::*` also holds a `test`, which hides the `#[test]` of the language.
    use gpui_kit::{Entity, TestAppContext, VisualTestContext};
    use sdp_core::office::{OfficeInput, PersonState};

    use super::{OfficeEvent, OfficePage, demo};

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
}
