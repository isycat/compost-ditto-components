//! Rows and columns.

use std::{cell::Cell, cmp::Ordering, collections::HashSet, hash::Hash, rc::Rc};

use compost_components::{
    boxed::box_with_constraints,
    canvas::{DrawScope, TextMeasurer},
    md3::{
        lazy_list::{LazyListState, lazy_column, remember_lazy_list_state},
        modifier::ModifierExt as _,
        scrollable::{ScrollBarBehavior, remember_scroll_state},
    },
};
use compost_foundation::pointer_gestures::{TapHandlers, detect_double_tap_gestures};
use compost_platform::clipboard;
use compost_ui::{
    Constraint, DownRequirement, PointerEventPass, PressKeyEventType, PxPosition,
    modifier::{CursorModifierExt as _, FocusModifierExt as _},
    time::frame_time,
    winit::window::CursorIcon,
};

use crate::{
    Escapes, MenuEntry, MenuItem, carry::carries, context_menu, inline_edit, kit::*, middle_scroll,
    press::DOUBLE_TAP, scrollbar, theme::SEMI_BOLD,
};

type Compares<T> = Rc<dyn Fn(&T, &T) -> Ordering>;
type Keeps<T> = Rc<dyn Fn(&T, String)>;
type Pictures<T> = Rc<dyn Fn(&T) -> Option<Symbol>>;

/// A column of a [`table`].
pub struct TableColumn<T> {
    /// What tells it apart.
    pub key: String,
    /// What its heading says.
    pub name: String,
    text: Rc<dyn Fn(&T) -> String>,
    /// Its width at first; what is left over is shared out among those not set by hand.
    pub width: Dp,
    /// Whether it holds numbers, which stand at the right, in digits of one width.
    pub numeric: bool,
    /// How little it is needed: the highest go first where there is no room, and 0 never does.
    pub spare: u32,
    order: Option<Compares<T>>,
    on_edit: Option<Keeps<T>>,
    icon: Option<Pictures<T>>,
}

impl<T> Clone for TableColumn<T> {
    fn clone(&self) -> Self {
        Self {
            key: self.key.clone(),
            name: self.name.clone(),
            text: self.text.clone(),
            width: self.width,
            numeric: self.numeric,
            spare: self.spare,
            order: self.order.clone(),
            on_edit: self.on_edit.clone(),
            icon: self.icon.clone(),
        }
    }
}

impl<T> PartialEq for TableColumn<T> {
    fn eq(&self, other: &Self) -> bool {
        fn same<F: ?Sized>(one: Option<&Rc<F>>, other: Option<&Rc<F>>) -> bool {
            match (one, other) {
                (Some(one), Some(other)) => Rc::ptr_eq(one, other),
                (None, None) => true,
                _ => false,
            }
        }
        (&self.key, &self.name, self.width) == (&other.key, &other.name, other.width)
            && (self.numeric, self.spare) == (other.numeric, other.spare)
            && Rc::ptr_eq(&self.text, &other.text)
            && same(self.order.as_ref(), other.order.as_ref())
            && same(self.on_edit.as_ref(), other.on_edit.as_ref())
            && same(self.icon.as_ref(), other.icon.as_ref())
    }
}

impl<T> TableColumn<T> {
    /// A column of what `text` says of each row, 120 dp wide at first.
    pub fn new(
        key: impl Into<String>,
        name: impl Into<String>,
        text: impl Fn(&T) -> String + 'static,
    ) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
            text: Rc::new(text),
            width: Dp(120.0),
            numeric: false,
            spare: 0,
            order: None,
            on_edit: None,
            icon: None,
        }
    }

    /// Its width at first.
    pub fn width(mut self, width: Dp) -> Self {
        self.width = width;
        self
    }

    /// Whether it holds numbers.
    pub fn numeric(mut self, numeric: bool) -> Self {
        self.numeric = numeric;
        self
    }

    /// How little it is needed.
    pub fn spare(mut self, spare: u32) -> Self {
        self.spare = spare;
        self
    }

    /// What sorts it, where that is not its text or its number.
    pub fn order(mut self, order: impl Fn(&T, &T) -> Ordering + 'static) -> Self {
        self.order = Some(Rc::new(order));
        self
    }

    /// Keeps what was typed in a cell; without it the column cannot be edited.
    pub fn on_edit(mut self, keeps: impl Fn(&T, String) + 'static) -> Self {
        self.on_edit = Some(Rc::new(keeps));
        self
    }

    /// What stands before a cell's text.
    pub fn icon(mut self, icon: impl Fn(&T) -> Option<Symbol> + 'static) -> Self {
        self.icon = Some(Rc::new(icon));
        self
    }

    fn sort(&self, rows: &mut [T], descending: bool) {
        let number = |row: &T| {
            let written = (self.text)(row).trim().replace(',', ".");
            written.parse().unwrap_or(f64::NEG_INFINITY)
        };
        let compare = |one: &T, other: &T| match &self.order {
            Some(order) => order(one, other),
            None if self.numeric => number(one).total_cmp(&number(other)),
            None => {
                let lower = |row: &T| (self.text)(row).to_lowercase();
                lower(one).cmp(&lower(other))
            }
        };
        rows.sort_by(|one, other| {
            if descending {
                compare(other, one)
            } else {
                compare(one, other)
            }
        });
    }
}

