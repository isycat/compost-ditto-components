//! What a program does with every popup of the parts.

use compost_ui::{
    popup::{PopupPositionPolicy, popup},
    provide_context, use_context,
};

use crate::{DittoSizes, ditto_sized, kit::*, typed::KeysBack};

/// What a program does with every popup of the parts: menus, tooltips, lists under a field.
#[derive(Clone, Default, PartialEq)]
pub struct Layers {
    on_key: Option<Handler<KeyEvent, bool>>,
    frame: Option<Handler<RenderSlot>>,
    keys_there: Option<Handler<(), Handler<KeyEvent, bool>>>,
}

impl Layers {
    /// Sees each key before a popup that has the keyboard, which takes the window's keys: for what a program does with
    /// one whatever has the keyboard. True where it was used.
    pub fn on_key(mut self, does: impl Fn(KeyEvent) -> bool + 'static) -> Self {
        self.on_key = Some(Handler::new(does));
        self
    }

    /// Shows a popup's content, as a program does that has to know where its popups stand.
    pub fn frame(mut self, shows: impl Fn(RenderSlot) + 'static) -> Self {
        self.frame = Some(Handler::new(shows));
        self
    }

    /// [`on_key`](Self::on_key) as it is where a popup opens, for a program whose own differs from one part of its window
    /// to another.
    pub fn keys_there(mut self, there: impl Fn() -> Handler<KeyEvent, bool> + 'static) -> Self {
        self.keys_there = Some(Handler::new(move |()| there()));
        self
    }
}

/// Has the parts in `content` open their popups as `layers` says.
pub fn with_layers(layers: Layers, content: impl FnOnce()) {
    provide_context(layers, content);
}

/// Every popup of the parts, over the window where `place` says; a `focusable` one takes the keys, and closes on a press
/// beside it. It is compact, whatever it opens from.
#[compost]
pub(crate) fn layer<P: PopupPositionPolicy + Clone + PartialEq + 'static>(
    place: P,
    content: RenderSlot,
    on_close: Option<Callback>,
    focusable: Option<bool>,
) {
    let focusable = focusable.unwrap_or(false);
    let Layers {
        on_key,
        frame,
        keys_there,
    } = use_context::<Layers>()
        .map(|layers| layers.get())
        .unwrap_or_default();
    let keys = keys_there
        .map(|there| there.call(()))
        .or(on_key)
        .filter(|_| focusable);
    let shown = popup(place)
        .isolate_keyboard_input(focusable)
        .preserve_focus_on_pointer_press(!focusable);
    let shown = match on_close {
        Some(on_close) => shown.on_dismiss_request(move || on_close.call()),
        None => shown,
    };
    shown.child(move || {
        let frame = frame.clone();
        let framed = move || {
            let compact = move || {
                ditto_sized(DittoSizes::COMPACT, || {
                    provide_context(KeysBack(None), || content.render());
                });
            };
            match &frame {
                Some(frame) => frame.call(RenderSlot::new(compact)),
                None => compact(),
            }
        };
        match keys.clone() {
            Some(keys) => {
                boxed()
                    .modifier(
                        Modifier::new().on_preview_key_event(move |event| keys.call(event.clone())),
                    )
                    .propagate_min_constraints(true)
                    .children(framed);
            }
            None => framed(),
        }
    });
}
