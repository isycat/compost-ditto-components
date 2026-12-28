//! Renaming something where it stands.

use std::{cell::Cell, rc::Rc};

use compost_ui::{
    AxisConstraint, ComputedData, Constraint, LayoutCoordinates, LayoutModifier,
    LayoutModifierChild, LayoutModifierInput, LayoutResult, MeasurementError, Px, PxPosition,
    modifier::{FocusModifierExt as _, ModifierCapabilityExt as _},
};

use crate::{
    field::with_reason,
    kit::*,
    looking::Presses,
    sums::Refusal,
    typed::{Chosen, Typing, typed_text},
};

/// # inline_edit
///
/// Renames something where it stands: takes the place of its name with the same text in the same spot, in a box that
/// reaches 8 out to the left of it.
///
/// Everything is chosen, or for a file all before its ending. Enter, Tab and leaving, as by a press anywhere else, keep
/// it, Escape does not, and an empty name keeps the old one.
///
/// ## Parameters
///
/// - `name` — the name that stands.
/// - `on_name` — takes the new one.
/// - `on_end` — always follows, with whether Tab asks for the next one's name.
/// - `modifier` — layout around it.
/// - `file` — whether it is a file's name.
/// - `style` — how the name is written, the theme's body text unless said otherwise.
/// - `height` — how high the box is, a row's height less 4 unless said otherwise.
/// - `check` — refuses what cannot be kept.
/// - `begun` — what was typed to begin it, in place of the old text, as a table's cell takes it.
/// - `placeholder` — what is asked for, where there is no name yet: seen until something is typed.
/// - `takes_empty` — an empty name is one too, as for a thing that is then called by its kind again: `on_name` hears it.
#[compost]
pub fn inline_edit(
    #[prop(into)] name: String,
    on_name: CallbackWith<String>,
    on_end: CallbackWith<bool>,
    modifier: Option<Modifier>,
    file: Option<bool>,
    style: Option<TextStyle>,
    height: Option<Dp>,
    check: Option<CallbackWith<String, Option<Refusal>>>,
    #[prop(into)] begun: Option<String>,
    #[prop(into)] placeholder: Option<String>,
    takes_empty: Option<bool>,
) {
    inline_editor(name, on_name, move |end: NameEnd| {
        on_end.call(end == NameEnd::Next);
    })
    .modifier_optional(modifier)
    .file_optional(file)
    .style_optional(style)
    .height_optional(height)
    .check_optional(check)
    .begun_optional(begun)
    .placeholder_optional(placeholder)
    .takes_empty_optional(takes_empty);
}

/// What ended the typing of a name.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum NameEnd {
    /// Tab, which asks for the next one's name.
    Next,
    /// Enter or Escape: the keyboard goes back to where the name stands.
    Key,
    /// A press elsewhere, or whatever took the keyboard: it stays with that.
    Away,
}