/// The least a column is wide.
const LEAST: f64 = 40.0;
/// Under this the spare columns go.
const NARROW: f64 = 480.0;
const HEAD: Dp = Dp(24.0);
/// The lane of the bar.
const LANE: f64 = 12.0;
/// How many rows a column is fitted to; more would only make a long table slow.
const FITTED: usize = 500;

/// How a table stands, as it is kept.
#[derive(Clone, Debug, Default, PartialEq)]
struct Kept {
    sorted_by: Option<String>,
    descending: bool,
    order: Vec<String>,
    hidden: Vec<String>,
    widths: Vec<(String, f64)>,
}

impl Kept {
    fn read(saved: &str) -> Self {
        let mut kept = Self::default();
        for line in saved.lines() {
            let (what, rest) = line.split_once('|').unwrap_or((line, ""));
            let parts: Vec<&str> = rest.split('|').filter(|part| !part.is_empty()).collect();
            let owned = || parts.iter().map(|part| (*part).to_owned()).collect();
            match (what, parts.as_slice()) {
                ("sort", [column, turned]) => {
                    kept.sorted_by = Some((*column).to_owned());
                    kept.descending = *turned == "true";
                }
                ("order", _) => kept.order = owned(),
                ("hidden", _) => kept.hidden = owned(),
                ("width", [column, width, ..]) => {
                    if let Ok(width) = width.parse::<f64>() {
                        kept.set_width(column, width);
                    }
                }
                _ => {}
            }
        }
        kept
    }

    fn written(&self) -> String {
        let sort = (self.sorted_by.as_ref()).map(|by| format!("sort|{by}|{}", self.descending));
        let order = format!("order|{}", self.order.join("|"));
        let hidden = format!("hidden|{}", self.hidden.join("|"));
        let widths = (self.widths.iter()).map(|(key, width)| format!("width|{key}|{width}"));
        let lines = sort.into_iter().chain([order, hidden]).chain(widths);
        lines.collect::<Vec<_>>().join("\n")
    }

    fn set_width(&mut self, column: &str, width: f64) {
        let width = width.max(LEAST);
        match self.widths.iter_mut().find(|(key, _)| key == column) {
            Some(own) => own.1 = width,
            None => self.widths.push((column.to_owned(), width)),
        }
    }

    fn press(&mut self, column: &str) {
        if self.sorted_by.as_deref() != Some(column) {
            self.sorted_by = Some(column.to_owned());
            self.descending = false;
        } else if !self.descending {
            self.descending = true;
        } else {
            self.sorted_by = None;
        }
    }

    /// The place `key` has, which is its own among `all` unless it was moved.
    fn place(&self, key: &str, own: usize) -> usize {
        let moved = self.order.iter().position(|one| one == key);
        moved.unwrap_or(own)
    }

    /// The `columns` shown in a table `room` wide, in their order now, each with its width.
    fn laid<T>(&self, columns: &[TableColumn<T>], room: f64) -> Vec<(TableColumn<T>, f64)> {
        let mut placed: Vec<_> = columns.iter().enumerate().collect();
        placed.sort_by_key(|(own, column)| self.place(&column.key, *own));
        let by_hand = |column: &TableColumn<T>| {
            let own = self.widths.iter().find(|(key, _)| *key == column.key);
            own.map(|(_, width)| *width)
        };
        let wide = |column: &TableColumn<T>| by_hand(column).unwrap_or(column.width.0);
        let mut shown: Vec<_> = (placed.iter())
            .map(|(_, column)| *column)
            .filter(|column| !self.hidden.contains(&column.key))
            .collect();
        if shown.is_empty() {
            shown.extend(placed.first().map(|(_, column)| *column));
        }
        let total = |shown: &[&TableColumn<T>]| shown.iter().map(|one| wide(one)).sum::<f64>();
        while room < NARROW && total(&shown) > room {
            let most = shown.iter().map(|column| column.spare).max().unwrap_or(0);
            let Some(at) = (shown.iter()).position(|column| most > 0 && column.spare == most)
            else {
                break;
            };
            shown.remove(at);
        }
        let over = (room - total(&shown)).max(0.0);
        let mut free: Vec<bool> = (shown.iter())
            .map(|column| by_hand(column).is_none())
            .collect();
        if let Some(last) = free.last_mut().filter(|_| !shown.is_empty()) {
            let none = shown.iter().all(|column| by_hand(column).is_some());
            *last |= none;
        }
        let shares: f64 = (shown.iter().zip(&free))
            .filter(|(_, free)| **free)
            .map(|(column, _)| wide(column))
            .sum();
        (shown.iter().zip(free))
            .map(|(column, free)| {
                let more = if free {
                    over * wide(column) / shares
                } else {
                    0.0
                };
                ((*column).clone(), wide(column) + more)
            })
            .collect()
    }

