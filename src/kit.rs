//! What the parts are built from.

use std::rc::Rc;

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
