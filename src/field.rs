//! Fields of text.

use std::ops::Range;

use crate::{
    Along, Side, Suggestion, floating_content,
    frame::{Ring, field_button, field_frame},
    kit::*,
    layers::layer,
    loading_mark, middle_scroll,
    place::Beside,
    scroll_hints,
    suggestions::suggestion_popup,
    sums::Refusal,
    theme::BOLD,
    tooltip,
    typed::{Chosen, Typing, UnitDrawn, remember_suggestions, typed_text},
};
use compost_components::md3::{
    modifier::ModifierExt as _,
    scrollable::remember_scroll_state,
    text::{TextSpan, TextSpanStyle},
    text_input::{
        PasswordTransformation, TextFieldLayout, TextTransformation as _, VisualTransformation,
    },
};

/// A value as several chosen things have it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shared<T> {
    /// All have this one.
    Same(T),
    /// They disagree.
    Mixed,
}

impl<T> Shared<T> {
    /// The one all have.
    pub fn same(self) -> Option<T> {
        match self {
            Self::Same(value) => Some(value),
            Self::Mixed => None,
        }
    }

    /// Whether they disagree.
    pub const fn is_mixed(&self) -> bool {
        matches!(self, Self::Mixed)
    }
}

impl<T> From<T> for Shared<T> {
    fn from(value: T) -> Self {
        Self::Same(value)
    }
}

impl<T> From<Option<T>> for Shared<T> {
    fn from(value: Option<T>) -> Self {
        value.map_or(Self::Mixed, Self::Same)
    }
}

impl From<&str> for Shared<String> {
    fn from(value: &str) -> Self {
        Self::Same(value.to_owned())
    }
}

