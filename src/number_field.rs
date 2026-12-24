//! Fields of numbers.

use std::{cell::Cell, rc::Rc};

use compost_components::{
    canvas::TextMeasurer,
    md3::text_input::{DisplayTransformText, TextTransformation as _},
};
use compost_ui::{
    CursorEventContent, DownRequirement, PointerEventPass, PressKeyEventType, PxPosition,
    modifier::CursorModifierExt as _, pointer_input::PointerInputScope, winit::window::CursorIcon,
};

use crate::{
    AnyMaths, Escapes, Handler, Measure, Shared,
    field::with_reason,
    frame::{Ring, field_button, field_frame},
    kit::*,
    sums::{Maths as _, Refusal, Worked, settled, written_number},
    theme::SEMI_BOLD,
    tooltip,
    typed::{Chosen, Typing, UnitDrawn, after_rest, typed_text},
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
}

impl Limits {
    /// Between `min` and `max`.
    pub const fn new(min: f64, max: f64) -> Self {
        Self {
            min,
            max,
            soft: false,
        }
    }

    /// Between `min` and `max` as it is dragged, and past them as it is typed.
    pub const fn soft(min: f64, max: f64) -> Self {
        Self {
            min,
            max,
            soft: true,
        }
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
        .trail_optional(trail);
}

/// What a drag reads of the field while it goes on.
#[derive(Clone, Debug, Default, PartialEq)]
struct Now {
    value: Option<f64>,
    sum: Option<String>,
    step: f64,
    per_pixel: f64,
    /// How much of the field's end belongs to the controls there.
    trailing: f32,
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
    on_enter: Option<CallbackWith<(), bool>>,
    on_escape: Option<Callback>,
    on_blank: Option<Callback>,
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
    let symbol = unit.as_ref().map_or("", Measure::symbol).to_owned();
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
            before.set(None);
            if let Some(on_live) = on_live {
                on_live.call(first);
            }
        }
    });
    let set = CallbackWith::new(move |(number, of): (f64, Option<String>)| {
        before.set_if_changed(None);
        draft.set_if_changed(None);
        let (latest, sum) = now.with(|now| (now.value, now.sum.clone()));
        if let Some(on_sum) = on_sum.filter(|_| of != sum) {
            on_sum.call(of.clone());
        }
        if Some(number) != latest || of != sum {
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
    let text = summed.clone().unwrap_or_else(|| {
        shown.map_or_else(String::new, |shown| {
            let number = written_number(shown, decimals);
            if written {
                number + &behind_symbol
            } else {
                number
            }
        })
    });

    let (resting, unit_resting) = (maths.clone(), unit.clone());
    after_rest(
        draft.get(),
        CallbackWith::new(move |typed: String| {
            if let Worked::Value { value, .. } = resting.work(&typed, unit_resting.as_ref()) {
                live.call(hold(value));
            }
        }),
    );

    // Dragging: across its own width where it has limits, else 4 dp a step.
    let per_pixel = match limits {
        Some(limits) => (limits.max - limits.min) / f64::from(width.get()),
        None => step / f64::from(Dp(4.0).to_pixels_f32()),
    };
    now.set_if_changed(Now {
        value,
        sum: sum.clone(),
        step,
        per_pixel,
        trailing: trailing.get(),
    });
    let drags =
        enabled && value.is_some() && sum.as_ref().is_none_or(|sum| last_number(sum).is_some());

    let style = TextStyle {
        font_features: Some("tnum"),
        ..Ditto::types().body
    };
    let quiet = Ditto::colors().on_surface_variant;
    let small = style.font_size * 0.9;
    let result = summed
        .as_ref()
        .and(shown)
        .map(|shown| written_number(shown, decimals) + &behind_symbol);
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

    let draws = move || {
        let mut sized =
            Modifier::new()
                .fill_max_width()
                .on_layout_size_changed(move |size: PxSize| {
                    let across = size.width.to_f32();
                    width.set_if_changed(across.max(1.0));
                });
        if drags {
            let escapes = escapes.clone();
            sized = sized.pointer_input_once(move |mut scope| {
                let escapes = escapes.clone();
                async move {
                    scope
                        .await_each_gesture(|scope| drag(scope, typing, moves, escapes.clone()))
                        .await;
                }
            });
        }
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
        if let (Some(limits), Some(shown)) = (limits, shown) {
            sized = sized.semantics(SemanticsArgs {
                numeric_value: Some(shown),
                numeric_range: Some((limits.min, limits.max)),
                ..SemanticsArgs::default()
            });
        }
        let ring = Ring::of(wrong, typing.focused(), pointed || dragged.get().is_some());
        let fill = limits.map(|limits| match shown {
            Some(shown) if limits.max > limits.min => {
                ((shown - limits.min) / (limits.max - limits.min)).clamp(0.0, 1.0) as f32
            }
            _ => 0.0,
        });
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
                                written: written || had_sum,
                            })
                            .chosen(Chosen::All)
                            .on_enter(move || {
                                // Kept already, a sum gives way to what it comes to.
                                let had = had_sum && !typing.typed() && draft.get().is_none();
                                if let Some(on_sum) = on_sum.filter(|_| had) {
                                    on_sum.call(None);
                                }
                                on_enter.is_some_and(|on_enter| on_enter.call(())) || had
                            })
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
                            .source(source);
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
                let style = if word.chars().count() > 1 {
                    style
                } else {
                    Ditto::types().caption
                };
                crate::text(word.clone()).style(style).color(quiet);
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

/// `words`, the units in them dimmed.
pub(crate) fn drawn_value(words: &str) -> DisplayTransformText {
    let drawn = UnitDrawn {
        suffix: String::new(),
        quiet: Ditto::colors().on_surface_variant,
        size: Ditto::types().body.font_size * 0.9,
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
    let Some(mut down) = scope
        .await_first_down(pass, left, DownRequirement::Any)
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
    let escape = Handler::new({
        let escaped = escaped.clone();
        move |()| escaped.set(true)
    });
    let _held = Held(escapes.clone(), escape.clone(), moves.dragged);
    let slop = Dp(3.0).to_pixels_f32();
    let mut at = start.x;
    let mut gone = 0.0;
    let mut now = from;
    let mut on = false;
    loop {
        let mut event = scope.await_pointer_event(PointerEventPass::Initial).await;
        if event.is_cancelled() {
            return;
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
            if on {
                on = false;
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
            if on {
                moves.dragged.set(None);
                let sum = moves.now.with(|now| now.sum.clone());
                moves
                    .set
                    .call((now, sum.map(|sum| last_number_changed(&sum, now - from))));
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
        if !on && (here.x - start.x).abs() > slop {
            on = true;
            gone = 0.0;
            escapes.add(escape.clone());
        }
        if on {
            let (step, per_pixel) = moves.now.with(|now| (now.step, now.per_pixel));
            // Rounded to the step, so a drag comes to round numbers; what is typed is never rounded.
            let step = if fine { step / 10.0 } else { step };
            let next = ((from + gone * per_pixel) / step).round_ties_even() * step;
            let next = settled(moves.held.call(next));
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
