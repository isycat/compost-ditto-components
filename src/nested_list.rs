//! A short nested list inside a panel.

use std::hash::Hash;

use crate::{
    Handler, MenuEntry, Shared, context_menu,
    item_list::{piece_shape, row_arrow},
    kit::*,
};

/// A row of a [`nested_list`].
#[derive(Clone, PartialEq)]
pub struct NestedItem<K> {
    /// What tells it apart.
    pub key: K,
    /// Its name.
    pub name: String,
    /// How many rows it lies within.
    pub level: usize,
    /// Its icon.
    pub icon: Option<Symbol>,
    /// Whether the rows in it show, or none where there are none, and then no room is kept for an arrow.
    pub open: Option<bool>,
    /// Its one or two buttons, small ones.
    pub actions: Option<Handler>,
}

impl<K> NestedItem<K> {
    /// A row by its name.
    pub fn new(key: K, name: impl Into<String>, level: usize) -> Self {
        Self {
            key,
            name: name.into(),
            level,
            icon: None,
            open: None,
            actions: None,
        }
    }

    /// Its icon.
    pub fn icon(mut self, icon: Symbol) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Whether the rows in it show.
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Its one or two buttons.
    pub fn actions(mut self, draws: impl Fn() + 'static) -> Self {
        self.actions = Some(Handler::new(move |()| draws()));
        self
    }
}

/// # nested_list
///
/// A short nested list of parts inside a panel, as a plant's: each row itself moves in 32 a level, and each unbroken
/// run at one level is a segmented list of its own. Not the tree of a model, a scene or files, which is a
/// [`tree`](crate::tree()).
///
/// ## Parameters
///
/// - `items` — the rows.
/// - `picked` — the one that is lit, or [`Shared::Mixed`] for none.
/// - `on_pick` — takes the one pressed.
/// - `modifier` — layout around it.
/// - `on_open` — takes which is to be opened or folded.
/// - `menu` — what else can be done with one.
#[compost]
pub fn nested_list<K: Clone + Eq + Hash + 'static>(
    items: Vec<NestedItem<K>>,
    #[prop(into)] picked: Shared<K>,
    on_pick: CallbackWith<K>,
    modifier: Option<Modifier>,
    on_open: Option<CallbackWith<(K, bool)>>,
    menu: Option<CallbackWith<K, Vec<MenuEntry>>>,
) {
    let picked = picked.same();
    column()
        .modifier(modifier.unwrap_or_default().fill_max_width())
        .item_spacing(Dp(2.0))
        .children(move || {
            for (at, item) in items.iter().enumerate() {
                let level = |at: Option<usize>| at.and_then(|at| items.get(at)).map(|at| at.level);
                let lit = picked.as_ref() == Some(&item.key);
                let shape = piece_shape(
                    level(at.checked_sub(1)) != Some(item.level),
                    level(Some(at + 1)) != Some(item.level),
                    lit,
                );
                key(item.key.clone(), || {
                    nested_row(item.clone(), shape, lit, on_pick)
                        .on_open_optional(on_open)
                        .menu_optional(menu);
                });
            }
        });
}

#[compost]
fn nested_row<K: Clone + Eq + Hash + 'static>(
    item: NestedItem<K>,
    shape: Shape,
    lit: bool,
    on_pick: CallbackWith<K>,
    on_open: Option<CallbackWith<(K, bool)>>,
    menu: Option<CallbackWith<K, Vec<MenuEntry>>>,
) {
    let of = item.key.clone();
    let deep = Modifier::new().padding(Padding::new(
        Dp(32.0 * item.level as f64),
        Dp::ZERO,
        Dp::ZERO,
        Dp::ZERO,
    ));
    let entries = move || menu.map_or_else(Vec::new, |menu| menu.call(of.clone()));
    context_menu(entries, move || {
        let colors = Ditto::colors();
        let look = Pressable::new(shape).ground(if lit {
            colors.secondary_container
        } else {
            Ditto::raised()
        });
        let (item, own) = (item.clone(), item.key.clone());
        row()
            .modifier(
                pressable(Modifier::new().fill_max_width(), look, move || {
                    on_pick.call(own.clone());
                })
                .height(Ditto::sizes().row)
                .padding(Padding::new(Dp(8.0), Dp::ZERO, Dp(4.0), Dp::ZERO)),
            )
            .item_spacing(Dp(6.0))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .children(move || {
                if let Some(open) = item.open {
                    let own = item.key.clone();
                    row_arrow(open, item.name.clone(), move |open| {
                        if let Some(on_open) = on_open {
                            on_open.call((own.clone(), open));
                        }
                    });
                }
                let ink = if lit {
                    colors.on_secondary_container
                } else {
                    colors.on_surface
                };
                if let Some(symbol) = item.icon {
                    let tint = if lit { ink } else { colors.on_surface_variant };
                    icon(symbol).size(Ditto::sizes().small_icon).tint(tint);
                }
                text(item.name.clone())
                    .modifier(Modifier::new().weight(1.0))
                    .color(ink);
                if let Some(actions) = &item.actions {
                    actions.call(());
                }
            });
    })
    .modifier(deep);
}
