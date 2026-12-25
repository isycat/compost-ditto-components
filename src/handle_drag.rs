//! Dragging the handles on a view.

use std::{cell::Cell, f64::consts::PI, rc::Rc};

use compost_components::{canvas::DrawScope, painter::Painter};
use compost_ui::{
    MOUSE_POINTER_ID, PointerEvent, PointerEventPass, PressKeyEventType, PxPosition,
    pointer_input::PointerInputScope,
};

use crate::{
    Escapes, Handle, HandlePart, Handler, Key, Sight, Vec3,
    handles::{
        Drawn, HandleInks, LENGTH, MARK, RING_SHARE, beside_head, draw_part, drawn, length,
        part_at, units_per_pixel,
    },
    kit::*,
    sight::{meets, nearest},
};

/// What a drag's number steps by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Steps {
    /// Round ones for the zoom.
    #[default]
    Round,
    /// Ten times larger, with Ctrl.
    Large,
    /// None, with Shift.
    None,
}

/// A handle being dragged: how far its part has gone since it was taken.
#[derive(Clone, PartialEq)]
pub struct HandleDrag {
    /// The handle.
    pub handle: Handle,
    /// The part of it that is held.
    pub part: HandlePart,
    /// How far the thing has moved.
    pub by: Vec3,
    /// How far along the arrow held, which is what a [`FaceArrow`](crate::FaceArrow)'s size grows by.
    pub along: f64,
    /// How far round the ring held, in degrees, in steps already.
    pub turned: f64,
    /// How many times its size, by a [`ScaleHandle`](crate::ScaleHandle). Never nought.
    pub scaled: f64,
    /// What its number steps by.
    pub steps: Steps,
    /// How much of the model a pixel is where the handle stands: for [`step_for`].
    pub units_per_pixel: f64,
    /// The pointer, on the view.
    pub pointer: PxPosition,
}

impl HandleDrag {
    /// `value` on the round step for the zoom and the keys held. Give it the number itself, not how far it has come, so
    /// that it is the number that ends up round.
    pub fn rounded(&self, value: f64) -> f64 {
        if self.steps == Steps::None {
            return value;
        }
        let step = step_for(self.units_per_pixel, self.steps);
        tidy(whole(value / step), step)
    }
}

/// The finest of 1, 2 and 5 times a power of ten that is 4 pixels or more; ten times that for [`Steps::Large`].
pub fn step_for(units_per_pixel: f64, steps: Steps) -> f64 {
    let least = units_per_pixel * 4.0;
    let ten = least.log10().floor() as i32;
    let round = [1.0, 2.0, 5.0]
        .into_iter()
        .find(|round| round * 10_f64.powi(ten) >= least * (1.0 - 1e-9))
        .unwrap_or(10.0);
    round * 10_f64.powi(if steps == Steps::Large { ten + 1 } else { ten })
}

/// `count` times `step` without the dust of a division by ten.
fn tidy(count: f64, step: f64) -> f64 {
    if step >= 1.0 {
        count * step
    } else {
        count / whole(1.0 / step)
    }
}

/// The nearest whole number, upwards from the middle.
pub(crate) fn whole(value: f64) -> f64 {
    (value + 0.5).floor()
}

/// What the view does as its handles are used.
pub trait HandleActions {
    /// A part was taken hold of and is dragged: show it, without an undo step.
    fn on_drag(&self, drag: &HandleDrag);

    /// Let go: one undo step.
    fn on_drop(&self, drag: &HandleDrag);

    /// Escape: as it was before.
    fn on_back(&self, handle: &Handle);

    /// Pressed and let go without a drag: opens its size to type.
    fn on_press(&self, _handle: &Handle, _part: HandlePart) {}
}

