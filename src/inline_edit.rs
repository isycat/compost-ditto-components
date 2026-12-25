//! Renaming something where it stands.

use compost_ui::{
    AxisConstraint, ComputedData, Constraint, LayoutModifier, LayoutModifierChild,
    LayoutModifierInput, LayoutResult, MeasurementError, Px, PxPosition,
    modifier::ModifierCapabilityExt as _,
};

use crate::{
    field::with_reason,
    kit::*,
    sums::Refusal,
    typed::{Chosen, Typing, typed_text},
};

/// # inline_edit
///
/// Renames something where it stands: takes the place of its name with the same text in the same spot, in a box that
/// reaches 8 out to the left of it.
///
/// Everything is chosen, or for a file all before its ending. Enter, Tab and leaving keep it, Escape does not, and an
/// empty name keeps the old one.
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
) {
    let typing = Typing::remember();
    let height = height.unwrap_or_else(|| Dp(Ditto::sizes().row.0 - 4.0));
    let style = style.unwrap_or_else(|| Ditto::types().body);
    // The name typed stays in sight until the edit ends, however late the program takes it.
    let shown = remember_with_key(name.clone(), || name.clone());
    let had = remember(|| false);
    let next = remember(|| false);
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
            on_end.call(next.get());
        }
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
        let (called, placeholder) = (called.clone(), placeholder.clone());
        boxed()
            .modifier(
                Modifier::new()
                    .fill_max_width()
                    .height(height)
                    .background_with_shape(Ditto::colors().surface_lowest, shape)
                    .inside_line(Dp(2.0), line, shape)
                    .padding_symmetric(Dp(8.0), Dp::ZERO),
            )
            .alignment(Alignment::CenterStart)
            .children(move || {
                typed_text(typing, shown.get(), called.clone(), move |typed: String| {
                    if !typed.trim().is_empty() {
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
                    typing.leave();
                    true
                })
                .on_key(move |event: KeyEvent| {
                    if event.is(NamedKey::Tab) && !event.is_shift_pressed() {
                        next.set(true);
                        if typing.commit() {
                            typing.leave();
                        }
                    } else if event.is(NamedKey::Escape) {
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
