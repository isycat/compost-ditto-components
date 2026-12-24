//! Scrolling by the middle button.

use compost_ui::{
    CursorEventContent, DownRequirement, PointerEventPass, PressKeyEventType,
    modifier::CursorModifierExt as _, winit::window::CursorIcon, with_frame_time,
};

use crate::{Handler, Scroll, kit::*};

/// What the middle button scrolls.
#[derive(Clone, PartialEq)]
pub struct MiddleScroll {
    /// Whether its content is longer than it.
    pub can_scroll: Handler<(), bool>,
    /// Whether it goes up and down.
    pub vertical: bool,
    /// Whether it goes across.
    pub horizontal: bool,
    /// Scrolls it by so many pixels right and down.
    pub scroll: Handler<[f32; 2]>,
}

/// Scrolls `scroll` by the middle button.
///
/// A middle press on a view whose content is longer than it starts it, and the view scrolls towards the pointer the
/// faster the further that is. Held and moved, letting go ends it; a click keeps it on until a wheel turn or any other
/// press, which it takes. A press something within takes first, as a tab closing on it, is left to it.
pub fn middle_scroll(under: Modifier, scroll: impl Into<Scroll>) -> Modifier {
    let scroll = scroll.into();
    let what = remember(move || MiddleScroll {
        can_scroll: Handler::new(move |()| scroll.most() > 0.5),
        vertical: true,
        horizontal: false,
        scroll: Handler::new(move |[_, down]: [f32; 2]| scroll.by(down)),
    });
    middle_scroll_by(under, what.get())
}

/// [`middle_scroll`] for a view that scrolls itself, up and down, across or both.
pub fn middle_scroll_by(under: Modifier, what: MiddleScroll) -> Modifier {
    let now = remember(|| what.clone());
    now.set_if_changed(what);
    // Where it began, and where the pointer is.
    let going = remember(|| None::<([f32; 2], [f32; 2])>);
    let runs = going.with(Option::is_some);
    launch(runs, async move {
        if !runs {
            return;
        }
        let mut last = with_frame_time(|time| time).await;
        while let Some((anchor, at)) = going.get() {
            let time = with_frame_time(|time| time).await;
            let seconds = time.saturating_duration_since(last).as_secs_f32().min(0.05);
            last = time;
            let by = speed(&now.get(), anchor, at).map(|speed| speed * seconds);
            if by != [0.0; 2] {
                now.with(|what| what.scroll.clone()).call(by);
            }
        }
    });
    let under = if runs {
        under.override_cursor_icon(if now.with(|what| what.vertical) {
            CursorIcon::NsResize
        } else {
            CursorIcon::EwResize
        })
    } else {
        under
    };
    under.pointer_input_once(move |mut scope| async move {
        let middle = PressKeyEventType::Middle;
        loop {
            let pass = PointerEventPass::Main;
            let wanted = DownRequirement::Unconsumed;
            let Some(mut down) = scope.await_first_down(pass, Some(middle), wanted).await else {
                continue;
            };
            let Some(anchor) = down.local_position.filter(|_| {
                let can = now.with(|what| what.can_scroll.clone());
                can.call(())
            }) else {
                continue;
            };
            down.change.consume();
            let anchor = [anchor.x, anchor.y];
            going.set(Some((anchor, anchor)));
            let (mut held, mut dragged) = (true, false);
            // The button whose press ended it: its release is taken too.
            let mut ending = None;
            loop {
                let mut event = scope.await_pointer_event(PointerEventPass::Initial).await;
                if event.is_cancelled() {
                    break;
                }
                if let Some(at) = event.cursor_position {
                    let at = [at.x, at.y];
                    if ending.is_none() {
                        going.set_if_changed(Some((anchor, at)));
                    }
                    dragged |= held && speed(&now.get(), anchor, at) != [0.0; 2];
                }
                let mut ends = false;
                for change in &mut event.changes {
                    match change.content {
                        CursorEventContent::Released(button) if Some(button) == ending => {
                            change.consume();
                            ends = true;
                        }
                        _ if ending.is_some() => change.consume(),
                        CursorEventContent::Scroll(_) => ends = true,
                        CursorEventContent::Pressed(button) => {
                            change.consume();
                            ending = Some(button);
                            going.set(None);
                        }
                        CursorEventContent::Released(PressKeyEventType::Middle) => {
                            change.consume();
                            ends = dragged;
                            held = false;
                        }
                        CursorEventContent::Moved(_) => change.consume(),
                        _ => {}
                    }
                }
                if ends {
                    break;
                }
            }
            going.set_if_changed(None);
        }
    })
}

/// How fast it scrolls each way, in pixels a second.
fn speed(what: &MiddleScroll, anchor: [f32; 2], at: [f32; 2]) -> [f32; 2] {
    let density = px(1.0);
    let along = |goes: bool, way: usize| {
        if goes {
            auto_scroll_speed(at[way] - anchor[way], density)
        } else {
            0.0
        }
    };
    [along(what.horizontal, 0), along(what.vertical, 1)]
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
