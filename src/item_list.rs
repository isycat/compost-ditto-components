//! Things of one kind that are picked, switched, removed and put in order.

use std::{hash::Hash, rc::Rc};

use crate::{
    Handler, IconSize, MenuEntry, Moved, Shared, context_menu, icon_button, kit::*,
    panel::unfolding, property_rows, reorder_list, switch, with_ink,
};

/// A thing in an [`item_list`].
#[derive(Clone, PartialEq)]
pub struct ListItem<K> {
    /// What tells it apart.
    pub key: K,
    /// Its name.
    pub name: String,
    /// A quiet word at its right: a value, a kind.
    pub value: String,
    /// Its icon.
    pub icon: Option<Symbol>,
    /// What it looks like, in place of an icon.
    pub picture: Option<Handler>,
    /// Whether it is on, or none where it cannot be turned off. One that is off can still be picked, dragged and
    /// edited.
    pub on: Option<bool>,
    /// Whether it is hidden in the view, or none for what isn't a thing in the view; never for whether it is on.
    pub hidden: Option<bool>,
    /// Another line under its name.
    pub about: String,
    /// Its value, where that can be set in the row itself.
    pub field: Option<Handler>,
    /// Its settings, unfolding inside its own piece while it is picked. Where they open in a
    /// [`one_off_panel`](crate::one_off_panel()) instead, leave this out.
    pub settings: Option<Handler>,
}

impl<K> ListItem<K> {
    /// A thing by its name.
    pub fn new(key: K, name: impl Into<String>) -> Self {
        Self {
            key,
            name: name.into(),
            value: String::new(),
            icon: None,
            picture: None,
            on: None,
            hidden: None,
            about: String::new(),
            field: None,
            settings: None,
        }
    }

    /// A quiet word at its right.
    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.value = value.into();
        self
    }

    /// Its icon.
    pub fn icon(mut self, icon: Symbol) -> Self {
        self.icon = Some(icon);
        self
    }

    /// What it looks like, in place of an icon.
    pub fn picture(mut self, draws: impl Fn() + 'static) -> Self {
        self.picture = Some(Handler::new(move |()| draws()));
        self
    }

    /// Whether it is on.
    pub fn on(mut self, on: bool) -> Self {
        self.on = Some(on);
        self
    }

    /// Whether it is hidden in the view.
    pub fn hidden(mut self, hidden: bool) -> Self {
        self.hidden = Some(hidden);
        self
    }

    /// Another line under its name.
    pub fn about(mut self, about: impl Into<String>) -> Self {
        self.about = about.into();
        self
    }

    /// Its value, set in the row itself.
    pub fn field(mut self, draws: impl Fn() + 'static) -> Self {
        self.field = Some(Handler::new(move |()| draws()));
        self
    }

    /// Its settings, unfolding in its piece.
    pub fn settings(mut self, draws: impl Fn() + 'static) -> Self {
        self.settings = Some(Handler::new(move |()| draws()));
        self
    }
}

