//! Rows and columns.

use std::{
    cell::Cell,
    cmp::Ordering,
    collections::{HashMap, HashSet},
    hash::Hash,
    rc::Rc,
};

use compost_components::{
    boxed::box_with_constraints,
    canvas::{CanvasPaint, CanvasPath, DrawScope, TextMeasurer},
    md3::text::TextAlign,
    md3::{
        lazy_list::{LazyListState, lazy_column, remember_lazy_list_state},
        modifier::ModifierExt as _,
        scrollable::{ScrollBarBehavior, remember_scroll_state},
    },
};
use compost_foundation::pointer_gestures::{TapHandlers, detect_double_tap_gestures};
use compost_platform::clipboard;
use compost_ui::{
    Constraint, DownRequirement, MOUSE_POINTER_ID, PointerEventPass, PressKeyEventType, PxPosition,
    modifier::{CursorModifierExt as _, FocusModifierExt as _},
    winit::window::CursorIcon,
};

use crate::{
    DittoColors, Escapes, MenuEntry, MenuItem,
    carry::carries,
    context_menu,
    inline_edit::{NameEnd, inline_editor},
    kit::*,
    middle_scroll,
    press::DOUBLE_TAP,
    scrollbar,
    tabular_list::keep_seen,
    theme::SEMI_BOLD,
};

type Compares<T> = Rc<dyn Fn(&T, &T) -> Ordering>;
type Keeps<T> = Rc<dyn Fn(&T, String)>;
type Pictures<T> = Rc<dyn Fn(&T) -> Option<Symbol>>;

/// A column of a [`table`] or a [`tabular_list`](crate::tabular_list()); in the latter nothing is edited.
pub struct TableColumn<T> {
    /// What tells it apart.
    pub key: String,
    /// What its heading says.
    pub name: String,
    pub(crate) text: Rc<dyn Fn(&T) -> String>,
    /// Its width at first; what is left over is shared out among those not set by hand.
    pub width: Dp,
    /// Whether it holds numbers, which stand at the right, in digits of one width.
    pub numeric: bool,
    /// How little it is needed: the highest go first where there is no room, and 0 never does.
    pub spare: u32,
    pub(crate) order: Option<Compares<T>>,
    on_edit: Option<Keeps<T>>,
    pub(crate) icon: Option<Pictures<T>>,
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

    pub(crate) fn compare(&self, one: &T, other: &T) -> Ordering {
        let number = |row: &T| {
            let written = (self.text)(row).trim().replace(',', ".");
            written.parse().unwrap_or(f64::NEG_INFINITY)
        };
        match &self.order {
            Some(order) => order(one, other),
            None if self.numeric => number(one).total_cmp(&number(other)),
            None => {
                let lower = |row: &T| (self.text)(row).to_lowercase();
                lower(one).cmp(&lower(other))
            }
        }
    }

    fn sort(&self, rows: &mut [T], descending: bool) {
        rows.sort_by(|one, other| {
            if descending {
                self.compare(other, one)
            } else {
                self.compare(one, other)
            }
        });
    }
}

/// The least a column is wide.
const LEAST: f64 = 40.0;
/// Under this the spare columns go.
const NARROW: f64 = 480.0;
const HEAD: Dp = Dp(32.0);
/// Room at the sides of a cell.
const CELL: Dp = Dp(16.0);
/// How much lighter the cell with the caret is.
const CARET: f32 = 0.13;
/// The lane of the bar.
const LANE: f64 = 12.0;
/// How many rows a column is fitted to; more would only make a long table slow.
const FITTED: usize = 500;

