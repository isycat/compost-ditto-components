//! Things of one kind that are picked, switched, removed and put in order.

use std::{collections::HashMap, hash::Hash, rc::Rc};

use compost_ui::{
    AxisConstraint, ComputedData, Constraint, LayoutPolicy, LayoutResult, MeasurementError,
    PointerEventPass, Px, PxPosition, keyboard_modifiers,
    layout::{MeasureScope, layout},
    modifier::FocusModifierExt as _,
    winit::keyboard::ModifiersState,
};

use crate::{
    Handler, IconSize, MenuEntry, Moved, Shared, Takes, context_menu, icon_button,
    inline_edit::name_typing, keycaps, kit::*, looked_at, looking::looked_past, panel::unfolding,
    property_rows, reorder_list, switch, theme::SEMI_BOLD, tooltip, with_ink,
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
    /// Its settings, unfolding inside its own piece while it is picked, or as `open` says; the piece then starts with an
    /// arrow. Where they open in a [`one_off_panel`](crate::one_off_panel()) instead, leave this out.
    pub settings: Option<Handler>,
    /// More about it, in a tooltip.
    pub tip: String,
    /// Whether it can be picked. One that cannot, as for want of a model, is quiet and slanted; what else its row has still
    /// works.
    pub pickable: bool,
    /// Whether it is unfolded, where that is not for the picking to say: its arrow then tells the list's `on_open`, and shows
    /// or hides its `settings` or, for one that others lie in, those. With no `on_open` there is no arrow, and it stays as
    /// it is.
    pub open: Option<bool>,
    /// How many items it lies within: its piece stands in by as many steps.
    pub level: usize,
    /// What the icon's colour says, as a kind's; no theme changes that.
    pub color: Option<Color>,
    /// The keys that are its name, drawn as such; `name` is then what a screen reader and its buttons say.
    pub keys: Vec<String>,
    /// What its name says by the way it is written.
    pub look: NameLook,
    /// Its name in the face of code.
    pub mono: bool,
    /// Goes on its piece.
    pub modifier: Modifier,
    /// A small button of its own, before the eye and the cross.
    pub trail: Option<Handler>,
}

/// What the name of a [`ListItem`] says by the way it is written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NameLook {
    /// Nothing.
    #[default]
    Plain,
    /// Stands out among the others.
    Strong,
    /// Quiet and slanted, though it can be picked, as what comes from elsewhere.
    Inherited,
    /// Struck through, quiet and slanted, as what was taken out and can come back.
    Removed,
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
            tip: String::new(),
            pickable: true,
            open: None,
            level: 0,
            color: None,
            keys: Vec::new(),
            look: NameLook::Plain,
            mono: false,
            modifier: Modifier::new(),
            trail: None,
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

    /// More about it, in a tooltip.
    pub fn tip(mut self, tip: impl Into<String>) -> Self {
        self.tip = tip.into();
        self
    }

    /// Whether it can be picked.
    pub fn pickable(mut self, pickable: bool) -> Self {
        self.pickable = pickable;
        self
    }

    /// Whether it is unfolded, where that is not for the picking to say.
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// How many items it lies within.
    pub fn level(mut self, level: usize) -> Self {
        self.level = level;
        self
    }

    /// What the icon's colour says.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// The keys that are its name.
    pub fn keys(mut self, keys: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.keys = keys.into_iter().map(Into::into).collect();
        self
    }

    /// What its name says by the way it is written.
    pub fn look(mut self, look: NameLook) -> Self {
        self.look = look;
        self
    }

    /// Its name in the face of code.
    pub fn mono(mut self, mono: bool) -> Self {
        self.mono = mono;
        self
    }

    /// Goes on its piece.
    pub fn modifier(mut self, modifier: Modifier) -> Self {
        self.modifier = modifier;
        self
    }

    /// A small button of its own, before the eye and the cross.
    pub fn trail(mut self, draws: impl Fn() + 'static) -> Self {
        self.trail = Some(Handler::new(move |()| draws()));
        self
    }

    fn slanted(&self) -> bool {
        !self.pickable || matches!(self.look, NameLook::Inherited | NameLook::Removed)
    }

    fn name_style(&self) -> TextStyle {
        let types = Ditto::types();
        let style = if self.mono {
            TextStyle {
                font_size: Dp(types.body.font_size.0 * MONO),
                line_height: types.body.line_height,
                ..types.code
            }
        } else {
            types.body
        };
        if self.slanted() {
            TextStyle {
                italic: true,
                ..style
            }
        } else if self.look == NameLook::Strong {
            TextStyle {
                font_weight: SEMI_BOLD,
                ..style
            }
        } else {
            style
        }
    }
}