/// # item_list
///
/// Things of one kind that are picked, switched, removed and put in order: modifiers, layers, bindings, targets.
///
/// Each is a piece on a ground of its own, 2 apart, and the picked one is lit. Its settings open in a one-off panel
/// beside the list, where they are many or need the view, or unfold in it, where they are a few rows; one list does one
/// of the two.
///
/// ## Parameters
///
/// - `items` — the things.
/// - `picked` — the one that is lit, or [`Shared::Mixed`] for none.
/// - `on_pick` — takes the one pressed, or none where the one that was picked is pressed again.
/// - `modifier` — layout around it.
/// - `on_switch` — takes which is to be on or off.
/// - `on_hide` — takes which is to be hidden or shown.
/// - `on_remove` — removes one.
/// - `on_move` — puts one in another place, by dragging.
/// - `refuses` — says why one cannot go somewhere, or none where it can.
/// - `menu` — what else can be done with one.
#[compost]
pub fn item_list<K: Clone + Eq + Hash + 'static>(
    items: Vec<ListItem<K>>,
    #[prop(into)] picked: Shared<K>,
    on_pick: CallbackWith<Option<K>>,
    modifier: Option<Modifier>,
    on_switch: Option<CallbackWith<(K, bool)>>,
    on_hide: Option<CallbackWith<(K, bool)>>,
    on_remove: Option<CallbackWith<K>>,
    on_move: Option<CallbackWith<Moved<K>>>,
    refuses: Option<CallbackWith<Moved<K>, Option<String>>>,
    menu: Option<CallbackWith<K, Vec<MenuEntry>>>,
) {
    let picked = picked.same();
    let rows = items.iter().map(|item| item.key.clone()).collect();
    let items: Rc<[ListItem<K>]> = items.into();
    reorder_list(rows, move |row: K| {
        let Some(at) = items.iter().position(|item| item.key == row) else {
            return;
        };
        let lit = picked.as_ref() == Some(&row);
        let shape = piece_shape(at == 0, at + 1 == items.len(), lit);
        piece(items[at].clone(), shape, lit, on_pick)
            .on_switch_optional(on_switch)
            .on_hide_optional(on_hide)
            .on_remove_optional(on_remove)
            .menu_optional(menu);
    })
    .modifier(modifier.unwrap_or_default())
    .gap(Dp(2.0))
    .on_move_optional(on_move)
    .refuses_optional(refuses);
}

/// 12 at a segmented list's two ends and all round the lit piece, 4 between pieces.
pub(crate) fn piece_shape(first: bool, last: bool, lit: bool) -> Shape {
    let top = Dp(if first || lit { 12.0 } else { 4.0 });
    let foot = Dp(if last || lit { 12.0 } else { 4.0 });
    corners([top, top, foot, foot])
}

#[compost]
fn piece<K: Clone + Eq + Hash + 'static>(
    item: ListItem<K>,
    shape: Shape,
    lit: bool,
    on_pick: CallbackWith<Option<K>>,
    on_switch: Option<CallbackWith<(K, bool)>>,
    on_hide: Option<CallbackWith<(K, bool)>>,
    on_remove: Option<CallbackWith<K>>,
    menu: Option<CallbackWith<K, Vec<MenuEntry>>>,
) {
    let of = item.key.clone();
    let entries = move || menu.map_or_else(Vec::new, |menu| menu.call(of.clone()));
    context_menu(entries, move || {
        let ground = if lit {
            Ditto::colors().secondary_container
        } else {
            Ditto::raised()
        };
        let item = item.clone();
        column()
            .modifier(
                Modifier::new()
                    .fill_max_width()
                    .background_with_shape(ground, shape),
            )
            .children(move || {
                let own = item.key.clone();
                let picks = move || on_pick.call((!lit).then(|| own.clone()));
                let row_of = item.clone();
                row()
                    .modifier(
                        pressable(
                            Modifier::new().fill_max_width(),
                            Pressable::new(shape),
                            picks,
                        )
                        .size_in(None, None, Some(Ditto::sizes().item), None)
                        .padding(Padding::new(
                            Dp(12.0),
                            Dp::ZERO,
                            Dp(4.0),
                            Dp::ZERO,
                        )),
                    )
                    .item_spacing(Dp(8.0))
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .children(move || {
                        piece_row(row_of.clone(), lit)
                            .on_switch_optional(on_switch)
                            .on_hide_optional(on_hide)
                            .on_remove_optional(on_remove);
                    });
                if let Some(settings) = item.settings.clone() {
                    unfolding(lit, move || {
                        let settings = settings.clone();
                        on_piece(lit, || {
                            property_rows(move || settings.call(())).modifier(
                                Modifier::new().fill_max_width().padding(Padding::new(
                                    Dp(12.0),
                                    Dp(2.0),
                                    Dp(12.0),
                                    Dp(12.0),
                                )),
                            );
                        });
                    });
                }
            });
    });
}

