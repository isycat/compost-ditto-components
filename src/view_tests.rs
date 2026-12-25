//! The handles on a model and the view cube, used with a pointer.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use compost_ui::{PxPosition, winit::keyboard::NamedKey};

use crate::{
    FaceArrow, Handle, HandleActions, HandleDrag, HandlePart, MoveHandle, ParallelSight,
    RotateRings, ScaleHandle, Sight, Steps, Turn, Upright, Vec3, handle_at, handles,
    kit::*,
    room::{Room, takes_moves},
    samples::canvas::turned,
    step_for, view_cube,
    view_cube::{Spin, looking_from},
};

#[derive(Default)]
struct Heard {
    drags: RefCell<Vec<HandleDrag>>,
    said: RefCell<Vec<String>>,
}

impl Heard {
    fn last(&self) -> HandleDrag {
        self.drags.borrow().last().cloned().expect("a drag")
    }
}

impl HandleActions for Heard {
    fn on_drag(&self, drag: &HandleDrag) {
        self.drags.borrow_mut().push(drag.clone());
    }
    fn on_drop(&self, drag: &HandleDrag) {
        self.drags.borrow_mut().push(drag.clone());
        self.said.borrow_mut().push("drop".into());
    }
    fn on_back(&self, _: &Handle) {
        self.said.borrow_mut().push("back".into());
    }
    fn on_press(&self, _: &Handle, part: HandlePart) {
        self.said.borrow_mut().push(format!("press {part:?}"));
    }
}

/// `handle` in the middle of a view of 400 each way seen from the front: X right and Z up, two pixels to a unit.
fn view(handle: impl Into<Handle>) -> (Room, Rc<Heard>) {
    view_in(handle, Rc::default())
}

/// [`view`] in something that takes each movement for its own while it is `taken`.
fn view_in(handle: impl Into<Handle>, taken: Rc<Cell<bool>>) -> (Room, Rc<Heard>) {
    let handle = handle.into();
    let heard = Rc::new(Heard::default());
    let hears = heard.clone();
    let room = Room::keyed(400, 400, move || {
        let sight = || {
            let front = Turn::looking(Vec3::Y);
            let middle = PxPosition::from_f32_xy(200.0, 200.0);
            Some(Rc::new(ParallelSight::new(front, middle, 2.0)) as Rc<dyn Sight>)
        };
        let taken = taken.clone();
        let fills = takes_moves(Modifier::new().fill_max_size(), move || taken.get());
        boxed().modifier(handles(
            fills,
            vec![handle.clone()],
            sight,
            hears.clone(),
            false,
        ));
    });
    (room, heard)
}

#[track_caller]
fn near(expected: f64, got: f64) {
    assert!((expected - got).abs() < 1e-3, "{got}, not {expected}");
}

#[test]
fn an_arrow_moves_along_itself_alone() {
    let (mut room, heard) = view(MoveHandle::new(0, Vec3::ZERO));
    room.drag([250.0, 200.0], [290.0, 230.0]);
    let last = heard.last();
    assert_eq!(last.part, HandlePart::Arrow(0));
    near(20.0, last.by.x);
    near(0.0, last.by.z);
    near(20.0, last.along);
    assert_eq!(*heard.said.borrow(), ["drop"]);
}

#[test]
fn a_square_moves_across_its_plane_and_the_cube_freely() {
    let (mut room, heard) = view(MoveHandle::new(0, Vec3::ZERO));
    room.drag([228.0, 172.0], [248.0, 152.0]);
    let last = heard.last();
    assert_eq!(last.part, HandlePart::Square(1));
    near(10.0, last.by.x);
    near(10.0, last.by.z);
    room.drag([200.0, 200.0], [180.0, 210.0]);
    let last = heard.last();
    assert_eq!(last.part, HandlePart::Centre);
    near(-10.0, last.by.x);
    near(-5.0, last.by.z);
}