/// The face of code looks as large as the names beside it at this share of their size.
const MONO: f64 = 0.92;

/// # item_list
///
/// Things of one kind that are picked, switched, removed and put in order: modifiers, layers, bindings, targets.
///
/// Each is a piece on a ground of its own, 2 apart, and the picked one is lit. Its settings open in a one-off panel
/// beside the list, where they are many or need the view, or unfold in it, where they are a few rows; one list does one
/// of the two.
///
/// Where there is room they stand in as many equal columns as fit, read down and then across: 200 is enough for a piece of
/// one line, and 320 for one with a second line, a switch or buttons. Those put in order by hand or unfolding stay in one
/// column, and so do all with `one_column`.
///
/// Where a pick only shows something, a [`looking`](crate::looking()) round it ends that with a press on anything else.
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
/// - `on_open` — hears the arrow of an item that has an `open` of its own.
/// - `into_rows` — whether the middle third of a piece takes in what is dragged onto it.
/// - `takes` — what it does with things dragged to it from elsewhere in the window.
/// - `naming` — the one whose name is being typed where it stands, as the program says.
/// - `on_name` — hears the name it got, or none where it stays as it was.
/// - `one_column` — whether it stays in one column however wide it is, as where each piece says several things in line with
///   the others'.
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
    on_open: Option<CallbackWith<(K, bool)>>,
    into_rows: Option<bool>,
    takes: Option<Takes<K>>,
    naming: Option<K>,
    on_name: Option<CallbackWith<(K, Option<String>)>>,
    one_column: Option<bool>,
) {
    let picked = picked.same();
    let chosen = picked.iter().cloned().collect();
    pieces(items, chosen, move |key: K| {
        on_pick.call((picked.as_ref() != Some(&key)).then_some(key));
    })
    .modifier_optional(modifier)
    .on_switch_optional(on_switch)
    .on_hide_optional(on_hide)
    .on_remove_optional(on_remove)
    .on_move_optional(on_move)
    .refuses_optional(refuses)
    .menu_optional(menu)
    .on_open_optional(on_open)
    .into_rows_optional(into_rows)
    .takes_optional(takes)
    .naming_optional(naming)
    .on_name_optional(on_name)
    .one_column_optional(one_column);
}