    /// Puts `column` where `onto` stands.
    fn put(&mut self, column: &str, onto: &str, all: &[String]) {
        let mut now: Vec<_> = all.iter().enumerate().collect();
        now.sort_by_key(|(own, key)| self.place(key, *own));
        let mut now: Vec<String> = now.into_iter().map(|(_, key)| key.clone()).collect();
        let place = |key: &str| now.iter().position(|one| one == key);
        if let (Some(from), Some(to)) = (place(column), place(onto)) {
            let moved = now.remove(from);
            now.insert(to, moved);
            self.order = now;
        }
    }
}

/// How a [`table`] is sorted, and how its columns stand. A program keeps [`saved`](Self::saved).
#[derive(Clone, Copy, PartialEq)]
pub struct TableState(State<Kept>);

impl TableState {
    /// Keeps it for as long as what calls this stands, from what the program `saved`.
    pub fn remember(saved: Option<&str>) -> Self {
        Self(remember(|| saved.map(Kept::read).unwrap_or_default()))
    }

    /// The column it is sorted by, or none in the rows' own order.
    pub fn sorted_by(self) -> Option<String> {
        self.0.with(|kept| kept.sorted_by.clone())
    }

    /// Whether the last comes first.
    pub fn descending(self) -> bool {
        self.0.with(|kept| kept.descending)
    }

    /// Sorts it by `column`, or not at all.
    pub fn sort(self, column: Option<String>, descending: bool) {
        self.0.with_mut(|kept| {
            kept.sorted_by = column;
            kept.descending = descending;
        });
    }

    /// What a program keeps, and gives back.
    pub fn saved(self) -> String {
        self.0.with(Kept::written)
    }

    /// A press on a heading: sorts by it, turned round the next time, and the rows' own order after that.
    pub fn press(self, column: &str) {
        self.0.with_mut(|kept| kept.press(column));
    }

    /// The `rows` as this sorts them.
    pub fn sorted<T: Clone>(self, rows: &[T], columns: &[TableColumn<T>]) -> Vec<T> {
        let mut rows = rows.to_vec();
        self.0.with(|kept| {
            let by = (columns.iter()).find(|column| Some(&column.key) == kept.sorted_by.as_ref());
            if let Some(by) = by {
                by.sort(&mut rows, kept.descending);
            }
        });
        rows
    }
}

/// How the cells of a table are gone about.
struct Desk<T: 'static, K: 'static> {
    rows: State<Rc<[(K, T)]>>,
    laid: State<Laid<T>>,
    chosen: State<HashSet<K>>,
    row: State<Option<K>>,
    column: State<Option<String>>,
    editing: State<Option<String>>,
    from: State<Option<K>>,
    keys: State<FocusRequester>,
    on_choose: Option<CallbackWith<HashSet<K>>>,
    on_enter: Option<CallbackWith<T>>,
}

type Laid<T> = Rc<[(TableColumn<T>, f64)]>;

impl<T, K> Clone for Desk<T, K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T, K> Copy for Desk<T, K> {}

impl<T, K> PartialEq for Desk<T, K> {
    fn eq(&self, other: &Self) -> bool {
        self.rows == other.rows
            && self.on_choose == other.on_choose
            && self.on_enter == other.on_enter
    }
}

impl<T: Clone + 'static, K: Clone + Eq + Hash + 'static> Desk<T, K> {
    fn place(self, key: Option<&K>) -> Option<usize> {
        let key = key?;
        self.rows
            .with(|rows| rows.iter().position(|(own, _)| own == key))
    }

    fn row_at(self) -> Option<usize> {
        self.place(self.row.get().as_ref())
    }

    fn column_at(self) -> usize {
        let column = self.column.get();
        self.laid.with(|laid| {
            let at = laid
                .iter()
                .position(|(one, _)| Some(&one.key) == column.as_ref());
            at.unwrap_or(0)
        })
    }

    fn choose(self, chosen: HashSet<K>) {
        if let Some(on_choose) = self.on_choose {
            on_choose.call(chosen);
        }
    }

    fn go(self, to: usize, extends: bool) {
        let rows = self.rows.get();
        let to = to.min(rows.len().saturating_sub(1));
        let Some((key, _)) = rows.get(to) else { return };
        self.row.set(Some(key.clone()));
        if self.column.with(Option::is_none) {
            self.stand(0);
        }
        if extends {
            let from = self.place(self.from.get().as_ref()).unwrap_or(0);
            let run = &rows[from.min(to)..=from.max(to)];
            self.choose(run.iter().map(|(key, _)| key.clone()).collect());
        } else {
            self.from.set(Some(key.clone()));
            self.choose(HashSet::from([key.clone()]));
        }
    }

