//! The bar of something long.

use compost_components::{
    canvas::DrawScope,
    md3::{lazy_grid::LazyGridState, lazy_list::LazyListState, scrollable::ScrollState},
    popup_alignment::AlignedPopup,
};
use compost_ui::{
    DownRequirement, PointerEventPass, PressKeyEventType, Px, PxPosition, popup::popup,
};

use crate::{kit::*, tooltip::tooltip_body};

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

/// What a [`scrollbar`] moves, in pixels, or in any other unit alike for all three.
pub trait Scrolled: Clone + PartialEq + 'static {
    /// How far it has gone.
    fn offset(&self) -> f32;
    /// How much of it shows.
    fn viewport(&self) -> f32;
    /// How long it is.
    fn content(&self) -> f32;
    /// Goes to `offset`.
    fn to(&self, offset: f32);
}

impl Scrolled for ScrollState {
    fn offset(&self) -> f32 {
        self.value()
    }

    fn viewport(&self) -> f32 {
        self.viewport_size()
    }

    fn content(&self) -> f32 {
        self.viewport_size() + self.max_value()
    }

    fn to(&self, offset: f32) {
        self.scroll_to(offset.round());
    }
}

/// How high each row of a list is taken to be: as those seen.
fn each(state: LazyListState) -> f32 {
    let seen = state.visible_items();
    if seen.is_empty() {
        1.0
    } else {
        seen.iter().map(|item| item.size).sum::<f32>() / seen.len() as f32 + state.item_spacing()
    }
}

/// Its unseen rows are taken to be as high as those seen.
impl Scrolled for LazyListState {
    fn offset(&self) -> f32 {
        self.first_visible_item_index() as f32 * each(*self)
            + self.first_visible_item_scroll_offset()
    }

    fn viewport(&self) -> f32 {
        self.viewport_end_offset()
    }

    fn content(&self) -> f32 {
        self.total_items_count() as f32 * each(*self)
    }

    fn to(&self, offset: f32) {
        let size = each(*self);
        let index = (offset / size).max(0.0) as usize;
        self.scroll_to_item_offset(index, (offset - index as f32 * size).round().max(0.0));
    }
}

/// How high each row of a grid is taken to be: as those seen.
fn each_row(state: LazyGridState) -> f32 {
    let seen = state.visible_items();
    if seen.is_empty() {
        1.0
    } else {
        seen.iter().map(|item| item.size).sum::<f32>() / seen.len() as f32 + state.line_spacing()
    }
}

/// In how many rows a grid's items stand.
pub(crate) fn rows(state: LazyGridState) -> usize {
    state.total_items_count().div_ceil(state.items_per_line())
}

/// Its unseen rows are taken to be as high as those seen.
impl Scrolled for LazyGridState {
    fn offset(&self) -> f32 {
        self.visible_items().first().map_or(0.0, |first| {
            (first.index / self.items_per_line()) as f32 * each_row(*self) - first.offset
        })
    }

    fn viewport(&self) -> f32 {
        self.viewport_end_offset()
    }

    fn content(&self) -> f32 {
        rows(*self) as f32 * each_row(*self)
    }

    fn to(&self, offset: f32) {
        let size = each_row(*self);
        let row = (offset / size).max(0.0) as usize;
        let into = (offset - row as f32 * size).round().max(0.0);
        self.scroll_to_item_offset(row * self.items_per_line(), into);
    }
}

/// How long the thumb is and where, in a lane `lane` high; none where everything shows.
fn thumb(now: &impl Scrolled, lane: f32) -> Option<(f32, f32)> {
    let (content, seen) = (now.content(), now.viewport());
    if content <= seen + 0.5 || lane <= 0.0 {
        return None;
    }
    let least = Dp(28.0).to_pixels_f32();
    let long = (lane * seen / content).clamp(least.min(lane), lane);
    let share = (now.offset() / (content - seen)).clamp(0.0, 1.0);
    Some((long, (lane - long) * share))
}

