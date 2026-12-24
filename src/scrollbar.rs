//! The bar of something long.

use compost_components::canvas::{DrawScope, draw_behind};
use compost_ui::{
    PxPosition,
    popup::{PopupPositionInput, PopupPositionPolicy, popup},
};

use crate::{
    Handler, Scroll,
    drags::{Dragging, Step, on_drag},
    kit::*,
    place::{in_window, measured},
    tooltip::tooltip_body,
};

/// A place worth finding in something long: a change, an error, something found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollMark {
    /// Where, as a share of the whole, 0 to 1.
    pub at: f32,
    /// Its colour.
    pub color: Color,
}

impl ScrollMark {
    /// A mark `at` a share of the whole.
    pub const fn new(at: f32, color: Color) -> Self {
        Self { at, color }
    }
}

/// Where something long is, in pixels, or in any other unit alike for all three.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Extent {
    /// How far it has gone.
    pub offset: f32,
    /// How much of it shows.
    pub viewport: f32,
    /// How long it is.
    pub content: f32,
}

/// What a [`scrollbar`] moves.
#[derive(Clone, PartialEq)]
pub struct Scrolled {
    now: Handler<(), Extent>,
    to: Handler<f32>,
}

impl Scrolled {
    /// Something that says where it is, and goes to an offset.
    pub fn new(now: impl Fn() -> Extent + 'static, to: impl Fn(f32) + 'static) -> Self {
        Self {
            now: Handler::new(move |()| now()),
            to: Handler::new(to),
        }
    }

    fn now(&self) -> Extent {
        self.now.call(())
    }
}

/// What `scroll` scrolls: a column's, or a long list's.
pub fn scrolled(scroll: impl Into<Scroll>) -> Scrolled {
    let scroll = scroll.into();
    remember(move || {
        Scrolled::new(
            move || Extent {
                offset: scroll.offset(),
                viewport: scroll.viewport(),
                content: scroll.viewport() + scroll.most().max(0.0),
            },
            move |to| scroll.to(to),
        )
    })
    .get()
}

const WIDE: f64 = 12.0;

/// How long the thumb is and where, in a lane `lane` high; none where everything shows.
fn thumb(now: Extent, lane: f32) -> Option<(f32, f32)> {
    if now.content <= now.viewport + 0.5 || lane <= 0.0 {
        return None;
    }
    let least = px(28.0).min(lane);
    let long = (lane * now.viewport / now.content).clamp(least, lane);
    let share = (now.offset / (now.content - now.viewport)).clamp(0.0, 1.0);
    Some((long, (lane - long) * share))
}

/// # scrollbar
///
/// The bar of something long, and of places in it worth finding: documents, code, tables, logs, results.
///
/// It has a lane of its own from the start, 12 wide, so nothing moves as it comes. It rests at 40% until the pointer is
/// over it or what it scrolls. A press in the lane goes there, and with Shift one height.
///
/// ## Parameters
///
/// - `of` — what it moves, from [`scrolled`].
/// - `modifier` — layout around it.
/// - `marks` — the places worth finding.
/// - `always` — whether it is always in full strength, as it is in text.
/// - `pointed` — whether the pointer is over what it scrolls.
/// - `says` — tells where a long list is while it is dragged, from its share of the whole: a letter, a date, a line.
#[compost]
pub fn scrollbar(
    of: Scrolled,
    modifier: Option<Modifier>,
    marks: Option<Vec<ScrollMark>>,
    always: Option<bool>,
    pointed: Option<bool>,
    says: Option<CallbackWith<f32, String>>,
) {
    let marks = marks.unwrap_or_default();
    let source = remember(InteractionState::new);
    // Where in the thumb it is held.
    let grip = remember(|| None::<f32>);
    let high = remember(|| 0.0_f32);
    let hovered = source.with(InteractionState::is_hovered);
    let held = grip.get().is_some();
    let fast = tween(Ditto::motion().fast());
    let strong = always.unwrap_or(false) || pointed.unwrap_or(false) || hovered || held;
    let strength = animate_number(if strong { 1.0 } else { 0.4 }, fast) as f32;
    let wide = animate_number(if hovered || held { 10.0 } else { 6.0 }, fast);
    let colors = Ditto::colors();
    let color = if hovered || held {
        colors.on_surface_variant
    } else {
        colors.outline
    };
    let now = of.now();
    let (moved, places) = (of.clone(), marks.clone());
    let hears = CallbackWith::new(move |drag: Dragging| {
        let now = moved.now();
        let lane = drag.size.height.to_f32();
        let Some((long, top)) = thumb(now, lane) else {
            grip.set_if_changed(None);
            return false;
        };
        let (y, most) = (drag.at.y, now.content - now.viewport);
        let go = |top: f32| {
            let share = if lane > long {
                (top / (lane - long)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            moved.to.call(share * most);
        };
        match drag.step {
            Step::Down => {
                let on = y >= top && y <= top + long;
                if !on && drag.held.shift_key() {
                    let by = if y < top { -now.viewport } else { now.viewport };
                    moved.to.call((now.offset + by).clamp(0.0, most));
                    return true;
                }
                let away = |mark: &ScrollMark| (mark.at * lane - y).abs();
                let mark = (places.iter())
                    .min_by(|one, other| away(one).total_cmp(&away(other)))
                    .filter(|mark| away(mark) <= px(3.0));
                match mark {
                    _ if on => {}
                    // A place found stands in the middle; else the thumb comes under the pointer.
                    Some(mark) => {
                        let middle = mark.at * now.content - now.viewport / 2.0;
                        moved.to.call(middle.clamp(0.0, most));
                    }
                    None => go(y - long / 2.0),
                }
                grip.set(Some(if on { y - top } else { long / 2.0 }));
            }
            Step::Move => {
                if let Some(grip) = grip.get() {
                    go(y - grip);
                }
            }
            Step::Up | Step::Lost => {
                grip.set_if_changed(None);
            }
        }
        true
    });
    let lane = modifier
        .unwrap_or_default()
        .width(Dp(WIDE))
        .fill_max_height()
        .hoverable(source, true);
    let sized = on_size(lane, move |_, tall| {
        high.set_if_changed(tall);
    });
    let drawn = draw_behind(on_drag(sized, hears, None), move |draw: DrawScope| {
        let [across, tall] = [draw.width, draw.height];
        for mark in &marks {
            let y = (mark.at * tall - px(1.0)).clamp(0.0, tall);
            draw.draw_rect([0.0, y], [across, px(2.0)], mark.color);
        }
        if let Some((long, top)) = thumb(now, tall) {
            let width = px(wide);
            let color = color.with_alpha(color.a * strength);
            let at = [(across - width) / 2.0, top];
            draw.draw_round_rect(at, [width, long], width / 2.0, color);
        }
    });
    boxed().modifier(drawn).children(move || {
        let (Some(says), Some((_, top))) = (says.filter(|_| held), thumb(now, high.get())) else {
            return;
        };
        let share = now.offset / (now.content - now.viewport).max(1.0);
        popup(LeftOf(top)).child(move || {
            tooltip_body(says.call(share), Vec::new());
        });
    });
}

/// To the left of the lane, this many pixels down.
#[derive(Clone, Copy, PartialEq)]
struct LeftOf(f32);

impl PopupPositionPolicy for LeftOf {
    fn position(&self, input: &PopupPositionInput) -> PxPosition {
        let (owner, size, _) = measured(input);
        let x = owner.right - px(18.0).round() as i32 - size[0];
        in_window(input, [x, owner.top + self.0.round() as i32])
    }
}