/// # field
///
/// One line of text. One too long for it ends in an ellipsis at rest, with all of it in a tooltip.
///
/// ## Parameters
///
/// - `value` — the text. [`Shared::Mixed`] reads Mixed, and what is typed then goes to all of what is chosen.
/// - `on_set` — takes the text once it is kept: one undo step.
/// - `name` — what it is called, for who cannot see its label.
/// - `modifier` — layout and drawing around it.
/// - `placeholder` — what stands in it while it is empty.
/// - `icon` — a picture before the text.
/// - `check` — refuses what cannot be kept. Why shows under the field, over what lies there, so nothing moves.
/// - `error` — what is wrong with the text that stands.
/// - `room` — keeps a line under the field for what is wrong instead.
/// - `enabled` — whether it can be typed in.
/// - `code` — sets it in the face of code.
/// - `suggest` — what could finish the text as typed, best first: shown under it, and never in the way of typing.
/// - `on_draft` — hears each letter before it is kept, and none where the old text comes back.
/// - `live` — each letter is kept, for a name that shows elsewhere as it is typed.
/// - `secret` — shown as dots, never in the clear, as a password is.
/// - `selection` — what of its text is chosen as it is entered; else all of it by the keys, and a press puts the caret
///   down.
/// - `chosen_by_press` — a press chooses that too, as in a value mostly typed over; a second press puts the caret down.
/// - `draw` — draws what is typed, as code in its colours.
/// - `style` — where its text has a size or a face of its own.
/// - `on_space` — hears a space typed, for a text that has none: the key is then its surroundings' to use.
/// - `on_enter` — Enter, once what is typed is kept: true where it was used, and then the field keeps the keyboard unless
///   this gives it away.
/// - `on_escape` — Escape with nothing typed, in place of leaving: false where it is still to be heard outside, as by a
///   dialog.
/// - `lead` — what stands before its text.
/// - `trail` — what stands at its end.
#[compost]
pub fn field(
    #[prop(into)] value: Shared<String>,
    on_set: CallbackWith<String>,
    #[prop(into)] name: String,
    modifier: Option<Modifier>,
    #[prop(into)] placeholder: Option<String>,
    icon: Option<Symbol>,
    check: Option<CallbackWith<String, Option<Refusal>>>,
    #[prop(into)] error: Option<String>,
    room: Option<bool>,
    enabled: Option<bool>,
    code: Option<bool>,
    suggest: Option<CallbackWith<String, Vec<Suggestion>>>,
    on_draft: Option<CallbackWith<Option<String>>>,
    live: Option<bool>,
    secret: Option<bool>,
    selection: Option<CallbackWith<String, Range<usize>>>,
    chosen_by_press: Option<bool>,
    #[prop(into)] draw: Option<VisualTransformation>,
    style: Option<TextStyle>,
    on_space: Option<Callback>,
    on_enter: Option<CallbackWith<(), bool>>,
    on_escape: Option<CallbackWith<(), bool>>,
    lead: Option<RenderSlot>,
    trail: Option<RenderSlot>,
) {
    let typing = Typing::remember();
    let offered = remember_suggestions(typing, suggest, false, move |taken| {
        typing.replace(&taken.text);
    });
    let source = remember(InteractionState::new);
    let mixed = value.is_mixed();
    let value = value.same().unwrap_or_default();
    let placeholder = if mixed {
        Ditto::words().mixed()
    } else {
        placeholder.unwrap_or_default()
    };
    let enabled = enabled.unwrap_or(true);
    let wrong = typing.wrong().or(error);
    let reason = wrong.clone();
    let style = style.unwrap_or_else(|| {
        if code.unwrap_or(false) {
            Ditto::types().code
        } else {
            Ditto::field_text()
        }
    });
    let secret = secret.unwrap_or(false);
    let live = live.unwrap_or(false);
    let chosen_by_press = chosen_by_press.unwrap_or(false);
    let draw = if secret {
        PasswordTransformation::default().into()
    } else {
        draw.unwrap_or_default()
    };
    with_reason(move || {
        let (value, name, placeholder) = (value.clone(), name.clone(), placeholder.clone());
        let draw = draw.clone();
        let ring = Ring::of(
            wrong.is_some(),
            typing.focused(),
            source.with(InteractionState::is_hovered),
        );
        field_frame(ring, move || {
            let width = remember(|| 0.0_f32);
            let layout = remember(|| None::<TextFieldLayout>);
            let cut = !secret
                && !typing.focused()
                && width.get() > 0.0
                && layout
                    .get()
                    .is_some_and(|layout| layout.width().ceil() > width.get());
            let whole = if cut { typing.text() } else { String::new() };
            let (value, name, placeholder) = (value.clone(), name.clone(), placeholder.clone());
            let draw = draw.clone();
            tooltip(whole, move || {
                typed_text(typing, value.clone(), name.clone(), on_set)
                    .modifier(
                        Modifier::new()
                            .fill_max_width()
                            .alpha(if cut { 0.0 } else { 1.0 }),
                    )
                    .check_optional(check)
                    .on_draft_optional(on_draft)
                    .placeholder(placeholder.clone())
                    .enabled(enabled)
                    .style(style)
                    .selection_optional(selection)
                    .chosen_by_press(chosen_by_press)
                    .live(live)
                    .on_space_optional(on_space)
                    .on_escape_optional(on_escape)
                    .draw(draw.clone())
                    .secret(secret)
                    .source(source)
                    .on_key(move |event: KeyEvent| offered.keyed(&event))
                    .leaves(true)
                    .on_enter_optional(on_enter)
                    .on_layout(move |now: TextFieldLayout| layout.set(Some(now)));
                if cut {
                    let drawn = draw.filter(&typing.text());
                    text(drawn.text().to_owned())
                        .spans(drawn.spans().to_vec())
                        .style(style);
                }
            })
            .modifier(Modifier::new().weight(1.0).on_layout_size_changed(
                move |size: PxSize| {
                    width.set_if_changed(size.width.to_f32());
                },
            ));
        })
        .modifier(Modifier::new().fill_max_width())
        .enabled(enabled)
        .lead(move || {
            if let Some(symbol) = icon {
                crate::icon(symbol)
                    .size(Ditto::control_icon())
                    .tint(Ditto::colors().on_surface_variant);
            }
            if let Some(lead) = lead {
                lead.render();
            }
        })
        .trail(move || {
            if let Some(trail) = trail {
                trail.render();
            }
        });
        suggestion_popup(offered);
    })
    .reason_optional(reason)
    .room(room.unwrap_or(false))
    .modifier(modifier.unwrap_or_default());
}

