//! Something is on its way.

use std::{f64::consts::PI, time::Duration};

use compost_components::{
    alignment::CrossAxisAlignment,
    animation::{AnimationSpec, Easing, remember_infinite_transition},
    boxed::boxed,
    canvas::{CanvasPath, DrawScope, canvas},
    modifier::ModifierExt as _,
    row::row,
    shape_def::Shape,
};
use compost_foundation::modifier::{ModifierExt as _, SemanticsArgs};
use compost_ui::{Color, Dp, Modifier, compost, launch, launch_once, remember, time::delay};

use crate::{Ditto, text};

/// # loading_mark
///
/// The ditto blob, changing shape while something is on its way.
///
/// ## Usage
///
/// 32 on a page, 48 on a splash, 16 within a button. Whoever shows it keeps it with [`remember_loading`] so that it
/// never flashes.
///
/// ## Parameters
///
/// - `modifier` — layout around it.
/// - `size` — how far across it is, 32 dp unless said otherwise.
/// - `color` — the accent unless said otherwise.
/// - `at_once` — shows it at once, not only after 300 ms.
///
/// ## Examples
///
/// ```
/// use compost_ditto_components::{ditto_theme, loading_mark};
/// use compost_ui::compost;
///
/// #[compost]
/// fn waiting() {
///     ditto_theme(|| {
///         loading_mark();
///     });
/// }
/// ```
#[compost]
pub fn loading_mark(
    modifier: Option<Modifier>,
    size: Option<Dp>,
    color: Option<Color>,
    at_once: Option<bool>,
) {
    let size = size.unwrap_or(Dp(32.0));
    let color = color.unwrap_or(Ditto::colors().primary);
    let shown = remember(|| at_once.unwrap_or(false));
    launch_once(async move {
        delay(WAIT).await;
        shown.set_if_changed(true);
    });
    let name = Ditto::words().loading();
    let named = modifier
        .unwrap_or_default()
        .semantics(SemanticsArgs::labelled(name.clone()))
        .alpha(if shown.get() { 1.0 } else { 0.0 });
    if Ditto::motion().reduced {
        row()
            .modifier(named)
            .item_spacing(Dp(8.0))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .children(move || {
                boxed().modifier(
                    Modifier::new()
                        .size(size, size)
                        .background_with_shape(color, Shape::CAPSULE),
                );
                if size.0 >= 32.0 {
                    text(name.clone()).color(Ditto::quiet_ink());
                }
            });
        return;
    }
    let round = AnimationSpec::tween(TURN).easing(Easing::Linear);
    let turn = remember_infinite_transition().animate_float(0.0, 1.0, round);
    canvas(move |scope: DrawScope| {
        scope.draw_path(
            &blob(f64::from(turn.get()), scope.width.min(scope.height)),
            color,
        );
    })
    .modifier(named.size(size, size));
}

/// Whether to show a [`loading_mark`] for work that is `running`: after 300 ms of it, and then for at least 400 ms.
pub fn remember_loading(running: bool) -> bool {
    let shown = remember(|| false);
    launch(running, async move {
        delay(if running {
            WAIT
        } else if shown.get() {
            LEAST
        } else {
            Duration::ZERO
        })
        .await;
        shown.set_if_changed(running);
    });
    shown.get()
}

const WAIT: Duration = Duration::from_millis(300);
const LEAST: Duration = Duration::from_millis(400);
const TURN: u64 = 2400;
const POINTS: usize = 96;

/// Its outline `turn` of the way round, `across` wide: from ball to blob to rounded square and back, turning once.
fn blob(turn: f64, across: f32) -> CanvasPath {
    let shapes: [fn(f64) -> f64; 3] = [
        |_| 1.0,
        |angle| 0.92 + 0.08 * (3.0 * angle).cos(),
        |angle| 0.86 / (angle.cos().abs().powi(4) + angle.sin().abs().powi(4)).powf(0.25),
    ];
    let at = turn * shapes.len() as f64;
    let from = shapes[at as usize % shapes.len()];
    let to = shapes[(at as usize + 1) % shapes.len()];
    let part = at.fract();
    let part = part * part * (3.0 - 2.0 * part);
    let half = f64::from(across) / 2.0;
    let mut path = CanvasPath::new();
    for step in 0..POINTS {
        let angle = 2.0 * PI * step as f64 / POINTS as f64;
        let radius = half * (from(angle) * (1.0 - part) + to(angle) * part);
        let (sin, cos) = (angle + turn * 2.0 * PI).sin_cos();
        let point = [(half + radius * cos) as f32, (half + radius * sin) as f32];
        if step == 0 {
            path.move_to(point);
        } else {
            path.line_to(point);
        }
    }
    path.close();
    path
}
