//! Things with several short facts each, picked whole.

use std::{cell::Cell, cmp::Ordering, collections::HashSet, hash::Hash, rc::Rc};

use compost_components::{
    boxed::box_with_constraints,
    canvas::{CanvasPaint, DrawScope},
    md3::{
        lazy_list::{LazyListState, lazy_column, remember_lazy_list_state},
        scrollable::ScrollBarBehavior,
    },
};
use compost_ui::{
    Constraint, DownRequirement, MOUSE_POINTER_ID, PointerEventPass, PressKeyEventType, PxPosition,
    modifier::FocusModifierExt as _,
};

use crate::{
    MenuEntry, TableColumn, context_menu,
    file_browser::compare_names,
    item_list::piece_shape,
    kit::*,
    middle_scroll,
    panel::fold_arrow,
    press::DOUBLE_TAP,
    scrollbar,
    table::{Kept, aligned},
    theme::SEMI_BOLD,
};

/// Rows of a [`grouped_tabular_list`] under a name of their own, which folds them away.
#[derive(Clone, Debug, PartialEq)]
pub struct TabularGroup<T> {
    /// What the group is called.
    pub name: String,
    /// What it holds.
    pub rows: Vec<T>,
}

impl<T> TabularGroup<T> {
    /// The `rows` under `name`.
    pub fn new(name: impl Into<String>, rows: Vec<T>) -> Self {
        Self {
            name: name.into(),
            rows,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Sorting {
    sorted_by: Option<String>,
    descending: bool,
    folded: HashSet<String>,
}

/// How a [`tabular_list`] is sorted, and which of its groups are folded away, by name.
#[derive(Clone, Copy, PartialEq)]
pub struct TabularState(State<Sorting>);

impl TabularState {
    /// Keeps it for as long as what calls this stands: in the rows' own order, with nothing folded.
    pub fn remember() -> Self {
        Self(remember(Sorting::default))
    }

    /// Keeps it, sorted by a column at first, with the groups named folded away.
    pub fn remember_sorted(sorted_by: Option<&str>, descending: bool, folded: &[&str]) -> Self {
        Self(remember(|| Sorting {
            sorted_by: sorted_by.map(str::to_owned),
            descending,
            folded: folded.iter().map(|&name| name.to_owned()).collect(),
        }))
    }

    /// The column it is sorted by, or none in the rows' own order.
    pub fn sorted_by(self) -> Option<String> {
        self.0.with(|now| now.sorted_by.clone())
    }

    /// Whether the last comes first.
    pub fn descending(self) -> bool {
        self.0.with(|now| now.descending)
    }

    /// Sorts it by `column`, or not at all.
    pub fn sort(self, column: Option<String>, descending: bool) {
        self.0.with_mut(|now| {
            now.sorted_by = column;
            now.descending = descending;
        });
    }

    /// The names of the groups folded away.
    pub fn folded(self) -> HashSet<String> {
        self.0.with(|now| now.folded.clone())
    }

    /// Folds the groups named away, and no other.
    pub fn fold(self, folded: HashSet<String>) {
        self.0.with_mut(|now| now.folded = folded);
    }

    /// A press on a column's name: sorts by it, and turned round where it is sorted by it already.
    pub fn press(self, column: &str) {
        self.0.with_mut(|now| {
            now.descending = now.sorted_by.as_deref() == Some(column) && !now.descending;
            now.sorted_by = Some(column.to_owned());
        });
    }

    fn sorted<T: Clone>(self, rows: &[T], columns: &[TableColumn<T>]) -> Vec<T> {
        let mut rows = rows.to_vec();
        let now = self.0.get();
        let on = (columns.iter()).find(|column| Some(&column.key) == now.sorted_by.as_ref());
        let Some(on) = on else { return rows };
        // C2 before C12, as files are.
        let by = |one: &T, other: &T| -> Ordering {
            if on.numeric || on.order.is_some() {
                on.compare(one, other)
            } else {
                compare_names(&(on.text)(one), &(on.text)(other))
            }
        };
        rows.sort_by(|one, other| {
            if now.descending {
                by(other, one)
            } else {
                by(one, other)
            }
        });
        rows
    }
}

/// # tabular_list
///
/// Things of one kind with several short facts each, a row for every one: the parts of a board, the files of a directory.
///
/// A press picks the whole row, Ctrl adds one, Shift takes all up to it, and a drag begun beside the rows takes those it
/// touches. A press on a column's name sorts by it, and again turns it round. Up and Down, Home and End move through it,
/// with Shift taking all on the way, and Enter or a second press is `on_enter`.
///
/// The first of the `columns` is the one the thing is known by. A row that isn't `pickable` is dimmed. Where a press is to
/// pick a cell it is a [`table`](crate::table()), and where there are no columns an [`item_list`](crate::item_list()). It
/// fills its room.
///
/// ## Parameters
///
/// - `rows` — the things.
/// - `columns` — what is said of them.
/// - `key` — what tells one from another.
/// - `picked` — those that are lit.
/// - `on_pick` — takes those to be picked instead.
/// - `modifier` — layout around it.
/// - `state` — how it is sorted, its own unless given one.
/// - `on_enter` — opens a row, on Enter or a second press.
/// - `pickable` — whether a row can be picked, as all can unless this says otherwise.
/// - `menu` — what can be done with a row.
/// - `list` — what its rows scroll by, its own unless given one.
#[compost]
pub fn tabular_list<T: Clone + PartialEq + 'static, K: Clone + Eq + Hash + 'static>(
    rows: Vec<T>,
    columns: Vec<TableColumn<T>>,
    key: CallbackWith<T, K>,
    picked: HashSet<K>,
    on_pick: CallbackWith<HashSet<K>>,
    modifier: Option<Modifier>,
    state: Option<TabularState>,
    on_enter: Option<CallbackWith<T>>,
    pickable: Option<CallbackWith<T, bool>>,
    menu: Option<CallbackWith<T, Vec<MenuEntry>>>,
    list: Option<LazyListState>,
) {
    let groups = vec![TabularGroup::new("", rows)];
    tabular(groups, false, columns, key, picked, on_pick)
        .modifier_optional(modifier)
        .state_optional(state)
        .on_enter_optional(on_enter)
        .pickable_optional(pickable)
        .menu_optional(menu)
        .list_optional(list);
}

/// # grouped_tabular_list
///
/// A [`tabular_list`] in groups, each a list of its own under its name and how many it holds, which a press there folds
/// away.
///
/// ## Parameters
///
/// - `groups` — the things, by group.
/// - `columns` — what is said of them.
/// - `key` — what tells one from another.
/// - `picked` — those that are lit.
/// - `on_pick` — takes those to be picked instead.
/// - `modifier` — layout around it.
/// - `state` — how it is sorted and what is folded away, its own unless given one.
/// - `on_enter` — opens a row, on Enter or a second press.
/// - `pickable` — whether a row can be picked, as all can unless this says otherwise.
/// - `menu` — what can be done with a row.
/// - `list` — what its rows scroll by, its own unless given one.
#[compost]
pub fn grouped_tabular_list<T: Clone + PartialEq + 'static, K: Clone + Eq + Hash + 'static>(
    groups: Vec<TabularGroup<T>>,
    columns: Vec<TableColumn<T>>,
    key: CallbackWith<T, K>,
    picked: HashSet<K>,
    on_pick: CallbackWith<HashSet<K>>,
    modifier: Option<Modifier>,
    state: Option<TabularState>,
    on_enter: Option<CallbackWith<T>>,
    pickable: Option<CallbackWith<T, bool>>,
    menu: Option<CallbackWith<T, Vec<MenuEntry>>>,
    list: Option<LazyListState>,
) {
    tabular(groups, true, columns, key, picked, on_pick)
        .modifier_optional(modifier)
        .state_optional(state)
        .on_enter_optional(on_enter)
        .pickable_optional(pickable)
        .menu_optional(menu)
        .list_optional(list);
}

/// What stands on one line of the list: a group's name with how many it holds, or one of its rows with whether it is the
/// first or last of them.
#[derive(Clone, PartialEq)]
enum Line<T, K> {
    Group(String, usize),
    Row {
        row: T,
        key: K,
        first: bool,
        last: bool,
        pickable: bool,
    },
}

/// What tells a line from the others.
#[derive(Clone, PartialEq, Eq, Hash)]
enum LineKey<K> {
    Group(String),
    Row(K),
}

impl<T, K: PartialEq> Line<T, K> {
    fn is(&self, own: &K) -> bool {
        matches!(self, Self::Row { key, .. } if key == own)
    }

    /// Its row, where that can be picked.
    fn taken(&self) -> Option<&K> {
        match self {
            Self::Row { key, pickable, .. } if *pickable => Some(key),
            _ => None,
        }
    }
}

/// How the rows are gone about.
struct Going<T: 'static, K: Eq + Hash + 'static> {
    lines: State<Rc<[Line<T, K>]>>,
    picked: State<HashSet<K>>,
    cursor: State<Option<K>>,
    from: State<Option<K>>,
    keys: State<FocusRequester>,
    on_pick: CallbackWith<HashSet<K>>,
    on_enter: Option<CallbackWith<T>>,
}

impl<T, K: Eq + Hash> Clone for Going<T, K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T, K: Eq + Hash> Copy for Going<T, K> {}

impl<T, K: Eq + Hash> PartialEq for Going<T, K> {
    fn eq(&self, other: &Self) -> bool {
        self.lines == other.lines
            && self.on_pick == other.on_pick
            && self.on_enter == other.on_enter
    }
}

impl<T: Clone + 'static, K: Clone + Eq + Hash + 'static> Going<T, K> {
    /// The rows that can be picked.
    fn shown(self) -> Vec<K> {
        (self.lines).with(|lines| lines.iter().filter_map(Line::taken).cloned().collect())
    }

    fn go(self, to: usize, extends: bool) {
        let shown = self.shown();
        let to = to.min(shown.len().saturating_sub(1));
        let Some(key) = shown.get(to) else { return };
        self.cursor.set_if_changed(Some(key.clone()));
        let from = self.from.get().filter(|_| extends);
        let start = from.and_then(|from| shown.iter().position(|one| *one == from));
        if let Some(start) = start {
            let run = &shown[start.min(to)..=start.max(to)];
            self.on_pick.call(run.iter().cloned().collect());
        } else {
            self.from.set(Some(key.clone()));
            self.on_pick.call(HashSet::from([key.clone()]));
        }
    }

    fn press(self, own: K, adds: bool, runs: bool) {
        self.keys.get().request_focus();
        if adds {
            self.cursor.set(Some(own.clone()));
            self.from.set(Some(own.clone()));
            let mut picked = self.picked.get();
            if !picked.remove(&own) {
                picked.insert(own);
            }
            self.on_pick.call(picked);
        } else if let Some(at) = self.shown().iter().position(|one| *one == own) {
            self.go(at, runs);
        }
    }

    /// Opens the row of `own`.
    fn enter(self, own: &K) -> bool {
        let row = self.lines.with(|lines| {
            lines.iter().find_map(|line| match line {
                Line::Row { row, key, .. } if key == own => Some(row.clone()),
                _ => None,
            })
        });
        let found = row.is_some();
        if let (Some(row), Some(on_enter)) = (row, self.on_enter) {
            on_enter.call(row);
        }
        found
    }

    fn hears(self, event: &KeyEvent) -> bool {
        let shown = self.shown();
        if !event.is_key_down() || shown.is_empty() {
            return false;
        }
        let cursor = self.cursor.get();
        let now = shown.iter().position(|one| Some(one) == cursor.as_ref());
        let runs = event.is_shift_pressed();
        match (event.named(), event.character()) {
            (Some(NamedKey::ArrowDown), _) => self.go(now.map_or(0, |now| now + 1), runs),
            (Some(NamedKey::ArrowUp), _) => {
                self.go(now.map_or(0, |now| now.saturating_sub(1)), runs);
            }
            (Some(NamedKey::Home), _) => self.go(0, runs),
            (Some(NamedKey::End), _) => self.go(usize::MAX, runs),
            (_, Some('a' | 'A')) if event.is_ctrl_pressed() || event.is_meta_pressed() => {
                self.on_pick.call(shown.into_iter().collect());
            }
            (Some(NamedKey::Enter), _) => {
                return now.is_some_and(|now| self.enter(&shown[now]));
            }
            _ => return false,
        }
        true
    }
}

#[compost]
fn tabular<T: Clone + PartialEq + 'static, K: Clone + Eq + Hash + 'static>(
    groups: Vec<TabularGroup<T>>,
    named: bool,
    columns: Vec<TableColumn<T>>,
    key: CallbackWith<T, K>,
    picked: HashSet<K>,
    on_pick: CallbackWith<HashSet<K>>,
    modifier: Option<Modifier>,
    state: Option<TabularState>,
    on_enter: Option<CallbackWith<T>>,
    pickable: Option<CallbackWith<T, bool>>,
    menu: Option<CallbackWith<T, Vec<MenuEntry>>>,
    list: Option<LazyListState>,
) {
    let own = TabularState::remember();
    let state = state.unwrap_or(own);
    let own = remember_lazy_list_state();
    let list = list.unwrap_or(own);
    let columns: Rc<[TableColumn<T>]> = columns.into();
    let folded = state.folded();
    let mut lines = Vec::new();
    for group in &groups {
        if named {
            lines.push(Line::Group(group.name.clone(), group.rows.len()));
            if folded.contains(&group.name) {
                continue;
            }
        }
        let count = group.rows.len();
        let rows = state.sorted(&group.rows, &columns).into_iter().enumerate();
        lines.extend(rows.map(|(at, row)| Line::Row {
            key: key.call(row.clone()),
            first: at == 0,
            last: at + 1 == count,
            pickable: pickable.is_none_or(|pickable| pickable.call(row.clone())),
            row,
        }));
    }
    let lines: Rc<[Line<T, K>]> = lines.into();
    let going = Going {
        lines: remember(|| lines.clone()),
        picked: remember(|| picked.clone()),
        cursor: remember(|| None),
        from: remember(|| None),
        keys: remember(FocusRequester::new),
        on_pick,
        on_enter,
    };
    going.lines.set_if_changed(lines);
    going.picked.set_if_changed(picked);
    let cursor = going.cursor.get();
    launch(cursor.clone(), async move {
        let Some(cursor) = cursor else { return };
        let line = (going.lines).with(|lines| lines.iter().position(|line| line.is(&cursor)));
        if let Some(line) = line {
            keep_seen(list, line);
        }
    });
    let source = remember(InteractionState::new);
    box_with_constraints(move |given: Constraint| {
        // Given its height, it has room under its rows to begin a drag in.
        let fills = Some(given.height.min) == given.height.max;
        let room = given.width.max.map_or(480.0, |most| Dp::from(most).0);
        let laid = Kept::default().laid(&columns, room - ROW_SIDE.0 * 2.0 + ROW_GAP.0);
        let laid: Laid<T> = laid.into();
        let stands = Modifier::new()
            .fill_max_width()
            .focus_requester(going.keys.get())
            .on_key_event(move |event| going.hears(event))
            .focusable();
        column().modifier(stands).children(move || {
            let names = laid.clone();
            tabular_head(move || {
                for (column, wide) in names.iter() {
                    let own = column.key.clone();
                    let sorted = state.sorted_by().as_ref() == Some(&own);
                    let name = column.name.clone();
                    compost_ui::key(own.clone(), || {
                        tabular_name(name, sorted, state.descending(), move || state.press(&own))
                            .modifier(Modifier::new().width(Dp(*wide - ROW_GAP.0)))
                            .end(column.numeric);
                    });
                }
            });
            let laid = laid.clone();
            let stands = Modifier::new().weight_with_fill(1.0, fills);
            boxed()
                .modifier(stands.hoverable(source, true))
                .children(move || {
                    tabular_rows(going, laid.clone(), named, fills, state, list)
                        .menu_optional(menu);
                    boxed()
                        .modifier(Modifier::new().match_parent_size())
                        .alignment(Alignment::TopEnd)
                        .children(move || {
                            scrollbar(list).pointed(source.with(InteractionState::is_hovered));
                        });
                });
        });
    })
    .modifier(modifier.unwrap_or_default());
}

type Laid<T> = Rc<[(TableColumn<T>, f64)]>;

#[compost]
fn tabular_rows<T: Clone + PartialEq + 'static, K: Clone + Eq + Hash + 'static>(
    going: Going<T, K>,
    laid: Laid<T>,
    named: bool,
    fills: bool,
    state: TabularState,
    list: LazyListState,
    menu: Option<CallbackWith<T, Vec<MenuEntry>>>,
) {
    let lines = going.lines.get();
    let before = remember(HashSet::<K>::new);
    let mut stands = Modifier::new().fill_max_width();
    if fills {
        stands = stands.fill_max_height();
    }
    let stands = picks_by_drag(
        middle_scroll(stands, list),
        list,
        move |at: usize| {
            going.lines.with(|lines| {
                (lines.get(at)).is_some_and(|line| named || matches!(line, Line::Row { .. }))
            })
        },
        move |adds: bool| {
            going.keys.get().request_focus();
            before.set(if adds {
                going.picked.get()
            } else {
                HashSet::new()
            });
            going.on_pick.call(before.get());
        },
        move |touched: Vec<usize>| {
            let mut picked = before.get();
            going.lines.with(|lines| {
                let touched = touched.iter().filter_map(|&at| lines.get(at));
                picked.extend(touched.filter_map(Line::taken).cloned());
            });
            going.on_pick.call(picked);
        },
    );
    let keyed = lines.clone();
    lazy_column()
        .modifier(stands)
        .state(list)
        .scrollbar_behavior(ScrollBarBehavior::Hidden)
        .item_spacing(Dp(2.0))
        .items_with_key(
            lines.len(),
            move |at| match &keyed[at] {
                Line::Group(name, _) => LineKey::Group(name.clone()),
                Line::Row { key, .. } => LineKey::Row(key.clone()),
            },
            move |at| match lines[at].clone() {
                Line::Group(name, count) => {
                    let folded = state.0.with(|now| now.folded.contains(&name));
                    let own = name.clone();
                    group_name(name, count, folded, move || {
                        state.0.with_mut(|now| {
                            if !now.folded.remove(&own) {
                                now.folded.insert(own.clone());
                            }
                        });
                    });
                }
                Line::Row {
                    row,
                    key,
                    first,
                    last,
                    pickable,
                } => {
                    let (own, laid) = (key.clone(), laid.clone());
                    let of = row.clone();
                    let entries = move || menu.map_or_else(Vec::new, |menu| menu.call(of.clone()));
                    context_menu(entries, move || {
                        let (row, laid) = (row.clone(), laid.clone());
                        let (presses, enters) = (own.clone(), own.clone());
                        let picked = going.picked.with(|picked| picked.contains(&own));
                        let cursor = going.cursor.with(|cursor| cursor.as_ref() == Some(&own));
                        tabular_row(
                            picked,
                            cursor,
                            [first, last],
                            pickable,
                            move |(adds, runs)| going.press(presses.clone(), adds, runs),
                            move || {
                                going.enter(&enters);
                            },
                            move |(ink, quiet): (Color, Color)| {
                                for (nth, (column, wide)) in laid.iter().enumerate() {
                                    let color = if nth == 0 { ink } else { quiet };
                                    compost_ui::key(column.key.clone(), || {
                                        fact(row.clone(), column.clone(), *wide, color);
                                    });
                                }
                            },
                        );
                    });
                }
            },
        );
}

#[compost]
fn fact<T: Clone + PartialEq + 'static>(of: T, column: TableColumn<T>, wide: f64, color: Color) {
    row()
        .modifier(Modifier::new().width(Dp(wide - ROW_GAP.0)))
        .main_axis_alignment(aligned(column.numeric))
        .item_spacing(Dp(8.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            if let Some(symbol) = column.icon.as_ref().and_then(|icon| icon(&of)) {
                icon(symbol).size(Ditto::sizes().small_icon).tint(color);
            }
            text((column.text)(&of))
                .modifier(Modifier::new().weight_with_fill(1.0, false))
                .style(TextStyle {
                    font_features: Some("tnum"),
                    ..Ditto::types().body
                })
                .color(color);
        });
}

#[compost]
fn group_name(name: String, count: usize, folded: bool, on_fold: Callback) {
    let said = if folded {
        Ditto::words().unfold(&name)
    } else {
        Ditto::words().fold_named(&name)
    };
    let tall = Dp(if Ditto::touch() { 48.0 } else { 32.0 });
    let look = Pressable::new(rounded(Dp(6.0)));
    let stands = pressable(Modifier::new().fill_max_width().height(tall), look, on_fold);
    row()
        .modifier(
            stands
                .semantics(SemanticsArgs {
                    description: Some(said),
                    ..SemanticsArgs::default()
                })
                .padding_symmetric(Dp(6.0), Dp::ZERO),
        )
        .item_spacing(Dp(6.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            let (types, colors) = (Ditto::types(), Ditto::colors());
            fold_arrow(!folded);
            text(name.clone())
                .style(types.heading)
                .color(colors.on_surface);
            text(count.to_string())
                .style(types.caption)
                .color(colors.on_surface_variant);
        });
}

/// Room at a row's sides.
const ROW_SIDE: Dp = Dp(12.0);
/// Room between a row's columns.
const ROW_GAP: Dp = Dp(12.0);

/// Brings the line at `at` in sight where it isn't.
pub(crate) fn keep_seen(list: LazyListState, at: usize) {
    let seen = list.visible_items();
    let whole = seen.iter().any(|it| {
        it.index == at && it.offset >= 0.0 && it.offset + it.size <= list.viewport_end_offset()
    });
    if let Some(first) = seen.first().filter(|_| !whole) {
        list.scroll_to_item(if at <= first.index {
            at
        } else {
            (at + 2).saturating_sub(seen.len())
        });
    }
}

/// The line of column names over a tabular list, on no ground.
#[compost]
pub(crate) fn tabular_head(names: RenderSlot, modifier: Option<Modifier>) {
    let tall = if Ditto::touch() {
        Dp(40.0)
    } else {
        Ditto::sizes().row
    };
    row()
        .modifier(
            modifier
                .unwrap_or_default()
                .fill_max_width()
                .height(tall)
                .padding_symmetric(ROW_SIDE, Dp::ZERO),
        )
        .item_spacing(ROW_GAP)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children_shared(names);
}

/// One column's name, with the arrow beside it where the list is `sorted` by it.
#[compost]
pub(crate) fn tabular_name(
    name: String,
    sorted: bool,
    descending: bool,
    on_press: Callback,
    modifier: Option<Modifier>,
    end: Option<bool>,
) {
    let look = Pressable::new(rounded(Dp(4.0)));
    row()
        .modifier(pressable(modifier.unwrap_or_default(), look, on_press))
        .main_axis_alignment(aligned(end.unwrap_or(false)))
        .item_spacing(Dp(4.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            let ink = Ditto::colors().on_surface_variant;
            text(name.clone())
                .modifier(Modifier::new().weight_with_fill(1.0, false))
                .style(TextStyle {
                    font_weight: SEMI_BOLD,
                    ..Ditto::types().caption
                })
                .color(ink);
            if sorted {
                icon(DittoIcons::ARROW_UPWARD)
                    .modifier(Modifier::new().rotate(if descending { 180.0 } else { 0.0 }))
                    .size(Dp(12.0))
                    .tint(ink);
            }
        });
}

/// One row's ground and presses: a piece of the list, round at the list's two `ends`, and on all four corners where it is
/// `picked`. The keys are on it with `cursor`. `on_press` hears whether it adds and whether it runs. `content` is given the
/// colours of its first column and of the others.
#[compost]
pub(crate) fn tabular_row(
    picked: bool,
    cursor: bool,
    ends: [bool; 2],
    pickable: bool,
    on_press: CallbackWith<(bool, bool)>,
    on_twice: Callback,
    content: CallbackWith<(Color, Color)>,
    modifier: Option<Modifier>,
) {
    let colors = Ditto::colors();
    let source = remember(InteractionState::new);
    let (press, twice) = (latest(on_press), latest(on_twice));
    let shape = piece_shape(ends[0], ends[1], picked);
    let mut stands = modifier
        .unwrap_or_default()
        .fill_max_width()
        .height(Ditto::sizes().row)
        .semantics(SemanticsArgs {
            role: Some(Role::ListItem),
            selected: Some(picked),
            ..SemanticsArgs::default()
        });
    if pickable {
        stands = stands.hoverable(source, true);
    }
    stands = stands.clip_shape(shape).background(if picked {
        colors.secondary_container
    } else {
        Ditto::raised()
    });
    if source.with(InteractionState::is_hovered) && !picked && pickable {
        stands = stands.background(colors.state_hover);
    }
    if cursor && !picked {
        stands = stands.inside_line(Dp(1.0), colors.outline, shape);
    }
    if pickable {
        stands = stands.pointer_input_once(move |mut scope| async move {
            let last = Cell::new(None);
            scope
                .await_each_gesture(|mut scope| {
                    let last = &last;
                    async move {
                        let (pass, left) = (PointerEventPass::Main, PressKeyEventType::Left);
                        let wanted = DownRequirement::Unconsumed;
                        let Some(down) = scope.await_first_down(pass, Some(left), wanted).await
                        else {
                            return;
                        };
                        let (held, time) = (down.key_modifiers, down.change.timestamp);
                        let adds = held.control_key() || held.super_key();
                        let again = !adds
                            && !held.shift_key()
                            && last.get().is_some_and(|last| time - last < DOUBLE_TAP);
                        last.set((!again).then_some(time));
                        if again {
                            twice.get().call();
                        } else {
                            press.get().call((adds, held.shift_key()));
                        }
                    }
                })
                .await;
        });
    }
    let quiet = if picked {
        colors.on_secondary_container
    } else {
        colors.on_surface_variant
    };
    let ink = if pickable && !picked {
        colors.on_surface
    } else {
        quiet
    };
    row()
        .modifier(stands.padding_symmetric(ROW_SIDE, Dp::ZERO))
        .item_spacing(ROW_GAP)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || content.call((ink, quiet)));
}

/// A drag with the mouse, begun where the list has no row (`is_row`), draws a box and tells which lines it touches; a press
/// there alone is `on_start` only, which clears what was picked unless it adds.
pub(crate) fn picks_by_drag(
    under: Modifier,
    list: LazyListState,
    is_row: impl Into<CallbackWith<usize, bool>>,
    on_start: impl Into<CallbackWith<bool>>,
    on_touch: impl Into<CallbackWith<Vec<usize>>>,
) -> Modifier {
    // The drag's two ends.
    let drawn = remember(|| None::<[PxPosition; 2]>);
    let (row, start, touch) = (
        latest(is_row.into()),
        latest(on_start.into()),
        latest(on_touch.into()),
    );
    let line = Ditto::colors().primary;
    under
        .pointer_input(list, move |mut scope| async move {
            scope
                .await_each_gesture(|mut scope| async move {
                    let (pass, left) = (PointerEventPass::Main, PressKeyEventType::Left);
                    let wanted = DownRequirement::Any;
                    let Some(down) = scope.await_first_down(pass, Some(left), wanted).await else {
                        return;
                    };
                    if down.change.pointer_id != MOUSE_POINTER_ID {
                        return;
                    }
                    let at = down.local_position.unwrap_or(PxPosition::ZERO);
                    let on_row = list.visible_items().iter().any(|it| {
                        at.y >= it.offset && at.y < it.offset + it.size && row.get().call(it.index)
                    });
                    if on_row {
                        return;
                    }
                    let held = down.key_modifiers;
                    let adds = held.control_key() || held.super_key() || held.shift_key();
                    start.get().call(adds);
                    let mut last = None;
                    loop {
                        let mut event = scope.await_pointer_event(pass).await;
                        if event.is_cancelled() || !event.is_pressed(left) {
                            break;
                        }
                        let Some(to) = event.cursor_position else {
                            continue;
                        };
                        let far = (to.x - at.x).abs() + (to.y - at.y).abs();
                        if drawn.with(Option::is_none) && far < Dp(3.0).to_pixels_f32() {
                            continue;
                        }
                        event.consume();
                        drawn.set(Some([at, to]));
                        let (top, foot) = (at.y.min(to.y).max(0.0), at.y.max(to.y));
                        let touched: Vec<usize> = (list.visible_items().iter())
                            .filter(|it| it.offset < foot && it.offset + it.size > top)
                            .map(|it| it.index)
                            .collect();
                        if last.as_ref() != Some(&touched) {
                            touch.get().call(touched.clone());
                        }
                        last = Some(touched);
                    }
                    drawn.set_if_changed(None);
                })
                .await;
        })
        .draw_over(move |scope: DrawScope| {
            let Some([at, to]) = drawn.get() else { return };
            let to = [to.x.clamp(0.0, scope.width), to.y.clamp(0.0, scope.height)];
            let origin = [at.x.min(to[0]), at.y.min(to[1])];
            let size = [(to[0] - at.x).abs(), (to[1] - at.y).abs()];
            scope.draw_rect(origin, size, line.with_alpha(0.12));
            let stroke = CanvasPaint::stroke(line, Dp(1.0).to_pixels_f32());
            scope.draw_rect(origin, size, stroke);
        })
}
