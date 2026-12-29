//! Scrolling by the middle button.

use compost_components::md3::scrollable::ScrollState;
use compost_ui::{
    CursorEventContent, PointerEvent, PointerEventPass, PressKeyEventType, PxPosition,
    modifier::CursorModifierExt as _, spawn_local, winit::window::CursorIcon, with_frame_time,
};

use crate::{Handler, kit::*};

/// Scrolling by the middle button: a middle press on a view whose content is longer than it starts it; the view scrolls
/// towards the pointer at [`auto_scroll_speed`] of its distance from the press. Held and moved, letting go ends it; a
/// click (let go before the pointer has moved far enough to scroll) keeps it on until a wheel turn or any other press,
/// which it takes. The pointer shows the way it scrolls. A press something inside takes first (a tab closing on it) is
/// left to it.
pub fn middle_scroll(under: Modifier, scroll: impl Into<ScrollState>) -> Modifier {
    let state = scroll.into();
    middle_scroll_keyed(
        under,
        state,
        MiddleScroll {
            can_scroll: Handler::new(move |()| {
                state.can_scroll_forward() || state.can_scroll_backward()
            }),
            vertical: true,
            horizontal: false,
            scroll: Handler::new(move |by: PxPosition| state.scroll_by(by.y)),
        },
    )
}

/// What [`middle_scroll_by`] scrolls.
#[derive(Clone)]
pub struct MiddleScroll {
    /// Whether its content is longer than it.
    pub can_scroll: Handler<(), bool>,
    /// Whether it scrolls up and down.
    pub vertical: bool,
    /// Whether it scrolls sideways.
    pub horizontal: bool,
    /// Scrolls it by so many pixels: positive is down and right.
    pub scroll: Handler<PxPosition>,
}

/// [`middle_scroll`] for a view that scrolls itself.
pub fn middle_scroll_by(under: Modifier, what: MiddleScroll) -> Modifier {
    middle_scroll_keyed(under, (), what)
}

/// [`middle_scroll_by`] that starts again with another `scrolled`: what the one before scrolled may be gone.
fn middle_scroll_keyed<K: Clone + PartialEq + 'static>(
    under: Modifier,
    scrolled: K,
    what: MiddleScroll,
) -> Modifier {
    let pointer = remember(|| None::<CursorIcon>);
    let under = match pointer.get() {
        Some(icon) => under.override_cursor_icon(icon),
        None => under,
    };
    under.pointer_input(scrolled, move |mut scope| {
        let MiddleScroll {
            can_scroll,
            vertical,
            horizontal,
            scroll,
        } = what.clone();
        async move {
            let speed = move |anchor: PxPosition, at: PxPosition| {
                let density = Dp(1.0).to_pixels_f32();
                let along = |goes: bool, distance: f32| {
                    if goes {
                        auto_scroll_speed(distance, density)
                    } else {
                        0.0
                    }
                };
                PxPosition::from_f32_xy(
                    along(horizontal, at.x - anchor.x),
                    along(vertical, at.y - anchor.y),
                )
            };
            loop {
                let mut down = scope.await_pointer_event(PointerEventPass::Main).await;
                if down.is_cancelled() {
                    return;
                }
                let middle = |event: &PointerEvent, content: CursorEventContent| {
                    event.changes.iter().any(|change| change.content == content)
                };
                let pressed = CursorEventContent::Pressed(PressKeyEventType::Middle);
                if !middle(&down, pressed) || !down.is_pointer_inside() {
                    continue;
                }
                let Some(anchor) = down.cursor_position else {
                    continue;
                };
                if down.is_consumed() || !can_scroll.call(()) {
                    continue;
                }
                down.consume();
                let at = std::rc::Rc::new(std::cell::Cell::new(anchor));
                let mut held = true;
                let mut dragged_while_held = false;
                let _shown = Shown(pointer);
                pointer.set(Some(if vertical {
                    CursorIcon::NsResize
                } else {
                    CursorIcon::EwResize
                }));
                let scrolling = spawn_local({
                    let (at, scroll) = (at.clone(), scroll.clone());
                    async move {
                        let mut last = with_frame_time(|now| now).await;
                        loop {
                            let now = with_frame_time(|now| now).await;
                            let seconds =
                                now.saturating_duration_since(last).as_secs_f32().min(0.05);
                            last = now;
                            let speed = speed(anchor, at.get());
                            if speed != PxPosition::ZERO && seconds > 0.0 {
                                scroll.call(speed * seconds);
                            }
                        }
                    }
                });
                // Set when a press ended it: its release is autoscroll's too.
                let mut swallow_release = false;
                loop {
                    let mut event = scope.await_pointer_event(PointerEventPass::Initial).await;
                    if event.is_cancelled() {
                        break;
                    }
                    if event.is_scroll() {
                        break;
                    }
                    if event.is_press() {
                        event.consume();
                        swallow_release = true;
                        break;
                    }
                    at.set(event.cursor_position.unwrap_or(at.get()));
                    let moved = speed(anchor, at.get()) != PxPosition::ZERO;
                    dragged_while_held |= held && moved;
                    if middle(
                        &event,
                        CursorEventContent::Released(PressKeyEventType::Middle),
                    ) {
                        event.consume();
                        if dragged_while_held {
                            break;
                        }
                        held = false;
                    } else if event.is_move() {
                        event.consume();
                    }
                }
                if swallow_release {
                    loop {
                        let mut event = scope.await_pointer_event(PointerEventPass::Initial).await;
                        if event.is_cancelled() {
                            break;
                        }
                        if event.is_release() || event.is_press() {
                            event.consume();
                        }
                        if ![
                            PressKeyEventType::Left,
                            PressKeyEventType::Right,
                            PressKeyEventType::Middle,
                        ]
                        .iter()
                        .any(|button| event.is_pressed(*button))
                        {
                            break;
                        }
                    }
                }
                drop(scrolling);
            }
        }
    })
}

/// Takes the scrolling pointer back however it ends.
struct Shown(State<Option<CursorIcon>>);

impl Drop for Shown {
    fn drop(&mut self) {
        if self.0.is_alive() {
            self.0.set(None);
        }
    }
}

/// Pixels a second at `distance` pixels from where it began, in the direction the pointer went: none within 4 dp, then
/// 9 dp a second for each dp beyond, and more the further the pointer goes.
fn auto_scroll_speed(distance: f32, density: f32) -> f32 {
    let travel = (distance.abs() / density - 4.0).max(0.0);
    distance.signum() * density * travel * (9.0 + travel * 0.09)
}

#[cfg(test)]
mod tests {
    use super::auto_scroll_speed;

    #[test]
    fn it_rests_near_its_start_and_hurries_further_off() {
        assert_eq!(auto_scroll_speed(4.0, 1.0), 0.0);
        assert!((auto_scroll_speed(14.0, 1.0) - 99.0).abs() < 1e-3);
        assert!((auto_scroll_speed(-28.0, 2.0) + 198.0).abs() < 1e-3);
    }
}
