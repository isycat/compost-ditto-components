//! The tree of a model, a scene or files.

use std::{
    cell::{OnceCell, RefCell},
    collections::{HashMap, HashSet},
    hash::Hash,
    ops::Range,
    rc::Rc,
    time::Duration,
};

use compost_components::md3::{lazy_list::LazyListState, theme::TextStyle};
use compost_foundation::pointer_gestures::{TapHandlers, detect_double_tap_gestures};
use compost_ui::{
    CursorEventContent, DownRequirement, MOUSE_POINTER_ID, PointerEventPass, PressKeyEventType,
    PxPosition, modifier::FocusModifierExt as _, time::Instant,
};

use crate::{
    IconSize, MenuEntry, Moved, Shared, Takes, Tone,
    badge::dot,
    field::marked,
    icon_button,
    inline_edit::{NameEnd, inline_editor},
    item_list::row_arrow,
    kit::*,
    menu::context_menu_on,
    middle::middle_pressed,
    press::DOUBLE_TAP,
    reorder_list::ordered_rows,
    reveal,
};

/// A row of a [`tree`], as it stands now: a program gives only the rows that no folded one hides, from the top.
#[derive(Clone)]
pub struct TreeItem<K> {
    /// What tells it apart.
    pub key: K,
    /// Its name.
    pub name: String,
    /// How many rows it lies within.
    pub level: usize,
    /// Its icon.
    pub icon: Option<Symbol>,
    /// What the icon's colour says, as an operation's or a file kind's; no theme changes that.
    pub color: Option<Color>,
    /// What the icon does not say, in a word at the right: the first to go where there is no room.
    pub detail: String,
    /// Whether the rows in it show, or none where there are none.
    pub open: Option<bool>,
    /// Whether it is hidden in the view, or none where it cannot be.
    pub hidden: Option<bool>,
    /// Whether it is left out of the model.
    pub suppressed: bool,
    /// What is wrong with it, on a second line.
    pub wrong: String,
    /// Something in it is wrong.
    pub troubled: bool,
    /// What it is besides, after its name, in this order: linked, locked, imported.
    pub marks: Vec<Symbol>,
    /// What to call a thing that is only being made, whose row stands where it will be: seen while its name is typed.
    pub asks: String,
    /// Takes it out, by the cross that its row has under the pointer, while it is chosen, and always at
    /// the larger sizes; without, a row has none.
    pub on_remove: Option<Handler>,
    /// Whether it is locked, or none where it cannot be: its row has a lock, faint while it is not, and shows its
    /// eye at all times.
    pub locked: Option<bool>,
    /// Locks it, or unlocks it, by that lock.
    pub on_lock: Handler<bool>,
    /// The letters of its name that a search found, by their bytes, as [`matched`](crate::matched()) tells them: they are
    /// marked.
    pub hits: Vec<Range<usize>>,
    /// It takes no part now, though it is neither hidden nor suppressed: its row is as dim as a hidden one's.
    pub inactive: bool,
    /// Goes on its row.
    pub modifier: Modifier,
    /// A small button or mark of the program's own at its row's end, before the lock.
    pub trail: Option<Handler>,
}

/// Whether it has the same row, whatever it does: many programs make their items anew each time, and only a row that looks
/// different is drawn again.
impl<K: PartialEq> PartialEq for TreeItem<K> {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
            && self.name == other.name
            && self.level == other.level
            && self.icon == other.icon
            && self.color == other.color
            && self.detail == other.detail
            && (self.open, self.hidden, self.suppressed)
                == (other.open, other.hidden, other.suppressed)
            && self.wrong == other.wrong
            && self.troubled == other.troubled
            && self.marks == other.marks
            && self.asks == other.asks
            && self.on_remove == other.on_remove
            && self.locked == other.locked
            && (self.locked.is_none() || self.on_lock == other.on_lock)
            && self.hits == other.hits
            && self.inactive == other.inactive
            && self.modifier == other.modifier
            && self.trail == other.trail
    }
}

impl<K> TreeItem<K> {
    /// A row by its name.
    pub fn new(key: K, name: impl Into<String>) -> Self {
        Self {
            key,
            name: name.into(),
            level: 0,
            icon: None,
            color: None,
            detail: String::new(),
            open: None,
            hidden: None,
            suppressed: false,
            wrong: String::new(),
            troubled: false,
            marks: Vec::new(),
            asks: String::new(),
            on_remove: None,
            locked: None,
            on_lock: Handler::new(|_| ()),
            hits: Vec::new(),
            inactive: false,
            modifier: Modifier::new(),
            trail: None,
        }
    }

    /// Takes it out, by the cross that its row has.
    pub fn on_remove(mut self, on_remove: impl Fn() + 'static) -> Self {
        self.on_remove = Some(Handler::new(move |()| on_remove()));
        self
    }

    /// Whether it is locked.
    pub fn locked(mut self, locked: bool) -> Self {
        self.locked = Some(locked);
        self
    }

    /// Locks it, or unlocks it, by its row's lock.
    pub fn on_lock(mut self, on_lock: impl Fn(bool) + 'static) -> Self {
        self.on_lock = Handler::new(on_lock);
        self
    }

    /// How many rows it lies within.
    pub fn level(mut self, level: usize) -> Self {
        self.level = level;
        self
    }

    /// Its icon.
    pub fn icon(mut self, icon: Symbol) -> Self {
        self.icon = Some(icon);
        self
    }

