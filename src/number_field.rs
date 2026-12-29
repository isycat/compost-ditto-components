//! Fields of numbers.

use std::{cell::Cell, rc::Rc};

use compost_components::{
    canvas::{CanvasPaint, CanvasPath, DrawScope, TextMeasurer},
    md3::text_input::{DisplayTransformText, TextTransformation as _},
};
use compost_ui::{
    ComputedData, Constraint, CursorEventContent, DownRequirement, FocusState, LayoutModifier,
    LayoutModifierChild, LayoutModifierInput, LayoutResult, MOUSE_POINTER_ID, MeasurementError,
    PointerEvent, PointerEventPass, PressKeyEventType, Px, PxPosition,
    modifier::{CursorModifierExt as _, FocusModifierExt as _, ModifierCapabilityExt as _},
    pointer_input::PointerInputScope,
    winit::window::{CursorIcon, ImePurpose},
};

use crate::{
    AnyMaths, DittoColors, Escapes, Handler, Measure, Shared,
    field::with_reason,
    frame::{Ring, field_button, field_frame, fill_colors},
    kit::*,
    lines::Lines,
    press::OFF,
    sums::{Maths as _, Refusal, Worked, settled, written_number},
    theme::SEMI_BOLD,
    tooltip,
    typed::{Chosen, Typing, UnitDrawn, after_rest, engages, typed_text, units_in},
};

/// Where a number stands between a least and a most: the field then fills from the left like a slider.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    /// The least.
    pub min: f64,
    /// The most.
    pub max: f64,
    /// Typing past them is allowed: they are where dragging goes, not where the number must stay.
    pub soft: bool,
    /// Fills the field like a slider; without, the limits only hold the number.
    pub fills: bool,
    /// For a wide range, as 0.01 to 100: dragging the same way multiplies the number by the same amount, so the small
    /// ones are as easy to reach as the large. Needs a [`min`](Self::min) above 0; else it is straight, as a
    /// [`slider`](crate::slider()) always is.
    pub logarithmic: bool,
    /// For a range far wider than what is mostly set, as 0 to 100 m where half a metre counts: the field still fills, but it
    /// drags by its step, as one without limits does, not across its own width.
    pub stepped: bool,
}

impl Limits {
    /// Between `min` and `max`.
    pub const fn new(min: f64, max: f64) -> Self {
        Self {
            min,
            max,
            soft: false,
            fills: true,
            logarithmic: false,
            stepped: false,
        }
    }

    /// Between `min` and `max` as it is dragged, and past them as it is typed.
    pub const fn soft(min: f64, max: f64) -> Self {
        Self {
            min,
            max,
            soft: true,
            fills: true,
            logarithmic: false,
            stepped: false,
        }
    }

    /// They only hold the number, and the field does not fill.
    pub const fn unfilled(self) -> Self {
        Self {
            fills: false,
            ..self
        }
    }

    /// Dragging multiplies the number, for a wide range.
    pub const fn logarithmic(self) -> Self {
        Self {
            logarithmic: true,
            ..self
        }
    }

    /// It fills, and drags by its step, for a range far wider than what is mostly set.
    pub const fn stepped(self) -> Self {
        Self {
            stepped: true,
            ..self
        }
    }

    fn bent(self) -> bool {
        self.logarithmic && self.min > 0.0 && self.max > self.min
    }

    /// How far `value` fills it.
    pub(crate) fn filled(self, value: Option<f64>) -> f32 {
        match value {
            Some(value) if self.max > self.min => {
                if !self.bent() {
                    ((value - self.min) / (self.max - self.min)).clamp(0.0, 1.0) as f32
                } else if value <= self.min {
                    0.0
                } else {
                    ((value / self.min).ln() / (self.max / self.min).ln()).clamp(0.0, 1.0) as f32
                }
            }
            _ => 0.0,
        }
    }

    /// What stands at `part` of the way, 0 to 1.
    pub(crate) fn at(self, part: f64) -> f64 {
        if self.bent() {
            self.curved(self.min, part, 9)
        } else {
            self.min + (self.max - self.min) * part
        }
    }

    /// Where a drag over `part` of the field's width brings `from`, to three digits that count but no finer than
    /// `decimals`.
    pub(crate) fn curved(self, from: f64, part: f64, decimals: usize) -> f64 {
        let next = from.max(self.min) * (self.max / self.min).powf(part);
        let fine = 10_f64.powi((next.log10().floor() as i32 - 2).max(-(decimals as i32)));
        (next / fine).round_ties_even() * fine
    }

    /// Whether its fill's end is dragged, and so stays under the pointer.
    fn slides(self) -> bool {
        self.fills && !self.stepped && self.max > self.min
    }

    /// What stands at `part` of the way for a drag over `room`, in which a step may be `coarsest` at most: whole `step`s,
    /// or round numbers as fine as that takes where a step is wider, so the fill's end stays under the pointer. No finer
    /// than `decimals`.
    fn slid(self, part: f64, room: f64, step: f64, decimals: usize, coarsest: f64) -> f64 {
        let part = part.clamp(0.0, 1.0);
        if self.bent() {
            return self
                .curved(self.min, part, decimals)
                .clamp(self.min, self.max);
        }
        let most = (self.max - self.min) * coarsest / room.max(1.0);
        let fine = if step <= most {
            step
        } else {
            round_below(most)
                .max(10_f64.powi(-(decimals as i32)))
                .min(step)
        };
        ((self.at(part) / fine).round_ties_even() * fine).clamp(self.min, self.max)
    }

    pub(crate) fn hold(self, value: f64) -> f64 {
        if self.soft {
            value
        } else {
            value.clamp(self.min, self.max)
        }
    }
}