    /// Goes to the column at `at`.
    fn stand(self, at: usize) {
        let key = self
            .laid
            .with(|laid| laid.get(at).map(|(column, _)| column.key.clone()));
        if key.is_some() {
            self.column.set_if_changed(key);
        }
    }

    fn can_edit(self, at: usize) -> bool {
        (self.laid).with(|laid| laid.get(at).is_some_and(|(one, _)| one.on_edit.is_some()))
    }

    /// Edits the cell the keys are on, or opens its row where it cannot be.
    fn enters(self) {
        if self.can_edit(self.column_at()) {
            self.editing.set(Some(String::new()));
        } else if let (Some(on_enter), Some(at)) = (self.on_enter, self.row_at()) {
            on_enter.call(self.rows.with(|rows| rows[at].1.clone()));
        }
    }

    fn ended(self, next: bool, down: bool) {
        self.editing.set(None);
        self.keys.get().request_focus();
        if next {
            let editable = |from| {
                let count = self.laid.with(|laid| laid.len());
                (from..count).find(|&at| self.can_edit(at))
            };
            if let Some(after) = editable(self.column_at() + 1) {
                self.stand(after);
                self.editing.set(Some(String::new()));
            } else if let Some(at) = self.row_at()
                && at + 1 < self.rows.with(|rows| rows.len())
            {
                self.go(at + 1, false);
                if let Some(first) = editable(0) {
                    self.stand(first);
                    self.editing.set(Some(String::new()));
                }
            }
        } else if down {
            self.go(self.row_at().map_or(0, |at| at + 1), false);
        }
    }

    fn copy(self) {
        let (rows, laid) = (self.rows.get(), self.laid.get());
        let plain = |cell: String| cell.replace(['\t', '\n'], " ");
        let lines: Vec<String> = self.chosen.with(|chosen| {
            (rows.iter())
                .filter(|(key, _)| chosen.contains(key))
                .map(|(_, row)| {
                    let cells = laid.iter().map(|(column, _)| plain((column.text)(row)));
                    cells.collect::<Vec<_>>().join("\t")
                })
                .collect()
        });
        if !lines.is_empty() {
            clipboard::set_text(&lines.join("\n"));
        }
    }

    fn paste(self) {
        let (Some(written), Some(top)) = (clipboard::get_text(), self.row_at()) else {
            return;
        };
        let (rows, laid, left) = (self.rows.get(), self.laid.get(), self.column_at());
        let written = written.trim_end_matches(['\n', '\r']);
        for (line, (_, row)) in written.split('\n').zip(&rows[top..]) {
            let cells = line.trim_end_matches('\r').split('\t');
            for (cell, (column, _)) in cells.zip(laid.iter().skip(left)) {
                if let Some(on_edit) = &column.on_edit {
                    on_edit(row, cell.to_owned());
                }
            }
        }
    }

    fn hears(self, event: &KeyEvent) -> bool {
        if !event.is_key_down() || self.editing.with(Option::is_some) {
            return false;
        }
        let held = event.is_ctrl_pressed() || event.is_meta_pressed();
        let at = self.row_at();
        match (event.named(), event.character()) {
            (_, Some('c' | 'C')) if held => self.copy(),
            (_, Some('v' | 'V')) if held => self.paste(),
            (_, Some('a' | 'A')) if held => {
                let all = |rows: &Rc<[(K, T)]>| rows.iter().map(|(key, _)| key.clone()).collect();
                self.choose(self.rows.with(all));
            }
            (Some(NamedKey::ArrowDown), _) => {
                self.go(at.map_or(0, |at| at + 1), event.is_shift_pressed())
            }
            (Some(NamedKey::ArrowUp), _) => {
                self.go(
                    at.map_or(0, |at| at.saturating_sub(1)),
                    event.is_shift_pressed(),
                );
            }
            (Some(NamedKey::ArrowLeft), _) => self.stand(self.column_at().saturating_sub(1)),
            (Some(NamedKey::ArrowRight), _) => self.stand(self.column_at() + 1),
            (Some(NamedKey::Home), _) => self.go(0, event.is_shift_pressed()),
            (Some(NamedKey::End), _) => self.go(usize::MAX, event.is_shift_pressed()),
            _ if at.is_none() || held || event.is_alt_pressed() => return false,
            (Some(NamedKey::Enter | NamedKey::F2), _) => self.enters(),
            (_, Some(letter)) if letter > ' ' => {
                if self.can_edit(self.column_at()) {
                    self.editing.set(Some(letter.to_string()));
                }
            }
            _ => return false,
        }
        true
    }
}

