//! An angle as a direction.

use std::{cell::Cell, rc::Rc};

use compost_components::canvas::{CanvasPaint, DrawScope, canvas};
use compost_ui::{
    DownRequirement, PointerEventPass, PointerInputScope, PressKeyEventType, PxPosition,
    modifier::FocusModifierExt as _,
    time::{Instant, frame_time},
};

use crate::{
    Escapes, Handler,
    kit::*,
    press::{DOUBLE_TAP, OFF, focus_ring},
    written_number,
};

/// Where a [`dial`]'s hand points at 0 degrees.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Zero {
    /// To the right.
    #[default]
    Right,
    /// Up.
    Up,
}

impl Zero {
    const fn degrees(self) -> f64 {
        match self {
            Self::Right => 0.0,
            Self::Up => 90.0,
        }
    }
}

/// # dial
///
/// An angle as a direction, always with a [`number_field`](crate::number_field()) beside it.
///
/// The hand is dragged round and holds at every 15 degrees unless Shift is down; a double press goes back to 0.
///
/// ## Parameters
///
/// - `degrees` — the angle.
/// - `on_set` — takes it at the end of a drag, which is one undo step.
/// - `name` — what it is called, for who cannot see its label.
/// - `modifier` — layout around it.
/// - `on_live` — hears each step of a drag.
/// - `zero` — where the hand points at 0 degrees.
/// - `clockwise` — whether it grows clockwise.
/// - `turns` — keeps what goes past a whole turn, as an animation does; without it the angle stays within 0 to 360.
/// - `size` — 26 dp in a row unless said otherwise, and 40 dp where the angle is the main thing.
/// - `enabled` — whether it can be turned.
#[compost]
pub fn dial(
    degrees: f64,
    on_set: CallbackWith<f64>,
    #[prop(into)] name: String,
    modifier: Option<Modifier>,
    on_live: Option<CallbackWith<f64>>,
    zero: Option<Zero>,
    clockwise: Option<bool>,
    turns: Option<bool>,
    size: Option<Dp>,
    enabled: Option<bool>,
) {
    let zero = zero.unwrap_or_default();
    let clockwise = clockwise.unwrap_or(false);
    let turns = turns.unwrap_or(false);
    let size = size.unwrap_or(Dp(if Ditto::touch() { 40.0 } else { 26.0 }));
    let enabled = enabled.unwrap_or(true);
    let escapes = Escapes::current();
    let now = remember(|| degrees);
    now.set_if_changed(degrees);
    let dragged = remember(|| None::<f64>);
    let last_press = remember(|| None::<Instant>);
    let shown = dragged.get().unwrap_or(degrees);
    let live = move |to: f64| {
        if let Some(on_live) = on_live {
            on_live.call(to);
        }
    };
    let focus = remember(FocusRequester::new).get();
    let seen = modifier
        .unwrap_or_default()
        .size(size, size)
        .alpha(if enabled { 1.0 } else { OFF });
    let mut face = focus_ring(seen, Shape::Ellipse, focus).semantics(SemanticsArgs {
        label: Some(name),
        state_description: Some(format!("{}°", written_number(shown, 1))),
        ..SemanticsArgs::default()
    });
    if enabled {
        face = face.focus_requester(focus).on_key_event(move |event| {
            let by = match event.named() {
                Some(NamedKey::ArrowUp | NamedKey::ArrowRight) => 1.0,
                Some(NamedKey::ArrowDown | NamedKey::ArrowLeft) => -1.0,
                _ => return false,
            };
            if event.is_key_down() {
                let by = if event.is_shift_pressed() {
                    by * 15.0
                } else {
                    by
                };
                on_set.call(wrapped(now.get() + by, turns));
            }
            true
        });
        let turn = Turn {
            zero,
            clockwise,
            turns,
            now,
            dragged,
            last_press,
            set: on_set,
            live: CallbackWith::new(live),
        };
        face = face
            .focusable()
            .pointer_input((zero, clockwise, turns), move |mut scope| {
                let escapes = escapes.clone();
                async move {
                    scope
                        .await_each_gesture(|scope| turn.drag(scope, escapes.clone()))
                        .await;
                }
            });
    }
    let colors = Ditto::colors();
    canvas(move |scope: DrawScope| {
        let middle = [scope.width / 2.0, scope.height / 2.0];
        let scale = scope.width / Dp(40.0).to_pixels_f32();
        let round = scope.width / 2.0 - Dp(2.0).to_pixels_f32() * scale;
        scope.draw_circle(middle, round, colors.surface_lowest);
        scope.draw_circle(
            middle,
            round,
            CanvasPaint::stroke(colors.outline, Dp(1.5).to_pixels_f32()),
        );
        let turn = (zero.degrees() + if clockwise { -shown } else { shown }).to_radians();
        let hand = [
            middle[0] + turn.cos() as f32 * round,
            middle[1] - turn.sin() as f32 * round,
        ];
        scope.draw_line(
            middle,
            hand,
            CanvasPaint::stroke(colors.primary, Dp(3.0).to_pixels_f32()).rounded(),
        );
        scope.draw_circle(
            middle,
            Dp(3.0).to_pixels_f32() * scale.min(1.0),
            colors.primary,
        );
    })
    .modifier(face);
}