/// # number_field
///
/// Every number: typed, dragged sideways, stepped by the arrows, or worked out as a sum.
///
/// ## Parameters
///
/// - `value` — the number, or [`Shared::Mixed`] where the chosen things disagree.
/// - `on_set` — takes the number once it is kept, as one undo step.
/// - `name` — what it is called, for who cannot see its label.
/// - `modifier` — layout and drawing around it.
/// - `unit` — what it is measured in.
/// - `on_live` — hears it while it changes (a drag, or typing that has rested 300 ms) and shows it without an undo step;
///   it gets the first value back where the change is thought better of.
/// - `limits` — where it goes from and to.
/// - `step` — what the arrows and 4 dp of dragging change it by, 1 unless said otherwise.
/// - `decimals` — the most digits shown after the point, 2 unless said otherwise; what is typed keeps all of its own. 0
///   is a whole number, always.
/// - `sum` — the sum as it was typed, which then shows with what it comes to.
/// - `on_sum` — keeps what was typed too, none for a plain number.
/// - `written` — makes the unit a part of the text, as dittoCAD has it, rather than a mark behind it.
/// - `maths` — works out what is typed, where not as every field here does.
/// - `axis` — the colour of its axis, at its left edge.
/// - `word` — a small word before the number: W and H of a pair, or what a number on the model is.
/// - `placeholder` — what stands in it while it is empty.
/// - `steppers` — minus and plus at its end, for counts alone.
/// - `enabled` — whether it can be changed.
/// - `error` — what is wrong with the number that stands.
/// - `on_blank` — takes a field left blank, where a number may be missing; elsewhere the old one comes back.
/// - `on_back` — hears that a change shown live was thought better of, once the first value is back.
/// - `on_space` — hears a space typed, which no plain number has: the key is then its surroundings' to use.
/// - `fill` — how far it is filled, 0 to 1, where that is not straight between its limits, as a frequency's is not.
/// - `say` — writes the number, where a program has a way of its own, as with a language's decimal mark.
/// - `typed` — what is put there to type over, where `say` says the number in words.
/// - `types` — whether it can be typed in; else a press sets it where it lands.
/// - `on_enter` — Enter, once what is typed is kept: true where it was used, and then the field keeps the keyboard unless
///   this gives it away.
/// - `trail` — what stands at its end.
#[compost]
pub fn number_field(
    #[prop(into)] value: Shared<f64>,
    on_set: CallbackWith<f64>,
    #[prop(into)] name: String,
    modifier: Option<Modifier>,
    unit: Option<Measure>,
    on_live: Option<CallbackWith<f64>>,
    limits: Option<Limits>,
    step: Option<f64>,
    decimals: Option<usize>,
    #[prop(into)] sum: Option<String>,
    on_sum: Option<CallbackWith<Option<String>>>,
    written: Option<bool>,
    maths: Option<AnyMaths>,
    axis: Option<Color>,
    #[prop(into)] word: Option<String>,
    #[prop(into)] placeholder: Option<String>,
    steppers: Option<bool>,
    enabled: Option<bool>,
    #[prop(into)] error: Option<String>,
    on_blank: Option<Callback>,
    on_back: Option<Callback>,
    on_space: Option<Callback>,
    fill: Option<f32>,
    say: Option<CallbackWith<f64, String>>,
    #[prop(into)] typed: Option<String>,
    types: Option<bool>,
    on_enter: Option<CallbackWith<(), bool>>,
    trail: Option<RenderSlot>,
) {
    number_box(Typing::remember(), value, on_set, name)
        .modifier(modifier.unwrap_or_default())
        .unit_optional(unit)
        .on_live_optional(on_live)
        .limits_optional(limits)
        .step_optional(step)
        .decimals_optional(decimals)
        .sum_optional(sum)
        .on_sum_optional(on_sum)
        .written_optional(written)
        .maths_optional(maths)
        .axis_optional(axis)
        .word_optional(word)
        .placeholder_optional(placeholder)
        .steppers_optional(steppers)
        .enabled_optional(enabled)
        .error_optional(error)
        .on_blank_optional(on_blank)
        .on_back_optional(on_back)
        .on_space_optional(on_space)
        .fill_optional(fill)
        .say_optional(say)
        .typed_optional(typed)
        .types_optional(types)
        .on_enter_optional(on_enter)
        .trail_optional(trail);
}

/// The largest 1, 2 or 5 of a power of ten that is no more than `size`.
fn round_below(size: f64) -> f64 {
    let power = 10_f64.powi(size.log10().floor() as i32);
    let fits = [5.0, 2.0]
        .into_iter()
        .find(|nice| nice * power <= size * (1.0 + 1e-9));
    fits.unwrap_or(1.0) * power
}

/// How far off a fill is still the one its limits make: as far as rounding takes it.
const EVEN: f32 = 0.005;

/// What the frame leaves free around the fill.
const FILL_EDGE: Dp = Dp(2.0);

/// What a drag reads of the field while it goes on.
#[derive(Clone, Debug, Default, PartialEq)]
struct Now {
    value: Option<f64>,
    sum: Option<String>,
    step: f64,
    per_pixel: f64,
    /// How much of the field's end belongs to the controls there.
    trailing: f32,
    limits: Option<Limits>,
    /// The limits, where the field's fill stands between them as they say. A program that fills it in a way of its own, as
    /// a frequency's, says no number for a place: that one goes by the way it is dragged.
    range: Option<Limits>,
    decimals: usize,
    types: bool,
}