/// # table
///
/// Rows and columns that are sorted, chosen and edited.
///
/// A press on a heading sorts by it, again turns it round, a third time gives the rows' own order. A heading is dragged
/// to move its column, its edge to size it, pressed twice there to fit it; and a right press picks the columns. Enter
/// or typing edits a cell that can be, Tab goes on and Enter down. Copying and pasting speak to spreadsheets. It fills
/// its room, and its head stays in view.
///
/// ## Parameters
///
/// - `rows` — what each row is of.
/// - `columns` — what is said of them.
/// - `key` — what tells one row from another.
/// - `modifier` — layout around it.
/// - `state` — how it is sorted and its columns stand, its own unless given one.
/// - `chosen` — the rows that are chosen.
/// - `on_choose` — takes the rows to be chosen instead.
/// - `on_enter` — opens a row, on Enter or a second press where its cell cannot be edited.
/// - `menu` — what can be done with a row.
/// - `list` — what its rows scroll by, its own unless given one.
#[compost]
pub fn table<T: Clone + PartialEq + 'static, K: Clone + Eq + Hash + 'static>(
    rows: Vec<T>,
    columns: Vec<TableColumn<T>>,
    key: CallbackWith<T, K>,
    modifier: Option<Modifier>,
    state: Option<TableState>,
    chosen: Option<HashSet<K>>,
    on_choose: Option<CallbackWith<HashSet<K>>>,
    on_enter: Option<CallbackWith<T>>,
    menu: Option<CallbackWith<T, Vec<MenuEntry>>>,
    list: Option<LazyListState>,
) {
    let own = TableState::remember(None);
    let state = state.unwrap_or(own);
    let own = remember_lazy_list_state();
    let list = list.unwrap_or(own);
    let sorted: Rc<[(K, T)]> = (state.sorted(&rows, &columns).into_iter())
        .map(|row| (key.call(row.clone()), row))
        .collect();
    let chosen = chosen.unwrap_or_default();
    let columns: Rc<[TableColumn<T>]> = columns.into();
    let desk = Desk {
        rows: remember(|| sorted.clone()),
        laid: remember(|| Laid::from([])),
        chosen: remember(|| chosen.clone()),
        row: remember(|| None),
        column: remember(|| None),
        editing: remember(|| None),
        from: remember(|| None),
        keys: remember(FocusRequester::new),
        on_choose,
        on_enter,
    };
    desk.rows.set_if_changed(sorted);
    desk.chosen.set_if_changed(chosen);
    launch(desk.row.get(), async move {
        let Some(at) = desk.row_at() else { return };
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
    });
    let source = remember(InteractionState::new);
    box_with_constraints(move |given: Constraint| {
        let room = given.width.max.map_or(NARROW, |most| Dp::from(most).0);
        let laid = state.0.with(|kept| kept.laid(&columns, room - LANE));
        desk.laid.set_if_changed(laid.into());
        let columns = columns.clone();
        // The rows go on under the lane of the bar, so that the ground of a chosen one reaches the edge.
        boxed()
            .modifier(Modifier::new().hoverable(source, true))
            .children(move || {
                let columns = columns.clone();
                let stands = Modifier::new()
                    .fill_max_width()
                    .horizontal_scroll(remember_scroll_state().controller())
                    .focus_requester(desk.keys.get());
                column()
                    .modifier(
                        stands
                            .on_key_event(move |event| desk.hears(event))
                            .focusable(),
                    )
                    .children(move || {
                        heads(state, columns.clone(), desk);
                        table_rows(desk, list).menu_optional(menu);
                    });
                boxed()
                    .modifier(Modifier::new().match_parent_size())
                    .alignment(Alignment::TopEnd)
                    .children(move || {
                        let under = Padding::new(Dp::ZERO, HEAD, Dp::ZERO, Dp::ZERO);
                        scrollbar(list)
                            .modifier(Modifier::new().padding(under))
                            .pointed(source.with(InteractionState::is_hovered));
                    });
            });
    })
    .modifier(modifier.unwrap_or_default());
}

#[compost]
fn table_rows<T: Clone + PartialEq + 'static, K: Clone + Eq + Hash + 'static>(
    desk: Desk<T, K>,
    list: LazyListState,
    menu: Option<CallbackWith<T, Vec<MenuEntry>>>,
) {
    let whole: f64 = (desk.laid).with(|laid| laid.iter().map(|(_, wide)| wide).sum());
    let stands = Modifier::new()
        .width(Dp(whole + LANE))
        .weight_with_fill(1.0, false);
    let rows = desk.rows.get();
    let keyed = rows.clone();
    lazy_column()
        .modifier(middle_scroll(stands, list))
        .state(list)
        .scrollbar_behavior(ScrollBarBehavior::Hidden)
        .estimated_item_size(Ditto::sizes().row)
        .items_with_key(
            rows.len(),
            move |at| keyed[at].0.clone(),
            move |at| {
                let (own, item) = rows[at].clone();
                table_row(desk, own, item).menu_optional(menu);
            },
        );
}

