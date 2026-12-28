//! A short nested list inside a panel.

use std::{collections::HashMap, hash::Hash, rc::Rc};

use compost_ui::{FocusProperties, modifier::FocusModifierExt as _};

use crate::{
    Handler, MenuEntry, Moved, Shared, Takes, context_menu,
    inline_edit::name_typing,
    item_list::{piece_shape, row_arrow},
    kit::*,
    reorder_list, tooltip,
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
    /// What the icon's colour says, as a kind's; no theme changes that.
    pub color: Option<Color>,
    /// It takes no part now, as what is hidden or switched off: its row is dim.
    pub faded: bool,
    /// What is wrong with it, in the tooltip of a warning at its row's end.
    pub wrong: String,
    /// More about it, in a tooltip.
    pub tip: String,
    /// Goes on its row, as a tag for tests.
    pub modifier: Modifier,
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
            color: None,
            faded: false,
            wrong: String::new(),
            tip: String::new(),
            modifier: Modifier::new(),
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

    /// What the icon's colour says.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Whether it takes no part now.
    pub fn faded(mut self, faded: bool) -> Self {
        self.faded = faded;
        self
    }

    /// What is wrong with it.
    pub fn wrong(mut self, wrong: impl Into<String>) -> Self {
        self.wrong = wrong.into();
        self
    }

    /// More about it.
    pub fn tip(mut self, tip: impl Into<String>) -> Self {
        self.tip = tip.into();
        self
    }

    /// Goes on its row.
    pub fn modifier(mut self, modifier: Modifier) -> Self {
        self.modifier = modifier;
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
/// Up and Down pick the next, Left and Right fold and open, and `on_enter` and `on_rename` hear Enter and F2. Rows are
/// dragged to another place (`on_move`), and into other lists of the window that take them ([`Takes`]).
///
/// ## Parameters
///
/// - `items` — the rows.
/// - `picked` — the one that is lit, or [`Shared::Mixed`] for none.
/// - `on_pick` — takes the one pressed.
/// - `modifier` — layout around it.
/// - `on_open` — takes which is to be opened or folded.
/// - `menu` — what else can be done with one.
/// - `lit` — others that are lit besides the one picked, as where one module is used in several places.
/// - `on_enter` — takes the one Enter is pressed on.
/// - `on_rename` — takes the one F2 is pressed on.
/// - `on_move` — takes the one dragged, and where to.
/// - `refuses` — says why one cannot go there, or none where it can.
/// - `takes` — what is taken from other lists.
/// - `naming` — the one whose name is being typed where it stands, as the program says.
/// - `on_name` — hears the name it got, or none where it stays as it was.
#[compost]
pub fn nested_list<K: Clone + Eq + Hash + 'static>(
    items: Vec<NestedItem<K>>,
    #[prop(into)] picked: Shared<K>,
    on_pick: CallbackWith<K>,
    modifier: Option<Modifier>,
    on_open: Option<CallbackWith<(K, bool)>>,
    menu: Option<CallbackWith<K, Vec<MenuEntry>>>,
    lit: Option<Vec<K>>,
    on_enter: Option<CallbackWith<K>>,
    on_rename: Option<CallbackWith<K>>,
    on_move: Option<CallbackWith<Moved<K>>>,
    refuses: Option<CallbackWith<Moved<K>, Option<String>>>,
    takes: Option<Takes<K>>,
    naming: Option<K>,
    on_name: Option<CallbackWith<(K, Option<String>)>>,
) {
    let picked = picked.same();
    let lit = lit.unwrap_or_default();
    let keys = remember(FocusRequester::new).get();
    let rows: Vec<K> = items.iter().map(|item| item.key.clone()).collect();
    let items: Rc<[NestedItem<K>]> = items.into();
    let places: Rc<HashMap<K, usize>> = Rc::new(rows.iter().cloned().zip(0..).collect());
    let walk = Walk {
        items: items.clone(),
        on: picked
            .as_ref()
            .and_then(|picked| places.get(picked))
            .copied(),
        on_pick,
        on_open,
        on_enter,
        on_rename,
    };
    let still = naming.is_some();
    let stands = modifier
        .unwrap_or_default()
        .fill_max_width()
        .focus_requester(keys)
        .on_key_event(move |event| !still && walk.hears(event))
        .focusable();
    let (levels, within, rested) = (items.clone(), items.clone(), items.clone());
    let (level_at, at_of, rest_at) = (places.clone(), places.clone(), places.clone());
    reorder_list(rows, move |key: K| {
        let Some(&at) = places.get(&key) else { return };
        let item = items[at].clone();
        let level = |at: Option<usize>| at.and_then(|at| items.get(at)).map(|at| at.level);
        let on = picked.as_ref() == Some(&key) || lit.contains(&key);
        let shape = piece_shape(
            level(at.checked_sub(1)) != Some(item.level),
            level(Some(at + 1)) != Some(item.level),
            on,
        );
        let typed = on_name.filter(|_| naming.as_ref() == Some(&key));
        nested_row(
            item,
            shape,
            on,
            keys,
            on_pick,
            naming.as_ref() == Some(&key),
        )
        .on_open_optional(on_open)
        .on_name_optional(typed)
        .menu_optional(menu);
    })
    .modifier(stands)
    .gap(Dp(2.0))
    .indent(move |key: K| Dp(32.0 * level_at.get(&key).map_or(0, |at| levels[*at].level) as f64))
    .into_rows(true)
    .on_move_optional(on_move)
    .refuses(move |moved: Moved<K>| {
        let first = moved.rows.first();
        let at = at_of.get(&moved.to.at).copied();
        let inside = std::iter::successors(at, |&at| parent(&within, at))
            .any(|at| Some(&within[at].key) == first);
        if inside || first == Some(&moved.to.at) {
            return Some(String::new());
        }
        refuses.and_then(|refuses| refuses.call(moved))
    })
    .on_rest(move |key: K| {
        let folded = rest_at
            .get(&key)
            .is_some_and(|at| rested[*at].open == Some(false));
        if let Some(on_open) = on_open.filter(|_| folded) {
            on_open.call((key, true));
        }
    })
    .takes_optional(takes);
}

/// The row that the one at `of` lies in.
fn parent<K>(items: &[NestedItem<K>], of: usize) -> Option<usize> {
    let level = items.get(of)?.level;
    (0..of).rev().find(|&at| items[at].level < level)
}

/// What the keys go about, and what they do.
struct Walk<K: 'static> {
    items: Rc<[NestedItem<K>]>,
    /// Where the one picked stands.
    on: Option<usize>,
    on_pick: CallbackWith<K>,
    on_open: Option<CallbackWith<(K, bool)>>,
    on_enter: Option<CallbackWith<K>>,
    on_rename: Option<CallbackWith<K>>,
}

