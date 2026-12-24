//! What the parts are built from.

use std::rc::Rc;

use compost_components::canvas::TextMeasurer;
pub(crate) use compost_components::{
    alignment::{Alignment, CrossAxisAlignment, MainAxisAlignment},
    boxed::boxed,
    column::column,
    md3::theme::TextStyle,
    modifier::ModifierExt as _,
    row::row,
    spacer::spacer,
};
pub(crate) use compost_foundation::{
    modifier::{InteractionState, ModifierExt as _, Padding, SemanticsArgs},
    shape_def::Shape,
};
pub(crate) use compost_ui::{
    Callback, CallbackWith, Color, Dp, FocusRequester, Modifier, RenderSlot, State,
    accesskit::Role, compost, key, launch, remember, remember_with_key, time::delay,
};
use compost_ui::{
    CursorEventContent, KeyboardEvent, KeyboardInput, LayoutCoordinates, PointerInput,
    PressKeyEventType, PxPosition,
    modifier::{
        FocusModifierExt as _, KeyboardInputModifierNode, ModifierCapabilityExt as _,
        PointerInputModifierNode,
    },
    winit::{
        event::ElementState,
        keyboard::{Key, ModifiersState},
    },
};

pub(crate) use compost_ui::winit::keyboard::NamedKey;

pub(crate) use crate::{
    Ditto, DittoIcons, DittoModifier as _, Floating, Pressable, Symbol,
    drawing::{Lines as _, corners, rounded},
    icon,
    motion::{animate_color, animate_number, settle, tween},
    pressable, text,
};

/// Something a program does or answers, kept by what a list or a menu says of one thing in it.
pub struct Handler<T = (), R = ()>(Rc<dyn Fn(T) -> R>);

impl<T, R> Handler<T, R> {
    /// Does `does`.
    pub fn new(does: impl Fn(T) -> R + 'static) -> Self {
        Self(Rc::new(does))
    }

    /// Does it.
    pub fn call(&self, with: T) -> R {
        (self.0)(with)
    }
}

impl<T, R> Clone for Handler<T, R> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T, R> PartialEq for Handler<T, R> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// Room at each side.
pub(crate) const fn room(left: f64, top: f64, right: f64, bottom: f64) -> Padding {
    Padding::new(Dp(left), Dp(top), Dp(right), Dp(bottom))
}

/// Semantics that leave a screen reader what is within: unless told so, they stand in its place.
pub(crate) fn with_what_is_within() -> SemanticsArgs {
    SemanticsArgs {
        merge_descendants: true,
        ..SemanticsArgs::default()
    }
}

/// What a screen reader calls something.
pub(crate) fn named(under: Modifier, name: impl Into<String>) -> Modifier {
    under.semantics(SemanticsArgs {
        label: Some(name.into()),
        ..with_what_is_within()
    })
}

/// Tab and a screen reader come to it.
pub(crate) fn reachable(under: Modifier) -> Modifier {
    under
        .semantics(SemanticsArgs {
            focusable: true,
            ..with_what_is_within()
        })
        .focusable()
}

/// Several of which one is chosen, for a screen reader.
pub(crate) fn choice_group(under: Modifier, role: Role) -> Modifier {
    under.semantics(SemanticsArgs {
        role: Some(role),
        ..with_what_is_within()
    })
}

/// One stroke of a key, as a field or a list hears it.
pub struct Stroke<'a> {
    event: &'a KeyboardEvent,
    held: ModifiersState,
}

impl Stroke<'_> {
    /// Whether it goes down rather than up.
    pub fn down(&self) -> bool {
        self.event.state == ElementState::Pressed
    }

    /// Whether it is `key`.
    pub fn is(&self, key: NamedKey) -> bool {
        self.named() == Some(key)
    }

    /// The key, where it has a name.
    pub fn named(&self) -> Option<NamedKey> {
        match self.event.logical_key {
            Key::Named(key) => Some(key),
            _ => None,
        }
    }

    /// The letter it writes.
    pub fn letter(&self) -> Option<char> {
        match &self.event.logical_key {
            Key::Character(written) => written.chars().next(),
            _ => None,
        }
    }

    /// All there is to know of it.
    pub fn event(&self) -> &KeyboardEvent {
        self.event
    }

    /// Whether Alt is held.
    pub fn alt(&self) -> bool {
        self.held.alt_key()
    }

    /// Whether Shift is held.
    pub fn shift(&self) -> bool {
        self.held.shift_key()
    }

    /// Ctrl, or the Command key where that is what shortcuts are made with.
    pub fn command(&self) -> bool {
        self.held.control_key() || self.held.super_key()
    }

    /// The keys held with it.
    pub fn held(&self) -> ModifiersState {
        self.held
    }
}