/// The column at `x` pixels from the left edge of the first, or the last.
fn column_under<T>(laid: &[(TableColumn<T>, f64)], mut x: f32) -> Option<&TableColumn<T>> {
    let hit = laid.iter().find(|(_, wide)| {
        x -= Dp(*wide).to_pixels_f32();
        x < 0.0
    });
    hit.or(laid.last()).map(|(column, _)| column)
}

fn head_style() -> TextStyle {
    let mut style = Ditto::types().caption;
    style.font_weight = SEMI_BOLD;
    style
}

#[compost]
fn heads<T: Clone + PartialEq + 'static, K: Clone + Eq + Hash + 'static>(
    state: TableState,
    columns: Rc<[TableColumn<T>]>,
    desk: Desk<T, K>,
) {
    let picked = columns.clone();
    let entries = move || -> Vec<MenuEntry> {
        let hidden = state.0.with(|kept| kept.hidden.clone());
        (picked.iter())
            .map(|column| {
                let own = column.key.clone();
                let hides = hidden.contains(&own);
                MenuItem::new(column.name.clone(), move || {
                    state.0.with_mut(|kept| {
                        if hides {
                            kept.hidden.retain(|key| *key != own);
                        } else {
                            kept.hidden.push(own.clone());
                        }
                    });
                })
                .checked(!hides)
                .enabled(hides || hidden.len() + 1 < picked.len())
                .into()
            })
            .collect()
    };
    // The column on its way, and the one it would go to.
    let carried = remember(|| None::<(String, String)>);
    context_menu(entries, move || {
        let columns = columns.clone();
        row()
            .modifier(Modifier::new().height(HEAD))
            .children(move || {
                let all: Rc<[String]> = columns.iter().map(|column| column.key.clone()).collect();
                for (column, wide) in desk.laid.get().iter() {
                    key(column.key.clone(), || {
                        head(state, desk, all.clone(), column.clone(), *wide, carried);
                    });
                }
            });
    });
}

#[compost]
fn head<T: Clone + PartialEq + 'static, K: Clone + Eq + Hash + 'static>(
    state: TableState,
    desk: Desk<T, K>,
    all: Rc<[String]>,
    column: TableColumn<T>,
    wide: f64,
    carried: State<Option<(String, String)>>,
) {
    let target = carried.with(|carried| {
        let carried = carried.as_ref();
        carried.is_some_and(|(from, onto)| *onto == column.key && *from != column.key)
    });
    let line = Ditto::colors().primary;
    let escapes = Escapes::current();
    let marks = Modifier::new()
        .width(Dp(wide))
        .fill_max_height()
        .draw_behind(move |scope: DrawScope| {
            if target {
                scope.draw_rect([0.0, 0.0], [Dp(2.0).to_pixels_f32(), scope.height], line);
            }
        });
    boxed().modifier(marks).children(move || {
        let (escapes, all) = (escapes.clone(), all.clone());
        let (own, sorts) = (column.key.clone(), column.key.clone());
        let stands = Modifier::new()
            .fill_max_width()
            .fill_max_height()
            .pointer_input(column.key.clone(), move |scope| {
                let (all, own) = (all.clone(), own.clone());
                let on_move = move |by: PxPosition, press: PxPosition| {
                    desk.laid.with(|laid| {
                        // The column under the pointer, counted from this one's left edge.
                        let before = laid.iter().take_while(|(one, _)| one.key != own);
                        let left: f32 = before.map(|(_, wide)| Dp(*wide).to_pixels_f32()).sum();
                        if let Some(onto) = column_under(laid, left + press.x + by.x) {
                            carried.set_if_changed(Some((own.clone(), onto.key.clone())));
                        }
                    });
                };
                let on_end = move |kept: bool| {
                    let at = carried.get();
                    carried.set(None);
                    if let Some((from, onto)) = at.filter(|_| kept) {
                        state.0.with_mut(|kept| kept.put(&from, &onto, &all));
                    }
                };
                carries(scope, escapes.clone(), true, false, on_move, on_end)
            })
            .pointer_input(column.key.clone(), move |mut scope| {
                let sorts = sorts.clone();
                let on_tap = CallbackWith::new(move |_: PxPosition| state.press(&sorts));
                async move {
                    let handlers = TapHandlers {
                        on_tap: Some(on_tap),
                        on_double_tap: None,
                    };
                    detect_double_tap_gestures(&mut scope, handlers).await;
                }
            })
            .padding_symmetric(Dp(12.0), Dp::ZERO);
        let shown = column.clone();
        row()
            .modifier(stands)
            .main_axis_alignment(aligned(column.numeric))
            .item_spacing(Dp(4.0))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .children(move || {
                text(shown.name.clone())
                    .modifier(Modifier::new().weight_with_fill(1.0, false))
                    .style(head_style())
                    .color(Ditto::colors().on_surface_variant);
                if state.sorted_by().as_ref() == Some(&shown.key) {
                    let turn = if state.descending() { 180.0 } else { 0.0 };
                    icon(DittoIcons::ARROW_UPWARD)
                        .modifier(Modifier::new().rotate(turn))
                        .size(Dp(14.0));
                }
            });
        head_edge(state, desk, column.clone());
    });
}

