//! How long something lasted, on a ruler.

use std::collections::HashSet;

use compost_components::md3::text::TextAlign;
use compost_ui::{
    ComputedData, Constraint, LayoutPolicy, LayoutResult, MeasurementError, Px, PxPosition,
    layout::{MeasureScope, layout},
};

use crate::kit::*;

const CELLS: i64 = 32;

/// # time_ruler
///
/// The time from nought to `end` milliseconds in cells, those before `limit` darker and the limit named under where it
/// stands: how long a press may last and still be a tap.
///
/// ## Parameters
///
/// - `limit` — where the darker cells end, in milliseconds.
/// - `end` — where the ruler does.
/// - `name` — says what is timed, for who cannot see it.
/// - `modifier` — layout around it.
/// - `marks` — the moments something happened, each lighting its cell; one past the end lights the last.
#[compost]
pub fn time_ruler(
    limit: i32,
    end: i32,
    #[prop(into)] name: String,
    modifier: Option<Modifier>,
    marks: Option<Vec<i32>>,
) {
    let marks = marks.unwrap_or_default();
    let lit: HashSet<i32> = marks.iter().map(|&mark| cell_at(mark, end)).collect();
    let before = cells_before(limit, end);
    let says: Vec<String> = marks.iter().map(|mark| format!("{mark} ms")).collect();
    column()
        .modifier(
            modifier
                .unwrap_or_default()
                .fill_max_width()
                .semantics(SemanticsArgs {
                    label: Some(name),
                    state_description: Some(says.join(", ")),
                    ..SemanticsArgs::default()
                }),
        )
        .item_spacing(Dp(4.0))
        .children(move || {
            let lit = lit.clone();
            row()
                .modifier(Modifier::new().fill_max_width())
                .item_spacing(Dp(2.0))
                .children(move || {
                    let colors = Ditto::colors();
                    for cell in 0..CELLS as i32 {
                        let ground = if lit.contains(&cell) {
                            colors.tertiary
                        } else if cell < before {
                            colors.primary_container
                        } else {
                            Ditto::raised()
                        };
                        spacer().modifier(
                            Modifier::new()
                                .weight(1.0)
                                .height(Dp(16.0))
                                .background_with_shape(ground, rounded(Dp(3.0))),
                        );
                    }
                });
            layout(Named { limit, end })
                .modifier(Modifier::new().fill_max_width().height(Dp(18.0)))
                .child(move || {
                    let (types, colors) = (Ditto::types(), Ditto::colors());
                    text("0")
                        .style(types.caption)
                        .color(colors.on_surface_variant);
                    text(format!("{limit} ms"))
                        .style(types.heading)
                        .color(colors.primary);
                    text(seconds(end))
                        .style(types.caption)
                        .color(colors.on_surface_variant)
                        .align(TextAlign::Start);
                });
        });
}

/// Nought, the limit and the end under the cells.
#[derive(Clone, Copy, PartialEq)]
struct Named {
    limit: i32,
    end: i32,
}

impl LayoutPolicy for Named {
    fn measure(&self, scope: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
        let parent = scope.parent_constraint();
        let width = parent.width().max.unwrap_or(Px::ZERO);
        let height = parent.height().max.unwrap_or(Px::ZERO);
        let [nought, at, last] = scope.children()[..] else {
            return Ok(LayoutResult::new(ComputedData { width, height }));
        };
        let nought_wide = nought.measure(scope, &Constraint::NONE)?.size().width.0;
        let at_wide = at.measure(scope, &Constraint::NONE)?.size().width.0;
        let last_wide = last.measure(scope, &Constraint::NONE)?.size().width.0;
        let gap = Dp(4.0).to_px().0;
        let mut result = LayoutResult::new(ComputedData { width, height });
        result.place_child(nought, PxPosition::ZERO);
        result.place_child(last, PxPosition::new(Px(width.0 - last_wide), Px::ZERO));
        // Under its moment, but never over the two ends.
        let least = nought_wide + gap;
        let most = (width.0 - last_wide - gap - at_wide).max(least);
        let middle = width.0 as f32 * (self.limit as f32 / self.end as f32);
        let x = (middle - at_wide as f32 / 2.0 + 0.5).floor() as i32;
        result.place_child(
            at,
            PxPosition::new(Px(x.clamp(least, most)), Dp(1.0).to_px()),
        );
        Ok(result)
    }
}

/// The cell `time` falls in.
pub(crate) fn cell_at(time: i32, end: i32) -> i32 {
    (i64::from(time.clamp(0, end - 1)) * CELLS / i64::from(end)) as i32
}

/// How many cells lie wholly before `limit`.
pub(crate) fn cells_before(limit: i32, end: i32) -> i32 {
    (i64::from(limit.clamp(0, end)) * CELLS / i64::from(end)) as i32
}

/// `time`, in milliseconds, in seconds to the hundredth: “1.20 s”.
fn seconds(time: i32) -> String {
    format!("{}.{:02} s", time / 1000, time % 1000 / 10)
}