    /// What the icon's colour says.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// What the icon does not say.
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = detail.into();
        self
    }

    /// Whether the rows in it show.
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Whether it is hidden in the view.
    pub fn hidden(mut self, hidden: bool) -> Self {
        self.hidden = Some(hidden);
        self
    }

    /// Whether it is left out of the model.
    pub fn suppressed(mut self, suppressed: bool) -> Self {
        self.suppressed = suppressed;
        self
    }

    /// What is wrong with it.
    pub fn wrong(mut self, wrong: impl Into<String>) -> Self {
        self.wrong = wrong.into();
        self
    }

    /// Whether something in it is wrong.
    pub fn troubled(mut self, troubled: bool) -> Self {
        self.troubled = troubled;
        self
    }

    /// What it is besides.
    pub fn marks(mut self, marks: Vec<Symbol>) -> Self {
        self.marks = marks;
        self
    }

    /// What to call a thing that is only being made.
    pub fn asks(mut self, asks: impl Into<String>) -> Self {
        self.asks = asks.into();
        self
    }

    /// The letters of its name that a search found, by their bytes.
    pub fn hits(mut self, hits: Vec<Range<usize>>) -> Self {
        self.hits = hits;
        self
    }

    /// Whether it takes no part now.
    pub fn inactive(mut self, inactive: bool) -> Self {
        self.inactive = inactive;
        self
    }

    /// Goes on its row.
    pub fn modifier(mut self, modifier: Modifier) -> Self {
        self.modifier = modifier;
        self
    }

    /// A small button or mark of the program's own at its row's end.
    pub fn trail(mut self, draws: impl Fn() + 'static) -> Self {
        self.trail = Some(Handler::new(move |()| draws()));
        self
    }
}

/// How much is seen of the lock of a row that is not locked: enough to find it, and less than of one that is.
const UNLOCKED: f32 = 0.45;

/// What a tree does for its rows.
#[derive(Clone, PartialEq)]
struct Does<K: Eq + Hash + 'static> {
    on_choose: CallbackWith<HashSet<K>>,
    on_open: CallbackWith<(K, bool)>,
    on_enter: CallbackWith<K>,
    on_rename: Option<CallbackWith<(K, String)>>,
    on_press: Option<CallbackWith<K>>,
    on_preview: Option<CallbackWith<K>>,
    on_hide: CallbackWith<(HashSet<K>, bool)>,
    on_light: CallbackWith<Option<K>>,
    menu: Option<CallbackWith<K, Vec<MenuEntry>>>,
    files: bool,
    on_naming: Option<CallbackWith<Option<K>>>,
    naming: Option<K>,
    on_middle: Option<CallbackWith<K>>,
    letters: bool,
    takes_empty: bool,
}

/// Where a tree is now.
#[derive(Clone)]
struct Now<K> {
    items: Rc<[TreeItem<K>]>,
    chosen: HashSet<K>,
    /// Made only as something is chosen or done: drawing a long list's rows needs none.
    places: Rc<OnceCell<HashMap<K, usize>>>,
}

impl<K: Eq + Hash> PartialEq for Now<K> {
    fn eq(&self, other: &Self) -> bool {
        self.items == other.items && self.chosen == other.chosen
    }
}

impl<K: Clone + Eq + Hash> Now<K> {
    fn at(&self, key: &K) -> Option<usize> {
        let all = || self.items.iter().enumerate();
        let places =
            (self.places).get_or_init(|| all().map(|(at, it)| (it.key.clone(), at)).collect());
        places.get(key).copied()
    }

    /// The row the one at `at` lies in.
    fn parent(&self, at: usize) -> Option<usize> {
        let level = self.items.get(at)?.level;
        (0..at).rev().find(|&at| self.items[at].level < level)
    }

    /// Whether the row at `at` is `key`, or lies in it.
    fn lies_in(&self, at: Option<usize>, key: &K) -> bool {
        std::iter::successors(at, |&at| self.parent(at)).any(|at| self.items[at].key == *key)
    }
}

/// A tree's own state, which its keys and its rows share.
struct Walk<K: Eq + Hash + 'static> {
    now: State<Now<K>>,
    does: State<Does<K>>,
    keys: State<FocusRequester>,
    from: State<Option<K>>,
    cursor: State<Option<K>>,
    begun: State<Option<K>>,
    /// What is chosen, in the order it was, as far as it was chosen here.
    ordered: State<Rc<RefCell<Vec<K>>>>,
    /// Whether the pointer chose last: what it is on moves no further than it must, or a second press falls beside it.
    pointed: State<bool>,
    /// Eyes the pointer goes down over with its button held all become as the first did.
    sweeping: State<Option<bool>>,
    jump: State<Rc<RefCell<Jump>>>,
    /// What was chosen here last: anything else was chosen elsewhere, and the keys go on from that.
    own: State<HashSet<K>>,
    /// The row that was pressed last, whose menu a right press opens; none where that was beside them all.
    under: State<Option<K>>,
    /// The rows as last given, for what they do, which their looks say nothing of.
    given: State<Rc<RefCell<Rc<[TreeItem<K>]>>>>,
}

impl<K: Eq + Hash> Clone for Walk<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K: Eq + Hash> Copy for Walk<K> {}

impl<K: Eq + Hash> PartialEq for Walk<K> {
    fn eq(&self, other: &Self) -> bool {
        self.now == other.now
    }
}