/// [`inline_edit`], told besides what ended it, for what then takes the keyboard back.
#[compost]
pub(crate) fn inline_editor(
    name: String,
    on_name: CallbackWith<String>,
    on_end: CallbackWith<NameEnd>,
    modifier: Option<Modifier>,
    file: Option<bool>,
    style: Option<TextStyle>,
    height: Option<Dp>,
    check: Option<CallbackWith<String, Option<Refusal>>>,
    begun: Option<String>,
    placeholder: Option<String>,
    takes_empty: Option<bool>,
) {
    let takes_empty = takes_empty.unwrap_or(false);
    let typing = Typing::remember();
    let height = height.unwrap_or_else(|| Dp(Ditto::sizes().row.0 - 4.0));
    let style = style.unwrap_or_else(|| Ditto::types().body);
    // The name typed stays in sight until the edit ends, however late the program takes it.
    let shown = remember_with_key(name.clone(), || name.clone());
    let had = remember(|| false);
    let end = remember(|| NameEnd::Away);
    launch((), async move {
        typing.requester.request_focus();
        typing.select(if file.unwrap_or(false) {
            Chosen::NameWithoutEnding
        } else {
            Chosen::All
        });
        if let Some(begun) = begun {
            typing.put(&begun);
        }
    });
    let focused = typing.focused();
    launch(focused, async move {
        if focused {
            had.set(true);
        } else if had.get() {
            on_end.call(end.get());
        }
    });
    let place = remember(|| Rc::new(Cell::new(None::<LayoutCoordinates>))).get();
    let presses = Presses::around();
    let stands = place.clone();
    remember(|| {
        presses.map(|presses| {
            Rc::new(presses.hear(move |at| {
                let outside = stands
                    .get()
                    .is_some_and(|here| !here.bounds_in_window().contains(at));
                if outside && typing.focused() {
                    typing.leave();
                }
            }))
        })
    });
    let shape = rounded(Dp(6.0));
    let wrong = typing.wrong();
    let line = if wrong.is_some() {
        Ditto::colors().error
    } else {
        Ditto::colors().primary
    };
    let placeholder = placeholder.unwrap_or_default();
    let called = if name.is_empty() {
        placeholder.clone()
    } else {
        name.clone()
    };
    with_reason(move || {
        let place = place.clone();
        let (called, placeholder) = (called.clone(), placeholder.clone());
        boxed()
            .modifier(
                Modifier::new()
                    .fill_max_width()
                    .height(height)
                    .on_layout_coordinates(move |here: LayoutCoordinates| place.set(Some(here)))
                    .background_with_shape(Ditto::colors().surface_lowest, shape)
                    .inside_line(Dp(2.0), line, shape)
                    .padding_symmetric(Dp(8.0), Dp::ZERO),
            )
            .alignment(Alignment::CenterStart)
            .children(move || {
                typed_text(typing, shown.get(), called.clone(), move |typed: String| {
                    if takes_empty || !typed.trim().is_empty() {
                        shown.set(typed.clone());
                        on_name.call(typed.trim().to_owned());
                    }
                })
                .check(move |typed: String| -> Option<Refusal> {
                    let typed = typed.trim();
                    check
                        .filter(|_| !typed.is_empty())
                        .and_then(|check| check.call(typed.to_owned()))
                })
                .placeholder(placeholder.clone())
                .style(style)
                .on_enter(move || {
                    end.set(NameEnd::Key);
                    typing.leave();
                    true
                })
                .on_key(move |event: KeyEvent| {
                    if event.is(NamedKey::Tab) && !event.is_shift_pressed() {
                        if typing.commit() {
                            end.set(NameEnd::Next);
                            typing.leave();
                        }
                    } else if event.is(NamedKey::Escape) {
                        end.set(NameEnd::Key);
                        typing.revert();
                        typing.leave();
                    } else {
                        return false;
                    }
                    true
                });
            });
    })
    .reason_optional(wrong)
    .modifier(
        modifier
            .unwrap_or_default()
            .push_layout(ReachingLeft(Dp(8.0))),
    );
}

/// [`inline_editor`] in a list whose program says which thing is being named: `on_name` hears once how it ended, with none
/// where the name stays as it was, and after a key ended it `on_back` takes the keyboard back.
#[compost]
pub(crate) fn name_typing(
    name: String,
    on_name: CallbackWith<Option<String>>,
    on_back: Callback,
    modifier: Option<Modifier>,
    style: Option<TextStyle>,
) {
    let typed = remember(|| None::<String>);
    let was = name.clone();
    inline_editor(
        name,
        move |name: String| typed.set((name != was).then_some(name)),
        move |end: NameEnd| {
            on_name.call(typed.get());
            if end != NameEnd::Away {
                on_back.call();
            }
        },
    )
    .modifier_optional(modifier)
    .style_optional(style);
}

/// Laid out in its own room, but wider to the left of it, so that what is padded by as much stands where the room starts.
#[derive(Clone, Copy, PartialEq)]
struct ReachingLeft(Dp);

impl LayoutModifier for ReachingLeft {
    fn measure(
        &self,
        input: &LayoutModifierInput<'_>,
        child: &mut dyn LayoutModifierChild,
    ) -> Result<LayoutResult, MeasurementError> {
        let more = self.0.to_px();
        let given = input.layout_input.parent_constraint();
        let (width, height) = (given.width(), given.height());
        let across = match width.max {
            Some(most) => AxisConstraint::new(
                if width.min == Px::ZERO {
                    Px::ZERO
                } else {
                    width.min + more
                },
                Some(most + more),
            ),
            None => width,
        };
        let placed = child.measure(&Constraint::new(across, height))?;
        child.place(PxPosition::new(Px(-more.0), Px::ZERO));
        Ok(LayoutResult::new(ComputedData {
            width: (placed.width - more).max(Px::ZERO),
            height: placed.height,
        }))
    }
}