#[test]
fn a_press_without_a_drag_opens_the_size_and_empty_ground_is_the_views() {
    let (mut room, heard) = view(FaceArrow::new("top", Vec3::ZERO, Vec3::Z));
    room.click(200.0, 180.0);
    assert_eq!(*heard.said.borrow(), ["press Arrow(0)"]);
    room.drag([60.0, 60.0], [90.0, 90.0]);
    assert!(heard.drags.borrow().is_empty());
}

#[test]
fn what_a_formula_places_is_not_held() {
    let (mut room, heard) = view(MoveHandle::new(0, Vec3::ZERO).drags([false, false, true]));
    room.drag([250.0, 200.0], [290.0, 200.0]);
    assert!(heard.drags.borrow().is_empty());
    room.drag([200.0, 150.0], [200.0, 130.0]);
    near(10.0, heard.last().along);
}

/// The Y ring faces the eye; angles grow anticlockwise as Y comes at the eye, so clockwise as it goes away from it.
#[test]
fn a_ring_turns_by_fives_and_more_than_once_round() {
    let (mut room, heard) = view(RotateRings::new(0, Vec3::ZERO));
    room.press(251.0, 210.0);
    let round = [[51.0, 0.0], [0.0, 51.0], [-51.0, 0.0], [0.0, -51.0]];
    for step in 1..7 {
        let [x, y] = round[step % 4];
        room.move_to(200.0 + x, 200.0 + y);
    }
    room.let_go(149.0, 200.0);
    let last = heard.last();
    assert!(matches!(last.part, HandlePart::Ring(_)));
    assert_eq!(last.turned % 5.0, 0.0);
    assert!(last.turned > 500.0, "{}", last.turned);
}

#[test]
fn a_ball_scales_away_from_the_middle() {
    let (mut room, heard) = view(ScaleHandle::new(0, Vec3::ZERO));
    room.drag([279.0, 200.0], [364.0, 200.0]);
    near(2.0, heard.last().scaled);
    assert_eq!(heard.last().by, Vec3::ZERO);
    room.drag([279.0, 200.0], [20.0, 200.0]);
    near(0.01, heard.last().scaled);
}

#[test]
fn escape_takes_a_drag_back() {
    let (mut room, heard) = view(MoveHandle::new(0, Vec3::ZERO));
    room.press(250.0, 200.0);
    room.move_to(290.0, 200.0);
    room.key(NamedKey::Escape);
    let far = heard.drags.borrow().len();
    room.move_to(320.0, 200.0);
    room.let_go(320.0, 200.0);
    assert_eq!(heard.drags.borrow().len(), far);
    assert_eq!(*heard.said.borrow(), ["back"]);
}

#[test]
fn steps_are_round_for_the_zoom() {
    near(5.0, step_for(1.0, Steps::Round));
    near(50.0, step_for(1.0, Steps::Large));
    near(0.05, step_for(0.01, Steps::Round));
    near(1.0, step_for(0.25, Steps::Round));
    let drag = HandleDrag {
        handle: MoveHandle::new(0, Vec3::ZERO).into(),
        part: HandlePart::Arrow(0),
        by: Vec3::ZERO,
        along: 0.0,
        turned: 0.0,
        scaled: 1.0,
        steps: Steps::Round,
        units_per_pixel: 0.05,
        pointer: PxPosition::ZERO,
    };
    assert_eq!(drag.rounded(12.37), 12.4);
}

#[test]
fn a_turn_goes_the_short_way() {
    let (from, to) = (turned(10.0, 20.0), turned(200.0, -40.0));
    near(1.0, from.towards(to, 0.0).facing.dot(from.facing));
    near(1.0, from.towards(to, 1.0).facing.dot(to.facing));
    near(1.0, from.towards(to, 1.0).right.dot(to.right));
    let quarter = Turn::looking(Vec3::Y).towards(Turn::looking(Vec3::X), 0.5);
    near(std::f64::consts::FRAC_1_SQRT_2, quarter.facing.x);
    near(std::f64::consts::FRAC_1_SQRT_2, quarter.facing.y);
}