impl<K: Clone + Eq + Hash + 'static> Walk<K> {
    fn does(self) -> Does<K> {
        self.does.get()
    }

    /// Whose name is being typed.
    fn renamed(self) -> Option<K> {
        let (told, naming) =
            (self.does).with(|does| (does.on_naming.is_some(), does.naming.clone()));
        if told { naming } else { self.begun.get() }
    }

    fn name(self, key: Option<K>) {
        match self.does().on_naming {
            Some(on_naming) => on_naming.call(key),
            None => self.begun.set(key),
        }
    }

    /// What is chosen, the latest last; from the top where that was not chosen here.
    fn in_order(self) -> Vec<K> {
        let ordered = self.ordered.get();
        let ordered = ordered.borrow();
        self.now.with(|now| {
            let held = |key: &K| now.chosen.contains(key);
            if ordered.len() == now.chosen.len() && ordered.iter().all(held) {
                return ordered.clone();
            }
            let keys = now.items.iter().map(|item| &item.key);
            keys.filter(|key| held(key)).cloned().collect()
        })
    }

    fn press(self, key: K, adds: bool, runs: bool) {
        let now = self.now.get();
        self.cursor.set(Some(key.clone()));
        let mut ordered = if adds { self.in_order() } else { Vec::new() };
        let mut chosen: HashSet<K> = ordered.iter().cloned().collect();
        let mut add = |key: &K| {
            if chosen.insert(key.clone()) {
                ordered.push(key.clone());
            }
        };
        if runs {
            let from = self.from.get().unwrap_or_else(|| key.clone());
            let from = now.at(&from).unwrap_or(0);
            let to = now.at(&key).unwrap_or(0);
            let run = &now.items[from.min(to)..=from.max(to)];
            run.iter().for_each(|item| add(&item.key));
        } else if adds && now.chosen.contains(&key) {
            chosen.remove(&key);
            ordered.retain(|one| *one != key);
        } else {
            add(&key);
        }
        *self.ordered.get().borrow_mut() = ordered;
        self.own.set(chosen.clone());
        self.does().on_choose.call(chosen);
        if !runs {
            self.from.set(Some(key));
        }
    }

    fn step(self, to: usize, extends: bool) {
        let key = self.now.with(|now| {
            let last = now.items.len().saturating_sub(1);
            now.items.get(to.min(last)).map(|item| item.key.clone())
        });
        if let Some(key) = key {
            self.pointed.set(false);
            self.press(key, false, extends);
        }
    }

    fn hears(self, event: &KeyEvent) -> bool {
        let now = self.now.get();
        if !event.is_key_down() || self.renamed().is_some() || now.items.is_empty() {
            return false;
        }
        let does = self.does();
        let at = (self.cursor.get().and_then(|key| now.at(&key)))
            .or_else(|| (now.items.iter()).position(|item| now.chosen.contains(&item.key)));
        let extends = event.is_shift_pressed();
        match event.named() {
            Some(NamedKey::ArrowDown) => self.step(at.map_or(0, |at| at + 1), extends),
            Some(NamedKey::ArrowUp) => self.step(at.map_or(0, |at| at.saturating_sub(1)), extends),
            Some(NamedKey::Home) => self.step(0, extends),
            Some(NamedKey::End) => self.step(now.items.len() - 1, extends),
            _ if (event.is_ctrl_pressed() || event.is_meta_pressed())
                && matches!(event.character(), Some('a' | 'A')) =>
            {
                does.on_choose
                    .call(now.items.iter().map(|item| item.key.clone()).collect());
            }
            named => {
                let Some(at) = at else { return false };
                let item = &now.items[at];
                let own = item.key.clone();
                let opens = |open| does.on_open.call((own.clone(), open));
                match named {
                    Some(NamedKey::ArrowLeft) => {
                        if item.open == Some(true) {
                            opens(false);
                        } else if let Some(parent) = now.parent(at) {
                            self.step(parent, false);
                        }
                    }
                    Some(NamedKey::ArrowRight) => match item.open {
                        Some(false) => opens(true),
                        Some(true) => self.step(at + 1, false),
                        None => {}
                    },
                    Some(NamedKey::Enter) => does.on_enter.call(own),
                    Some(NamedKey::F2) if does.on_rename.is_some() && does.on_naming.is_none() => {
                        self.name(Some(own));
                    }
                    _ => return self.jumps(event, &now, at),
                }
            }
        }
        true
    }

    fn jumps(self, event: &KeyEvent, now: &Now<K>, at: usize) -> bool {
        let space = event.is(NamedKey::Space);
        let jump = self.jump.get();
        if let Some(on_preview) = self.does().on_preview.filter(|_| space)
            && jump.borrow().idle()
        {
            on_preview.call(now.items[at].key.clone());
            return true;
        }
        if !self.does.with(|does| does.letters)
            || (event.is_ctrl_pressed() || event.is_meta_pressed())
            || event.is_alt_pressed()
        {
            return false;
        }
        let Some(letter) = event.character().or(space.then_some(' ')) else {
            return false;
        };
        let names: Vec<&str> = now.items.iter().map(|item| item.name.as_str()).collect();
        let found = jump.borrow_mut().to(letter, &names, at);
        if let Some(found) = found {
            self.step(found, false);
        }
        true
    }

    /// What was chosen elsewhere is where the keys go on from.
    fn chosen_elsewhere(self) {
        let chosen = self.now.with(|now| now.chosen.clone());
        if chosen.is_empty() || self.own.with(|own| *own == chosen) {
            return;
        }
        let within = |key: State<Option<K>>| {
            key.with(|key| key.as_ref().is_some_and(|key| chosen.contains(key)))
        };
        if !within(self.cursor) {
            self.cursor.set(self.in_order().pop());
        }
        if !within(self.from) {
            self.from.set(self.cursor.get());
        }
    }

    /// The row of `key` as the program gave it last.
    fn item(self, key: &K) -> Option<TreeItem<K>> {
        let at = self.now.with(|now| now.at(key))?;
        let given = self.given.get();
        let given = given.borrow();
        given.get(at).filter(|item| item.key == *key).cloned()
    }

    /// Hides or shows `key`, and all that is chosen with it.
    fn hides(self, key: &K, hidden: bool) {
        let chosen = self.now.with(|now| now.chosen.clone());
        let which = if chosen.contains(key) {
            chosen
        } else {
            HashSet::from([key.clone()])
        };
        self.sweeping.set(Some(hidden));
        self.does().on_hide.call((which, hidden));
    }

    /// The pointer came over the eye of `key`.
    fn eyes(self, key: &K, hidden: bool) {
        if let Some(to) = self.sweeping.get().filter(|to| *to != hidden) {
            self.does().on_hide.call((HashSet::from([key.clone()]), to));
        }
    }
}

