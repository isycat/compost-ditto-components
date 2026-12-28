//! A button that tells how it is pressed.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use compost_ui::{
    CursorEventContent, DownRequirement, PointerEventPass, PointerInputScope, PressKeyEventType,
    modifier::FocusModifierExt as _, time::Instant,
};

use crate::{
    ButtonKind,
    button::{Face, Label, button_face},
    kit::*,
    press::{pressed, state_layer},
};

/// # press_pad
///
/// A main button that tells how it is pressed rather than that it was, to try out what a key does by the time it is
/// held. Space and Enter press it as the pointer does, and it is held wherever the pointer goes meanwhile. A press that
/// something else ends, as by the window losing the keyboard, is not released.
///
/// ## Parameters
///
/// - `words` — its name.
/// - `on_press` — hears it go down, and how many milliseconds after the press before it, none for the first.
/// - `on_release` — hears how many milliseconds it was held.
/// - `modifier` — layout around it.
/// - `enabled` — whether it can be pressed now.
#[compost]
pub fn press_pad(
    #[prop(into)] words: String,
    on_press: CallbackWith<Option<i64>>,
    on_release: CallbackWith<i64>,
    modifier: Option<Modifier>,
    enabled: Option<bool>,
) {
    let enabled = enabled.unwrap_or(true);
    let presses = remember(|| Rc::new(Presses::default())).get();
    *presses.told.borrow_mut() = Some((on_press, on_release));
    boxed()
        .modifier(modifier.unwrap_or_default())
        .children(move || {
            let label = Label {
                words: words.clone(),
                icon: None,
                kind: ButtonKind::Main,
                busy: false,
                large: false,
                height: None,
            };
            let presses = presses.clone();
            button_face(label, move |face: Face| {
                let look = Pressable::new(face.shape)
                    .enabled(enabled)
                    .source(face.source)
                    .ground(face.ground);
                let presses = presses.clone();
                pressed(face.under, look, move |under, source, focus| {
                    timed(under, presses.clone(), source, focus, enabled)
                })
            });
        });
}

/// One press at a time, by the pointer or by the keys, whose times are not of one clock.
#[derive(Default)]
struct Presses {
    told: RefCell<Option<(CallbackWith<Option<i64>>, CallbackWith<i64>)>>,
    down: Cell<bool>,
    by_keys: Cell<bool>,
    at: Cell<Option<Instant>>,
}

fn millis(from: Instant, to: Instant) -> i64 {
    to.saturating_duration_since(from).as_millis() as i64
}

impl Presses {
    /// False where it is held already, as by a key that repeats.
    fn press(&self, now: Instant, keys: bool, source: State<InteractionState>) -> bool {
        if self.down.get() {
            return false;
        }
        let before = self.at.get().filter(|_| self.by_keys.get() == keys);
        let since = before.map(|at| millis(at, now));
        self.down.set(true);
        source.with_mut(|source| source.set_pressed(true));
        self.by_keys.set(keys);
        self.at.set(Some(now));
        let told = *self.told.borrow();
        if let Some((on_press, _)) = told {
            on_press.call(since);
        }
        true
    }

    /// Whether what was held by these is let go.
    fn end(&self, keys: bool, source: State<InteractionState>) -> bool {
        if !self.down.get() || self.by_keys.get() != keys {
            return false;
        }
        self.down.set(false);
        if source.is_alive() {
            source.with_mut(|source| source.set_pressed(false));
        }
        true
    }

    fn release(&self, now: Instant, keys: bool, source: State<InteractionState>) {
        if !self.end(keys, source) {
            return;
        }
        let told = *self.told.borrow();
        if let Some((_, on_release)) = told {
            on_release.call(millis(self.at.get().unwrap_or(now), now));
        }
    }

    fn cancel(&self, keys: bool, source: State<InteractionState>) {
        self.end(keys, source);
    }
}

fn timed(
    under: Modifier,
    presses: Rc<Presses>,
    source: State<InteractionState>,
    focus: FocusRequester,
    enabled: bool,
) -> Modifier {
    let clicked = presses.clone();
    let on_click = Callback::new(move || {
        let now = Instant::now();
        if clicked.press(now, true, source) {
            clicked.release(now, true, source);
        }
    });
    let (keyed, left, pointed) = (presses.clone(), presses.clone(), presses);
    let drawn = state_layer(under, source).semantics(SemanticsArgs {
        role: Some(Role::Button),
        on_click: enabled.then_some(on_click),
        disabled: !enabled,
        ..SemanticsArgs::default()
    });
    let heard = drawn
        .on_key_event(move |event| {
            let presses = matches!(event.named(), Some(NamedKey::Space | NamedKey::Enter));
            if !enabled || !presses {
                return false;
            }
            if event.is_key_down() {
                keyed.press(Instant::now(), true, source);
            } else {
                keyed.release(Instant::now(), true, source);
            }
            true
        })
        .focus_requester(focus)
        .on_focus_changed(move |now: compost_ui::FocusState| {
            if !now.is_focused() {
                left.cancel(true, source);
            }
        });
    let heard = if enabled { heard.focusable() } else { heard };
    heard
        .hoverable(source, enabled)
        .pointer_input(enabled, move |mut scope| {
            let presses = pointed.clone();
            async move {
                if enabled {
                    scope
                        .await_each_gesture(|scope| hold(scope, presses.clone(), source, focus))
                        .await;
                }
            }
        })
}

async fn hold(
    mut scope: PointerInputScope,
    presses: Rc<Presses>,
    source: State<InteractionState>,
    focus: FocusRequester,
) {
    /// Ends the press however it is left.
    struct Held(Rc<Presses>, State<InteractionState>);
    impl Drop for Held {
        fn drop(&mut self) {
            self.0.cancel(false, self.1);
        }
    }
    let (pass, left) = (PointerEventPass::Main, Some(PressKeyEventType::Left));
    let wanted = DownRequirement::Unconsumed;
    let Some(mut first) = scope.await_first_down(pass, left, wanted).await else {
        return;
    };
    first.consume();
    focus.request_focus();
    if !presses.press(first.change.timestamp, false, source) {
        return;
    }
    let _held = Held(presses.clone(), source);
    loop {
        let mut event = scope.await_pointer_event(pass).await;
        if event.is_cancelled() {
            return;
        }
        for change in &mut event.changes {
            if change.pointer_id != first.change.pointer_id {
                continue;
            }
            // Taken by something else, or by the system.
            if change.is_consumed() || matches!(change.content, CursorEventContent::Cancelled(_)) {
                return;
            }
            change.consume();
            if matches!(change.content, CursorEventContent::Released(_)) {
                presses.release(change.timestamp, false, source);
                return;
            }
        }
    }
}