impl Now {
    /// The number whose fill ends at `x` in a field `wide`, ten times finer if `slowly`; none where dragging doesn't move
    /// the fill's end.
    fn under(&self, x: f32, wide: f32, slowly: bool) -> Option<f64> {
        let range = self.range.filter(|range| range.slides())?;
        let finer = if slowly { 10.0 } else { 1.0 };
        let edge = FILL_EDGE.to_pixels_f32();
        let room = fill_room(wide);
        Some(range.slid(
            f64::from((x - edge) / room),
            f64::from(room),
            self.step / finer,
            self.decimals,
            f64::from(Dp(4.0).to_pixels_f32()) / finer,
        ))
    }
}

/// How wide a full field's fill is, in one `wide`.
fn fill_room(wide: f32) -> f32 {
    (wide - 2.0 * FILL_EDGE.to_pixels_f32()).max(1.0)
}

/// What a drag, the keys and the wheel do to the number.
#[derive(Clone, Copy)]
struct Moves {
    now: State<Now>,
    dragged: State<Option<f64>>,
    held: CallbackWith<f64, f64>,
    live: CallbackWith<f64>,
    set: CallbackWith<(f64, Option<String>)>,
    back: Callback,
}

impl Moves {
    fn nudge(self, typing: Typing, by: f64) {
        if !typing.commit() {
            return;
        }
        let now = self.now.get();
        let Some(from) = now.value else { return };
        let whole = by * now.step;
        let next = self.held.call(settled(from + whole));
        let sum = now.sum.map(|sum| last_number_changed(&sum, whole));
        self.set.call((next, sum));
    }
}