/// # tree
///
/// The tree of a model, a scene or files, or a plain list of such things.
///
/// A press chooses, Ctrl adds and Shift takes the run between; a press on empty space clears. The arrows move, fold and
/// open, letters jump, Enter edits, F2 renames, Space previews. Rows are dragged to another place, and dragging down
/// the eyes changes many.
///
/// A short list of parts inside a panel is a [`nested_list`](crate::nested_list()), which shares nothing with this.
///
/// ## Parameters
///
/// - `items` — the rows that no folded one hides, from the top.
/// - `chosen` — the rows that are chosen.
/// - `on_choose` — takes the rows to be chosen instead.
/// - `modifier` — layout around it.
/// - `on_open` — takes which is to be opened or folded.
/// - `on_enter` — edits a row, on Enter or a double press.
/// - `on_rename` — takes a row's new name; without it none is renamed.
/// - `on_press` — hears a press without Ctrl or Shift besides, as in a tree of files, where one opens what it falls on.
/// - `on_preview` — shows a row in full, on Space.
/// - `on_hide` — takes which are to be hidden or shown.
/// - `on_move` — puts rows in another place, by dragging.
/// - `refuses` — why what is dragged cannot go there, or none where it can. A row never goes into itself.
/// - `into_rows` — whether a row takes others in, as it does unless said otherwise.
/// - `lit` — the thing under the pointer in the view, whose row lights.
/// - `on_light` — tells of the row under the pointer here.
/// - `menu` — what else can be done with a row.
/// - `files` — whether they are files, which keep their ending when renamed.
/// - `lazy` — given, the tree scrolls itself, for a long one.
/// - `on_naming` — given, the program says whose name is being typed, as from a menu or for a thing it is making, and its
///   own keys begin it, not F2. It is told of the row to name next, or none where there is none.
/// - `naming` — whose name is being typed, for a program that says so.
/// - `on_middle` — hears a middle press on a row, which chooses nothing, as where it opens the thing in a tab of its own.
/// - `letters` — whether letters typed go to the name that starts so, as they do unless said otherwise. Without, they are
///   left to a program whose tools they pick.
/// - `takes_empty` — an empty name typed is one too, as for a thing that is then called by its kind again.
/// - `ordered` — whether rows stand in an order that dragging changes, as they do unless said otherwise. Without, a thing
///   is only ever dragged into another, and the whole row takes it.
/// - `takes` — what it does with things dragged to it from elsewhere in the window, as from a grid of elements.
/// - `gap` — between two rows, 1 unless given.
#[compost]
pub fn tree<K: Clone + Eq + Hash + 'static>(
    items: Vec<TreeItem<K>>,
    chosen: HashSet<K>,
    on_choose: CallbackWith<HashSet<K>>,
    modifier: Option<Modifier>,
    on_open: Option<CallbackWith<(K, bool)>>,
    on_enter: Option<CallbackWith<K>>,
    on_rename: Option<CallbackWith<(K, String)>>,
    on_press: Option<CallbackWith<K>>,
    on_preview: Option<CallbackWith<K>>,
    on_hide: Option<CallbackWith<(HashSet<K>, bool)>>,
    on_move: Option<CallbackWith<Moved<K>>>,
    refuses: Option<CallbackWith<Moved<K>, Option<String>>>,
    into_rows: Option<bool>,
    lit: Option<Shared<K>>,
    on_light: Option<CallbackWith<Option<K>>>,
    menu: Option<CallbackWith<K, Vec<MenuEntry>>>,
    files: Option<bool>,
    lazy: Option<LazyListState>,
    on_naming: Option<CallbackWith<Option<K>>>,
    naming: Option<Shared<K>>,
    on_middle: Option<CallbackWith<K>>,
    letters: Option<bool>,
    takes_empty: Option<bool>,
    ordered: Option<bool>,
    takes: Option<Takes<K>>,
    gap: Option<Dp>,
) {
    let items: Rc<[TreeItem<K>]> = items.into();
    let now = Now {
        items: items.clone(),
        chosen,
        places: Rc::default(),
    };
    let on_open = on_open.unwrap_or_else(CallbackWith::default_value);
    let does = Does {
        on_choose,
        on_open,
        on_enter: on_enter.unwrap_or_else(CallbackWith::default_value),
        on_rename,
        on_press,
        on_preview,
        on_hide: on_hide.unwrap_or_else(CallbackWith::default_value),
        on_light: on_light.unwrap_or_else(CallbackWith::default_value),
        menu,
        files: files.unwrap_or(false),
        on_naming,
        naming: naming.and_then(Shared::same),
        on_middle,
        letters: letters.unwrap_or(true),
        takes_empty: takes_empty.unwrap_or(false),
    };
    let walk = Walk {
        now: remember(|| now.clone()),
        does: remember(|| does.clone()),
        keys: remember(FocusRequester::new),
        from: remember(|| None),
        cursor: remember(|| None),
        begun: remember(|| None),
        ordered: remember(Rc::default),
        pointed: remember(|| false),
        sweeping: remember(|| None),
        jump: remember(Rc::default),
        own: remember(|| now.chosen.clone()),
        under: remember(|| None),
        given: remember(|| Rc::new(RefCell::new(items.clone()))),
    };
    *walk.given.get().borrow_mut() = items;
    walk.now.set_if_changed(now.clone());
    walk.does.set_if_changed(does);
    launch(turns_of(&now.chosen), async move {
        walk.chosen_elsewhere();
    });
    if let Some(lazy) = lazy {
        let place = move |key: Option<K>| walk.now.with(|now| key.and_then(|key| now.at(&key)));
        // What is chosen elsewhere scrolls into view here, and so does the row whose name is asked for.
        launch(turns_of(&now.chosen), async move {
            if let Some(at) = place(walk.in_order().pop()) {
                reveal(lazy, at, !walk.pointed.get());
            }
        });
        let renamed = walk.renamed();
        let at = place(renamed.clone());
        launch((renamed, at), async move {
            if let Some(at) = at {
                reveal(lazy, at, true);
            }
        });
    }
    let keys = walk.keys.get();
    let clears = CallbackWith::new(move |_: PxPosition| {
        keys.request_focus();
        on_choose.call(HashSet::new());
    });
    let stands = modifier
        .unwrap_or_default()
        .focus_requester(keys)
        .on_key_event(move |event| walk.hears(event))
        .focusable()
        .pointer_input_once(move |mut scope| async move {
            let handlers = TapHandlers {
                on_tap: Some(clears),
                on_double_tap: None,
            };
            detect_double_tap_gestures(&mut scope, handlers).await;
        })
        .pointer_input_once(move |mut scope| async move {
            loop {
                let event = scope.await_pointer_event(PointerEventPass::Main).await;
                if event.is_cancelled() {
                    return;
                }
                if event.is_release() {
                    walk.sweeping.set_if_changed(None);
                }
            }
        })
        // Before the row that is pressed says so.
        .pointer_input_once(move |mut scope| async move {
            loop {
                let event = scope.await_pointer_event(PointerEventPass::Initial).await;
                if event.is_cancelled() {
                    return;
                }
                if event.is_press() {
                    walk.under.set_if_changed(None);
                }
            }
        });
    let offered = move || -> Vec<MenuEntry> {
        let Some(key) = walk.under.get() else {
            return Vec::new();
        };
        // The menu speaks of what is chosen, so a right press outside it chooses first.
        if !walk.now.with(|now| now.chosen.contains(&key)) {
            walk.press(key.clone(), false, false);
        }
        let menu = walk.does().menu;
        menu.map_or_else(Vec::new, |menu| menu.call(key))
    };
    let on_a_row = move || walk.under.with(Option::is_some);
    let rows: Vec<K> = now.items.iter().map(|item| item.key.clone()).collect();
    let own = refuses;
    let lit = lit.and_then(Shared::same);
    let chosen: Vec<K> = now.chosen.iter().cloned().collect();
    let indent = Ditto::sizes().indent.0;
    // One menu for all rows: one for each would be made for every row that scrolls or is found.
    boxed().modifier(stands).children(move || {
        let (rows, lit, chosen, takes) = (rows.clone(), lit.clone(), chosen.clone(), takes.clone());
        context_menu_on(offered, on_a_row, move || {
            let lit = lit.clone();
            ordered_rows(rows.clone(), move |(at, key): (usize, K)| {
                let renaming = walk.renamed().as_ref() == Some(&key);
                let found = walk.now.with(|now| {
                    let chosen = |at: Option<usize>| {
                        let item = at.and_then(|at| now.items.get(at));
                        item.is_some_and(|item| now.chosen.contains(&item.key))
                    };
                    let standing = Standing {
                        chosen: now.chosen.contains(&key),
                        joins: [chosen(at.checked_sub(1)), chosen(Some(at + 1))],
                        lit: lit.as_ref() == Some(&key),
                        renaming,
                        carried: on_move.is_some(),
                    };
                    Some((now.items.get(at)?.clone(), standing))
                });
                if let Some((item, standing)) = found {
                    tree_row(walk, item, standing);
                }
            })
            .on_move_optional(on_move)
            .row_height(Ditto::sizes().row)
            .modifier(Modifier::new().fill_max_width())
            .chosen(chosen.clone())
            .indent(move |key: K| {
                let level = walk.now.with(|now| {
                    let at = now.at(&key);
                    at.map_or(0, |at| now.items[at].level)
                });
                Dp(indent * level as f64 + 20.0)
            })
            .into_rows(into_rows.unwrap_or(true))
            .refuses(move |moved: Moved<K>| {
                let inside = walk.now.with(|now| {
                    let to = now.at(&moved.to.at);
                    moved.rows.iter().any(|row| now.lies_in(to, row))
                });
                if inside {
                    Some(String::new())
                } else {
                    own.and_then(|refuses| refuses.call(moved))
                }
            })
            .on_rest(move |key: K| {
                let folded = walk.now.with(|now| {
                    let at = now.at(&key);
                    at.is_some_and(|at| now.items[at].open == Some(false))
                });
                if folded {
                    on_open.call((key, true));
                }
            })
            .between(ordered.unwrap_or(true))
            .takes_optional(takes.clone())
            .gap(gap.unwrap_or(Dp(1.0)))
            .lazy_optional(lazy);
        });
    });
}