/// What turning the hand reads and tells.
#[derive(Clone, Copy)]
struct Turn {
    zero: Zero,
    clockwise: bool,
    turns: bool,
    now: State<f64>,
    dragged: State<Option<f64>>,
    last_press: State<Option<Instant>>,
    set: CallbackWith<f64>,
    live: CallbackWith<f64>,
}

impl Turn {
    async fn drag(self, mut scope: PointerInputScope, escapes: Escapes) {
        /// Lets go of the drag however it ends.
        struct Held(Escapes, Handler, State<Option<f64>>);
        impl Drop for Held {
            fn drop(&mut self) {
                self.0.remove(&self.1);
                if self.2.is_alive() {
                    self.2.set_if_changed(None);
                }
            }
        }
        let (pass, left) = (PointerEventPass::Main, Some(PressKeyEventType::Left));
        let wanted = DownRequirement::Unconsumed;
        let Some(mut down) = scope.await_first_down(pass, left, wanted).await else {
            return;
        };
        down.consume();
        let before = self.now.get();
        let time = frame_time();
        if (self.last_press.get()).is_some_and(|last| time - last < DOUBLE_TAP) {
            self.last_press.set(None);
            self.set.call(0.0);
            return;
        }
        self.last_press.set(Some(time));
        let taken = Rc::new(Cell::new(false));
        let mut free = before;
        let middle = PxPosition::from_f32_xy(
            down.size.width.to_f32() / 2.0,
            down.size.height.to_f32() / 2.0,
        );
        let mut at = |place: PxPosition, shift: bool| {
            let from = place - middle;
            free = turned_to(
                free,
                pointed_at([from.x, from.y], self.zero, self.clockwise),
            );
            let held = wrapped(if shift { free } else { held_at(free) }, self.turns);
            if self.dragged.get() == Some(held) {
                return;
            }
            self.dragged.set(Some(held));
            self.live.call(held);
        };
        let back = Handler::new({
            let taken = taken.clone();
            move |()| {
                taken.set(true);
                self.dragged.set(None);
                self.live.call(before);
            }
        });
        escapes.add(back.clone());
        let _held = Held(escapes, back, self.dragged);
        let place = down.local_position.unwrap_or(PxPosition::ZERO);
        at(place, down.key_modifiers.shift_key());
        let ended = scope
            .drag(&down, |change| {
                change.consume();
                if !taken.get() {
                    at(change.position, change.key_modifiers.shift_key());
                }
            })
            .await;
        if taken.get() {
            return;
        }
        match self.dragged.get().filter(|&result| result != before) {
            Some(result) if ended => self.set.call(result),
            _ if !ended => self.live.call(before),
            _ => {}
        }
    }
}

/// The angle a place `from` the middle is at, 0 until 360.
pub(crate) fn pointed_at(from: [f32; 2], zero: Zero, clockwise: bool) -> f64 {
    let counter = f64::from(-from[1]).atan2(f64::from(from[0])).to_degrees() - zero.degrees();
    (if clockwise { -counter } else { counter }).rem_euclid(360.0)
}

/// `angle` with the whole turns that bring it nearest `before`, so a hand dragged past 0 goes on counting.
pub(crate) fn turned_to(before: f64, angle: f64) -> f64 {
    before + ((angle - before + 180.0).rem_euclid(360.0) - 180.0)
}

/// The multiple of 15 within 3 degrees of `angle`, or else the whole degree it is at.
pub(crate) fn held_at(angle: f64) -> f64 {
    let whole = |angle: f64| (angle + 0.5).floor();
    let near = whole(angle / 15.0) * 15.0;
    if (angle - near).abs() <= 3.0 {
        near
    } else {
        whole(angle)
    }
}

fn wrapped(angle: f64, turns: bool) -> f64 {
    if turns {
        angle
    } else {
        angle.rem_euclid(360.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_holds_at_fifteen_and_counts_on_past_a_turn() {
        assert_eq!(held_at(43.2), 45.0);
        assert_eq!(held_at(40.4), 40.0);
        assert_eq!(turned_to(355.0, 10.0), 370.0);
        assert_eq!(turned_to(3.0, 355.0), -5.0);
        assert_eq!(pointed_at([0.0, -10.0], Zero::Right, false), 90.0);
        assert_eq!(pointed_at([10.0, 0.0], Zero::Up, true), 90.0);
    }
}