/// # item_list_of_many
///
/// An [`item_list`] of which several can be chosen: a press chooses, Ctrl adds and Shift takes the run between, and all of
/// them are dragged together.
///
/// ## Parameters
///
/// - `items` — the things.
/// - `chosen` — those that are lit.
/// - `on_choose` — takes those that are chosen then.
/// - `modifier` — layout around it.
/// - `on_switch` — takes which is to be on or off.
/// - `on_hide` — takes which is to be hidden or shown.
/// - `on_remove` — removes one.
/// - `on_move` — puts the chosen ones in another place, by dragging.
/// - `refuses` — says why they cannot go somewhere, or none where they can.
/// - `menu` — what else can be done with one.
/// - `on_open` — hears the arrow of an item that has an `open` of its own.
/// - `into_rows` — whether the middle third of a piece takes in what is dragged onto it.
/// - `takes` — what it does with things dragged to it from elsewhere in the window.
/// - `naming` — the one whose name is being typed where it stands, as the program says.
/// - `on_name` — hears the name it got, or none where it stays as it was.
/// - `one_column` — whether it stays in one column however wide it is.
#[compost]
pub fn item_list_of_many<K: Clone + Eq + Hash + 'static>(
    items: Vec<ListItem<K>>,
    chosen: Vec<K>,
    on_choose: CallbackWith<Vec<K>>,
    modifier: Option<Modifier>,
    on_switch: Option<CallbackWith<(K, bool)>>,
    on_hide: Option<CallbackWith<(K, bool)>>,
    on_remove: Option<CallbackWith<K>>,
    on_move: Option<CallbackWith<Moved<K>>>,
    refuses: Option<CallbackWith<Moved<K>, Option<String>>>,
    menu: Option<CallbackWith<K, Vec<MenuEntry>>>,
    on_open: Option<CallbackWith<(K, bool)>>,
    into_rows: Option<bool>,
    takes: Option<Takes<K>>,
    naming: Option<K>,
    on_name: Option<CallbackWith<(K, Option<String>)>>,
    one_column: Option<bool>,
) {
    // The keys held as the pointer went down.
    let held = remember(|| None::<ModifiersState>);
    let from = remember(|| None::<K>);
    let order: Vec<(K, bool)> = (items.iter())
        .map(|item| (item.key.clone(), item.pickable))
        .collect();
    let lit = chosen.clone();
    let press = move |key: K| {
        let keys = held.get().unwrap_or_else(keyboard_modifiers);
        held.set(None);
        let adds = keys.control_key() || keys.super_key();
        let start = from.with(|from| {
            let from = from.as_ref()?;
            order.iter().position(|(one, _)| one == from)
        });
        let end = order.iter().position(|(one, _)| *one == key);
        if let (true, Some(start), Some(end)) = (keys.shift_key(), start, end) {
            let mut now = if adds { lit.clone() } else { Vec::new() };
            for (one, pickable) in &order[start.min(end)..=start.max(end)] {
                if *pickable && !now.contains(one) {
                    now.push(one.clone());
                }
            }
            on_choose.call(now);
            return;
        }
        from.set(Some(key.clone()));
        let mut now = if adds { lit.clone() } else { Vec::new() };
        if adds && now.contains(&key) {
            now.retain(|one| *one != key);
        } else {
            now.push(key);
        }
        on_choose.call(now);
    };
    let lit = chosen.clone();
    let offers = move |key: K| {
        // The menu speaks of what is chosen, so a right press outside it chooses first.
        if !lit.contains(&key) {
            on_choose.call(vec![key.clone()]);
        }
        menu.map_or_else(Vec::new, |menu| menu.call(key))
    };
    let listens = modifier
        .unwrap_or_default()
        .pointer_input_once(move |mut scope| async move {
            loop {
                let event = scope.await_pointer_event(PointerEventPass::Initial).await;
                if event.is_cancelled() {
                    return;
                }
                if event.is_press() {
                    held.set(Some(event.key_modifiers));
                } else if event.is_exit() {
                    held.set_if_changed(None);
                }
            }
        });
    pieces(items, chosen, press)
        .modifier(listens)
        .on_switch_optional(on_switch)
        .on_hide_optional(on_hide)
        .on_remove_optional(on_remove)
        .on_move_optional(on_move)
        .refuses_optional(refuses)
        .menu(offers)
        .on_open_optional(on_open)
        .into_rows_optional(into_rows)
        .takes_optional(takes)
        .naming_optional(naming)
        .on_name_optional(on_name)
        .one_column_optional(one_column);
}