/// How soon a letter follows the last to go on with the same name.
const JUMP: Duration = Duration::from_millis(900);

/// Letters typed soon after one another, which go to the next name that starts so.
#[derive(Default)]
pub(crate) struct Jump {
    typed: String,
    last: Option<Instant>,
}

impl Jump {
    /// Whether nothing was typed lately.
    pub(crate) fn idle(&self) -> bool {
        let lately = self.last.is_some_and(|last| last.elapsed() <= JUMP);
        self.typed.is_empty() || !lately
    }

    /// Where `letter` goes from the name at `from`.
    pub(crate) fn to(&mut self, letter: char, names: &[&str], from: usize) -> Option<usize> {
        if self.idle() {
            self.typed.clear();
        }
        // The same letter again goes on to the next.
        if !self.typed.chars().eq([letter]) {
            self.typed.push(letter);
        }
        self.last = Some(Instant::now());
        let one = self.typed.chars().nth(1).is_none();
        let start = if one { from + 1 } else { from };
        let typed = self.typed.to_lowercase();
        (0..names.len())
            .map(|at| (at + start) % names.len())
            .find(|&at| names[at].to_lowercase().starts_with(&typed))
    }
}

/// How a row stands among the others.
#[derive(Clone, Copy, PartialEq)]
struct Standing {
    chosen: bool,
    /// Whether the rows above and below are chosen too.
    joins: [bool; 2],
    lit: bool,
    renaming: bool,
    /// Whether rows can be dragged.
    carried: bool,
}