/// # read_value
///
/// A value that is only read: text without a box.
///
/// ## Parameters
///
/// - `value` — the text.
/// - `modifier` — layout and drawing around it.
/// - `unit` — its unit, dimmed behind it.
#[compost]
pub fn read_value(
    #[prop(into)] value: String,
    modifier: Option<Modifier>,
    #[prop(into)] unit: Option<String>,
) {
    let unit = unit.unwrap_or_default();
    boxed()
        .modifier(modifier.unwrap_or_default().size_in(
            None,
            None,
            Some(Ditto::sizes().control),
            None,
        ))
        .alignment(Alignment::CenterStart)
        .children(move || {
            let drawn = UnitDrawn {
                suffix: unit.clone(),
                quiet: Ditto::colors().on_surface_variant,
                size: Ditto::field_text().font_size * 0.9,
                written: true,
            };
            let drawn = drawn.filter(&value);
            text(drawn.text().to_owned())
                .spans(drawn.spans().to_vec())
                .style(Ditto::field_text());
        });
}

/// `content`, a field, with `reason` under it while it is wrong: in a line of its own with `room`, else over what is
/// there.
#[compost]
pub(crate) fn with_reason(
    content: RenderSlot,
    reason: Option<String>,
    room: Option<bool>,
    modifier: Option<Modifier>,
) {
    let kept = room.unwrap_or(false);
    column()
        .modifier(modifier.unwrap_or_default())
        .children(move || {
            content.render();
            let reason = reason.clone();
            if kept {
                boxed()
                    .modifier(Modifier::new().height(Dp(18.0)).padding(Padding::new(
                        Dp::ZERO,
                        Dp(4.0),
                        Dp::ZERO,
                        Dp::ZERO,
                    )))
                    .children(move || {
                        if let Some(reason) = reason.clone() {
                            text(reason)
                                .style(Ditto::types().caption)
                                .color(Ditto::colors().error);
                        }
                    });
            } else if let Some(reason) = reason {
                boxed().children(move || reason_popup(reason.clone()));
            }
        });
}

#[compost]
fn reason_popup(reason: String) {
    layer(
        Beside::new(Side::Below, Along::Start, Dp(4.0).into()),
        move || {
            let reason = reason.clone();
            floating_content(move || {
                text(reason.clone())
                    .modifier(
                        Modifier::new()
                            .floating(Floating::Tooltip)
                            .padding_symmetric(Dp(8.0), Dp(5.0)),
                    )
                    .style(Ditto::types().small)
                    .color(Ditto::colors().error)
                    .lines(3);
            });
        },
    );
}

/// What Enter does in a [`text_area`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum EnterIn {
    /// Enter makes a line, and Ctrl Enter keeps the text.
    #[default]
    Text,
    /// Enter sends, and Shift Enter makes a line.
    Message,
}

