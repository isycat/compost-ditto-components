//! An angle as a direction.

use compost_components::canvas::{CanvasPaint, DrawScope, canvas};
use compost_ui::modifier::FocusModifierExt as _;

use crate::{
    drags::{Dragging, Presses, Step, on_drag},
    kit::*,
    press::{OFF, focus_ring},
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
    let presses = Presses::remember();
    let turning = remember(|| None::<Turning>);
    let shown = turning
        .with(|turning| turning.as_ref().and_then(|turning| turning.held))
        .unwrap_or(degrees);
    let live = move |to: f64| {
        if let Some(on_live) = on_live {
            on_live.call(to);
        }
    };
    let hears = CallbackWith::new(move |now: Dragging| {
        match now.step {
            Step::Down if presses.twice() => {
                turning.set(None);
                on_set.call(0.0);
                return true;
            }
            Step::Down => turning.set(Some(Turning {
                before: degrees,
                free: degrees,
                held: None,
            })),
            Step::Move => {}
            Step::Up | Step::Lost => {
                let Some(last) = turning.get() else {
                    return true;
                };
                turning.set(None);
                if now.step == Step::Lost {
                    live(last.before);
                } else if let Some(held) = last.held.filter(|&held| held != last.before) {
                    on_set.call(held);
                }
                return true;
            }
        }
        let Some(last) = turning.get() else {
            return true;
        };
        let from = [
            now.at.x - now.size.width.to_f32() / 2.0,
            now.at.y - now.size.height.to_f32() / 2.0,
        ];
        let free = turned_to(last.free, pointed_at(from, zero, clockwise));
        let to = if now.held.shift_key() {
            free
        } else {
            held_at(free)
        };
        let held = Some(wrapped(to, turns));
        turning.set(Some(Turning { free, held, ..last }));
        if held != last.held {
            live(wrapped(to, turns));
        }
        true
    });
    let back = Callback::new(move || {
        if let Some(last) = turning.get() {
            turning.set(None);
            live(last.before);
        }
    });
    let focus = remember(FocusRequester::new).get();
    let seen = modifier
        .unwrap_or_default()
        .size(size, size)
        .alpha(if enabled { 1.0 } else { OFF });
    let mut face = focus_ring(seen, Shape::Ellipse, focus).semantics(SemanticsArgs {
        label: Some(name),
        state_description: Some(format!("{}°", written_number(shown, 1))),
        ..with_what_is_within()
    });
    if enabled {
        face = on_keys(face.focus_requester(focus), move |stroke| {
            let by = match stroke.named() {
                Some(NamedKey::ArrowUp | NamedKey::ArrowRight) => 1.0,
                Some(NamedKey::ArrowDown | NamedKey::ArrowLeft) => -1.0,
                _ => return false,
            };
            if stroke.down() {
                let by = if stroke.shift() { by * 15.0 } else { by };
                on_set.call(wrapped(degrees + by, turns));
            }
            true
        });
        face = on_drag(reachable(face), hears, Some(back));
    }
    let colors = Ditto::colors();
    canvas(move |scope: DrawScope| {
        let middle = [scope.width / 2.0, scope.height / 2.0];
        let scale = scope.width / px(40.0);
        let round = scope.width / 2.0 - px(2.0) * scale;
        scope.draw_circle(middle, round, colors.surface_lowest);
        scope.draw_circle(middle, round, CanvasPaint::stroke(colors.outline, px(1.5)));
        let turn = (zero.degrees() + if clockwise { -shown } else { shown }).to_radians();
        let hand = [
            middle[0] + turn.cos() as f32 * round,
            middle[1] - turn.sin() as f32 * round,
        ];
        scope.draw_line(
            middle,
            hand,
            CanvasPaint::stroke(colors.primary, px(3.0)).rounded(),
        );
        scope.draw_circle(middle, px(3.0) * scale.min(1.0), colors.primary);
    })
    .modifier(face);
}

/// What a drag of the hand has come to: the angle `before`, where the pointer has turned it, and where it `held`.
#[derive(Clone, Copy)]
struct Turning {
    before: f64,
    free: f64,
    held: Option<f64>,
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