#[compost]
fn tree_row<K: Clone + Eq + Hash + 'static>(walk: Walk<K>, item: TreeItem<K>, standing: Standing) {
    let Standing {
        chosen,
        joins,
        lit,
        carried,
        ..
    } = standing;
    let hovered = remember(|| false);
    let round = Ditto::sizes().field_radius;
    // Chosen rows one under another are one block.
    let [top, foot] = joins.map(|joins| if chosen && joins { Dp(2.0) } else { round });
    let colors = Ditto::colors();
    let own = item.key.clone();
    // Whether the press on it now is the second of two.
    let again = remember(|| false);
    let (chooses, enters, middles) = (own.clone(), own.clone(), own);
    let look = SemanticsArgs {
        role: Some(Role::Button),
        selected: Some(chosen),
        ..SemanticsArgs::default()
    };
    let mut stands = item.modifier.clone().fill_max_width().semantics(look);
    if chosen || hovered.get() || lit {
        let ground = if chosen {
            colors.secondary_container
        } else {
            colors.state_hover
        };
        stands = stands.background_with_shape(ground, corners([top, top, foot, foot]));
    }
    let on_middle = walk.does.with(|does| does.on_middle);
    let on_middle = on_middle.map(|does| Callback::new(move || does.call(middles.clone())));
    let taking = middle_pressed(stands, on_middle)
        .pointer_input(carried, move |scope| {
            let chooses = chooses.clone();
            async move {
                let mut scope = scope;
                scope
                    .await_each_gesture(move |mut scope| {
                        let chooses = chooses.clone();
                        async move {
                            let pass = PointerEventPass::Main;
                            let unconsumed = DownRequirement::Unconsumed;
                            let Some(mut down) =
                                scope.await_first_down(pass, None, unconsumed).await
                            else {
                                return;
                            };
                            let mouse = down.change.pointer_id == MOUSE_POINTER_ID;
                            let left = CursorEventContent::Pressed(PressKeyEventType::Left);
                            if mouse && down.change.content != left {
                                return;
                            }
                            let held = down.key_modifiers;
                            // Chosen as it is let go, so that dragging one of many takes them all, or a finger scrolls;
                            // at once where a press can become neither.
                            if mouse && !carried {
                                down.consume();
                            }
                            loop {
                                if mouse && !carried {
                                    break;
                                }
                                let mut event = scope.await_pointer_event(pass).await;
                                if event.is_cancelled() || event.is_consumed() {
                                    return;
                                }
                                if !event.is_pressed(PressKeyEventType::Left) {
                                    event.consume();
                                    break;
                                }
                                // The list, or what scrolls, hears a movement after the row, and makes it its own only then.
                                let after =
                                    scope.await_pointer_event(PointerEventPass::Final).await;
                                if after.is_consumed() {
                                    // Dragged, it is Escape that puts it back, so the tree has to hear the keys.
                                    if mouse {
                                        walk.keys.get().request_focus();
                                    }
                                    return;
                                }
                            }
                            // The second of two may have begun a name, which has the keyboard now.
                            if !again.get() {
                                walk.keys.get().request_focus();
                            }
                            walk.pointed.set(true);
                            let adds = held.control_key() || held.super_key();
                            let runs = held.shift_key();
                            walk.press(chooses.clone(), adds, runs);
                            let on_press = walk.does().on_press.filter(|_| !adds && !runs);
                            if let Some(on_press) = on_press {
                                on_press.call(chooses);
                            }
                        }
                    })
                    .await
            }
        })
        .pointer_input_once(move |mut scope| {
            let enters = enters.clone();
            async move {
                // Whether the pointer is on it, and two presses soon after one another; the first has chosen already.
                let mut last = None::<Instant>;
                loop {
                    let event = scope.await_pointer_event(PointerEventPass::Initial).await;
                    if event.is_cancelled() {
                        return;
                    }
                    if event.is_enter() || event.is_exit() {
                        hovered.set_if_changed(event.is_enter());
                        let on = event.is_enter().then(|| enters.clone());
                        walk.does().on_light.call(on);
                    }
                    if event.is_press() && event.is_pointer_inside() {
                        walk.under.set_if_changed(Some(enters.clone()));
                    }
                    let Some(press) = event.changes.first() else {
                        continue;
                    };
                    let mouse = press.pointer_id == MOUSE_POINTER_ID;
                    if !event.is_press()
                        || !event.is_pointer_inside()
                        || mouse && !event.is_pressed(PressKeyEventType::Left)
                    {
                        continue;
                    }
                    let time = press.timestamp;
                    let twice = last.is_some_and(|last| time - last < DOUBLE_TAP);
                    again.set_if_changed(twice);
                    if twice {
                        last = None;
                        walk.does().on_enter.call(enters.clone());
                    } else {
                        last = Some(time);
                    }
                }
            }
        });
    let item = item.clone();
    column().modifier(taking.clone()).children(move || {
        tree_line(walk, item.clone(), standing, hovered.get());
        if !item.wrong.is_empty() {
            let left = 48.0 + Ditto::sizes().indent.0 * item.level as f64;
            text(item.wrong.clone())
                .modifier(Modifier::new().padding(Padding::new(
                    Dp(left),
                    Dp::ZERO,
                    Dp(8.0),
                    Dp(6.0),
                )))
                .style(Ditto::types().caption)
                .color(Ditto::colors().error)
                .lines(3);
        }
    });
}