/// Draws `handles` over a view and drags them, before the view's own presses. `sight` is read as they are drawn, so that
/// a turn of the view only draws them again; `None` shows none. `near_only` shows a [`FaceArrow`](crate::FaceArrow) only
/// near the pointer.
pub fn handles(
    under: Modifier,
    handles: Vec<Handle>,
    sight: impl Fn() -> Option<Rc<dyn Sight>> + 'static,
    actions: Rc<dyn HandleActions>,
    near_only: bool,
) -> Modifier {
    let inks = HandleInks::current();
    let sight: Rc<dyn Fn() -> Option<Rc<dyn Sight>>> = Rc::new(sight);
    let view = View {
        shown: latest(handles.clone()),
        seen: latest(sight.clone()),
        does: latest(actions),
        // The key of the handle and its part, rather than the handle: a drag makes new ones as the thing moves.
        lit: remember(|| None),
        pointer: remember(|| None),
        held: remember(|| false),
    };
    let escapes = Escapes::current();
    let marks = Marks::of(&handles);
    // While one is held the others stay as they were.
    let near = remember(|| Rc::new(Cell::new(None::<PxPosition>))).get();
    let dragging = under.pointer_input_once(move |mut scope| {
        let escapes = escapes.clone();
        async move {
            scope
                .await_each_gesture(|scope| view.take(scope, escapes.clone()))
                .await;
        }
    });
    dragging.draw_over(move |scope: DrawScope| {
        let Some(now) = sight() else {
            return;
        };
        if !view.held.get() {
            near.set(view.pointer.get());
        }
        for handle in &handles {
            let mut parts = drawn(handle, &*now, inks);
            parts.sort_by(|one, other| other.depth.total_cmp(&one.depth));
            for part in &parts {
                let on = (part.part).is_some_and(|held| {
                    view.lit.with(|lit| {
                        lit.as_ref()
                            .is_some_and(|(key, part)| key == handle.key() && *part == held)
                    })
                });
                let seen = match handle {
                    Handle::Face(_) if near_only && !on => {
                        near.get().map_or(0.0, |at| nearness(part.distance_to(at)))
                    }
                    _ => 1.0,
                };
                if seen == 0.0 {
                    continue;
                }
                draw_part(&scope, part, on, seen);
                marks.draw(&scope, handle, part, seen);
            }
        }
    })
}

/// The icons beside a [`FaceArrow`](crate::FaceArrow)'s head: a lock, and what it keeps.
struct Marks {
    ink: Color,
    lock: Painter,
    kept: Vec<(Symbol, Painter)>,
}

impl Marks {
    fn of(handles: &[Handle]) -> Self {
        let kept = handles.iter().filter_map(|handle| match handle {
            Handle::Face(arrow) => arrow.keeps,
            _ => None,
        });
        Self {
            ink: Ditto::colors().on_surface,
            lock: remember(|| Painter::from(DittoIcons::LOCK)).get(),
            kept: kept.map(|icon| (icon, Painter::from(icon))).collect(),
        }
    }

    fn draw(&self, scope: &DrawScope, handle: &Handle, part: &Drawn, alpha: f32) {
        let Handle::Face(arrow) = handle else {
            return;
        };
        if arrow.locked {
            mark(scope, &self.lock, beside_head(part, false), self.ink, alpha);
        }
        if let Some((_, icon)) = (self.kept.iter()).find(|(icon, _)| Some(*icon) == arrow.keeps) {
            mark(scope, icon, beside_head(part, true), self.ink, alpha);
        }
    }
}

/// Draws `handles` as [`handles`](handles()) does, with the part in `lit`, a handle's key and its part, lit. For a view
/// that has its own way with the pointer: it asks [`handle_at`] what is under it.
pub fn shows_handles(
    under: Modifier,
    handles: Vec<Handle>,
    sight: impl Fn() -> Option<Rc<dyn Sight>> + 'static,
    lit: Option<(Key, HandlePart)>,
) -> Modifier {
    let inks = HandleInks::current();
    let marks = Marks::of(&handles);
    under.draw_over(move |scope: DrawScope| {
        let Some(now) = sight() else {
            return;
        };
        for handle in &handles {
            let mut parts = drawn(handle, &*now, inks);
            parts.sort_by(|one, other| other.depth.total_cmp(&one.depth));
            for part in &parts {
                let on = (lit.as_ref())
                    .is_some_and(|(key, held)| key == handle.key() && part.part == Some(*held));
                draw_part(&scope, part, on, 1.0);
                marks.draw(&scope, handle, part, 1.0);
            }
        }
    })
}