#[compost]
pub(crate) fn number_box(
    typing: Typing,
    value: Shared<f64>,
    on_set: CallbackWith<f64>,
    name: String,
    modifier: Option<Modifier>,
    unit: Option<Measure>,
    on_live: Option<CallbackWith<f64>>,
    limits: Option<Limits>,
    step: Option<f64>,
    decimals: Option<usize>,
    sum: Option<String>,
    on_sum: Option<CallbackWith<Option<String>>>,
    written: Option<bool>,
    maths: Option<AnyMaths>,
    axis: Option<Color>,
    word: Option<String>,
    placeholder: Option<String>,
    steppers: Option<bool>,
    enabled: Option<bool>,
    error: Option<String>,
    gap: Option<Dp>,
    side: Option<Dp>,
    ground: Option<Color>,
    /// Enter keeps the number and leaves; a refused one stays.
    leaves: Option<bool>,
    on_enter: Option<CallbackWith<(), bool>>,
    on_escape: Option<Callback>,
    on_blank: Option<Callback>,
    on_back: Option<Callback>,
    on_space: Option<Callback>,
    fill: Option<f32>,
    say: Option<CallbackWith<f64, String>>,
    #[prop(into)] typed: Option<String>,
    types: Option<bool>,
    trail: Option<RenderSlot>,
) {
    let value = value.same();
    let step = step.unwrap_or(1.0);
    let decimals = decimals.unwrap_or(2);
    let written = written.unwrap_or(false);
    let maths = maths.unwrap_or_else(AnyMaths::current);
    let steppers = steppers.unwrap_or(false);
    let enabled = enabled.unwrap_or(true);
    let side = side.unwrap_or_else(|| Ditto::sizes().field_padding);
    let ground = ground.unwrap_or(Ditto::colors().well);
    let word = word.unwrap_or_default();
    let source = remember(InteractionState::new);
    let pointed = source.with(InteractionState::is_hovered);
    let types = types.unwrap_or(true);
    let said = typed.is_some() && !typing.focused();
    let say = move |number: f64| match say {
        Some(say) => say.call(number),
        None => written_number(number, decimals),
    };
    let behind_symbol = unit.as_ref().map(Measure::behind).unwrap_or_default();

    let dragged = remember(|| None::<f64>);
    // The first value of a change that shows already, to go back to.
    let before = remember(|| None::<f64>);
    let draft = remember(|| None::<String>);
    let now = remember(Now::default);
    let trailing = remember(|| 0.0_f32);
    let width = remember(|| 1.0_f32);

    let hold = move |number: f64| {
        let number = if decimals == 0 {
            (number + 0.5).floor()
        } else {
            number
        };
        limits.map_or(number, |limits| limits.hold(number))
    };
    let held = CallbackWith::new(hold);
    let live = CallbackWith::new(move |number: f64| {
        if before.get().is_none() {
            before.set(now.with(|now| now.value));
        }
        if let Some(on_live) = on_live {
            on_live.call(number);
        }
    });
    let back = Callback::new(move || {
        draft.set_if_changed(None);
        if let Some(first) = before.get() {
            if let Some(on_live) = on_live {
                on_live.call(first);
            }
            before.set(None);
            if let Some(on_back) = on_back {
                on_back.call();
            }
        }
    });
    let set = CallbackWith::new(move |(number, of): (f64, Option<String>)| {
        // Shown live, the program has it already: it is still told that it is kept, or that it came to nothing.
        let from = before.get();
        before.set_if_changed(None);
        draft.set_if_changed(None);
        let (latest, sum) = now.with(|now| (now.value, now.sum.clone()));
        if let Some(on_sum) = on_sum.filter(|_| of != sum) {
            on_sum.call(of.clone());
        }
        if from == Some(number) && of == sum {
            if let Some(on_live) = on_live {
                on_live.call(number);
            }
            if let Some(on_back) = on_back {
                on_back.call();
            }
        } else if Some(number) != latest || of != sum || from.is_some() {
            on_set.call(number);
        }
    });
    let moves = Moves {
        now,
        dragged,
        held,
        live,
        set,
        back,
    };

    let shown = dragged.get().or(value);
    let summed = sum.clone().filter(|_| dragged.get().is_none());
    let put = typed.filter(|_| typing.focused());
    let words = put.is_some();
    let text = summed.clone().or(put).unwrap_or_else(|| {
        shown.map_or_else(String::new, |shown| {
            let number = say(shown);
            if written {
                number + &behind_symbol
            } else {
                number
            }
        })
    });

    // A number said in words says its unit too, or has none: “Never”, “5 minutes”; “08:30” has it.
    let symbol = unit
        .as_ref()
        .filter(|_| !(written || said && text.chars().any(char::is_alphabetic)))
        .map_or("", Measure::symbol)
        .to_owned();
    // What `say` writes with a unit of its own, as readings from Hz to kHz do, has that as quiet as the field's.
    let units = written || symbol.is_empty();

    let (resting, unit_resting) = (maths.clone(), unit.clone());
    after_rest(
        draft.get(),
        CallbackWith::new(move |typed: String| {
            if let Worked::Value { value, .. } = resting.work(&typed, unit_resting.as_ref()) {
                live.call(hold(value));
            }
        }),
    );

    // Dragging: the fill's end goes with the pointer where it has limits, unless they are stepped, else 4 dp a step.
    let per_pixel = match limits {
        Some(limits) if limits.fills && !limits.stepped => {
            (limits.max - limits.min) / f64::from(width.get())
        }
        _ => step / f64::from(Dp(4.0).to_pixels_f32()),
    };
    now.set_if_changed(Now {
        value,
        sum: sum.clone(),
        step,
        per_pixel,
        trailing: trailing.get(),
        limits,
        range: limits
            .filter(|limits| fill.is_none_or(|fill| (fill - limits.filled(value)).abs() < EVEN)),
        decimals,
        types,
    });
    let drags =
        enabled && value.is_some() && sum.as_ref().is_none_or(|sum| last_number(sum).is_some());

    let style = TextStyle {
        font_features: Some("tnum"),
        ..Ditto::field_text()
    };
    let quiet = Ditto::colors().on_surface_variant;
    let small = style.font_size * 0.9;
    let result = summed
        .as_ref()
        .and(shown)
        .map(|shown| say(shown) + &behind_symbol);
    // With no room for the sum and what it comes to, at rest it shows what it comes to alone, behind a small =.
    let room_for = remember(|| f32::INFINITY);
    let measurer = remember(TextMeasurer::default);
    let short = !typing.focused()
        && result.as_ref().is_some_and(|result| {
            let wide = |words: &str| {
                measurer
                    .with(|measurer| measurer.measure_style(words, style).metrics().size[0] as f32)
            };
            wide(&text) + wide(&format!("= {result}")) > room_for.get()
        });

    let escapes = Escapes::current();
    let reason = typing.wrong().or(error);
    let wrong = reason.is_some();
    let mixed = value.is_none();
    let placeholder = match placeholder {
        Some(placeholder) if !placeholder.is_empty() => placeholder,
        _ if mixed => Ditto::words().mixed(),
        _ => String::new(),
    };
    let had_sum = sum.is_some();
    let whole_sum = text.clone();

    let fill = fill.or(limits
        .filter(|limits| limits.fills)
        .map(|limits| limits.filled(shown)));
    let dragged_over = move |modifier: Modifier| {
        let sized = modifier.on_layout_size_changed(move |size: PxSize| {
            let across = size.width.to_f32();
            width.set_if_changed(across.max(1.0));
        });
        if !drags {
            return sized;
        }
        let escapes = escapes.clone();
        sized.pointer_input_once(move |mut scope| {
            let escapes = escapes.clone();
            async move {
                scope
                    .await_each_gesture(|scope| drag(scope, typing, moves, escapes.clone()))
                    .await;
            }
        })
    };
    let ranged = move |modifier: Modifier| match (limits.filter(|limits| limits.fills), shown) {
        (Some(limits), Some(shown)) => modifier.semantics(SemanticsArgs {
            numeric_value: Some(shown),
            numeric_range: Some((limits.min, limits.max)),
            ..SemanticsArgs::default()
        }),
        _ => modifier,
    };
    let plain = types && !had_sum && trail.is_none() && !steppers && word.is_empty();
    if !typing.engaged() && plain && !wrong {
        let look = Resting {
            typing,
            name,
            enabled,
            ground,
            axis,
            fill,
            side,
            source: enabled.then_some(source),
            pointed,
            dragged: dragged.get().is_some(),
        };
        let mut pressed = dragged_over(Modifier::new().fill_max_width());
        if drags {
            pressed = pressed.hover_cursor_icon(CursorIcon::Pointer);
        }
        let quietly = text.is_empty();
        let words = if quietly { placeholder } else { text };
        resting_number(
            words,
            quietly,
            symbol,
            [written, units],
            style,
            look,
            ranged(pressed),
        )
        .modifier(modifier.unwrap_or_default());
        return;
    }

    let whole = words.then(|| CallbackWith::new(|text: String| 0..text.len()));
    let draws = move || {
        let mut sized = Modifier::new().fill_max_width();
        if !types {
            sized = sized.on_key_event(move |event| {
                let by = if event.is_shift_pressed() { 10.0 } else { 1.0 };
                let does: &dyn Fn() = match event.named() {
                    Some(NamedKey::ArrowUp | NamedKey::ArrowRight) => &|| moves.nudge(typing, by),
                    Some(NamedKey::ArrowDown | NamedKey::ArrowLeft) => &|| moves.nudge(typing, -by),
                    Some(NamedKey::Home) => &|| {
                        if let Some(limits) = limits {
                            set.call((limits.min, None));
                        }
                    },
                    Some(NamedKey::End) => &|| {
                        if let Some(limits) = limits {
                            set.call((limits.max, None));
                        }
                    },
                    _ => return false,
                };
                if event.is_key_down() {
                    does();
                }
                true
            });
        }
        sized = dragged_over(sized);
        // The wheel steps the field that has the keyboard, and scrolls the panel over any other.
        sized = sized.pointer_input_once(move |mut scope| async move {
            loop {
                let mut event = scope.await_pointer_event(PointerEventPass::Initial).await;
                if event.is_cancelled() {
                    return;
                }
                let turned = event
                    .changes
                    .iter()
                    .find_map(|change| match &change.content {
                        CursorEventContent::Scroll(scroll) => Some(scroll.delta_y),
                        _ => None,
                    });
                let Some(up) = turned.filter(|_| typing.focused() && event.is_pointer_inside())
                else {
                    continue;
                };
                event.consume();
                if up != 0.0 {
                    let (more, fine) = (
                        event.key_modifiers.shift_key(),
                        event.key_modifiers.alt_key(),
                    );
                    wheel_step(up, more, fine, |by| moves.nudge(typing, by));
                }
            }
        });
        if drags && !typing.focused() {
            sized = sized.hover_cursor_icon(CursorIcon::Pointer);
        }
        sized = ranged(sized);
        let ring = Ring::of(wrong, typing.focused(), pointed).dragged(dragged.get().is_some());
        let (text, name, placeholder, result) = (
            text.clone(),
            name.clone(),
            placeholder.clone(),
            result.clone(),
        );
        let (unit, maths, symbol) = (unit.clone(), maths.clone(), symbol.clone());
        let word = word.clone();
        field_frame(ring, move || {
            let (text, name, placeholder, result) = (
                text.clone(),
                name.clone(),
                placeholder.clone(),
                result.clone(),
            );
            let (unit, maths, symbol) = (unit.clone(), maths.clone(), symbol.clone());
            if !types {
                let held = Modifier::new().weight(1.0).hoverable(source, enabled);
                let held = if enabled {
                    held.on_focus_changed(move |now: FocusState| {
                        source.with_mut(|source| source.set_focused(now.is_focused()));
                    })
                    .focusable()
                } else {
                    held
                };
                crate::text(text)
                    .modifier(held.semantics(SemanticsArgs::labelled(name)))
                    .style(style);
                return;
            }
            row()
                .modifier(Modifier::new().weight(1.0).on_layout_size_changed(
                    move |size: PxSize| {
                        let across = size.width.to_f32();
                        room_for.set_if_changed(across);
                    },
                ))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    let (text, name, placeholder) =
                        (text.clone(), name.clone(), placeholder.clone());
                    let (unit, maths, symbol) = (unit.clone(), maths.clone(), symbol.clone());
                    let rested = result.clone().filter(|_| short);
                    boxed()
                        .modifier(Modifier::new().weight(1.0))
                        .children(move || {
                            let (keeping, keeping_unit) = (maths.clone(), unit.clone());
                            let (checking, checking_unit) = (maths.clone(), unit.clone());
                            let behind = if had_sum || written { "" } else { &symbol };
                            // Behind what it comes to, the sum stays to be typed in.
                            typed_text(typing, text.clone(), name.clone(), move |typed: String| {
                                let blank = typed.trim().is_empty();
                                if let Some(on_blank) = on_blank.filter(|_| blank) {
                                    on_blank.call();
                                }
                                if let Worked::Value { value, plain } =
                                    keeping.work(&typed, keeping_unit.as_ref())
                                {
                                    let of = (on_sum.is_some() && !plain)
                                        .then(|| typed.trim().to_owned());
                                    set.call((hold(value), of));
                                }
                            })
                            .modifier(Modifier::new().fill_max_width().alpha(if short {
                                0.0
                            } else {
                                1.0
                            }))
                            .check(move |typed: String| -> Option<Refusal> {
                                if typed.trim().is_empty() && on_blank.is_some() {
                                    return None;
                                }
                                match checking.work(&typed, checking_unit.as_ref()) {
                                    Worked::Value { .. } => None,
                                    Worked::Wrong(refusal) => Some(refusal),
                                }
                            })
                            .on_draft(move |typed: Option<String>| match typed {
                                None => back.call(),
                                typed => draft.set(typed),
                            })
                            .placeholder(placeholder.clone())
                            .enabled(enabled)
                            .style(style)
                            .draw(UnitDrawn {
                                suffix: behind.to_owned(),
                                quiet,
                                size: small,
                                written: units || had_sum,
                            })
                            .chosen(Chosen::All)
                            .leaves(leaves.unwrap_or(true))
                            .on_enter_optional(on_enter)
                            .on_key(move |event: KeyEvent| {
                                let by = if event.is_shift_pressed() {
                                    10.0
                                } else if event.is_alt_pressed() {
                                    0.1
                                } else {
                                    1.0
                                };
                                match event.named() {
                                    Some(NamedKey::ArrowUp) => moves.nudge(typing, by),
                                    Some(NamedKey::ArrowDown) => moves.nudge(typing, -by),
                                    Some(NamedKey::Escape) => {
                                        if let Some(on_escape) =
                                            on_escape.filter(|_| !typing.typed())
                                        {
                                            on_escape.call();
                                        }
                                        return false;
                                    }
                                    _ => return false,
                                }
                                true
                            })
                            .source(source)
                            .rests(true)
                            .purpose(ImePurpose::Number)
                            .on_space_optional(on_space)
                            .selection_optional(whole);
                            if let Some(result) = rested.clone() {
                                let drawn = drawn_value(&result);
                                crate::text(drawn.text().to_owned())
                                    .spans(drawn.spans().to_vec())
                                    .style(style);
                            }
                        });
                    if let Some(result) = result.clone().filter(|_| !short) {
                        let drawn = drawn_value(&format!("= {result}"));
                        crate::text(drawn.text().to_owned())
                            .spans(drawn.spans().to_vec())
                            .modifier(Modifier::new().padding(Padding::new(
                                Dp(6.0),
                                Dp::ZERO,
                                Dp::ZERO,
                                Dp::ZERO,
                            )))
                            .style(TextStyle {
                                font_features: Some("tnum"),
                                ..Ditto::types().caption
                            })
                            .color(quiet);
                    }
                });
        })
        .modifier(sized)
        .enabled(enabled)
        .axis_optional(axis)
        .fill_optional(fill)
        .gap(gap.unwrap_or(Dp(6.0)))
        .side(side)
        .ground(ground)
        .lead(move || {
            if !word.is_empty() {
                crate::text(word.clone())
                    .style(Ditto::types().caption)
                    .color(quiet);
            }
            if short {
                crate::text("=")
                    .style(TextStyle {
                        font_weight: SEMI_BOLD,
                        ..style
                    })
                    .color(Ditto::colors().accent_text);
            }
        })
        .trail(move || {
            if !steppers && trail.is_none() {
                return;
            }
            row()
                .modifier(Modifier::new().on_layout_size_changed(move |size: PxSize| {
                    let across = size.width.to_f32();
                    trailing.set_if_changed(across + side.to_pixels_f32().round());
                }))
                .item_spacing(Dp(6.0))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    if steppers {
                        field_button(DittoIcons::REMOVE, "−".to_owned(), move || {
                            moves.nudge(typing, -1.0);
                        });
                        field_button(DittoIcons::ADD, "+".to_owned(), move || {
                            moves.nudge(typing, 1.0);
                        });
                    }
                    if let Some(trail) = trail {
                        trail.render();
                    }
                });
        });
    };
    with_reason(move || {
        if short {
            tooltip(whole_sum.clone(), draws.clone());
        } else {
            draws();
        }
    })
    .reason_optional(reason)
    .modifier(modifier.unwrap_or_default());
}

