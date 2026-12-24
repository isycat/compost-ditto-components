//! Values that move to where they are set: Compose's `animate*AsState`.

use std::time::Duration;

use compost_ui::{Color, State, launch, remember, with_frame_time};

use crate::{Ditto, colors::lerp};

/// How a value moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Spec {
    /// At once.
    Snap,
    /// In this many milliseconds, along Material's standard curve.
    Tween(u64),
    /// On a spring, by its damping ratio and stiffness.
    Spring { damping: f64, stiffness: f64 },
}

/// The spring of what squares, slides or settles.
pub(crate) fn settle() -> Spec {
    if Ditto::motion().reduced {
        Spec::Snap
    } else {
        Spec::Spring {
            damping: 0.6,
            stiffness: 400.0,
        }
    }
}

pub(crate) fn tween(millis: u64) -> Spec {
    if millis == 0 {
        Spec::Snap
    } else {
        Spec::Tween(millis)
    }
}

/// A cubic from 0 to 1 with its two control points, as CSS and Compose write them.
pub(crate) fn cubic(controls: [f64; 4], at: f64) -> f64 {
    let along = |a: f64, b: f64, t: f64| {
        let rest = 1.0 - t;
        3.0 * rest * rest * t * a + 3.0 * rest * t * t * b + t * t * t
    };
    if at <= 0.0 || at >= 1.0 {
        return at.clamp(0.0, 1.0);
    }
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..32 {
        let middle = (low + high) / 2.0;
        if along(controls[0], controls[2], middle) < at {
            low = middle;
        } else {
            high = middle;
        }
    }
    along(controls[1], controls[3], (low + high) / 2.0)
}

/// Material's standard curve, Compose's `FastOutSlowInEasing`.
pub(crate) const STANDARD: [f64; 4] = [0.4, 0.0, 0.2, 1.0];

/// Where a spring of `stiffness` and `damping`, `off` from its rest and moving at `speed`, is after `time` seconds.
fn sprung(off: f64, speed: f64, damping: f64, stiffness: f64, time: f64) -> (f64, f64) {
    let natural = stiffness.sqrt();
    if damping < 1.0 {
        let fade = -damping * natural;
        let turn = natural * (1.0 - damping * damping).sqrt();
        let sine = (speed - fade * off) / turn;
        let (sin, cos) = (turn * time).sin_cos();
        let scale = (fade * time).exp();
        let at = scale * (off * cos + sine * sin);
        (at, fade * at + scale * turn * (sine * cos - off * sin))
    } else {
        let slope = speed + natural * off;
        let scale = (-natural * time).exp();
        let at = (off + slope * time) * scale;
        (at, slope * scale - natural * at)
    }
}

#[derive(Clone, Copy)]
struct Moving<const N: usize> {
    at: [f64; N],
    speed: [f64; N],
}

fn animate<const N: usize>(target: [f64; N], spec: Spec, near: f64) -> State<[f64; N]> {
    let shown = remember(|| target);
    let moving = remember(|| Moving {
        at: target,
        speed: [0.0; N],
    });
    if spec == Spec::Snap && shown.get() != target {
        shown.set(target);
        moving.set(Moving {
            at: target,
            speed: [0.0; N],
        });
    }
    launch((target, spec), async move {
        let from = moving.get();
        if from.at == target && from.speed == [0.0; N] {
            return;
        }
        let started = with_frame_time(|now| now).await;
        loop {
            let done = with_frame_time(|now| {
                let time = now.saturating_duration_since(started).as_secs_f64();
                let mut at = target;
                let mut speed = [0.0; N];
                let mut done = true;
                match spec {
                    Spec::Snap => {}
                    Spec::Tween(millis) => {
                        let part = time * 1000.0 / millis as f64;
                        done = part >= 1.0;
                        if !done {
                            let eased = cubic(STANDARD, part);
                            at = std::array::from_fn(|i| {
                                from.at[i] + (target[i] - from.at[i]) * eased
                            });
                        }
                    }
                    Spec::Spring { damping, stiffness } => {
                        for i in 0..N {
                            let (off, moves) = sprung(
                                from.at[i] - target[i],
                                from.speed[i],
                                damping,
                                stiffness,
                                time,
                            );
                            at[i] = target[i] + off;
                            speed[i] = moves;
                            done &= off.abs() < near && moves.abs() < near * 60.0;
                        }
                        if done {
                            at = target;
                            speed = [0.0; N];
                        }
                    }
                }
                moving.set(Moving { at, speed });
                shown.set_if_changed(at);
                done
            })
            .await;
            if done {
                break;
            }
        }
    });
    shown
}

/// A number on its way to `target`. Lengths are animated in dp.
pub(crate) fn animate_number(target: f64, spec: Spec) -> f64 {
    animate([target], spec, 0.01).get()[0]
}

/// A colour on its way to `target`.
pub(crate) fn animate_color(target: Color, spec: Spec) -> Color {
    let ends = remember(|| [target; 2]);
    let part = remember(|| 1.0);
    let shown = |part: f64| {
        let [from, to] = ends.get();
        if part >= 1.0 {
            to
        } else {
            lerp(from, to, part as f32)
        }
    };
    if ends.get()[1] != target {
        ends.set([shown(part.get()), target]);
        part.set(0.0);
    }
    let millis = match spec {
        Spec::Tween(millis) => millis,
        _ => 0,
    };
    launch(target.to_srgba8(), async move {
        if part.get() >= 1.0 {
            return;
        }
        let started = with_frame_time(|now| now).await;
        while part.get() < 1.0 {
            with_frame_time(|now| {
                let time = now.saturating_duration_since(started).as_secs_f64() * 1000.0;
                let at = if millis == 0 {
                    1.0
                } else {
                    time / millis as f64
                };
                part.set(cubic(STANDARD, at));
            })
            .await;
        }
    });
    if millis == 0 {
        target
    } else {
        shown(part.get())
    }
}

/// How far round a turn of `length` that never ends is, 0 to 1.
pub(crate) fn turning(length: Duration) -> State<f64> {
    let turn = remember(|| 0.0);
    launch(length, async move {
        let started = with_frame_time(|now| now).await;
        loop {
            with_frame_time(|now| {
                let time = now.saturating_duration_since(started).as_secs_f64();
                turn.set((time / length.as_secs_f64()).fract());
            })
            .await;
        }
    });
    turn
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spring_overshoots_once_and_comes_to_rest() {
        let at = |time| sprung(-1.0, 0.0, 0.6, 400.0, time).0;
        assert!((at(0.0) + 1.0).abs() < 1e-9);
        assert!(at(0.2) > 0.05);
        assert!(at(1.0).abs() < 1e-3);
    }

    #[test]
    fn the_standard_curve_starts_and_ends_where_it_should() {
        assert_eq!(cubic(STANDARD, 0.0), 0.0);
        assert_eq!(cubic(STANDARD, 1.0), 1.0);
        assert!((cubic(STANDARD, 0.5) - 0.7755).abs() < 0.001);
    }
}

/// Calls `shows` each frame with how much of `millis` has gone, 0 to 1, and with 1 at the end.
pub(crate) async fn play(millis: u64, shows: impl Fn(f64)) {
    if millis > 0 {
        let started = with_frame_time(|now| now).await;
        loop {
            let time = with_frame_time(|now| {
                now.saturating_duration_since(started).as_secs_f64() * 1000.0
            })
            .await;
            if time >= millis as f64 {
                break;
            }
            shows(time / millis as f64);
        }
    }
    shows(1.0);
}