/// The part of `handles` that a press at `point` takes hold of, as `sight` shows them; none where there is none.
pub fn handle_at(
    handles: &[Handle],
    sight: &dyn Sight,
    point: PxPosition,
) -> Option<(Handle, HandlePart)> {
    let parts: Vec<Drawn> = (handles.iter())
        .flat_map(|handle| drawn(handle, sight, HandleInks::NONE))
        .collect();
    let part = part_at(parts, point, sight)?;
    Some((part.handle, part.part?))
}

type Seen = Rc<dyn Fn() -> Option<Rc<dyn Sight>>>;

/// What dragging reads and tells.
#[derive(Clone, Copy)]
struct View {
    shown: Latest<Vec<Handle>>,
    seen: Latest<Seen>,
    does: Latest<Rc<dyn HandleActions>>,
    lit: State<Option<(Key, HandlePart)>>,
    pointer: State<Option<PxPosition>>,
    held: State<bool>,
}

impl View {
    fn under(self, at: PxPosition) -> Option<(Handle, HandlePart)> {
        let now = (self.seen.get())()?;
        handle_at(&self.shown.get(), &*now, at)
    }

    async fn take(self, mut scope: PointerInputScope, escapes: Escapes) {
        let mut event = scope.await_pointer_event(PointerEventPass::Initial).await;
        if event.is_cancelled() {
            return;
        }
        let Some(press) = event.cursor_position.filter(|_| !event.is_exit()) else {
            self.pointer.set_if_changed(None);
            self.lit.set_if_changed(None);
            return;
        };
        self.pointer.set_if_changed(Some(press));
        if !event.is_press() {
            if !holds(&event) {
                let under = self.under(press);
                (self.lit).set_if_changed(under.map(|(handle, part)| (handle.key().clone(), part)));
            }
            return;
        }
        if event.is_consumed()
            || !event.is_pressed(PressKeyEventType::Left)
            || !event.is_pointer_inside()
        {
            return;
        }
        let Some((handle, part)) = self.under(press) else {
            return;
        };
        let Some(from) = (self.seen.get())() else {
            return;
        };
        let pointer = event.changes[0].pointer_id;
        event.consume();
        self.lit.set(Some((handle.key().clone(), part)));
        self.held.set(true);
        let mut drag = Dragging::new(handle.clone(), part, from, press, LENGTH.to_pixels_f32());
        let mut taken = Taken {
            view: self,
            handle: handle.clone(),
            escapes,
            back: Handler::new(|()| ()),
            over: Rc::new(Cell::new(false)),
            dragged: false,
            by_touch: pointer != MOUSE_POINTER_ID,
        };
        taken.back = Handler::new({
            let (over, handle) = (taken.over.clone(), handle.clone());
            move |()| {
                over.set(true);
                self.does.get().on_back(&handle);
            }
        });
        loop {
            let mut next = scope.await_pointer_event(PointerEventPass::Initial).await;
            if next.is_cancelled() {
                return;
            }
            if next.changes.iter().all(|one| one.pointer_id != pointer) {
                continue;
            }
            if next.is_consumed() {
                return;
            }
            next.consume();
            let Some(at) = next.cursor_position else {
                return;
            };
            let pressed = holds(&next);
            let far = length(at - press) > DEAD_ZONE.to_pixels_f32();
            let over = taken.over.get();
            if !taken.dragged && far && !over {
                taken.escapes.add(taken.back.clone());
            }
            if !over && (taken.dragged || far) {
                let now = drag.to(at, steps_of(&next));
                taken.dragged = true;
                let does = self.does.get();
                if pressed {
                    does.on_drag(&now);
                } else {
                    does.on_drop(&now);
                }
            }
            if !pressed {
                if !taken.dragged {
                    self.does.get().on_press(&handle, part);
                }
                taken.over.set(true);
                return;
            }
        }
    }
}