#[compost]
fn tree_line<K: Clone + Eq + Hash + 'static>(
    walk: Walk<K>,
    item: TreeItem<K>,
    standing: Standing,
    hovered: bool,
) {
    let chosen = standing.chosen;
    let sizes = Ditto::sizes();
    let left = 6.0 + sizes.indent.0 * item.level as f64;
    row()
        .modifier(
            Modifier::new()
                .fill_max_width()
                .height(sizes.row)
                .padding(Padding::new(Dp(left), Dp::ZERO, Dp(4.0), Dp::ZERO)),
        )
        .item_spacing(Dp(6.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            let colors = Ditto::colors();
            let dim = item.hidden == Some(true) || item.suppressed || item.inactive;
            let ink = if chosen {
                colors.on_secondary_container
            } else if dim {
                colors.on_surface_variant
            } else {
                colors.on_surface
            };
            if let Some(open) = item.open {
                let own = item.key.clone();
                row_arrow(open, item.name.clone(), move |open| {
                    walk.does().on_open.call((own.clone(), open));
                });
            } else {
                spacer().modifier(Modifier::new().size(Dp(14.0), Dp(14.0)));
            }
            if let Some(symbol) = item.icon {
                let plain = if chosen {
                    ink
                } else {
                    colors.on_surface_variant
                };
                icon(symbol)
                    .modifier(Modifier::new().alpha(if dim { 0.5 } else { 1.0 }))
                    .size(Dp(if Ditto::touch() { 24.0 } else { 16.0 }))
                    .tint(item.color.unwrap_or(plain));
            }
            tree_name(walk, item.clone(), ink, standing);
            if !item.wrong.is_empty() {
                icon(DittoIcons::ERROR)
                    .size(sizes.small_icon)
                    .tint(colors.error);
            }
            let live = hovered || chosen || Ditto::touch();
            if let Some(trail) = &item.trail {
                trail.call(());
            }
            if let Some(locked) = item.locked {
                let words = Ditto::words();
                let says = if locked {
                    words.unlock(&item.name)
                } else {
                    words.lock(&item.name)
                };
                let quiet = Ditto::quiet_ink();
                let tint = if locked {
                    colors.primary
                } else {
                    quiet.with_alpha(quiet.a * UNLOCKED)
                };
                let own = item.key.clone();
                row_button(DittoIcons::ROW_LOCK, says, live, tint, move || {
                    if let Some(item) = walk.item(&own) {
                        item.on_lock.call(!locked);
                    }
                });
            }
            if let Some(hidden) = item.hidden {
                tree_eye(
                    walk,
                    item.key.clone(),
                    item.name.clone(),
                    hidden,
                    live,
                    item.locked.is_some(),
                );
            }
            // Its room is kept, so that the detail does not move as the pointer comes.
            if item.on_remove.is_some() {
                let side = Dp(if Ditto::touch() { 40.0 } else { 20.0 });
                let (own, name) = (item.key.clone(), item.name.clone());
                boxed()
                    .modifier(Modifier::new().size(side, side))
                    .children(move || {
                        if live && !standing.renaming {
                            let own = own.clone();
                            let says = Ditto::words().remove_named(&name);
                            icon_button(DittoIcons::CLOSE, says, move || {
                                let item = walk.item(&own);
                                if let Some(on_remove) = item.and_then(|item| item.on_remove) {
                                    on_remove.call(());
                                }
                            })
                            .size(IconSize::Small);
                        }
                    });
            }
        });
}