#[compost]
fn pieces<K: Clone + Eq + Hash + 'static>(
    items: Vec<ListItem<K>>,
    chosen: Vec<K>,
    on_press: CallbackWith<K>,
    modifier: Option<Modifier>,
    on_switch: Option<CallbackWith<(K, bool)>>,
    on_hide: Option<CallbackWith<(K, bool)>>,
    on_remove: Option<CallbackWith<K>>,
    on_move: Option<CallbackWith<Moved<K>>>,
    refuses: Option<CallbackWith<Moved<K>, Option<String>>>,
    menu: Option<CallbackWith<K, Vec<MenuEntry>>>,
    on_open: Option<CallbackWith<(K, bool)>>,
    into_rows: Option<bool>,
    takes: Option<Takes<K>>,
    naming: Option<K>,
    on_name: Option<CallbackWith<(K, Option<String>)>>,
    one_column: Option<bool>,
) {
    let modifier = modifier.unwrap_or_default();
    let step = Ditto::sizes().indent.0;
    let rows: Vec<K> = items.iter().map(|item| item.key.clone()).collect();
    let count = items.len();
    let plain =
        |item: &ListItem<K>| item.settings.is_none() && item.open.is_none() && item.level == 0;
    let in_columns = !one_column.unwrap_or(false)
        && on_move.is_none()
        && takes.is_none()
        && count > 1
        && items.iter().all(plain);
    let large = on_remove.is_some()
        || items.iter().any(|item| {
            !item.about.is_empty()
                || item.on.is_some()
                || item.hidden.is_some()
                || item.trail.is_some()
                || item.field.is_some()
        });
    let items: Rc<[ListItem<K>]> = items.into();
    let places: HashMap<K, usize> = (rows.iter().cloned()).zip(0..).collect();
    let (levels, rested, spots) = (items.clone(), items.clone(), Rc::new(places));
    let lit_ones = chosen.clone();
    let draw = CallbackWith::new(move |(at, first, last): (usize, bool, bool)| {
        let item = items[at].clone();
        let own = item.key.clone();
        let lit = lit_ones.contains(&own);
        let shape = piece_shape(first, last, lit);
        let (named, opened, now) = (own.clone(), own.clone(), item.open == Some(true));
        let opens = on_open.filter(|_| item.open.is_some());
        let types = on_name.filter(|_| naming.as_ref() == Some(&own));
        let arrow = opens.map(|opens| Callback::new(move || opens.call((opened.clone(), !now))));
        let typed = types.map(|types| {
            CallbackWith::new(move |name: Option<String>| types.call((named.clone(), name)))
        });
        piece(item, shape, lit, !lit_ones.is_empty(), move || {
            on_press.call(own.clone())
        })
        .on_switch_optional(on_switch)
        .on_hide_optional(on_hide)
        .on_remove_optional(on_remove)
        .on_open_optional(arrow)
        .on_name_optional(typed)
        .menu_optional(menu);
    });
    if in_columns {
        let least = Dp(if large { 320.0 } else { 200.0 });
        columns(rows, least, draw).modifier(modifier);
        return;
    }
    let at = spots.clone();
    reorder_list(rows, move |row: K| {
        if let Some(&at) = at.get(&row) {
            draw.call((at, at == 0, at + 1 == count));
        }
    })
    .modifier(modifier)
    .chosen(chosen)
    .gap(BETWEEN)
    .indent({
        let spots = spots.clone();
        move |row: K| Dp(step * spots.get(&row).map_or(0, |at| levels[*at].level) as f64)
    })
    .into_rows_optional(into_rows)
    .on_move_optional(on_move)
    .refuses_optional(refuses)
    .on_rest(move |row: K| {
        let folded = spots
            .get(&row)
            .is_some_and(|at| rested[*at].open == Some(false));
        if let Some(on_open) = on_open.filter(|_| folded) {
            on_open.call((row, true));
        }
    })
    .takes_optional(takes);
}

/// Pieces in as many equal columns as have `least` each, 16 apart, read down and then across; each is told its place and
/// whether it is its column's first or last.
#[compost]
fn columns<K: Clone + Eq + Hash + 'static>(
    rows: Vec<K>,
    least: Dp,
    piece: CallbackWith<(usize, bool, bool)>,
    modifier: Option<Modifier>,
) {
    let count = rows.len();
    let columns = remember(|| 1_usize);
    let starts = column_starts(count, columns.get().min(count));
    layout(Columns { least, columns })
        .modifier(modifier.unwrap_or_default().fill_max_width())
        .child(move || {
            for (at, row) in rows.iter().enumerate() {
                let first = starts.contains(&at);
                let last = at + 1 == count || starts.contains(&(at + 1));
                key(row.clone(), || {
                    boxed()
                        .propagate_min_constraints(true)
                        .children(move || piece.call((at, first, last)));
                });
            }
        });
}

#[derive(Clone, PartialEq)]
struct Columns {
    least: Dp,
    columns: State<usize>,
}

impl LayoutPolicy for Columns {
    fn measure(&self, scope: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
        let given = scope.parent_constraint();
        let (across, down) = (given.width(), given.height());
        let children = scope.children();
        let count = children.len();
        let (apart, between) = (APART.to_px().0, BETWEEN.to_px().0);
        let (fit, room) = if let Some(most) = across.max {
            let step = Dp(self.least.0 + APART.0).to_px().0;
            let fit = ((most.0 + apart) / step.max(1)).clamp(1, count.max(1) as i32);
            (fit as usize, most.0)
        } else {
            let mut widest = 0;
            for child in &children {
                widest = widest.max(child.max_intrinsic_width(scope, None)?.0);
            }
            (1, widest)
        };
        if !scope.is_intrinsic() {
            self.columns.set_if_changed(fit);
        }
        let wide = (room - apart * (fit as i32 - 1)) / fit as i32;
        let within = Constraint::new(AxisConstraint::exact(Px(wide)), AxisConstraint::NONE);
        let starts = column_starts(count, fit);
        let (mut column, mut y, mut high) = (-1, 0, 0);
        let mut places = Vec::with_capacity(count);
        for (at, child) in children.iter().enumerate() {
            if starts.contains(&at) {
                column += 1;
                y = 0;
            }
            let size = child.measure(scope, &within)?.size();
            places.push((*child, PxPosition::new(Px(column * (wide + apart)), Px(y))));
            high = high.max(y + size.height.0);
            y += size.height.0 + between;
        }
        let mut result = LayoutResult::new(ComputedData {
            width: Px(room),
            height: down.clamp(Px(high)),
        });
        for (child, place) in places {
            result.place_child(child, place);
        }
        Ok(result)
    }
}

