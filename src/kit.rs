//! What the parts are built from.

use std::{cell::RefCell, rc::Rc};

pub(crate) use compost_components::{
    alignment::{Alignment, CrossAxisAlignment, MainAxisAlignment},
    animation::{
        AnimationSpec, animate_color_as_state, animate_dp_as_state, animate_float_as_state,
        remember_animatable,
    },
    boxed::boxed,
    column::column,
    md3::theme::TextStyle,
    modifier::ModifierExt as _,
    row::row,
    spacer::spacer,
};
pub(crate) use compost_foundation::{
    modifier::{InteractionState, KeyEvent, ModifierExt as _, Padding, SemanticsArgs},
    shape_def::Shape,
};
pub(crate) use compost_ui::popup::menu_trigger;
pub(crate) use compost_ui::winit::keyboard::NamedKey;
pub(crate) use compost_ui::{
    Callback, CallbackWith, Color, Dp, FocusRequester, Modifier, PxSize, RenderSlot, State,
    accesskit::Role, compost, key, launch, remember, remember_with_key, time::delay,
};

pub(crate) use crate::{
    Ditto, DittoIcons, DittoModifier as _, Floating, Pressable, Symbol,
    button::settle,
    drawing::{Lines as _, corners, rounded},
    icon, pressable, text,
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

/// What tells a thing from the others beside it: words or a number.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    /// By words.
    Words(Rc<str>),
    /// By a number.
    Number(i64),
}

impl From<&str> for Key {
    fn from(words: &str) -> Self {
        Self::Words(words.into())
    }
}

impl From<String> for Key {
    fn from(words: String) -> Self {
        Self::Words(words.into())
    }
}

impl From<i64> for Key {
    fn from(number: i64) -> Self {
        Self::Number(number)
    }
}

impl std::fmt::Display for Key {
    fn fmt(&self, into: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Words(words) => words.fmt(into),
            Self::Number(number) => number.fmt(into),
        }
    }
}

/// What a part was given as it was last built, for a gesture that began before.
pub(crate) struct Latest<T: 'static>(State<Rc<RefCell<T>>>);

impl<T> Clone for Latest<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Latest<T> {}

impl<T: Clone> Latest<T> {
    pub(crate) fn get(self) -> T {
        let kept = self.0.get();

        kept.borrow().clone()
    }
}

/// Keeps `now` where a gesture finds it.
pub(crate) fn latest<T: Clone + 'static>(now: T) -> Latest<T> {
    let given = now.clone();
    let kept = remember(|| Rc::new(RefCell::new(given)));
    *kept.get().borrow_mut() = now;
    Latest(kept)
}

/// How often `now` has become another, for what starts again as it does.
pub(crate) fn turns_of<T: Clone + PartialEq + 'static>(now: &T) -> u32 {
    let given = now.clone();
    let kept = remember(|| (given, 0_u32));
    if !kept.with(|(before, _)| before == now) {
        kept.with_mut(|(before, turns)| {
            before.clone_from(now);
            *turns += 1;
        });
    }
    kept.with(|(_, turns)| *turns)
}
