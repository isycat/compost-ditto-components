//! Renaming something where it stands.

use compost_ui::{
    AxisConstraint, ComputedData, Constraint, LayoutPolicy, LayoutResult, MeasurementError, Px,
    PxPosition,
    layout::{MeasureScope, layout},
};

use crate::{
    field::with_reason,
    kit::*,
    sums::Refusal,
    typed::{Chosen, OnKey, Typing, typed_text},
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
) {
    let typing = Typing::remember();
    let height = height.unwrap_or_else(|| Dp(Ditto::sizes().row.0 - 4.0));
    let style = style.unwrap_or_else(|| Ditto::types().body);
    let had = remember(|| false);
    let next = remember(|| false);
    launch((), async move {
        typing.focus().request_focus();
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
    layout(ReachingLeft(Dp(8.0)))
        .modifier(modifier.unwrap_or_default())
        .child(move || {
            let line = if wrong.is_some() {
                Ditto::colors().error
            } else {
                Ditto::colors().primary
            };
            let name = name.clone();
            with_reason(move || {
                let name = name.clone();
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
                        typed_text(typing, name.clone(), name.clone(), move |typed: String| {
                            if !typed.trim().is_empty() {
                                on_name.call(typed.trim().to_owned());
                            }
                        })
                        .check(move |typed: String| -> Option<Refusal> {
                            let typed = typed.trim();
                            check
                                .filter(|_| !typed.is_empty())
                                .and_then(|check| check.call(typed.to_owned()))
                        })
                        .style(style)
                        // What is chosen as it appears is settled above.
                        .chosen(Chosen::None)
                        .on_enter(move || {
                            typing.leave();
                            true
                        })
                        .on_key(OnKey::new(move |stroke| {
                            if stroke.is(NamedKey::Tab) && !stroke.shift() {
                                next.set(true);
                                if typing.commit() {
                                    typing.leave();
                                }
                            } else if stroke.is(NamedKey::Escape) {
                                typing.revert();
                                typing.leave();
                            } else {
                                return false;
                            }
                            true
                        }));
                    });
            })
            .reason_optional(wrong.clone());
        });
}

/// Laid out in its own room, but wider to the left of it, so that what is padded by as much stands where the room
/// starts.
#[derive(Clone, Copy, PartialEq)]
struct ReachingLeft(Dp);

impl LayoutPolicy for ReachingLeft {
    fn measure(&self, scope: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
        let more = self.0.to_px();
        let given = *scope.parent_constraint().as_ref();
        let across = match given.width.max {
            Some(most) => AxisConstraint::new(
                if given.width.min == Px::ZERO {
                    Px::ZERO
                } else {
                    given.width.min + more
                },
                Some(most + more),
            ),
            None => given.width,
        };
        let children = scope.children();
        let Some(child) = children.first() else {
            return Ok(LayoutResult::new(ComputedData::ZERO));
        };
        let size = child
            .measure(scope, &Constraint::new(across, given.height))?
            .size();
        let mut result = LayoutResult::new(ComputedData {
            width: (size.width - more).max(Px::ZERO),
            height: size.height,
        });
        result.place_child(*child, PxPosition::new(Px(-more.0), Px::ZERO));
        Ok(result)
    }
}