/// What a [`resting_number`] is drawn by.
#[derive(Clone, PartialEq)]
struct Resting {
    typing: Typing,
    name: String,
    enabled: bool,
    ground: Color,
    axis: Option<Color>,
    fill: Option<f32>,
    side: Dp,
    source: Option<State<InteractionState>>,
    pointed: bool,
    dragged: bool,
}

/// A number's field while the keyboard is elsewhere, as one element that draws all of it the way
/// [`field_frame`] would: a panel shows hundreds of them, and every one changes as time or a drag goes on. Cut short, it
/// says its number whole in a tooltip.
#[compost]
fn resting_number(
    words: String,
    quietly: bool,
    unit: String,
    units: [bool; 2],
    style: TextStyle,
    look: Resting,
    pressed: Modifier,
    modifier: Option<Modifier>,
) {
    let quiet = Ditto::colors().on_surface_variant;
    let ink = if quietly {
        quiet
    } else {
        Ditto::colors().on_surface
    };
    let lines = Lines::current();
    let [written, units] = units;
    // Drawn as the text field would, so that nothing moves as the keyboard comes.
    let drawn = UnitDrawn {
        suffix: if quietly { String::new() } else { unit.clone() },
        quiet,
        size: style.font_size * 0.9,
        written: units,
    }
    .filter(&words);
    let unit_at = units_in(&words)
        .into_iter()
        .next()
        .filter(|at| written && at.end == words.len());
    let number = words[..unit_at.map_or(words.len(), |at| at.start)]
        .trim_end()
        .to_owned();
    let cut = remember(|| false);
    let start = if look.axis.is_some() {
        look.side + Dp(3.0)
    } else {
        look.side
    };
    let whole = words + &unit;
    let mut place = pressed;
    if let Some(source) = look.source {
        place = place.hoverable(source, true);
    }
    let strength = if look.enabled { 1.0 } else { OFF };
    let (colors, radius) = (Ditto::colors(), Ditto::sizes().field_radius);
    let framed = look.clone();
    let says_width = SaysWidth {
        lines: lines.clone(),
        drawn: drawn.clone(),
        style,
        cut,
    };
    let place = engages(place, look.typing, look.name, look.enabled)
        .semantics(SemanticsArgs {
            value: Some(whole.clone()),
            ..SemanticsArgs::default()
        })
        .alpha(strength)
        .height(Ditto::sizes().control)
        .draw_behind(move |scope: DrawScope| draw_frame(&scope, &framed, &colors, radius))
        .padding(Padding::new(start, Dp::ZERO, look.side, Dp::ZERO))
        .push_layout(says_width)
        .draw_behind(move |scope: DrawScope| {
            let room = scope.width.trunc();
            if room <= 0.0 || scope.height <= 0.0 {
                return;
            }
            // Without room for both, the unit goes first: cut short, the number has all of it.
            let line = lines.of(drawn.text(), drawn.spans(), style, None);
            let line = if line.metrics().size[0] as f32 <= room {
                line
            } else {
                lines.of(&number, &[], style, Some(room))
            };
            let down = ((scope.height - line.metrics().size[1] as f32) / 2.0).round();
            scope.draw_text(&line, [0.0, down], ink);
        });
    let outside = modifier.unwrap_or_default();
    if cut.get() {
        tooltip(whole, move || {
            spacer().modifier(place.clone());
        })
        .modifier(outside);
    } else {
        spacer().modifier(outside.then(place));
    }
}