#[compost]
fn piece_row<K: Clone + Eq + Hash + 'static>(
    item: ListItem<K>,
    lit: bool,
    on_switch: Option<CallbackWith<(K, bool)>>,
    on_hide: Option<CallbackWith<(K, bool)>>,
    on_remove: Option<CallbackWith<K>>,
) {
    let colors = Ditto::colors();
    let off = item.on == Some(false) || item.hidden == Some(true);
    let quiet = if lit {
        colors.on_secondary_container
    } else {
        colors.on_surface_variant
    };
    match (&item.picture, item.icon) {
        (Some(picture), _) => picture.call(()),
        (None, Some(symbol)) => {
            icon(symbol).size(Ditto::sizes().small_icon).tint(quiet);
        }
        _ => {}
    }
    let ink = if off {
        colors.on_surface_variant
    } else if lit {
        colors.on_secondary_container
    } else {
        colors.on_surface
    };
    let (name, about) = (item.name.clone(), item.about.clone());
    let named = if item.field.is_some() { 0.4 } else { 1.0 };
    column()
        .modifier(Modifier::new().weight(named))
        .children(move || {
            text(name.clone()).color(ink);
            if !about.is_empty() {
                text(about.clone())
                    .modifier(Modifier::new().padding(Padding::new(
                        Dp::ZERO,
                        Dp::ZERO,
                        Dp::ZERO,
                        Dp(6.0),
                    )))
                    .style(Ditto::types().caption)
                    .color(quiet)
                    .lines(2);
            }
        });
    if let Some(field) = item.field.clone() {
        row()
            .modifier(Modifier::new().weight(0.6))
            .item_spacing(Dp(6.0))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .children(move || on_piece(lit, || field.call(())));
    }
    if !item.value.is_empty() {
        text(item.value.clone())
            .style(Ditto::types().caption)
            .color(quiet);
    }
    if let Some(on) = item.on {
        let own = item.key.clone();
        switch(
            on,
            move |on| {
                if let Some(on_switch) = on_switch {
                    on_switch.call((own.clone(), on));
                }
            },
            item.name.clone(),
        );
    }
    row()
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            if let Some(hidden) = item.hidden {
                let own = item.key.clone();
                eye(hidden, item.name.clone(), move || {
                    if let Some(on_hide) = on_hide {
                        on_hide.call((own.clone(), !hidden));
                    }
                });
            }
            if let Some(on_remove) = on_remove {
                let own = item.key.clone();
                let says = Ditto::words().remove_named(&item.name);
                icon_button(DittoIcons::CLOSE, says, move || on_remove.call(own.clone()))
                    .size(IconSize::Small);
            }
        });
}

/// What a program puts on a piece: its text and icons take the lit piece's colour, the quiet ones too.
fn on_piece<R>(lit: bool, content: impl FnOnce() -> R) -> R {
    with_ink(lit.then(|| Ditto::colors().on_secondary_container), content)
}

/// Hides something in the view, or shows it again.
#[compost]
pub(crate) fn eye(hidden: bool, name: String, on_click: Callback) {
    let (symbol, says) = if hidden {
        (DittoIcons::VISIBILITY_OFF, Ditto::words().show(&name))
    } else {
        (DittoIcons::VISIBILITY, Ditto::words().hide(&name))
    };
    icon_button(symbol, says, move || on_click.call()).size(IconSize::Small);
}

/// Folds a row, or opens it.
#[compost]
pub(crate) fn row_arrow(open: bool, name: String, on_open: CallbackWith<bool>) {
    let under = Modifier::new().size(Dp(14.0), Dp(14.0));
    boxed()
        .modifier(pressable(
            under,
            Pressable::new(Shape::CAPSULE),
            move || {
                on_open.call(!open);
            },
        ))
        .alignment(Alignment::Center)
        .children(move || {
            let (symbol, says) = if open {
                (
                    DittoIcons::KEYBOARD_ARROW_DOWN,
                    Ditto::words().fold_named(&name),
                )
            } else {
                (
                    DittoIcons::KEYBOARD_ARROW_RIGHT,
                    Ditto::words().unfold(&name),
                )
            };
            icon(symbol).label(says).size(Dp(14.0));
        });
}
