//! Tracks for what is felt rather than typed.

use compost_components::{
    canvas::{CanvasPath, DrawScope, canvas},
    md3::text::TextAlign,
};
use compost_ui::{
    modifier::{CursorModifierExt as _, FocusModifierExt as _},
    winit::window::CursorIcon,
};

use crate::{
    Limits,
    drags::{Dragging, Step, on_drag},
    kit::*,
    press::{OFF, focus_ring},
    written_number,
};

const HANDLE: f64 = 4.0;
const SMALL_HANDLE: f64 = 16.0;

/// `value` without the last digits a sum of steps leaves.
fn plain(value: f64) -> f64 {
    written_number(value, 9).parse().unwrap_or(value)
}

/// # slider
///
/// A wide track for a setting felt rather than typed, on pages and phones; a panel has a
/// [`number_field`](crate::number_field()) with limits instead.
///
/// ## Parameters
///
/// - `value` — where it stands.
/// - `on_set` — takes it once it is let go.
/// - `limits` — where it goes from and to.
/// - `name` — what it is called, for who cannot see its label.
/// - `reading` — the value as it shows beside the track, always.
/// - `modifier` — layout around it.
/// - `on_live` — hears it while it moves.
/// - `step` — what the arrows change it by and where a drag stops, a hundredth of the way unless said otherwise.
/// - `stops` — pull it in from near by.
/// - `from` — where the fill starts, for a setting with a middle.
/// - `enabled` — whether it can be moved.
/// - `small` — its size in a popover.
#[compost]
pub fn slider(
    value: f64,
    on_set: CallbackWith<f64>,
    limits: Limits,
    #[prop(into)] name: String,
    #[prop(into)] reading: String,
    modifier: Option<Modifier>,
    on_live: Option<CallbackWith<f64>>,
    step: Option<f64>,
    stops: Option<Vec<f64>>,
    from: Option<f64>,
    enabled: Option<bool>,
    small: Option<bool>,
) {
    let Limits { min, max, .. } = limits;
    let step = step.unwrap_or((max - min) / 100.0);
    let stops = stops.unwrap_or_default();
    let from = from.unwrap_or(min);
    let enabled = enabled.unwrap_or(true);
    let small = small.unwrap_or(false);
    let held = remember(|| None::<f64>);
    let shown = held.get().unwrap_or(value).clamp(min, max);
    let handle = if small { SMALL_HANDLE } else { HANDLE };
    let focus = remember(FocusRequester::new).get();
    let hears = CallbackWith::new(move |now: Dragging| {
        if matches!(now.step, Step::Up | Step::Lost) {
            if let Some(at) = held.get() {
                held.set(None);
                on_set.call(at);
            }
            return true;
        }
        let across = now.size.width.to_f32() - px(handle);
        let share = ((now.at.x - px(handle) / 2.0) / across).clamp(0.0, 1.0);
        let raw = min + (max - min) * f64::from(share);
        let away = |stop: f64| (stop - raw).abs();
        let stop = stops
            .iter()
            .copied()
            .min_by(|&a, &b| away(a).total_cmp(&away(b)))
            .filter(|&stop| (away(stop) / (max - min)) as f32 * across < px(10.0));
        let next =
            stop.unwrap_or_else(|| plain((raw / step).round_ties_even() * step).clamp(min, max));
        if Some(next) != held.get() {
            held.set(Some(next));
            if let Some(on_live) = on_live {
                on_live.call(next);
            }
        }
        true
    });
    let mut track = focus_ring(
        Modifier::new()
            .weight(1.0)
            .height(Dp(if small { 20.0 } else { 44.0 })),
        rounded(Dp(8.0)),
        focus,
    )
    .semantics(SemanticsArgs {
        role: Some(Role::Slider),
        label: Some(name),
        numeric_value: Some(shown),
        numeric_range: Some((min, max)),
        ..SemanticsArgs::default()
    });
    if enabled {
        let stepped = move |by: f64| on_set.call(plain((value + by * step).clamp(min, max)));
        track = on_drag(
            on_keys(track.focus_requester(focus), move |stroke| {
                let does: &dyn Fn() = match stroke.named() {
                    Some(NamedKey::ArrowRight | NamedKey::ArrowUp) => &|| stepped(1.0),
                    Some(NamedKey::ArrowLeft | NamedKey::ArrowDown) => &|| stepped(-1.0),
                    Some(NamedKey::PageUp) => &|| stepped(10.0),
                    Some(NamedKey::PageDown) => &|| stepped(-10.0),
                    Some(NamedKey::Home) => &|| on_set.call(min),
                    Some(NamedKey::End) => &|| on_set.call(max),
                    _ => return false,
                };
                if stroke.down() {
                    does();
                }
                true
            })
            .focusable()
            .hover_cursor_icon(CursorIcon::Pointer),
            hears,
            None,
        );
    }
    let dimmed = modifier
        .unwrap_or_default()
        .alpha(if enabled { 1.0 } else { OFF });
    row()
        .modifier(dimmed)
        .item_spacing(Dp(24.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            let share = |of: f64| ((of - min) / (max - min)).clamp(0.0, 1.0) as f32;
            let (at, start) = (share(shown), share(from));
            let colors = Ditto::colors();
            canvas(move |scope: DrawScope| {
                let on = colors.primary;
                draw_track(&scope, [at, start], small, on, colors.primary_container);
            })
            .modifier(track.clone());
            text(reading.clone())
                .modifier(Modifier::new().width(Dp(if small { 44.0 } else { 56.0 })))
                .style(Ditto::types().page)
                .align(TextAlign::Start);
        });
}

fn draw_track(scope: &DrawScope, [at, from]: [f32; 2], small: bool, on: Color, off: Color) {
    let handle = px(if small { SMALL_HANDLE } else { HANDLE });
    let middle = scope.height / 2.0;
    let place = |share: f32| handle / 2.0 + (scope.width - handle) * share;
    let x = place(at);
    let start = if from <= 0.0 { 0.0 } else { place(from) };
    if small {
        let height = px(6.0);
        let top = middle - height / 2.0;
        scope.draw_round_rect([0.0, top], [scope.width, height], height / 2.0, off);
        scope.draw_round_rect(
            [start.min(x), top],
            [(x - start).abs(), height],
            height / 2.0,
            on,
        );
        scope.draw_circle([x, middle], handle / 2.0, on);
        return;
    }
    let height = px(16.0);
    let clear = px(5.0) + handle / 2.0;
    let piece = |left: f32, right: f32, color: Color| {
        if right - left < 1.0 {
            return;
        }
        let end = |outer: bool| if outer { height / 2.0 } else { px(4.0) };
        let (l, r) = (end(left <= 0.0), end(right >= scope.width));
        let mut path = CanvasPath::new();
        path.add_round_rect(
            [left, middle - height / 2.0],
            [right - left, height],
            [l, r, r, l],
        );
        scope.draw_path(&path, color);
    };
    if start > 0.0 {
        piece(0.0, (x - clear).min(start), off);
        if x > start {
            piece(start, x - clear, on);
        }
    } else {
        piece(0.0, x - clear, on);
    }
    if start > x {
        piece(x + clear, start, on);
    }
    piece((x + clear).max(start), scope.width, off);
    scope.draw_round_rect(
        [x - handle / 2.0, middle - px(18.0)],
        [handle, px(36.0)],
        px(2.0),
        on,
    );
}