fn aligned(numeric: bool) -> MainAxisAlignment {
    if numeric {
        MainAxisAlignment::End
    } else {
        MainAxisAlignment::Start
    }
}

/// What a column is sized by.
#[compost]
fn head_edge<T: Clone + PartialEq + 'static, K: Clone + Eq + Hash + 'static>(
    state: TableState,
    desk: Desk<T, K>,
    column: TableColumn<T>,
) {
    let measurer = remember(TextMeasurer::default);
    let (body, head) = (Ditto::types().body, head_style());
    let own = column.key.clone();
    let fit = CallbackWith::new(move |_: PxPosition| {
        let widest = measurer.with(|measurer| {
            let wide = |words: &str, style| measurer.measure_style(words, style).metrics().size[0];
            desk.rows.with(|rows| {
                let cells = rows.iter().take(FITTED);
                cells
                    .map(|(_, row)| wide(&(column.text)(row), body))
                    .fold(wide(&column.name, head), u32::max)
            })
        });
        let icons = if column.icon.is_some() { 24.0 } else { 0.0 };
        let fits = Dp::from_pixels_f32(widest as f32).0 + 24.0 + 16.0 + icons;
        state.0.with_mut(|kept| kept.set_width(&column.key, fits));
    });
    let edge = Modifier::new()
        .align(Alignment::CenterEnd)
        .width(Dp(6.0))
        .fill_max_height()
        .hover_cursor_icon(CursorIcon::EwResize)
        .pointer_input(own.clone(), move |mut scope| async move {
            let handlers = TapHandlers {
                on_tap: None,
                on_double_tap: Some(fit),
            };
            detect_double_tap_gestures(&mut scope, handlers).await;
        })
        .pointer_input(own.clone(), move |mut scope| {
            let own = own.clone();
            async move {
                scope
                    .await_each_gesture(|mut scope| {
                        let own = own.clone();
                        async move {
                            let (pass, left) = (PointerEventPass::Main, PressKeyEventType::Left);
                            let wanted = DownRequirement::Any;
                            let Some(down) = scope.await_first_down(pass, Some(left), wanted).await
                            else {
                                return;
                            };
                            let wide = desk.laid.with(|laid| {
                                let own = laid.iter().find(|(one, _)| one.key == own);
                                own.map(|(_, wide)| *wide)
                            });
                            let Some(mut wide) = wide else { return };
                            scope
                                .drag(&down, |change| {
                                    wide += Dp::from_pixels_f32(change.position_change.x).0;
                                    change.consume();
                                    state.0.with_mut(|kept| kept.set_width(&own, wide));
                                })
                                .await;
                        }
                    })
                    .await;
            }
        });
    boxed().modifier(edge);
}

#[compost]
fn table_row<T: Clone + PartialEq + 'static, K: Clone + Eq + Hash + 'static>(
    desk: Desk<T, K>,
    own: K,
    item: T,
    menu: Option<CallbackWith<T, Vec<MenuEntry>>>,
) {
    let source = remember(InteractionState::new);
    let chosen = desk.chosen.with(|chosen| chosen.contains(&own));
    let at = desk.row.with(|row| row.as_ref() == Some(&own));
    let colors = Ditto::colors();
    let ground = if chosen {
        colors.secondary_container
    } else if source.with(InteractionState::is_hovered) {
        colors.state_hover
    } else {
        Color::TRANSPARENT
    };
    let line = colors.outline_variant;
    let pressed = CallbackWith::new(move |(column, adds, runs): (Option<String>, bool, bool)| {
        desk.keys.get().request_focus();
        desk.editing.set_if_changed(None);
        desk.column.set_if_changed(column);
        if adds {
            desk.row.set(Some(own.clone()));
            desk.from.set(Some(own.clone()));
            let mut chosen = desk.chosen.get();
            if !chosen.remove(&own) {
                chosen.insert(own.clone());
            }
            desk.choose(chosen);
        } else if let Some(at) = desk.place(Some(&own)) {
            desk.go(at, runs);
        }
    });
    let stands = Modifier::new()
        .fill_max_width()
        .height(Ditto::sizes().row)
        .semantics(SemanticsArgs {
            selected: Some(chosen),
            role: Some(Role::Row),
            ..SemanticsArgs::default()
        })
        .hoverable(source, true)
        .background(ground)
        .draw_behind(move |scope: DrawScope| {
            scope.draw_rect([0.0, 0.0], [scope.width, Dp(1.0).to_pixels_f32()], line);
        })
        .pointer_input_once(move |mut scope| async move {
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
                        let held = down.key_modifiers;
                        let x = down.local_position.map_or(0.0, |at| at.x);
                        let at = (desk.laid)
                            .with(|laid| column_under(laid, x).map(|one| one.key.clone()));
                        let time = frame_time();
                        let again = (last.get()).is_some_and(|last| time - last < DOUBLE_TAP);
                        last.set((!again).then_some(time));
                        if again {
                            desk.enters();
                        } else {
                            let adds = held.control_key() || held.super_key();
                            pressed.call((at, adds, held.shift_key()));
                        }
                    }
                })
                .await;
        });
    let of = item.clone();
    context_menu(
        move || menu.map_or_else(Vec::new, |menu| menu.call(of.clone())),
        move || {
            let item = item.clone();
            row()
                .modifier(stands.clone())
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    for (column, wide) in desk.laid.get().iter() {
                        let on = at && (desk.column).with(|now| now.as_ref() == Some(&column.key));
                        let editing = desk.editing.get().filter(|_| on);
                        key(column.key.clone(), || {
                            cell(desk, item.clone(), column.clone(), *wide, chosen)
                                .editing_optional(editing);
                        });
                    }
                });
        },
    );
}