/// # text_area
///
/// Several lines of text: three to start with, growing and then scrolling under a fade. Leaving keeps the text, but for
/// a message, which stays a draft until it is sent.
///
/// ## Parameters
///
/// - `value` — the text. [`Shared::Mixed`] reads Mixed, and what is typed then goes to all of what is chosen.
/// - `on_set` — takes the text once it is kept: one undo step.
/// - `name` — what it is called, for who cannot see its label.
/// - `modifier` — layout and drawing around it.
/// - `placeholder` — what stands in it while it is empty.
/// - `enter` — what Enter does.
/// - `least` — how many lines it has room for at least, 3 unless said otherwise.
/// - `most` — how many show before it scrolls, 8 unless said otherwise.
/// - `error` — what is wrong with the text that stands.
/// - `enabled` — whether it can be typed in.
/// - `code` — sets it in the face of code.
/// - `on_draft` — hears each letter before it is kept, and none where the old text comes back.
#[compost]
pub fn text_area(
    #[prop(into)] value: Shared<String>,
    on_set: CallbackWith<String>,
    #[prop(into)] name: String,
    modifier: Option<Modifier>,
    #[prop(into)] placeholder: Option<String>,
    enter: Option<EnterIn>,
    least: Option<usize>,
    most: Option<usize>,
    #[prop(into)] error: Option<String>,
    enabled: Option<bool>,
    code: Option<bool>,
    on_draft: Option<CallbackWith<Option<String>>>,
) {
    let typing = Typing::remember();
    let source = remember(InteractionState::new);
    let scroll = remember_scroll_state();
    let mixed = value.is_mixed();
    let value = value.same().unwrap_or_default();
    let placeholder = if mixed {
        Ditto::words().mixed()
    } else {
        placeholder.unwrap_or_default()
    };
    let enabled = enabled.unwrap_or(true);
    let style = if code.unwrap_or(false) {
        Ditto::types().code
    } else {
        Ditto::field_text()
    };
    let line = style.line_height.map_or(style.font_size.0, |line| line.0);
    let tall = |lines: usize| Dp(line * lines as f64 + 12.0);
    let least = tall(least.unwrap_or(3));
    let most = tall(most.unwrap_or(8));
    let sends = enter == Some(EnterIn::Message);
    let wrong = error.is_some();
    with_reason(move || {
        let (value, name, placeholder) = (value.clone(), name.clone(), placeholder.clone());
        let ring = Ring::of(
            wrong,
            typing.focused(),
            source.with(InteractionState::is_hovered),
        );
        field_frame(ring, move || {
            let (value, name, placeholder) = (value.clone(), name.clone(), placeholder.clone());
            scroll_hints(scroll, move || {
                typed_text(typing, value.clone(), name.clone(), on_set)
                    .modifier(
                        middle_scroll(
                            Modifier::new().fill_max_width().size_in(
                                None,
                                None,
                                Some(least),
                                Some(most),
                            ),
                            scroll,
                        )
                        .vertical_scroll(scroll.controller())
                        .padding_symmetric(Dp::ZERO, Dp(6.0)),
                    )
                    .on_draft_optional(on_draft)
                    .placeholder(placeholder.clone())
                    .enabled(enabled)
                    .style(style)
                    .chosen(Chosen::None)
                    .single_line(false)
                    .source(source)
                    .on_key(move |event: KeyEvent| {
                        let plain = !event.is_shift_pressed()
                            && !(event.is_ctrl_pressed() || event.is_meta_pressed());
                        if sends && plain && event.is(NamedKey::Enter) {
                            typing.commit();
                            true
                        } else {
                            false
                        }
                    });
            })
            .modifier(Modifier::new().weight(1.0));
        })
        .modifier(Modifier::new().fill_max_width())
        .enabled(enabled)
        .height(least)
        .lines(true);
    })
    .reason_optional(error)
    .modifier(modifier.unwrap_or_default());
}

/// # area_frame
///
/// The ground and ring of a [`text_area`], round text a program edits in its own way, as one that checks spelling.
///
/// ## Parameters
///
/// - `focused` — whether what is in it has the keyboard.
/// - `content` — the text.
/// - `modifier` — layout and drawing around it.
/// - `least` — how many lines it has room for at least, 3 unless said otherwise.
#[compost]
pub fn area_frame(
    focused: bool,
    content: RenderSlot,
    modifier: Option<Modifier>,
    least: Option<usize>,
) {
    let line = Ditto::field_text().line_height.unwrap_or(Dp::ZERO).0;
    field_frame(Ring::of(false, focused, false), move || {
        boxed()
            .modifier(
                Modifier::new()
                    .weight(1.0)
                    .padding_symmetric(Dp::ZERO, Dp(6.0)),
            )
            .children_shared(content);
    })
    .modifier(modifier.unwrap_or_default())
    .height(Dp(line * least.unwrap_or(3) as f64 + 12.0))
    .lines(true);
}

/// # search_field
///
/// Narrows what is under it, on every letter. Escape clears it and then leaves.
///
/// ## Parameters
///
/// - `text` — what is searched for.
/// - `on_text` — takes it as it is typed.
/// - `placeholder` — says what it searches: “Find an element”.
/// - `modifier` — layout and drawing around it.
/// - `on_down` — goes into the results.
/// - `on_enter` — picks the first.
/// - `on_key` — hears each key first, as the list it stands over takes the arrows.
/// - `focused` — takes the keyboard as it appears.
/// - `working` — whether it is still looking.
/// - `on_escape` — Escape with nothing in it, in place of leaving: false where it is still to be heard outside, as by a
///   dialog.
/// - `trail` — what stands at its end.
#[compost]
pub fn search_field(
    #[prop(into)] text: String,
    on_text: CallbackWith<String>,
    #[prop(into)] placeholder: String,
    modifier: Option<Modifier>,
    on_down: Option<Callback>,
    on_enter: Option<Callback>,
    on_key: Option<CallbackWith<KeyEvent, bool>>,
    focused: Option<bool>,
    working: Option<bool>,
    on_escape: Option<CallbackWith<(), bool>>,
    trail: Option<RenderSlot>,
) {
    typed_search(Typing::remember(), text, on_text, placeholder)
        .modifier_optional(modifier)
        .on_down_optional(on_down)
        .on_enter_optional(on_enter)
        .on_key_optional(on_key)
        .focused_optional(focused)
        .working_optional(working)
        .on_escape_optional(on_escape)
        .trail_optional(trail);
}

