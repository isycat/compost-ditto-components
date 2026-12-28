//! What a tool's panel does at once.

use compost_ui::{
    AxisConstraint, ComputedData, Constraint, LayoutModifier, LayoutModifierChild,
    LayoutModifierInput, LayoutResult, MeasurementError, Px, PxPosition,
    modifier::ModifierCapabilityExt as _,
};

use crate::{Axis, kit::*, theme::SEMI_BOLD, tooltip};

/// # action_item
///
/// Something a tool's panel does at once, one of several that would be too many as buttons: its icon and words in a row as
/// a menu's, as wide as the panel.
///
/// ## Parameters
///
/// - `words` — what it does.
/// - `symbol` — its picture.
/// - `on_click` — does it.
/// - `modifier` — layout around it.
/// - `enabled` — whether it can be done now.
/// - `tip` — says why, where it cannot.
/// - `end` — what it takes, at its right.
#[compost]
pub fn action_item(
    #[prop(into)] words: String,
    symbol: Symbol,
    on_click: Callback,
    modifier: Option<Modifier>,
    enabled: Option<bool>,
    #[prop(into)] tip: Option<String>,
    end: Option<RenderSlot>,
) {
    let look = Pressable::new(rounded(Dp(12.0))).enabled(enabled.unwrap_or(true));
    tooltip(tip.unwrap_or_default(), move || {
        let words = words.clone();
        let stands = Modifier::new()
            .push_layout(Reaching)
            .fill_max_width()
            .height(Ditto::sizes().menu_row);
        row()
            .modifier(
                pressable(stands, look.clone(), on_click).padding_symmetric(Dp(12.0), Dp::ZERO),
            )
            .item_spacing(Dp(8.0))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .children(move || {
                icon(symbol)
                    .size(Ditto::sizes().small_icon)
                    .tint(Ditto::colors().on_surface_variant);
                text(words.clone()).modifier(Modifier::new().weight(1.0));
                if let Some(end) = end {
                    end.render();
                }
            });
    })
    .modifier(modifier.unwrap_or_default().fill_max_width());
}

/// # axis_actions
///
/// Something done at once along one axis, or about it: its icon and words, and a button for each axis, which does it.
///
/// ## Parameters
///
/// - `words` — what it does.
/// - `symbol` — its picture.
/// - `on_pick` — does it along the axis pressed.
/// - `modifier` — layout around it.
/// - `enabled` — whether it can be done now.
/// - `says` — a button's name in full: "Flip along X".
#[compost]
pub fn axis_actions(
    #[prop(into)] words: String,
    symbol: Symbol,
    on_pick: CallbackWith<Axis>,
    modifier: Option<Modifier>,
    enabled: Option<bool>,
    says: Option<CallbackWith<Axis, String>>,
) {
    let look = Pressable::new(rounded(Ditto::sizes().field_radius))
        .enabled(enabled.unwrap_or(true))
        .ground(Ditto::colors().well);
    row()
        .modifier(
            modifier
                .unwrap_or_default()
                .fill_max_width()
                .height(Ditto::sizes().control)
                .padding(Padding::new(Dp(4.0), Dp::ZERO, Dp::ZERO, Dp::ZERO)),
        )
        .item_spacing(Dp(8.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            icon(symbol)
                .size(Ditto::sizes().small_icon)
                .tint(Ditto::colors().on_surface_variant);
            text(words.clone()).modifier(Modifier::new().weight(1.0));
            for axis in Axis::ALL {
                let said = match says {
                    Some(says) => says.call(axis),
                    None => format!("{words} {}", axis.letter()),
                };
                let look = look.clone();
                key(axis, || {
                    tooltip(said.clone(), move || {
                        let side = Ditto::sizes().control;
                        let pressed =
                            pressable(Modifier::new().size(side, side), look.clone(), move || {
                                on_pick.call(axis)
                            });
                        boxed()
                            .modifier(pressed.semantics(SemanticsArgs::labelled(said.clone())))
                            .alignment(Alignment::Center)
                            .children(move || {
                                text(axis.letter())
                                    .style(TextStyle {
                                        font_weight: SEMI_BOLD,
                                        ..Ditto::types().small
                                    })
                                    .color(axis.color());
                            });
                    });
                });
            }
        });
}

/// 4 further out at each side than its place, so that its light goes round what lines up with the rows above.
#[derive(Clone, Copy, PartialEq)]
struct Reaching;

impl LayoutModifier for Reaching {
    fn measure(
        &self,
        input: &LayoutModifierInput<'_>,
        child: &mut dyn LayoutModifierChild,
    ) -> Result<LayoutResult, MeasurementError> {
        let given = input.layout_input.parent_constraint();
        let (width, height) = (given.width(), given.height());
        let out = match width.max {
            Some(_) => Dp(4.0).to_px(),
            None => Px::ZERO,
        };
        let both = out + out;
        let across = match width.max {
            Some(most) => AxisConstraint::new(width.min + both, Some(most + both)),
            None => width,
        };
        let placed = child.measure(&Constraint::new(across, height))?;
        child.place(PxPosition::new(Px(-out.0), Px::ZERO));
        Ok(LayoutResult::new(ComputedData {
            width: (placed.width - both).max(Px::ZERO),
            height: placed.height,
        }))
    }
}