/// Asked how wide it would be, as beside others that share a row, it says its text's width; where it has less, it is
/// `cut`.
#[derive(Clone)]
struct SaysWidth {
    lines: Lines,
    drawn: DisplayTransformText,
    style: TextStyle,
    cut: State<bool>,
}

impl PartialEq for SaysWidth {
    fn eq(&self, other: &Self) -> bool {
        self.lines == other.lines
            && self.drawn.text() == other.drawn.text()
            && self.drawn.spans() == other.drawn.spans()
            && self.style == other.style
    }
}

impl LayoutModifier for SaysWidth {
    fn measure(
        &self,
        input: &LayoutModifierInput<'_>,
        child: &mut dyn LayoutModifierChild,
    ) -> Result<LayoutResult, MeasurementError> {
        let (words, spans) = (self.drawn.text(), self.drawn.spans());
        let line = self.lines.of(words, spans, self.style, None);
        let wide = Px(line.metrics().size[0] as i32);
        let given = input.layout_input.parent_constraint();
        let bounded = given.width().max.is_some();
        let placed = child.measure(&Constraint::new(given.width(), given.height()))?;
        let width = if bounded {
            self.cut.set_if_changed(wide > placed.width);
            placed.width
        } else {
            placed.width.max(wide)
        };
        child.place(PxPosition::ZERO);
        Ok(LayoutResult::new(ComputedData {
            width,
            height: placed.height,
        }))
    }
}

