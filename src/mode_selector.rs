//! Ways of working.

use crate::{
    floating_content,
    kit::*,
    lit_word::{line_under, lit_word},
    press::choosable,
};

/// One way of working, by its name.
#[derive(Clone, Debug, PartialEq)]
pub struct Mode<T> {
    /// What stands for it.
    pub value: T,
    /// Its name.
    pub name: String,
}

impl<T> Mode<T> {
    /// `value`, called `name`.
    pub fn new(value: T, name: impl Into<String>) -> Self {
        Self {
            value,
            name: name.into(),
        }
    }
}

/// # mode_selector
///
/// Switches the whole place between a few ways of working (Edit, Sculpt, Paint), floating at the top of the view.
///
/// The mode that is on is a lit word with a line under it, never a filled shape. How one document is shown is changed
/// by a [`view_switch`](crate::view_switch), a part of its own.
///
/// ## Parameters
///
/// - `modes` — the ways of working.
/// - `on` — the one that is on.
/// - `on_mode` — told the one it becomes.
/// - `modifier` — layout around it.
#[compost]
pub fn mode_selector<T: Clone + PartialEq + 'static>(
    modes: Vec<Mode<T>>,
    on: T,
    on_mode: CallbackWith<T>,
    modifier: Option<Modifier>,
) {
    let height = Dp(if Ditto::touch() { 48.0 } else { 34.0 });
    row()
        .modifier(
            modifier
                .unwrap_or_default()
                .floating(Floating::Bar)
                .height(height)
                .padding_symmetric(Dp(6.0), Dp::ZERO)
                .semantics(SemanticsArgs {
                    role: Some(Role::TabList),
                    ..SemanticsArgs::default()
                }),
        )
        .item_spacing(Dp(2.0))
        .children(move || {
            let (modes, on) = (modes.clone(), on.clone());
            floating_content(move || {
                for (at, mode) in modes.iter().enumerate() {
                    let value = mode.value.clone();
                    let lit = mode.value == on;
                    key(at, || {
                        let pressed = choosable(
                            Modifier::new().fill_max_height(),
                            Pressable::new(rounded(Dp::ZERO)).role(Role::Tab),
                            lit,
                            move || on_mode.call(value.clone()),
                        );
                        let name = mode.name.clone();
                        boxed()
                            .modifier(
                                pressed
                                    .padding_symmetric(Dp(10.0), Dp::ZERO)
                                    .max_intrinsic_width(),
                            )
                            .alignment(Alignment::Center)
                            .children(move || {
                                lit_word(name.clone(), lit);
                                if lit {
                                    spacer().modifier(line_under(
                                        Modifier::new().align(Alignment::BottomCenter),
                                        Ditto::colors().primary,
                                        Dp(2.0),
                                    ));
                                }
                            });
                    });
                }
            });
        });
}