#[compost]
fn cell<T: Clone + PartialEq + 'static, K: Clone + Eq + Hash + 'static>(
    desk: Desk<T, K>,
    item: T,
    column: TableColumn<T>,
    wide: f64,
    chosen: bool,
    editing: Option<String>,
) {
    let colors = Ditto::colors();
    let ink = if chosen {
        colors.on_secondary_container
    } else {
        colors.on_surface
    };
    row()
        .modifier(
            Modifier::new()
                .width(Dp(wide))
                .padding_symmetric(Dp(12.0), Dp::ZERO),
        )
        .main_axis_alignment(aligned(column.numeric))
        .item_spacing(Dp(8.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            let says = (column.text)(&item);
            let style = TextStyle {
                font_features: Some("tnum"),
                ..Ditto::types().body
            };
            if let Some(typed) = editing.clone() {
                edited_cell(desk, item.clone(), column.clone(), says, typed, style);
                return;
            }
            let symbol = column.icon.as_ref().and_then(|icon| icon(&item));
            if let Some(symbol) = symbol {
                icon(symbol).size(Ditto::sizes().small_icon);
            }
            text(says)
                .modifier(Modifier::new().weight_with_fill(1.0, false))
                .style(style)
                .color(ink);
        });
}

#[compost]
fn edited_cell<T: Clone + PartialEq + 'static, K: Clone + Eq + Hash + 'static>(
    desk: Desk<T, K>,
    item: T,
    column: TableColumn<T>,
    says: String,
    typed: String,
    style: TextStyle,
) {
    let down = remember(|| false);
    let watched = Modifier::new()
        .weight(1.0)
        .on_preview_key_event(move |event| {
            if event.is_key_down() {
                down.set_if_changed(event.is(NamedKey::Enter));
            }
            false
        });
    inline_edit(
        says,
        move |typed| {
            if let Some(on_edit) = &column.on_edit {
                on_edit(&item, typed);
            }
        },
        move |next| desk.ended(next, down.get()),
    )
    .modifier(watched)
    .style(style)
    .begun_optional((!typed.is_empty()).then_some(typed));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn column(key: &str, width: f64, spare: u32) -> TableColumn<()> {
        TableColumn::new(key, key, |()| String::new())
            .width(Dp(width))
            .spare(spare)
    }

    fn keys(laid: &[(TableColumn<()>, f64)]) -> Vec<&str> {
        laid.iter().map(|(column, _)| column.key.as_str()).collect()
    }

    #[test]
    fn columns_make_room_by_how_spare_they_are_and_keep_their_places() {
        let columns = [
            column("a", 200.0, 0),
            column("b", 100.0, 1),
            column("c", 100.0, 2),
        ];
        let mut kept = Kept::default();
        assert_eq!(keys(&kept.laid(&columns, 310.0)), ["a", "b"]);
        let all = ["a", "b", "c"].map(str::to_owned);
        kept.put("c", "a", &all);
        let again = Kept::read(&kept.written());
        let laid = again.laid(&columns, 800.0);
        assert_eq!(keys(&laid), ["c", "a", "b"]);
        let whole: f64 = laid.iter().map(|(_, wide)| wide).sum();
        assert!((whole - 800.0).abs() < 1e-6);
    }

    #[test]
    fn a_heading_sorts_turns_round_and_lets_go() {
        let cost = TableColumn::new("cost", "cost", u32::to_string).numeric(true);
        let mut kept = Kept::default();
        let mut order = || {
            kept.press("cost");
            let mut rows = [10, 9, 100];
            cost.sort(&mut rows, kept.descending);
            (kept.sorted_by.is_some(), rows)
        };
        assert_eq!(order(), (true, [9, 10, 100]));
        assert_eq!(order(), (true, [100, 10, 9]));
        assert!(!order().0);
    }
}