impl<K: Clone + 'static> Walk<K> {
    fn hears(&self, event: &KeyEvent) -> bool {
        if !event.is_key_down() || self.items.is_empty() {
            return false;
        }
        let last = self.items.len() - 1;
        let pick = |at: usize| self.on_pick.call(self.items[at].key.clone());
        let named = event.named();
        match (named, self.on) {
            (Some(NamedKey::ArrowDown), on) => pick(on.map_or(0, |on| (on + 1).min(last))),
            (Some(NamedKey::ArrowUp), on) => pick(on.map_or(0, |on| on.saturating_sub(1))),
            (Some(key), Some(on)) => return self.does(key, on, pick),
            _ => return false,
        }
        true
    }

    /// What `key` does with the row at `on`, and whether it is one that does something.
    fn does(&self, key: NamedKey, on: usize, pick: impl Fn(usize)) -> bool {
        let item = &self.items[on];
        let opens = |open: bool| {
            if let Some(on_open) = self.on_open {
                on_open.call((item.key.clone(), open));
            }
        };
        match key {
            NamedKey::ArrowLeft if item.open == Some(true) => opens(false),
            NamedKey::ArrowLeft => {
                if let Some(at) = parent(&self.items, on) {
                    pick(at);
                }
            }
            NamedKey::ArrowRight if item.open == Some(false) => opens(true),
            NamedKey::ArrowRight => {
                if item.open == Some(true) && on + 1 < self.items.len() {
                    pick(on + 1);
                }
            }
            NamedKey::Enter | NamedKey::F2 => {
                let does = if key == NamedKey::Enter {
                    self.on_enter
                } else {
                    self.on_rename
                };
                let Some(does) = does else { return false };
                does.call(item.key.clone());
            }
            _ => return false,
        }
        true
    }
}