fn draw_frame(scope: &DrawScope, look: &Resting, colors: &DittoColors, radius: Dp) {
    let px = |dp: f64| Dp(dp).to_pixels_f32();
    let (wide, tall) = (scope.width, scope.height);
    let round = radius.to_pixels_f32();
    scope.draw_round_rect([0.0; 2], [wide, tall], round, look.ground);
    let fill = look.fill.filter(|fill| *fill > 0.0);
    if fill.is_some() || look.axis.is_some() {
        let inset = px(2.0);
        let high = tall - 2.0 * inset;
        let mut inside = CanvasPath::new();
        inside.add_round_rect(
            [inset; 2],
            [wide - 2.0 * inset, high],
            [px(radius.0 - 2.0); 4],
        );
        scope.clipped(&inside, |scope| {
            if let Some(fill) = fill {
                let across = (wide - 2.0 * inset) * fill.min(1.0);
                let (ground, foot) = fill_colors(colors, look.pointed, look.dragged);
                scope.draw_rect([inset; 2], [across, high], ground);
                let start = px(4.0);
                if across > start {
                    let at = [inset + start, tall - 2.0 * inset];
                    scope.draw_rect(at, [across - start, inset], foot);
                }
            }
            if let Some(axis) = look.axis {
                scope.draw_rect([inset; 2], [px(3.0), high], axis);
            }
        });
    }
    let line = px(1.0);
    let edge = if look.dragged {
        look.axis.unwrap_or(colors.primary)
    } else if look.pointed {
        colors.outline
    } else {
        colors.edge
    };
    scope.draw_round_rect(
        [line / 2.0; 2],
        [wide - line, tall - line],
        round - line / 2.0,
        CanvasPaint::stroke(edge, line),
    );
}

/// `words`, the units in them dimmed.
pub(crate) fn drawn_value(words: &str) -> DisplayTransformText {
    let drawn = UnitDrawn {
        suffix: String::new(),
        quiet: Ditto::colors().on_surface_variant,
        size: Ditto::field_text().font_size * 0.9,
        written: true,
    };
    drawn.filter(words)
}

fn wheel_step(up: f32, more: bool, fine: bool, nudge: impl Fn(f64)) {
    let by = if more {
        10.0
    } else if fine {
        0.1
    } else {
        1.0
    };
    nudge(if up > 0.0 { by } else { -by });
}

