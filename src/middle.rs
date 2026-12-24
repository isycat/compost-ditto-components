//! Presses of the middle button.

use compost_ui::{PointerEventPass, PressKeyEventType};

use crate::kit::*;

/// Hears a press of the middle button, as it is let go over this. None hears nothing.
pub(crate) fn middle_pressed(under: Modifier, on_press: Option<Callback>) -> Modifier {
    let Some(on_press) = on_press else {
        return under;
    };
    let (pass, middle) = (PointerEventPass::Main, PressKeyEventType::Middle);
    under.pointer_input_once(move |mut scope| async move {
        scope
            .await_each_gesture(|mut scope| async move {
                let mut first = scope.await_pointer_event(pass).await;
                if !first.is_press() || !first.is_pressed(middle) {
                    return;
                }
                first.consume();
                loop {
                    let mut event = scope.await_pointer_event(pass).await;
                    if event.is_cancelled() {
                        return;
                    }
                    event.consume();
                    if event.is_pressed(middle) {
                        continue;
                    }
                    if event.is_pointer_inside() {
                        on_press.call();
                    }
                    break;
                }
            })
            .await;
    })
}