#[compost]
fn tree_name<K: Clone + Eq + Hash + 'static>(
    walk: Walk<K>,
    item: TreeItem<K>,
    ink: Color,
    standing: Standing,
) {
    row()
        .modifier(Modifier::new().weight(1.0))
        .item_spacing(Dp(4.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            if standing.renaming {
                let asks = !item.asks.is_empty();
                let (own, ended) = (item.key.clone(), item.key.clone());
                inline_editor(
                    item.name.clone(),
                    move |name| {
                        if let Some(on_rename) = walk.does().on_rename {
                            on_rename.call((own.clone(), name));
                        }
                    },
                    move |end: NameEnd| {
                        let after = walk.now.with(|now| {
                            let at = now.at(&ended).filter(|_| end == NameEnd::Next && !asks)?;
                            now.items.get(at + 1).map(|item| item.key.clone())
                        });
                        if let Some(after) = &after {
                            walk.press(after.clone(), false, false);
                        }
                        let ends = after.is_none();
                        walk.name(after);
                        if ends && end != NameEnd::Away {
                            walk.keys.get().request_focus();
                        }
                    },
                )
                .modifier(Modifier::new().weight(1.0))
                .file(walk.does.with(|does| does.files) && item.open.is_none())
                .placeholder(item.asks.clone())
                .takes_empty(walk.does.with(|does| does.takes_empty));
                return;
            }
            // The name takes what it needs before the detail gets any.
            let style = TextStyle {
                italic: item.suppressed,
                ..Ditto::types().body
            };
            let mark = if standing.chosen {
                ink
            } else {
                Ditto::colors().primary
            };
            text(item.name.clone())
                .spans(marked(item.hits.iter().cloned(), mark))
                .style(style)
                .color(ink);
            for mark in &item.marks {
                icon(*mark).size(Dp(12.0));
            }
            if item.troubled {
                dot(Tone::Failed);
            }
            let (detail, chosen) = (item.detail.clone(), standing.chosen);
            let small = TextStyle {
                italic: item.suppressed,
                ..Ditto::types().caption
            };
            if detail.is_empty() {
                return;
            }
            boxed()
                .modifier(Modifier::new().weight(1.0))
                .alignment(Alignment::CenterEnd)
                .children(move || {
                    text(detail.clone()).style(small).color(if chosen {
                        ink
                    } else {
                        Ditto::colors().on_surface_variant
                    });
                });
        });
}

#[compost]
fn tree_eye<K: Clone + Eq + Hash + 'static>(
    walk: Walk<K>,
    own: K,
    name: String,
    hidden: bool,
    live: bool,
    lockable: bool,
) {
    let side = Dp(if Ditto::touch() { 40.0 } else { 24.0 });
    let told = remember(|| hidden);
    told.set_if_changed(hidden);
    let under = own.clone();
    let watched = Modifier::new()
        .size(side, side)
        .pointer_input_once(move |mut scope| {
            let under = under.clone();
            async move {
                loop {
                    let event = scope.await_pointer_event(PointerEventPass::Main).await;
                    if event.is_cancelled() {
                        return;
                    }
                    if event.is_enter() {
                        walk.eyes(&under, told.get());
                    }
                }
            }
        });
    boxed()
        .modifier(watched)
        .alignment(Alignment::Center)
        .children(move || {
            if live || hidden || lockable {
                let own = own.clone();
                let (symbol, says) = if hidden {
                    (DittoIcons::VISIBILITY_OFF, Ditto::words().show(&name))
                } else {
                    (DittoIcons::VISIBILITY, Ditto::words().hide(&name))
                };
                row_button(symbol, says, live, Ditto::quiet_ink(), move || {
                    walk.hides(&own, !hidden);
                });
            }
        });
}

/// A small button of a row: while the pointer is elsewhere it only looks and works as one, as a whole button in every row
/// of a long tree is felt.
#[compost]
fn row_button(symbol: Symbol, name: String, live: bool, tint: Color, on_click: Callback) {
    if live {
        icon_button(symbol, name, on_click)
            .size(IconSize::Small)
            .tint(tint);
        return;
    }
    let press = latest(on_click);
    let tapped = CallbackWith::new(move |_: PxPosition| press.get().call());
    let across = IconSize::Small.across();
    let stands = Modifier::new()
        .size(across, across)
        .semantics(SemanticsArgs {
            role: Some(Role::Button),
            on_click: Some(Callback::new(move || press.get().call())),
            ..SemanticsArgs::default()
        })
        .pointer_input_once(move |mut scope| async move {
            let handlers = TapHandlers {
                on_tap: Some(tapped),
                on_double_tap: None,
            };
            detect_double_tap_gestures(&mut scope, handlers).await;
        });
    boxed()
        .modifier(stands)
        .alignment(Alignment::Center)
        .children(move || {
            icon(symbol)
                .label(name.clone())
                .size(IconSize::Small.icon())
                .tint(tint);
        });
}

#[cfg(test)]
mod tests {
    use super::Jump;

    #[test]
    fn letters_typed_soon_after_one_another_spell_a_name() {
        let names = ["Alpha", "Beta", "Bore", "Delta"];
        let mut jump = Jump::default();
        assert!(jump.idle());
        assert_eq!(jump.to('b', &names, 0), Some(1));
        assert_eq!(jump.to('b', &names, 1), Some(2));
        assert_eq!(jump.to('o', &names, 2), Some(2));
        assert!(!jump.idle());
        assert_eq!(jump.to('x', &names, 2), None);
    }
}