fn go(now: &impl Scrolled, top: f32, lane: f32, long: f32) {
    let share = if lane > long {
        (top / (lane - long)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    now.to(share * (now.content() - now.viewport()));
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
/// - `of` — what it moves: what scrolls a column, a list's state, or anything else that is [`Scrolled`].
/// - `modifier` — layout around it.
/// - `marks` — the places worth finding.
/// - `always` — whether it is always in full strength, as it is in text.
/// - `pointed` — whether the pointer is over what it scrolls.
/// - `says` — tells where a long list is while it is dragged, from its share of the whole: a letter, a date, a line.
#[compost]
pub fn scrollbar<S: Scrolled>(
    of: S,
    modifier: Option<Modifier>,
    marks: Option<Vec<ScrollMark>>,
    always: Option<bool>,
    pointed: Option<bool>,
    says: Option<CallbackWith<f32, String>>,
) {
    let marks = marks.unwrap_or_default();
    let source = remember(InteractionState::new);
    let hovered = source.with(InteractionState::is_hovered);
    let held = remember(|| false);
    let high = remember(|| 0.0_f32);
    let now = remember(|| of.clone());
    now.set_if_changed(of.clone());
    let places = remember(|| marks.clone());
    places.set_if_changed(marks);
    let fast = AnimationSpec::tween(Ditto::motion().fast());
    let strong = always.unwrap_or(false) || pointed.unwrap_or(false) || hovered || held.get();
    let strength = animate_float_as_state(if strong { 1.0 } else { 0.4 }, fast);
    let wide = animate_float_as_state(if hovered || held.get() { 10.0 } else { 6.0 }, fast);
    let color = if hovered || held.get() {
        Ditto::colors().on_surface_variant
    } else {
        Ditto::colors().outline
    };
    let lane = modifier
        .unwrap_or_default()
        .width(Dp(12.0))
        .fill_max_height()
        .hoverable(source, true)
        .on_layout_size_changed(move |size: PxSize| {
            high.set_if_changed(size.height.to_f32());
        })
        .pointer_input_once(move |mut scope| async move {
            scope
                .await_each_gesture(|mut scope| async move {
                    let (pass, left) = (PointerEventPass::Main, Some(PressKeyEventType::Left));
                    let wanted = DownRequirement::Unconsumed;
                    let Some(mut down) = scope.await_first_down(pass, left, wanted).await else {
                        return;
                    };
                    let lane = down.size.height.to_f32();
                    let now = move || now.get();
                    let Some((long, top)) = thumb(&now(), lane) else {
                        return;
                    };
                    down.consume();
                    let y = down.local_position.map_or(0.0, |at| at.y);
                    let near = Dp(3.0).to_pixels_f32();
                    let away = |mark: &ScrollMark| (mark.at * lane - y).abs();
                    let mark = (places.get().into_iter())
                        .min_by(|one, other| away(one).total_cmp(&away(other)))
                        .filter(|mark| away(mark) <= near);
                    let on = y >= top && y <= top + long;
                    let (seen, most) = (now().viewport(), now().content() - now().viewport());
                    if !on && down.key_modifiers.shift_key() {
                        let by = if y < top { -seen } else { seen };
                        now().to((now().offset() + by).clamp(0.0, most));
                        return;
                    }
                    // A place found stands in the middle; else the thumb comes under the pointer.
                    if let Some(mark) = mark.filter(|_| !on) {
                        now().to((mark.at * now().content() - seen / 2.0).clamp(0.0, most));
                    } else if !on {
                        go(&now(), y - long / 2.0, lane, long);
                    }
                    let grip = if on { y - top } else { long / 2.0 };
                    held.set(true);
                    scope
                        .drag(&down, |change| {
                            change.consume();
                            go(&now(), change.position.y - grip, lane, long);
                        })
                        .await;
                    held.set(false);
                })
                .await;
        })
        .draw_behind(move |draw: DrawScope| {
            for mark in places.get() {
                let y = mark.at * draw.height - Dp(1.0).to_pixels_f32();
                let y = y.clamp(0.0, draw.height);
                let size = [draw.width, Dp(2.0).to_pixels_f32()];
                draw.draw_rect([0.0, y], size, mark.color);
            }
            let Some((long, top)) = now.with(|now| thumb(now, draw.height)) else {
                return;
            };
            let width = Dp(f64::from(wide.value())).to_pixels_f32();
            let at = [(draw.width - width) / 2.0, top];
            let color = color.with_alpha(color.a * strength.value());
            draw.draw_round_rect(at, [width, long], width / 2.0, color);
        });
    boxed().modifier(lane).children(move || {
        let at = says
            .filter(|_| held.get())
            .zip(now.with(|now| thumb(now, high.get())));
        if let Some((says, (_, top))) = at {
            let offset = PxPosition::new(-Px::from(Dp(18.0)), Px::from_f32(top.round()));
            popup(AlignedPopup::new(Alignment::TopEnd, offset)).child(move || {
                let share =
                    now.with(|now| now.offset() / (now.content() - now.viewport()).max(1.0));
                tooltip_body(says.call(share), Vec::new());
            });
        }
    });
}