type OnStroke = Rc<dyn Fn(&Stroke<'_>) -> bool>;

struct Strokes(OnStroke);

impl KeyboardInputModifierNode for Strokes {
    fn on_keyboard_input(&self, input: KeyboardInput<'_>) {
        let held = input.key_modifiers;
        input
            .keyboard_events
            .retain(|event| !(self.0)(&Stroke { event, held }));
    }
}

/// Hears the keys while they are on this or within it; `takes` answers whether it had a use for one.
pub(crate) fn on_keys(under: Modifier, takes: impl Fn(&Stroke<'_>) -> bool + 'static) -> Modifier {
    under.push_keyboard_input(Strokes(Rc::new(takes)))
}

/// [`on_keys`] before what is within this has heard them.
pub(crate) fn on_keys_first(
    under: Modifier,
    takes: impl Fn(&Stroke<'_>) -> bool + 'static,
) -> Modifier {
    under.push_keyboard_preview_input(Strokes(Rc::new(takes)))
}

struct Pointing<F>(F);

impl<F: Fn(PointerInput<'_>) + 'static> PointerInputModifierNode for Pointing<F> {
    fn on_pointer_input(&self, input: PointerInput<'_>) {
        (self.0)(input);
    }
}

/// Tells how wide and how high this is, in pixels, wherever that changes.
pub(crate) fn on_size(under: Modifier, tells: impl Fn(f32, f32) + 'static) -> Modifier {
    under.on_layout_coordinates(move |here: LayoutCoordinates| {
        tells(
            here.local_size.width.to_f32(),
            here.local_size.height.to_f32(),
        );
    })
}

/// Hears the pointer over this, after what is within it.
pub(crate) fn on_pointer(under: Modifier, hears: impl Fn(PointerInput<'_>) + 'static) -> Modifier {
    under.push_pointer_input(Pointing(hears))
}

/// Hears the pointer over this before what is within it, and takes nothing.
pub(crate) fn on_pointer_first(
    under: Modifier,
    hears: impl Fn(PointerInput<'_>) + 'static,
) -> Modifier {
    under.push_pointer_preview_input(Pointing(hears))
}

/// Whether the pointer is over what heard this.
pub(crate) fn inside(input: &PointerInput<'_>) -> Option<PxPosition> {
    input.cursor_position_rel.filter(|at| {
        at.x >= 0.0
            && at.y >= 0.0
            && at.x < input.computed_data.width.to_f32()
            && at.y < input.computed_data.height.to_f32()
    })
}

/// Tells of any press on this, whatever takes it.
pub(crate) fn on_any_press(under: Modifier, pressed: impl Fn() + 'static) -> Modifier {
    on_pointer_first(under, move |input| {
        let pressing = input
            .pointer_changes
            .iter()
            .any(|change| matches!(change.content, CursorEventContent::Pressed(_)));
        if pressing && inside(&input).is_some() {
            pressed();
        }
    })
}

/// Hears a press of the middle button, as it is let go over this.
pub(crate) fn middle_pressed(under: Modifier, press: Callback) -> Modifier {
    under.pointer_input_once(move |mut scope| async move {
        let middle = |content: &CursorEventContent, down: bool| match content {
            CursorEventContent::Pressed(PressKeyEventType::Middle) => down,
            CursorEventContent::Released(PressKeyEventType::Middle)
            | CursorEventContent::Cancelled(PressKeyEventType::Middle) => !down,
            _ => false,
        };
        let mut held = false;
        loop {
            let mut event = scope
                .await_pointer_event(compost_ui::PointerEventPass::Main)
                .await;
            let over = event.is_pointer_inside();
            for change in &mut event.changes {
                if held {
                    change.consume();
                    if middle(&change.content, false) {
                        held = false;
                        if over {
                            press.call();
                        }
                    }
                } else if over && !change.is_consumed() && middle(&change.content, true) {
                    change.consume();
                    held = true;
                }
            }
        }
    })
}

/// Whether a line of text has more to say than shows.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Cut {
    given: State<f32>,
    measurer: State<TextMeasurer>,
}

impl Cut {
    pub(crate) fn remember() -> Self {
        Self {
            given: remember(|| f32::INFINITY),
            measurer: remember(TextMeasurer::default),
        }
    }

    /// Whether `words` are cut, where [`watch`](Self::watch) saw them stand.
    pub(crate) fn of(self, words: &str, style: TextStyle) -> bool {
        self.given.get() < self.measurer.with(|measurer| wide(measurer, words, style))
    }

    /// Sees how much room the words have.
    pub(crate) fn watch(self, under: Modifier) -> Modifier {
        on_size(under, move |across, _| {
            self.given.set_if_changed(across);
        })
    }
}

/// How wide `words` are in one line, in pixels.
pub(crate) fn wide(measurer: &TextMeasurer, words: &str, style: TextStyle) -> f32 {
    measurer.measure_style(words, style).metrics().size[0] as f32
}

/// `size` in pixels.
pub(crate) fn px(size: f64) -> f32 {
    Dp(size).to_pixels_f32()
}