/// [`search_field`] whose `typing` is held by what it is in, which may empty it too.
#[compost]
pub(crate) fn typed_search(
    typing: Typing,
    text: String,
    on_text: CallbackWith<String>,
    placeholder: String,
    modifier: Option<Modifier>,
    on_down: Option<Callback>,
    on_enter: Option<Callback>,
    on_key: Option<CallbackWith<KeyEvent, bool>>,
    focused: Option<bool>,
    working: Option<bool>,
    on_escape: Option<CallbackWith<(), bool>>,
    trail: Option<RenderSlot>,
) {
    let focused = focused.unwrap_or(false);
    launch((), async move {
        if focused {
            typing.requester.request_focus();
        }
    });
    let source = remember(InteractionState::new);
    let ring = Ring::of(
        false,
        typing.focused(),
        source.with(InteractionState::is_hovered),
    );
    let empty = text.is_empty();
    let working = working.unwrap_or(false);
    field_frame(ring, move || {
        let on_key = on_key;
        typed_text(typing, text.clone(), placeholder.clone(), |_| {})
            .modifier(Modifier::new().weight(1.0))
            .on_draft(move |draft: Option<String>| {
                if let Some(draft) = draft {
                    on_text.call(draft);
                }
            })
            .placeholder(placeholder.clone())
            .source(source)
            .on_escape_optional(on_escape)
            .on_key(move |event: KeyEvent| {
                if on_key
                    .as_ref()
                    .is_some_and(|on_key| on_key.call(event.clone()))
                {
                    return true;
                }
                match event.named() {
                    Some(NamedKey::ArrowDown) => {
                        if let Some(on_down) = on_down {
                            on_down.call();
                        }
                    }
                    Some(NamedKey::Enter) => {
                        if let Some(on_enter) = on_enter {
                            on_enter.call();
                        }
                    }
                    // Emptied, by Escape or by hand, there is nothing typed for Escape to put back: it leaves.
                    Some(NamedKey::Escape) if typing.text().is_empty() => {
                        typing.untyped();
                        return false;
                    }
                    Some(NamedKey::Escape) => typing.replace(""),
                    _ => return false,
                }
                true
            });
    })
    .modifier(modifier.unwrap_or_default())
    .side(Dp(Ditto::sizes().field_padding.0 + 2.0))
    .end(Dp(4.0))
    .lead(|| {
        icon(DittoIcons::SEARCH)
            .size(Ditto::field_icon())
            .tint(Ditto::colors().on_surface_variant);
    })
    .trail(move || {
        if let Some(trail) = trail {
            trail.render();
        }
        if working {
            loading_mark().size(Dp(14.0)).at_once(true);
        }
        if !empty {
            // The press took the keyboard to the cross, which goes with the text.
            field_button(DittoIcons::CLOSE, Ditto::words().clear(), move || {
                typing.requester.request_focus();
                typing.replace("");
            });
        }
    });
}

/// The letters of `query` found in `text`, bold and in `color`, the accent as a rule.
pub(crate) fn found(text: &str, query: &str, color: Color) -> Vec<TextSpan> {
    marked(matched(text, query).unwrap_or_default(), color)
}

/// The letters at `hits` bold and in `color`.
pub(crate) fn marked(hits: impl IntoIterator<Item = Range<usize>>, color: Color) -> Vec<TextSpan> {
    let style = TextSpanStyle {
        color: Some(color),
        font_weight: Some(BOLD),
        ..TextSpanStyle::default()
    };
    runs(hits)
        .into_iter()
        .map(|run| TextSpan::new(run, style))
        .collect()
}

/// Letters side by side as one: a style for each would have the text set in as many pieces.
pub(crate) fn runs(hits: impl IntoIterator<Item = Range<usize>>) -> Vec<Range<usize>> {
    let mut runs: Vec<Range<usize>> = Vec::new();
    for letter in hits {
        match runs.last_mut() {
            Some(last) if last.end == letter.start => last.end = letter.end,
            _ => runs.push(letter),
        }
    }
    runs
}