/// The first of each of `columns` of `count` pieces, the earlier columns one longer where they don't come out even.
pub(crate) fn column_starts(count: usize, columns: usize) -> Vec<usize> {
    let (each, over) = (count / columns.max(1), count % columns.max(1));
    (0..columns).map(|at| at * each + at.min(over)).collect()
}

/// Between two columns of pieces.
const APART: Dp = Dp(16.0);
/// Between two pieces in one.
const BETWEEN: Dp = Dp(2.0);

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
    /// Whether one of the list is picked, which another then takes the place of.
    turns: bool,
    on_pick: Callback,
    on_switch: Option<CallbackWith<(K, bool)>>,
    on_hide: Option<CallbackWith<(K, bool)>>,
    on_remove: Option<CallbackWith<K>>,
    on_open: Option<Callback>,
    /// Given while its name is being typed.
    on_name: Option<CallbackWith<Option<String>>>,
    menu: Option<CallbackWith<K, Vec<MenuEntry>>>,
) {
    let keys = remember(FocusRequester::new).get();
    let returns = remember(|| false);
    let typing = on_name.is_some();
    launch(typing, async move {
        // The piece takes the keyboard once it can be pressed again.
        if !typing && returns.get() {
            keys.request_focus();
        }
        returns.set_if_changed(false);
    });
    let of = item.key.clone();
    let entries = move || menu.map_or_else(Vec::new, |menu| menu.call(of.clone()));
    let depth = Dp(Ditto::sizes().indent.0 * item.level as f64);
    context_menu(entries, move || {
        let ground = if lit {
            Ditto::colors().secondary_container
        } else {
            Ditto::raised()
        };
        let item = item.clone();
        let mut stands = item.modifier.clone().fill_max_width();
        if lit {
            stands = looked_at(stands);
        }
        let stands = stands.background_with_shape(ground, shape);
        let open = item.open.unwrap_or(item.settings.is_some() && lit);
        let arrow = on_open.is_some() || item.open.is_none() && item.settings.is_some();
        column().modifier(stands).children(move || {
            let row_of = item.clone();
            tooltip(item.tip.clone(), move || {
                let row_of = row_of.clone();
                let mut place = Modifier::new().fill_max_width().focus_requester(keys);
                if row_of.pickable && !typing {
                    place = pressable(place, Pressable::new(shape), on_pick);
                }
                if turns && !lit && row_of.pickable {
                    place = looked_at(place);
                }
                let ended =
                    row_of.hidden.is_some() || on_remove.is_some() || row_of.trail.is_some();
                let start = Dp(if arrow { 6.0 } else { 12.0 });
                let end = Dp(if ended { 6.0 } else { 12.0 });
                row()
                    .modifier(
                        place
                            .size_in(None, None, Some(Ditto::sizes().item), None)
                            .padding(Padding::new(start, Dp::ZERO, end, Dp::ZERO)),
                    )
                    .item_spacing(Dp(6.0))
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .children(move || {
                        if arrow {
                            piece_arrow(open, row_of.name.clone(), lit).on_open_optional(on_open);
                        }
                        piece_row(row_of.clone(), lit, returns)
                            .on_switch_optional(on_switch)
                            .on_hide_optional(on_hide)
                            .on_remove_optional(on_remove)
                            .on_name_optional(on_name);
                    });
            });
            if let Some(settings) = item.settings.clone() {
                unfolding(open, move || {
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
    })
    .modifier(Modifier::new().padding(Padding::new(depth, Dp::ZERO, Dp::ZERO, Dp::ZERO)));
}

fn quiet_on(lit: bool) -> Color {
    if lit {
        Ditto::colors().on_secondary_container
    } else {
        Ditto::colors().on_surface_variant
    }
}

/// Unfolds a piece. One that only the picking unfolds is pressed with its piece.
#[compost]
fn piece_arrow(open: bool, name: String, lit: bool, on_open: Option<Callback>) {
    let mut place = Modifier::new().size(Dp(14.0), Dp(14.0));
    if let Some(on_open) = on_open {
        place = pressable(place, Pressable::new(Shape::CAPSULE), on_open);
    }
    let symbol = if open {
        DittoIcons::KEYBOARD_ARROW_DOWN
    } else {
        DittoIcons::KEYBOARD_ARROW_RIGHT
    };
    let says = on_open.map(|_| {
        if open {
            Ditto::words().fold_named(&name)
        } else {
            Ditto::words().unfold(&name)
        }
    });
    boxed()
        .modifier(place)
        .alignment(Alignment::Center)
        .children(move || {
            icon(symbol)
                .label_optional(says.clone())
                .size(Dp(14.0))
                .tint(quiet_on(lit));
        });
}

#[compost]
fn piece_row<K: Clone + Eq + Hash + 'static>(
    item: ListItem<K>,
    lit: bool,
    returns: State<bool>,
    on_switch: Option<CallbackWith<(K, bool)>>,
    on_hide: Option<CallbackWith<(K, bool)>>,
    on_remove: Option<CallbackWith<K>>,
    on_name: Option<CallbackWith<Option<String>>>,
) {
    let own = |place: Modifier| if lit { place } else { looked_past(place) };
    match (&item.picture, item.icon) {
        (Some(picture), _) => picture.call(()),
        (None, Some(symbol)) => {
            icon(symbol)
                .size(Ditto::sizes().small_icon)
                .tint(item.color.unwrap_or_else(|| quiet_on(lit)));
        }
        _ => {}
    }
    let of = item.clone();
    let named = move |place: Modifier| {
        let Some(on_name) = on_name else {
            piece_name(of.clone(), lit);
            return;
        };
        let style = of.name_style();
        name_typing(of.name.clone(), on_name, move || returns.set(true))
            .modifier(place)
            .style(style);
    };
    if item.field.is_none() && item.about.is_empty() {
        let item = item.clone();
        row()
            .modifier(Modifier::new().weight(1.0))
            .item_spacing(Dp(6.0))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .children(move || {
                // The name takes what it needs, and a long value gives way.
                named(Modifier::new().weight(1.0));
                if !item.value.is_empty() && on_name.is_none() {
                    let item = item.clone();
                    boxed()
                        .modifier(Modifier::new().weight(1.0))
                        .alignment(Alignment::CenterEnd)
                        .children(move || piece_value(item.clone()));
                }
            });
    } else {
        let about = item.about.clone();
        let share = if item.field.is_some() { 0.4 } else { 1.0 };
        column()
            .modifier(Modifier::new().weight(share))
            .children(move || {
                named(Modifier::new());
                if !about.is_empty() {
                    let below = Padding::new(Dp::ZERO, Dp::ZERO, Dp::ZERO, Dp(6.0));
                    text(about.clone())
                        .modifier(Modifier::new().padding(below))
                        .style(Ditto::types().caption)
                        .color(quiet_on(lit))
                        .lines(2);
                }
            });
        if let Some(field) = item.field.clone() {
            row()
                .modifier(own(Modifier::new().weight(0.6)))
                .item_spacing(Dp(6.0))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || on_piece(lit, || field.call(())));
        }
        if !item.value.is_empty() {
            piece_value(item.clone());
        }
    }
    if item.on.is_none() && item.hidden.is_none() && item.trail.is_none() && on_remove.is_none() {
        return;
    }
    row()
        .modifier(own(Modifier::new()))
        .item_spacing(Dp(6.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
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
            if let Some(trail) = &item.trail {
                trail.call(());
            }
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

#[compost]
fn piece_name<K: Clone + PartialEq + 'static>(item: ListItem<K>, lit: bool) {
    if !item.keys.is_empty() {
        let named = SemanticsArgs {
            merge_descendants: true,
            ..SemanticsArgs::labelled(item.name.clone())
        };
        keycaps(item.keys.clone()).modifier(Modifier::new().semantics(named));
        return;
    }
    let colors = Ditto::colors();
    let off = item.on == Some(false) || item.hidden == Some(true) || item.slanted();
    let ink = if off {
        colors.on_surface_variant
    } else if lit {
        colors.on_secondary_container
    } else {
        colors.on_surface
    };
    text(item.name.clone())
        .style(item.name_style())
        .color(ink)
        .strikethrough(item.look == NameLook::Removed);
}

#[compost]
fn piece_value<K: Clone + PartialEq + 'static>(item: ListItem<K>) {
    text(item.value.clone())
        .style(TextStyle {
            italic: item.slanted(),
            ..Ditto::types().caption
        })
        .color(Ditto::colors().on_surface_variant);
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