/// How a table stands, as it is kept.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Kept {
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
    pub(crate) fn laid<T>(
        &self,
        columns: &[TableColumn<T>],
        room: f64,
    ) -> Vec<(TableColumn<T>, f64)> {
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

/// Every one of `rows` in `columns`, or in all where that is none.
#[derive(Clone, PartialEq)]
struct Block<K: Eq + Hash> {
    rows: HashSet<K>,
    columns: Option<HashSet<String>>,
}

/// Which cells of a table are picked: blocks of rows and columns, without some taken out again.
#[derive(Clone, PartialEq)]
struct CellPicks<K: Eq + Hash> {
    blocks: Vec<Block<K>>,
    without: HashSet<(K, String)>,
}

impl<K: Clone + Eq + Hash> CellPicks<K> {
    fn new() -> Self {
        Self {
            blocks: Vec::new(),
            without: HashSet::new(),
        }
    }

    fn pick(&mut self, rows: HashSet<K>, columns: Option<HashSet<String>>, adds: bool) {
        if adds {
            self.without.retain(|(row, column)| {
                !rows.contains(row)
                    || columns
                        .as_ref()
                        .is_some_and(|columns| !columns.contains(column))
            });
        } else {
            self.blocks.clear();
            self.without.clear();
        }
        self.blocks.push(Block { rows, columns });
    }

    fn take(&mut self, row: K, column: String) {
        self.without.insert((row, column));
    }

    fn has(&self, row: &K, column: &str) -> bool {
        let within = self.blocks.iter().any(|block| {
            let columns = block.columns.as_ref();
            block.rows.contains(row) && columns.is_none_or(|columns| columns.contains(column))
        });
        within
            && (self.without.is_empty()
                || !self.without.contains(&(row.clone(), column.to_owned())))
    }

    /// Those of `columns` picked in `row`.
    fn of(&self, row: &K, columns: &[String]) -> HashSet<String> {
        if !self.blocks.iter().any(|block| block.rows.contains(row)) {
            return HashSet::new();
        }
        let picked = columns.iter().filter(|column| self.has(row, column));
        picked.cloned().collect()
    }

    /// The rows with anything picked in one of `columns`.
    fn rows(&self, columns: &[String]) -> HashSet<K> {
        let all = self.blocks.iter().flat_map(|block| &block.rows).cloned();
        let mut all: HashSet<K> = all.collect();
        if !self.without.is_empty() {
            all.retain(|row| columns.iter().any(|column| self.has(row, column)));
        }
        all
    }

    /// The program says which rows are chosen: where they aren't those picked in, they are picked whole.
    fn given(&mut self, rows: &HashSet<K>, columns: &[String]) {
        if *rows == self.rows(columns) {
            return;
        }
        self.blocks.clear();
        self.without.clear();
        if !rows.is_empty() {
            self.blocks.push(Block {
                rows: rows.clone(),
                columns: None,
            });
        }
    }
}

/// How the cells of a table are gone about.
struct Desk<T: 'static, K: Eq + Hash + 'static> {
    rows: State<Rc<[(K, T)]>>,
    laid: State<Laid<T>>,
    picks: State<CellPicks<K>>,
    row: State<Option<K>>,
    column: State<Option<String>>,
    editing: State<Option<String>>,
    from: State<Option<(K, String)>>,
    /// The room of the rows' numbers.
    before: State<f64>,
    keys: State<FocusRequester>,
    on_choose: Option<CallbackWith<HashSet<K>>>,
    on_enter: Option<CallbackWith<T>>,
}

type Laid<T> = Rc<[(TableColumn<T>, f64)]>;

impl<T, K: Eq + Hash> Clone for Desk<T, K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T, K: Eq + Hash> Copy for Desk<T, K> {}

impl<T, K: Eq + Hash> PartialEq for Desk<T, K> {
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

    /// The columns shown, in their order.
    fn across(self) -> Vec<String> {
        (self.laid).with(|laid| laid.iter().map(|(column, _)| column.key.clone()).collect())
    }

    /// Tells the program the rows that anything is picked in.
    fn chooses(self) {
        if let Some(on_choose) = self.on_choose {
            let across = self.across();
            on_choose.call(self.picks.with(|picks| picks.rows(&across)));
        }
    }

    /// Puts the caret in the row at `to` and in column `on`; it alone is picked then, or all from where the last pick began.
    fn go(self, to: usize, extends: bool, on: Option<String>) {
        let rows = self.rows.get();
        let to = to.min(rows.len().saturating_sub(1));
        let across = self.across();
        let on = on
            .or_else(|| self.column.get())
            .or_else(|| across.first().cloned());
        let (Some((key, _)), Some(on)) = (rows.get(to), on) else {
            return;
        };
        self.row.set_if_changed(Some(key.clone()));
        self.column.set_if_changed(Some(on.clone()));
        let start = self.from.get().filter(|_| extends);
        let start = start.and_then(|(row, column)| Some((self.place(Some(&row))?, column)));
        if let Some((from, column)) = start {
            let place = |key: &str| across.iter().position(|one| one == key).unwrap_or(0);
            let (a, b) = (place(&column), place(&on));
            let run = &rows[from.min(to)..=from.max(to)];
            let run = run.iter().map(|(key, _)| key.clone()).collect();
            let columns = across[a.min(b)..=a.max(b)].iter().cloned().collect();
            (self.picks).with_mut(|picks| picks.pick(run, Some(columns), false));
        } else {
            self.from.set(Some((key.clone(), on.clone())));
            let (row, column) = (HashSet::from([key.clone()]), HashSet::from([on]));
            (self.picks).with_mut(|picks| picks.pick(row, Some(column), false));
        }
        self.chooses();
    }

    fn add(self, own: K, on: String) {
        self.row.set(Some(own.clone()));
        self.column.set(Some(on.clone()));
        self.from.set(Some((own.clone(), on.clone())));
        self.picks.with_mut(|picks| {
            if picks.has(&own, &on) {
                picks.take(own, on);
            } else {
                picks.pick(HashSet::from([own]), Some(HashSet::from([on])), true);
            }
        });
        self.chooses();
    }

    fn whole(self, rows: HashSet<K>, adds: bool) {
        self.picks.with_mut(|picks| picks.pick(rows, None, adds));
        self.chooses();
    }

    /// The key of the column at `at`, or of the last.
    fn key_at(self, at: usize) -> Option<String> {
        self.laid.with(|laid| {
            let column = laid.get(at).or(laid.last());
            column.map(|(column, _)| column.key.clone())
        })
    }

    /// The column under `x`, or none over the rows' numbers.
    fn column_under(self, x: f32) -> Option<String> {
        let x = x - Dp(self.before.get()).to_pixels_f32();
        if x < 0.0 {
            return None;
        }
        (self.laid).with(|laid| column_under(laid, x).map(|one| one.key.clone()))
    }

    fn pressed(self, own: K, at: Option<String>, adds: bool, runs: bool, again: bool) {
        match at {
            None => {
                self.row.set(Some(own.clone()));
                let first = self.key_at(0);
                self.from.set(first.map(|first| (own.clone(), first)));
                self.whole(HashSet::from([own]), adds);
            }
            Some(_) if again => self.enters(),
            Some(at) if adds => self.add(own, at),
            at => {
                if let Some(to) = self.place(Some(&own)) {
                    self.go(to, runs, at);
                }
            }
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

    fn ended(self, end: NameEnd, down: bool) {
        self.editing.set(None);
        if end == NameEnd::Away {
            return;
        }
        self.keys.get().request_focus();
        let row = self.row_at();
        if end == NameEnd::Next {
            let editable = |from| {
                let count = self.laid.with(|laid| laid.len());
                (from..count).find(|&at| self.can_edit(at))
            };
            let Some(at) = row else { return };
            if let Some(after) = editable(self.column_at() + 1) {
                self.go(at, false, self.key_at(after));
                self.editing.set(Some(String::new()));
            } else if at + 1 < self.rows.with(|rows| rows.len())
                && let Some(first) = editable(0)
            {
                self.go(at + 1, false, self.key_at(first));
                self.editing.set(Some(String::new()));
            }
        } else if down {
            self.go(row.map_or(0, |at| at + 1), false, None);
        }
    }

    fn copy(self) {
        let (rows, laid, across) = (self.rows.get(), self.laid.get(), self.across());
        let plain = |cell: String| cell.replace(['\t', '\n'], " ");
        let taken: Vec<(&T, HashSet<String>)> = self.picks.with(|picks| {
            let cells = rows.iter().map(|(key, row)| (row, picks.of(key, &across)));
            cells.filter(|(_, cells)| !cells.is_empty()).collect()
        });
        let wide = |column: &TableColumn<T>| taken.iter().any(|(_, on)| on.contains(&column.key));
        let wide: Vec<&TableColumn<T>> = (laid.iter().map(|(column, _)| column))
            .filter(|column| wide(column))
            .collect();
        let line = |(row, cells): &(&T, HashSet<String>)| {
            let written = wide.iter().map(|column| {
                if cells.contains(&column.key) {
                    plain((column.text)(row))
                } else {
                    String::new()
                }
            });
            written.collect::<Vec<_>>().join("\t")
        };
        let lines: Vec<String> = taken.iter().map(line).collect();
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
                self.whole(self.rows.with(all), false);
            }
            (Some(NamedKey::ArrowDown), _) => {
                self.go(at.map_or(0, |at| at + 1), event.is_shift_pressed(), None);
            }
            (Some(NamedKey::ArrowUp), _) => {
                self.go(
                    at.map_or(0, |at| at.saturating_sub(1)),
                    event.is_shift_pressed(),
                    None,
                );
            }
            (Some(NamedKey::ArrowLeft), _) => {
                let on = self.key_at(self.column_at().saturating_sub(1));
                self.go(at.unwrap_or(0), event.is_shift_pressed(), on);
            }
            (Some(NamedKey::ArrowRight), _) => {
                let on = self.key_at(self.column_at() + 1);
                self.go(at.unwrap_or(0), event.is_shift_pressed(), on);
            }
            (Some(NamedKey::Home), _) => self.go(0, event.is_shift_pressed(), None),
            (Some(NamedKey::End), _) => self.go(usize::MAX, event.is_shift_pressed(), None),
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
/// Rows and columns that are sorted, picked and edited, as a sheet of values.
///
/// A press picks a cell, a drag and Shift all up to another, and Ctrl one more; `chosen` are the rows anything is picked in,
/// and those a program chooses itself are picked whole. A press on a heading sorts by it, again turns it round, a third time gives the rows' own order. A heading is dragged
/// to move its column, its edge to size it, pressed twice there to fit it; and a right press picks the columns. Enter
/// or typing edits a cell that can be, Tab goes on and Enter down. Copying and pasting speak to spreadsheets. It fills
/// its room, and its head stays in view. Where a press is to pick a whole row it is a
/// [`tabular_list`](crate::tabular_list()).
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
/// - `numbers` — whether each row has its number in the rows' own order before it, which picks the row whole.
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
    numbers: Option<bool>,
) {
    let numbers = numbers.unwrap_or(false);
    let numbered: Rc<HashMap<K, usize>> = if numbers {
        let rows = rows.iter().enumerate();
        Rc::new(
            rows.map(|(at, row)| (key.call(row.clone()), at + 1))
                .collect(),
        )
    } else {
        Rc::default()
    };
    let before = if numbers {
        (26.0 + 7.0 * rows.len().to_string().len() as f64).max(56.0)
    } else {
        0.0
    };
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
        picks: remember(CellPicks::new),
        row: remember(|| None),
        column: remember(|| None),
        editing: remember(|| None),
        from: remember(|| None),
        before: remember(|| before),
        keys: remember(FocusRequester::new),
        on_choose,
        on_enter,
    };
    desk.rows.set_if_changed(sorted);
    desk.before.set_if_changed(before);
    remember_with_key(turns_of(&chosen), || {
        let all: Vec<String> = columns.iter().map(|column| column.key.clone()).collect();
        desk.picks.with_mut(|picks| picks.given(&chosen, &all));
    });
    launch(desk.row.get(), async move {
        if let Some(at) = desk.row_at() {
            keep_seen(list, at);
        }
    });
    let source = remember(InteractionState::new);
    box_with_constraints(move |given: Constraint| {
        let room = given.width.max.map_or(NARROW, |most| Dp::from(most).0);
        let laid = state
            .0
            .with(|kept| kept.laid(&columns, room - LANE - before));
        desk.laid.set_if_changed(laid.into());
        let (columns, numbered) = (columns.clone(), numbered.clone());
        // The rows go on under the lane of the bar, so that the ground of a chosen one reaches the edge.
        boxed()
            .modifier(Modifier::new().hoverable(source, true))
            .children(move || {
                let (columns, numbered) = (columns.clone(), numbered.clone());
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
                        table_rows(desk, list, numbered.clone()).menu_optional(menu);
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
    numbered: Rc<HashMap<K, usize>>,
    menu: Option<CallbackWith<T, Vec<MenuEntry>>>,
) {
    let whole: f64 = (desk.laid).with(|laid| laid.iter().map(|(_, wide)| wide).sum());
    let stands = Modifier::new()
        .width(Dp(whole + desk.before.get() + LANE))
        .weight_with_fill(1.0, false);
    let rows = desk.rows.get();
    let keyed = rows.clone();
    lazy_column()
        .modifier(picks_cells(middle_scroll(stands, list), desk, list))
        .state(list)
        .scrollbar_behavior(ScrollBarBehavior::Hidden)
        .estimated_item_size(Ditto::sizes().row)
        .items_with_key(
            rows.len(),
            move |at| keyed[at].0.clone(),
            move |at| {
                let (own, item) = rows[at].clone();
                let number = numbered.get(&own).copied();
                table_row(desk, at, own, item)
                    .number_optional(number)
                    .menu_optional(menu);
            },
        );
}

/// A press picks a cell or, on its number, a row; a drag goes on to where it is.
fn picks_cells<T: Clone + 'static, K: Clone + Eq + Hash + 'static>(
    under: Modifier,
    desk: Desk<T, K>,
    list: LazyListState,
) -> Modifier {
    under.pointer_input(list, move |mut scope| async move {
        let last = Cell::new(None);
        scope
            .await_each_gesture(|mut scope| {
                let last = &last;
                async move {
                    let (pass, left) = (PointerEventPass::Main, PressKeyEventType::Left);
                    let wanted = DownRequirement::Any;
                    let Some(down) = scope.await_first_down(pass, Some(left), wanted).await else {
                        return;
                    };
                    let place = down.local_position.unwrap_or(PxPosition::ZERO);
                    let key = |at: usize| {
                        (desk.rows).with(|rows| rows.get(at).map(|(key, _)| key.clone()))
                    };
                    let hit = list.visible_items().into_iter();
                    let hit = hit
                        .into_iter()
                        .find(|it| place.y >= it.offset && place.y < it.offset + it.size);
                    let Some(own) = hit.and_then(|it| key(it.index)) else {
                        return;
                    };
                    let at = desk.column_under(place.x);
                    let here = desk.row.get().as_ref() == Some(&own) && desk.column.get() == at;
                    if desk.editing.with(Option::is_some) && here {
                        return;
                    }
                    let held = down.key_modifiers;
                    let adds = held.control_key() || held.super_key();
                    let time = down.change.timestamp;
                    let again = at.is_some()
                        && here
                        && last.get().is_some_and(|last| time - last < DOUBLE_TAP);
                    last.set((!again).then_some(time));
                    desk.keys.get().request_focus();
                    desk.editing.set_if_changed(None);
                    desk.pressed(own.clone(), at.clone(), adds, held.shift_key(), again);
                    let mouse = down.change.pointer_id == MOUSE_POINTER_ID;
                    if again || adds || at.is_none() || !mouse {
                        return;
                    }
                    let mut onto = (own, at);
                    loop {
                        let event = scope.await_pointer_event(pass).await;
                        if event.is_cancelled() || !event.is_pressed(left) {
                            return;
                        }
                        let Some(place) = event.cursor_position else {
                            continue;
                        };
                        let shown = list.visible_items();
                        let (Some(first), Some(end)) = (shown.first(), shown.last()) else {
                            return;
                        };
                        let tall = list.viewport_end_offset();
                        // Beyond an end, the next row out of sight.
                        let index = if place.y < 0.0 {
                            first.index.saturating_sub(1)
                        } else {
                            let on = shown
                                .iter()
                                .find(|it| place.y < it.offset + it.size && place.y < tall);
                            on.map_or(end.index + usize::from(place.y > tall), |it| it.index)
                        };
                        let count = desk.rows.with(|rows| rows.len());
                        let Some(row) = key(index.min(count.saturating_sub(1))) else {
                            return;
                        };
                        let column = desk.column_under(place.x).or_else(|| desk.key_at(0));
                        let to = (row, column);
                        if to != onto {
                            onto = to.clone();
                            desk.pressed(to.0, to.1, false, true, false);
                        }
                    }
                }
            })
            .await;
    })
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
    let mut style = Ditto::types().body;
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
    let before = desk.before.get();
    let whole =
        before + LANE + (desk.laid).with(|laid| laid.iter().map(|(_, wide)| wide).sum::<f64>());
    // The column on its way, and the one it would go to.
    let carried = remember(|| None::<(String, String)>);
    context_menu(entries, move || {
        let columns = columns.clone();
        row()
            .modifier(
                Modifier::new()
                    .width(Dp(whole))
                    .height(HEAD)
                    .background(Ditto::colors().surface_highest),
            )
            .children(move || {
                if before > 0.0 {
                    spacer().modifier(Modifier::new().width(Dp(before)));
                }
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
            .padding_symmetric(CELL, Dp::ZERO);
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
                    .color(Ditto::colors().on_surface);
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

pub(crate) fn aligned(numeric: bool) -> MainAxisAlignment {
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
        let fits = Dp::from_pixels_f32(widest as f32).0 + CELL.0 * 2.0 + 16.0 + icons;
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
    at: usize,
    own: K,
    item: T,
    number: Option<usize>,
    menu: Option<CallbackWith<T, Vec<MenuEntry>>>,
) {
    let source = remember(InteractionState::new);
    let on = desk.row.with(|row| row.as_ref() == Some(&own));
    let cursor = desk.column.get().filter(|_| on);
    let across = desk.across();
    let picked_at = |at: Option<usize>| -> Vec<bool> {
        let key =
            at.and_then(|at| (desk.rows).with(|rows| rows.get(at).map(|(key, _)| key.clone())));
        let picked = key.map(|key| desk.picks.with(|picks| picks.of(&key, &across)));
        (across.iter())
            .map(|column| {
                picked
                    .as_ref()
                    .is_some_and(|picked| picked.contains(column))
            })
            .collect()
    };
    let near = [at.checked_sub(1), Some(at), Some(at + 1)].map(picked_at);
    let picked = near[1].clone();
    let colors = Ditto::colors();
    let ground = if at.is_multiple_of(2) {
        colors.surface_low
    } else {
        colors.surface_container
    };
    let hover = if source.with(InteractionState::is_hovered) {
        colors.state_hover
    } else {
        Color::TRANSPARENT
    };
    let before = desk.before.get();
    let caret = (cursor.as_ref())
        .and_then(|cursor| across.iter().position(|column| column == cursor))
        .filter(|&nth| picked[nth]);
    let stands = Modifier::new()
        .fill_max_width()
        .height(Ditto::sizes().row)
        .semantics(SemanticsArgs {
            selected: Some(picked.contains(&true)),
            role: Some(Role::Row),
            ..SemanticsArgs::default()
        })
        .hoverable(source, true)
        .background(ground)
        .background(hover)
        .draw_behind(move |scope: DrawScope| {
            let mut from = Dp(before).to_pixels_f32();
            let mut edges = vec![from];
            desk.laid.with(|laid| {
                for (_, wide) in laid.iter() {
                    from += Dp(*wide).to_pixels_f32();
                    edges.push(from);
                }
            });
            if edges.len() == near[1].len() + 1 {
                draw_picked(&scope, &colors, &edges, &near, caret);
            }
        });
    let of = item.clone();
    context_menu(
        move || menu.map_or_else(Vec::new, |menu| menu.call(of.clone())),
        move || {
            let (item, picked, cursor) = (item.clone(), picked.clone(), cursor.clone());
            row()
                .modifier(stands.clone())
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    if before > 0.0 {
                        let edges = Padding::new(Dp::ZERO, Dp::ZERO, Dp(14.0), Dp::ZERO);
                        text(number.map(|number| number.to_string()).unwrap_or_default())
                            .modifier(Modifier::new().width(Dp(before)).padding(edges))
                            .style(TextStyle {
                                font_features: Some("tnum"),
                                ..Ditto::types().caption
                            })
                            .color(Ditto::colors().on_surface_variant)
                            .align(TextAlign::End);
                    }
                    for (nth, (column, wide)) in desk.laid.get().iter().enumerate() {
                        let on = cursor.as_ref() == Some(&column.key);
                        let editing = desk.editing.get().filter(|_| on);
                        let picked = picked.get(nth) == Some(&true);
                        key(column.key.clone(), || {
                            cell(desk, item.clone(), column.clone(), *wide, picked, on)
                                .editing_optional(editing);
                        });
                    }
                });
        },
    );
}

/// The ground of the picked cells of a row whose columns begin and end at `edges`, and the part of the line round all
/// picked cells that runs here: where the cell beside, above or below isn't picked. `near` says which are in the row above,
/// this one and the one below. Corners are round only where two such sides meet. The inner corners are filled apart, as no
/// side reaches them.
fn draw_picked(
    scope: &DrawScope,
    colors: &DittoColors,
    edges: &[f32],
    near: &[Vec<bool>; 3],
    caret: Option<usize>,
) {
    if !near[1].contains(&true) {
        return;
    }
    let (mut ground, mut line, mut inside) =
        (CanvasPath::new(), CanvasPath::new(), CanvasPath::new());
    let (high, round) = (scope.height, Dp(6.0).to_pixels_f32());
    let notch = Dp(2.0).to_pixels_f32();
    let on = |row: usize, at: Option<usize>| {
        at.and_then(|at| near[row].get(at))
            .copied()
            .unwrap_or(false)
    };
    for at in 0..near[1].len() {
        if !on(1, Some(at)) {
            continue;
        }
        let (left, right) = (edges[at], edges[at + 1]);
        let (prior, next) = (at.checked_sub(1), Some(at + 1));
        let (up, down) = (on(0, Some(at)), on(2, Some(at)));
        let (start, end) = (on(1, prior), on(1, next));
        let corner = |a: bool, b: bool| if a || b { 0.0 } else { round };
        let radii = [
            corner(up, start),
            corner(up, end),
            corner(down, end),
            corner(down, start),
        ];
        ground.add_round_rect([left, 0.0], [right - left, high], radii);
        let sides = [!up, !end, !down, !start];
        outline(&mut line, [left, 0.0, right, high], radii, sides);
        // Where cells meet at an inner corner, the two lines leave a gap.
        let mut inner = |a: bool, b: bool, across: bool, x: f32, y: f32| {
            if a && b && !across {
                inside.add_rect([x - notch, y - notch], [notch * 2.0, notch * 2.0]);
            }
        };
        inner(up, start, on(0, prior), left, 0.0);
        inner(up, end, on(0, next), right, 0.0);
        inner(down, start, on(2, prior), left, high);
        inner(down, end, on(2, next), right, high);
    }
    scope.draw_path(&ground, colors.secondary_container);
    scope.clipped(&ground, |scope| {
        if let Some(nth) = caret {
            let light = colors.on_secondary_container.with_alpha(CARET);
            scope.draw_rect(
                [edges[nth], 0.0],
                [edges[nth + 1] - edges[nth], high],
                light,
            );
        }
        let stroke = CanvasPaint::stroke(colors.primary, Dp(4.0).to_pixels_f32());
        scope.draw_path(&line, stroke);
        scope.draw_path(&inside, colors.primary);
    });
}

/// Adds the top, right, bottom and left sides of a cell that are asked for, each with the round corner it shares with the
/// next.
fn outline(line: &mut CanvasPath, cell: [f32; 4], radii: [f32; 4], sides: [bool; 4]) {
    let [left, top, right, foot] = cell;
    let [a, b, c, d] = radii;
    let bend = 1.0 - 0.552_284_8;
    if sides[0] {
        line.move_to([left + a, top]).line_to([right - b, top]);
        if sides[1] {
            line.cubic_to(
                [right - b * bend, top],
                [right, top + b * bend],
                [right, top + b],
            );
        }
    }
    if sides[1] {
        line.move_to([right, top + b]).line_to([right, foot - c]);
        if sides[2] {
            line.cubic_to(
                [right, foot - c * bend],
                [right - c * bend, foot],
                [right - c, foot],
            );
        }
    }
    if sides[2] {
        line.move_to([right - c, foot]).line_to([left + d, foot]);
        if sides[3] {
            line.cubic_to(
                [left + d * bend, foot],
                [left, foot - d * bend],
                [left, foot - d],
            );
        }
    }
    if sides[3] {
        line.move_to([left, foot - d]).line_to([left, top + a]);
        if sides[0] {
            line.cubic_to(
                [left, top + a * bend],
                [left + a * bend, top],
                [left + a, top],
            );
        }
    }
}

#[compost]
fn cell<T: Clone + PartialEq + 'static, K: Clone + Eq + Hash + 'static>(
    desk: Desk<T, K>,
    item: T,
    column: TableColumn<T>,
    wide: f64,
    picked: bool,
    caret: bool,
    editing: Option<String>,
) {
    let colors = Ditto::colors();
    let ink = if picked {
        colors.on_secondary_container
    } else {
        colors.on_surface
    };
    row()
        .modifier(
            Modifier::new()
                .width(Dp(wide))
                .padding_symmetric(CELL, Dp::ZERO),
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
                .style(TextStyle {
                    font_weight: if caret && picked {
                        SEMI_BOLD
                    } else {
                        style.font_weight
                    },
                    ..style
                })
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
    inline_editor(
        says,
        move |typed| {
            if let Some(on_edit) = &column.on_edit {
                on_edit(&item, typed);
            }
        },
        move |end: NameEnd| desk.ended(end, down.get()),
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