async fn drag(mut scope: PointerInputScope, typing: Typing, moves: Moves, escapes: Escapes) {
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
    let (pass, left) = (PointerEventPass::Initial, Some(PressKeyEventType::Left));
    // One that what is around has taken already is not the field's: a node picked up, a canvas zoomed with two fingers.
    let Some(mut down) = scope
        .await_first_down(pass, left, DownRequirement::Unconsumed)
        .await
    else {
        return;
    };
    let start = down.local_position.unwrap_or(PxPosition::ZERO);
    // Typed in, a press is the text's, to put the caret down; one on a control at the end is that control's.
    let ended = moves.now.with(|now| now.trailing);
    if typing.focused() || start.x > down.size.width.to_f32() - ended {
        return;
    }
    down.consume();
    let Some(from) = moves.now.with(|now| now.value) else {
        return;
    };
    let pointer = down.change.pointer_id;
    let escaped = Rc::new(Cell::new(false));
    let on = Rc::new(Cell::new(false));
    // Put back as Escape is pressed: the pointer may lie still from then on.
    let escape = Handler::new({
        let (escaped, on) = (escaped.clone(), on.clone());
        move |()| {
            escaped.set(true);
            if on.replace(false) {
                moves.dragged.set(None);
                moves.back.call();
            }
        }
    });
    let _held = Held(escapes.clone(), escape.clone(), moves.dragged);
    // How far a press goes and is still one: a finger rolls as it taps.
    let slop = Dp(if pointer == MOUSE_POINTER_ID {
        3.0
    } else {
        18.0
    })
    .to_pixels_f32();
    let mut at = start.x;
    let mut gone = 0.0;
    // How far the fill's end stands from the pointer: only once Shift has made it go slower.
    let mut apart = 0.0;
    let wide = down.size.width.to_f32();
    let mut now = from;
    loop {
        let mut event = scope.await_pointer_event(PointerEventPass::Initial).await;
        if event.is_cancelled() {
            return;
        }
        let across = event.cursor_position.map(|here| here.x - start.x);
        let taken = |event: &PointerEvent| {
            (event.changes.iter())
                .any(|change| change.pointer_id == pointer && change.is_consumed())
        };
        let near = across.is_none_or(|across| across.abs() <= slop);
        if !taken(&event) && !on.get() && !escaped.get() && near && !event.is_release() {
            // Until it is a drag, what is around may still make the movement its own, in whichever pass it hears it.
            scope.await_pointer_event(PointerEventPass::Final).await;
        }
        if taken(&event) {
            if on.get() {
                moves.dragged.set(None);
                moves.back.call();
            }
            break;
        }
        let mut released = false;
        let mut cancelled = false;
        for change in &mut event.changes {
            if change.pointer_id != pointer {
                continue;
            }
            change.consume();
            released |= matches!(change.content, CursorEventContent::Released(_));
            cancelled |= matches!(change.content, CursorEventContent::Cancelled(_));
        }
        let ends = released || cancelled;
        if escaped.get() || cancelled {
            if on.replace(false) {
                moves.dragged.set(None);
                moves.back.call();
            }
            if ends {
                break;
            }
            continue;
        }
        let fine = event.key_modifiers.shift_key();
        if released {
            if on.get() {
                moves.dragged.set(None);
                let sum = moves.now.with(|now| now.sum.clone());
                moves
                    .set
                    .call((now, sum.map(|sum| last_number_changed(&sum, now - from))));
            } else if !moves.now.with(|now| now.types) {
                let here = event.cursor_position.unwrap_or(start);
                let to = moves.now.with(|now| {
                    now.under(here.x, wide, false).or_else(|| {
                        let share = f64::from(here.x / wide).clamp(0.0, 1.0);
                        now.limits.map(|limits| limits.at(share))
                    })
                });
                if let Some(to) = to {
                    moves.set.call((moves.held.call(to), None));
                }
            } else {
                typing.requester.request_focus();
                typing.select(Chosen::All);
            }
            break;
        }
        let Some(here) = event.cursor_position else {
            continue;
        };
        let moved = here.x - at;
        at = here.x;
        gone += f64::from(if fine { moved / 10.0 } else { moved });
        let across = here.x - start.x;
        if on.get() && fine {
            apart -= moved * 0.9;
        }
        if !on.get() && across.abs() > slop {
            on.set(true);
            // It counts from where it began to be a drag.
            gone = f64::from(across - across.signum() * slop) / if fine { 10.0 } else { 1.0 };
            // With Shift it goes on from where it stood; without, the fill's end comes to the pointer.
            if let Some(range) = moves.now.with(|now| now.range).filter(|_| fine) {
                let end = FILL_EDGE.to_pixels_f32() + fill_room(wide) * range.filled(Some(from));
                apart = end - here.x;
            }
            escapes.add(escape.clone());
        }
        if on.get() {
            // A kept sum changes in its last number, by how far it is dragged.
            let under = moves.now.with(|now| {
                (now.sum.is_none())
                    .then(|| now.under(here.x + apart, wide, fine))
                    .flatten()
            });
            let (step, per_pixel) = moves.now.with(|now| (now.step, now.per_pixel));
            let bent = moves
                .now
                .with(|now| now.limits)
                .filter(|limits| limits.bent() && !limits.stepped);
            // Rounded to the step, so a drag comes to round numbers; what is typed is never rounded.
            let step = if fine { step / 10.0 } else { step };
            let gone_to = || {
                bent.map_or_else(
                    || ((from + gone * per_pixel) / step).round_ties_even() * step,
                    |limits| {
                        let part = gone / f64::from(wide);
                        limits.curved(from, part, moves.now.with(|now| now.decimals))
                    },
                )
            };
            let next = settled(moves.held.call(under.unwrap_or_else(gone_to)));
            if next != now {
                now = next;
                moves.dragged.set(Some(next));
                moves.live.call(next);
            }
        }
    }
}

/// A sum's last number, which dragging changes: with none at the end, it does not drag.
fn last_number(sum: &str) -> Option<std::ops::Range<usize>> {
    let end = sum
        .trim_end()
        .trim_end_matches(')')
        .trim_end()
        .trim_end_matches(|here: char| here.is_alphabetic() || "°%×".contains(here))
        .trim_end()
        .len();
    let digits = |text: &str| {
        text.trim_end_matches(|here: char| here.is_ascii_digit())
            .len()
    };
    let part = digits(&sum[..end]);
    let whole = &sum[..part];
    let from = match whole.strip_suffix(['.', ',']) {
        Some(before) => {
            let from = digits(before);
            // A point alone is no number.
            if from == before.len() && part == end {
                return None;
            }
            from
        }
        None => part,
    };
    (from < end).then_some(from..end)
}

fn last_number_changed(sum: &str, by: f64) -> String {
    let Some(range) = last_number(sum) else {
        return sum.to_owned();
    };
    let Ok(number) = sum[range.clone()].replace(',', ".").parse::<f64>() else {
        return sum.to_owned();
    };
    let mut changed = sum.to_owned();
    changed.replace_range(range, &written_number(number + by, 9));
    changed
}

#[cfg(test)]
mod tests {
    use super::last_number_changed;

    #[test]
    fn a_drag_changes_the_last_number_of_a_sum() {
        assert_eq!(last_number_changed("seat / 2", 1.0), "seat / 3");
        assert_eq!(last_number_changed("(20 + 4.5 mm)", 0.5), "(20 + 5 mm)");
        assert_eq!(last_number_changed("2 * width", 1.0), "2 * width");
        assert_eq!(last_number_changed("1,5", 1.0), "2.5");
    }
}