/// Whether any button is held.
pub(crate) fn holds(event: &PointerEvent) -> bool {
    [
        PressKeyEventType::Left,
        PressKeyEventType::Right,
        PressKeyEventType::Middle,
    ]
    .into_iter()
    .any(|button| event.is_pressed(button))
}

/// A handle in the pointer's hand, let go however its gesture ends.
struct Taken {
    view: View,
    handle: Handle,
    escapes: Escapes,
    back: Handler,
    over: Rc<Cell<bool>>,
    dragged: bool,
    by_touch: bool,
}

impl Drop for Taken {
    fn drop(&mut self) {
        self.escapes.remove(&self.back);
        if !self.view.held.is_alive() {
            return;
        }
        self.view.held.set(false);
        if !self.over.get() && self.dragged {
            self.view.does.get().on_back(&self.handle);
        }
        if self.by_touch {
            self.view.lit.set(None);
        }
    }
}

fn steps_of(event: &PointerEvent) -> Steps {
    let keys = event.key_modifiers;
    if keys.shift_key() {
        Steps::None
    } else if keys.control_key() || keys.super_key() {
        Steps::Large
    } else {
        Steps::Round
    }
}

/// Whole within 56 of the pointer, gone by 150.
fn nearness(distance: f32) -> f32 {
    let gone = NEAR_GONE.to_pixels_f32();
    let share = ((gone - distance) / (gone - NEAR_FULL.to_pixels_f32())).clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// An icon beside an arrow's head, with the arrow's own black edge.
fn mark(scope: &DrawScope, icon: &Painter, middle: PxPosition, color: Color, alpha: f32) {
    let side = MARK.to_pixels_f32();
    let rim = Dp(1.0).to_pixels_f32();
    let at = |by: [f32; 2], ink: Color| {
        let corner = [middle.x - side / 2.0 + by[0], middle.y - side / 2.0 + by[1]];
        scope.draw_painter(icon, corner, [side, side], ink.with_alpha(ink.a * alpha));
    };
    for by in [[rim, 0.0], [-rim, 0.0], [0.0, rim], [0.0, -rim]] {
        at(by, Color::BLACK);
    }
    at([0.0, 0.0], color);
}

/// `part` of `handle` taken at `press`, in the view as it was then: what the pointer elsewhere makes of it. An axis or a
/// plane follows the pointer exactly, in perspective too.
struct Dragging {
    handle: Handle,
    axes: Vec<Vec3>,
    part: HandlePart,
    sight: Rc<dyn Sight>,
    press: PxPosition,
    length: f32,
    unit: f64,
    /// The axis it turns about, where it turns.
    turns_about: Option<Vec3>,
    angle: f64,
    before: Option<f64>,
}

impl Dragging {
    fn new(
        handle: Handle,
        part: HandlePart,
        sight: Rc<dyn Sight>,
        press: PxPosition,
        length: f32,
    ) -> Self {
        let mut drag = Self {
            axes: handle.axes(),
            unit: units_per_pixel(&*sight, handle.at()).unwrap_or(1.0),
            handle,
            part,
            sight,
            press,
            length,
            turns_about: None,
            angle: 0.0,
            before: None,
        };
        drag.turns_about = match part {
            HandlePart::Ring(axis) => Some(drag.axes[axis]),
            _ => matches!(drag.handle, Handle::Rotate(_)).then(|| drag.sight.turn().facing),
        };
        drag.before = drag.turns_about.and_then(|axis| drag.angle_at(press, axis));
        drag
    }

    fn to(&mut self, pointer: PxPosition, steps: Steps) -> HandleDrag {
        let far = match self.part {
            HandlePart::Arrow(axis) => self.along(self.axes[axis], pointer),
            _ => 0.0,
        };
        let across = match self.part {
            _ if self.turns_about.is_some() => Vec3::ZERO,
            HandlePart::Arrow(axis) => self.axes[axis] * far,
            HandlePart::Square(normal) => self.across(self.axes[normal], pointer),
            HandlePart::Centre => self.across(self.sight.turn().facing, pointer),
            HandlePart::Ring(_) => Vec3::ZERO,
        };
        let turned = self.turns_about.map_or(0.0, |axis| {
            self.turn_to(pointer, axis);
            self.stepped_angle(steps)
        });
        let scaling = matches!(self.handle, Handle::Scale(_));
        let scaled = if !scaling {
            1.0
        } else if matches!(self.part, HandlePart::Arrow(_)) {
            // Its ball stays under the pointer.
            1.0 + far / (f64::from(self.length) * self.unit)
        } else {
            let by = pointer - self.press;
            1.0 + f64::from(by.x - by.y) / f64::from(self.length)
        };
        HandleDrag {
            handle: self.handle.clone(),
            part: self.part,
            by: if scaling { Vec3::ZERO } else { across },
            along: far,
            turned,
            scaled: scaled.max(LEAST_SCALE),
            steps,
            units_per_pixel: self.unit,
            pointer,
        }
    }

    fn along(&self, way: Vec3, pointer: PxPosition) -> f64 {
        let at = |place| nearest(self.sight.ray(place), self.handle.at(), way);
        match (at(self.press), at(pointer)) {
            (Some(from), Some(to)) => to - from,
            _ => 0.0,
        }
    }

    fn across(&self, normal: Vec3, pointer: PxPosition) -> Vec3 {
        let at = |place| meets(self.sight.ray(place), self.handle.at(), normal);
        match (at(self.press), at(pointer)) {
            (Some(from), Some(to)) => to - from,
            _ => Vec3::ZERO,
        }
    }

    /// Followed a little at a time, so that it may go round more than once.
    fn turn_to(&mut self, pointer: PxPosition, axis: Vec3) {
        let Some(now) = self.angle_at(pointer, axis) else {
            return;
        };
        let step = now - self.before.unwrap_or(now);
        self.angle += step - 360.0 * whole(step / 360.0);
        self.before = Some(now);
    }

    /// Where the pointer is round `axis`, in degrees; on a ring seen edge on, by how far along it the pointer is.
    fn angle_at(&self, at: PxPosition, axis: Vec3) -> Option<f64> {
        let turn = self.sight.turn();
        let u = axis.cross(axis.least_axis()).unit();
        let v = axis.cross(u);
        if axis.dot(turn.facing).abs() < RING_EDGE_ON {
            let by = axis.cross(turn.facing).unit();
            let from = at - self.sight.at(self.handle.at())?;
            let aside = turn.right * f64::from(from.x) - turn.up * f64::from(from.y);
            // The side of the ring nearer the eye is the one held.
            return Some(-aside.dot(by) / f64::from(self.length * RING_SHARE) * 180.0 / PI);
        }
        let out = meets(self.sight.ray(at), self.handle.at(), axis)? - self.handle.at();
        Some(out.dot(v).atan2(out.dot(u)) * 180.0 / PI)
    }

    fn stepped_angle(&self, steps: Steps) -> f64 {
        match steps {
            Steps::Round => whole(self.angle / 5.0) * 5.0,
            Steps::Large => whole(self.angle / 15.0) * 15.0,
            Steps::None => whole(self.angle * 10.0) / 10.0,
        }
    }
}

const RING_EDGE_ON: f64 = 0.1;
const LEAST_SCALE: f64 = 0.01;
const DEAD_ZONE: Dp = Dp(4.0);
const NEAR_FULL: Dp = Dp(56.0);
const NEAR_GONE: Dp = Dp(150.0);
