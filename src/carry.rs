//! Lifting and carrying with the pointer.

use std::{cell::Cell, rc::Rc, time::Duration};

use compost_ui::{
    DownRequirement, LongPressResult, MOUSE_POINTER_ID, PointerEventPass, PointerInputScope,
    PressKeyEventType, PxPosition,
};

use crate::{DittoMotion, Escapes, Handler, kit::*};

/// How far a press goes before it lifts what it is on.
pub(crate) const LIFT: Dp = Dp(8.0);
/// How far a finger that rests may stray.
pub(crate) const TOUCH_SLOP: Dp = Dp(18.0);

/// What was taken hold of; it stops hearing Escape however the gesture ends.
struct Held<E: Fn(bool)> {
    escapes: Escapes,
    back: Handler,
    over: Rc<Cell<bool>>,
    lifted: bool,
    on_end: Rc<E>,
}

impl<E: Fn(bool)> Held<E> {
    fn lift(&mut self) {
        self.lifted = true;
        self.escapes.add(self.back.clone());
    }
}

impl<E: Fn(bool)> Drop for Held<E> {
    fn drop(&mut self) {
        self.escapes.remove(&self.back);
        if self.lifted && !self.over.get() {
            (self.on_end)(false);
        }
    }
}

/// Lifts what the pointer took hold of once it has gone 8, or, where it `rests`, a finger once it has rested 280 ms, and
/// hears how far it has gone from there, and where it was pressed. `on_end` says whether it was let go, rather than taken back by
/// Escape.
pub(crate) async fn carries(
    mut scope: PointerInputScope,
    escapes: Escapes,
    within: bool,
    rests: bool,
    on_move: impl Fn(PxPosition, PxPosition) + 'static,
    on_end: impl Fn(bool) + 'static,
) {
    let on_move = Rc::new(on_move);
    let on_end = Rc::new(on_end);
    scope
        .await_each_gesture(|scope| {
            let (escapes, on_move, on_end) = (escapes.clone(), on_move.clone(), on_end.clone());
            async move { carry(scope, escapes, within, rests, on_move, on_end).await }
        })
        .await;
}

async fn carry<E: Fn(bool) + 'static>(
    mut scope: PointerInputScope,
    escapes: Escapes,
    within: bool,
    rests: bool,
    on_move: Rc<impl Fn(PxPosition, PxPosition)>,
    on_end: Rc<E>,
) {
    let pass = PointerEventPass::Main;
    let wanted = if within {
        DownRequirement::Any
    } else {
        DownRequirement::Unconsumed
    };
    let left = Some(PressKeyEventType::Left);
    let Some(down) = scope.await_first_down(pass, left, wanted).await else {
        return;
    };
    let press = down.local_position.unwrap_or(PxPosition::ZERO);
    let mut by = PxPosition::ZERO;
    let over = Rc::new(Cell::new(false));
    let back = Handler::new({
        let (over, on_end) = (over.clone(), on_end.clone());
        move |()| {
            over.set(true);
            on_end(false);
        }
    });
    let mut held = Held {
        escapes,
        back,
        over: over.clone(),
        lifted: false,
        on_end,
    };
    if rests && down.change.pointer_id != MOUSE_POINTER_ID {
        // Moving sooner scrolls what it lies in.
        let rested = scope
            .await_long_press_or_cancellation(
                pass,
                &down,
                Duration::from_millis(DittoMotion::HOLD),
                TOUCH_SLOP.to_pixels_f32(),
            )
            .await;
        if !matches!(rested, LongPressResult::Triggered { .. }) {
            return;
        }
        held.lift();
        on_move(PxPosition::ZERO, press);
    }
    let mut last = down.position;
    loop {
        let mut event = scope.await_pointer_event(pass).await;
        if event.is_cancelled() {
            return;
        }
        if !event.is_pressed(PressKeyEventType::Left) {
            break;
        }
        if event.is_consumed() && !held.lifted {
            return;
        }
        let at = event.window_cursor_position;
        if let (Some(at), Some(from)) = (at, last) {
            by = by + event.local_to_window.inverse_vector(at - from);
        }
        last = at.or(last);
        if !held.lifted && by.distance_to(PxPosition::ZERO) > LIFT.to_pixels_f32() {
            held.lift();
        }
        if held.lifted {
            event.consume();
            if !over.get() {
                on_move(by, press);
            }
        }
    }
    if held.lifted && !over.get() {
        (held.on_end)(true);
    }
    over.set(true);
}