#[test]
fn the_cube_looks_from_what_is_pressed_then_from_behind() {
    let turn = Rc::new(RefCell::new(Turn::looking(Vec3::new(-1.0, 1.0, -1.0))));
    let dragged = Rc::new(RefCell::new(PxPosition::ZERO));
    let (turns, drags) = (turn.clone(), dragged.clone());
    let mut room = Room::sized(400, 400, move || {
        let (now, turns, drags) = (turns.clone(), turns.clone(), drags.clone());
        view_cube(
            move || *now.borrow(),
            move |to| *turns.borrow_mut() = to,
            move |by| {
                let so_far = *drags.borrow();
                *drags.borrow_mut() = so_far + by;
            },
        );
    });
    // The front face is the left of the two sides seen.
    room.click(30.0, 48.0);
    near(1.0, turn.borrow().facing.dot(Vec3::Y));
    near(1.0, turn.borrow().up.dot(Vec3::Z));
    room.click(42.0, 42.0);
    near(1.0, turn.borrow().facing.dot(-Vec3::Y));
    room.drag([42.0, 42.0], [62.0, 52.0]);
    assert_eq!(*dragged.borrow(), PxPosition::from_f32_xy(20.0, 10.0));
}

#[test]
fn a_look_from_above_keeps_the_front_down() {
    let above = looking_from(Turn::looking(Vec3::Y), Vec3::Z, Upright::Z_UP);
    near(1.0, above.right.dot(Vec3::X));
    near(1.0, above.up.dot(Vec3::Y));
    let round = Spin::Anticlockwise.from(Turn::looking(Vec3::Y), Vec3::Z);
    near(1.0, round.facing.dot(-Vec3::X));
    near(1.0, round.up.dot(Vec3::Z));
}

#[test]
fn the_ball_among_the_rings_turns_as_the_view_faces() {
    let (mut room, heard) = view(RotateRings::new(0, Vec3::ZERO).centre());
    room.press(204.0, 200.0);
    room.move_to(240.0, 200.0);
    room.move_to(200.0, 240.0);
    room.let_go(200.0, 240.0);
    let last = heard.last();
    assert_eq!(last.part, HandlePart::Centre);
    near(90.0, last.turned.abs());
    assert_eq!(last.by, Vec3::ZERO);
}

#[test]
fn a_view_with_its_own_pointer_asks_what_is_under_it() {
    let middle = PxPosition::from_f32_xy(200.0, 200.0);
    let front = ParallelSight::new(Turn::looking(Vec3::Y), middle, 2.0);
    let aside = ParallelSight::new(turned(145.0, 28.0), middle, 2.0);
    let arrows: Handle = MoveHandle::new("move", Vec3::ZERO).into();
    let rings = RotateRings::new(0, Vec3::ZERO);
    let under = |handle: Handle, sight: &ParallelSight, x: f32| {
        let at = PxPosition::from_f32_xy(200.0 + x, 200.0);
        handle_at(&[handle], sight, at).map(|(_, part)| part)
    };
    let arrow = Some(HandlePart::Arrow(0));
    assert_eq!(under(arrows.clone(), &front, 85.0 + 8.0), arrow);
    assert_eq!(under(arrows, &front, 85.0 + 10.0), None);
    let ball = Some(HandlePart::Centre);
    assert_eq!(under(rings.clone().centre().into(), &aside, 0.0), ball);
    assert_eq!(under(rings.into(), &aside, 0.0), None);
}

#[test]
fn what_is_around_takes_a_drag_back() {
    let taken = Rc::new(Cell::new(false));
    let (mut room, heard) = view_in(MoveHandle::new(0, Vec3::ZERO), taken.clone());
    let said = || heard.said.borrow().clone();
    room.press(250.0, 200.0);
    room.move_to(252.0, 200.0);
    taken.set(true);
    room.move_to(290.0, 200.0);
    room.let_go(290.0, 200.0);
    assert!(said().is_empty(), "{:?}", said());
    taken.set(false);
    room.press(250.0, 200.0);
    room.move_to(290.0, 200.0);
    taken.set(true);
    room.move_to(320.0, 200.0);
    room.let_go(320.0, 200.0);
    assert_eq!(said(), ["back"]);
    taken.set(false);
    room.drag([250.0, 200.0], [290.0, 200.0]);
    assert_eq!(said(), ["back", "drop"]);
}