#[compost]
fn nested_row<K: Clone + Eq + Hash + 'static>(
    item: NestedItem<K>,
    shape: Shape,
    lit: bool,
    keys: FocusRequester,
    on_pick: CallbackWith<K>,
    typing: bool,
    on_open: Option<CallbackWith<(K, bool)>>,
    on_name: Option<CallbackWith<(K, Option<String>)>>,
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
        let item = item.clone();
        tooltip(item.tip.clone(), move || {
            let colors = Ditto::colors();
            let ground = if lit {
                colors.secondary_container
            } else {
                Ditto::raised()
            };
            let mut stands = (item.modifier.clone())
                .fill_max_width()
                .background_with_shape(ground, shape);
            // The list has the keyboard for all its rows, but for a name being typed.
            if !typing {
                let own = item.key.clone();
                stands = pressable(
                    stands.focus_properties(FocusProperties::new().can_focus(false)),
                    Pressable::new(shape),
                    move || {
                        keys.request_focus();
                        on_pick.call(own.clone());
                    },
                );
            }
            let item = item.clone();
            row()
                .modifier(stands.height(Ditto::sizes().row).padding(Padding::new(
                    Dp(8.0),
                    Dp::ZERO,
                    Dp(4.0),
                    Dp::ZERO,
                )))
                .item_spacing(Dp(6.0))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    nested_cells(item.clone(), lit, keys, typing)
                        .on_open_optional(on_open)
                        .on_name_optional(on_name);
                });
        });
    })
    .modifier(deep);
}

/// What stands on a row, from its arrow to its buttons.
#[compost]
fn nested_cells<K: Clone + Eq + Hash + 'static>(
    item: NestedItem<K>,
    lit: bool,
    keys: FocusRequester,
    typing: bool,
    on_open: Option<CallbackWith<(K, bool)>>,
    on_name: Option<CallbackWith<(K, Option<String>)>>,
) {
    let colors = Ditto::colors();
    let ink = if lit {
        colors.on_secondary_container
    } else if item.faded {
        colors.on_surface_variant
    } else {
        colors.on_surface
    };
    if let Some(open) = item.open {
        let own = item.key.clone();
        row_arrow(open, item.name.clone(), move |open| {
            if let Some(on_open) = on_open {
                on_open.call((own.clone(), open));
            }
        });
    }
    if let Some(symbol) = item.icon {
        let quiet = if lit { ink } else { colors.on_surface_variant };
        icon(symbol)
            .modifier(if item.faded {
                Modifier::new().alpha(0.5)
            } else {
                Modifier::new()
            })
            .size(Ditto::sizes().small_icon)
            .tint(item.color.unwrap_or(quiet));
    }
    let wide = Modifier::new().weight(1.0);
    if typing {
        let own = item.key.clone();
        name_typing(
            item.name.clone(),
            move |name: Option<String>| {
                if let Some(on_name) = on_name {
                    on_name.call((own.clone(), name));
                }
            },
            move || keys.request_focus(),
        )
        .modifier(wide);
    } else {
        text(item.name.clone()).modifier(wide).color(ink);
    }
    if !item.wrong.is_empty() {
        let says = item.wrong.clone();
        tooltip(item.wrong.clone(), move || {
            icon(DittoIcons::WARNING)
                .label(says.clone())
                .size(Ditto::sizes().small_icon)
                .tint(Ditto::colors().warning);
        });
    }
    if let Some(actions) = &item.actions {
        actions.call(());
    }
}