fn alike(one: char, other: char) -> bool {
    one == other || one.to_lowercase().eq(other.to_lowercase())
}

/// Whether a word starts at `at`.
fn starts(text: &[char], at: usize) -> bool {
    at == 0 || !text[at - 1].is_alphanumeric()
}

/// Whether a word begins at `at`, as a name written in one also has them: H and B of HealthBar.
fn begins_word(text: &[char], at: usize) -> bool {
    starts(text, at) || text[at].is_uppercase() && !text[at - 1].is_uppercase()
}

fn hits(text: &[char], query: &str) -> Option<Vec<usize>> {
    let asked: Vec<char> = query.trim().chars().collect();
    if asked.is_empty() {
        return Some(Vec::new());
    }
    let mut runs = text
        .windows(asked.len())
        .enumerate()
        .filter(|(_, run)| {
            run.iter()
                .zip(&asked)
                .all(|(&one, &other)| alike(one, other))
        })
        .map(|(at, _)| at);
    if let Some(first) = runs.next() {
        let run = if starts(text, first) {
            first
        } else {
            runs.find(|&run| starts(text, run)).unwrap_or(first)
        };
        return Some((run..run + asked.len()).collect());
    }
    let letters: Vec<char> = (asked.into_iter())
        .filter(|letter| !letter.is_whitespace())
        .collect();
    let apart = |counts: &dyn Fn(usize) -> bool| -> Option<Vec<usize>> {
        let mut from = 0;
        (letters.iter())
            .map(|&letter| {
                let next = (from..text.len()).find(|&at| alike(text[at], letter) && counts(at))?;
                from = next + 1;
                Some(next)
            })
            .collect()
    };
    let any = apart(&|_| true)?;
    Some(apart(&|at| begins_word(text, at)).unwrap_or(any))
}

/// Where the letters of `query` stand in `text`, in their order, or none where they do not all stand there: the whole
/// run where there is one, first at the start of a word, else the letters that words begin with (“hb” in HealthBar), else
/// letter by letter. How every search here matches.
pub fn matched(text: &str, query: &str) -> Option<Vec<Range<usize>>> {
    let letters: Vec<char> = text.chars().collect();
    let places: Vec<Range<usize>> = text
        .char_indices()
        .map(|(at, letter)| at..at + letter.len_utf8())
        .collect();
    let hits = hits(&letters, query)?;
    Some(hits.into_iter().map(|hit| places[hit].clone()).collect())
}

/// How well `text` answers `query`: more is better, and none not at all. A whole run is worth 1000, 400 more at the
/// start and 200 more at a word; letters apart 8 each beside the one before, 6 at a word. Shorter texts come first.
pub fn match_score(text: &str, query: &str) -> Option<i32> {
    let letters: Vec<char> = text.chars().collect();
    let hits = hits(&letters, query)?;
    let (Some(&first), Some(&last)) = (hits.first(), hits.last()) else {
        return Some(0);
    };
    let length = letters.len() as i32;
    if last - first == hits.len() - 1 {
        let place = if first == 0 {
            400
        } else if starts(&letters, first) {
            200
        } else {
            0
        };
        return Some(1000 + place - first as i32 - length);
    }
    let worth: i32 = hits
        .iter()
        .enumerate()
        .map(|(at, &hit)| {
            if at > 0 && hits[at - 1] + 1 == hit {
                8
            } else if begins_word(&letters, hit) {
                6
            } else {
                1
            }
        })
        .sum();
    Some(worth - length)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_at_a_word_is_found_first() {
        assert_eq!(
            matched("Unbolt the bolt", "bolt"),
            Some(vec![11..12, 12..13, 13..14, 14..15])
        );
        assert_eq!(
            matched("Bearing block", "bbk"),
            Some(vec![0..1, 8..9, 12..13])
        );
        assert_eq!(matched("NoteBook", "nb"), Some(vec![0..1, 4..5]));
        assert_eq!(matched("Seat", "x"), None);
        assert!(match_score("Bolt", "bo") > match_score("Unbolt", "bo"));
        assert!(match_score("The bolt", "bo") > match_score("Unbolted", "bo"));
    }
}
