//! The tree of a model, a scene or files.

use std::{cell::RefCell, collections::HashSet, hash::Hash, rc::Rc, time::Duration};

use compost_components::md3::{lazy_list::LazyListState, theme::TextStyle};
use compost_foundation::pointer_gestures::{TapHandlers, detect_double_tap_gestures};
use compost_ui::{
    DownRequirement, PointerEventPass, PressKeyEventType, PxPosition,
    modifier::FocusModifierExt as _, time::Instant,
};

use crate::{
    MenuEntry, Moved, Shared, Tone,
    badge::dot,
    context_menu, inline_edit,
    item_list::{eye, row_arrow},
    kit::*,
    press::DOUBLE_TAP,
    reorder_list,
};

/// A row of a [`tree`], as it stands now: a program gives only the rows that no folded one hides, from the top.
#[derive(Clone, PartialEq)]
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
        }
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
}

/// What a tree does for its rows.
#[derive(Clone, PartialEq)]
struct Does<K: Eq + Hash + 'static> {
    on_choose: CallbackWith<HashSet<K>>,
    on_open: CallbackWith<(K, bool)>,
    on_enter: CallbackWith<K>,
    on_rename: Option<CallbackWith<(K, String)>>,
    on_preview: Option<CallbackWith<K>>,
    on_hide: CallbackWith<(HashSet<K>, bool)>,
    on_light: CallbackWith<Option<K>>,
    menu: Option<CallbackWith<K, Vec<MenuEntry>>>,
    files: bool,
}

/// Where a tree is now.
#[derive(Clone, PartialEq)]
struct Now<K: Eq + Hash> {
    items: Rc<[TreeItem<K>]>,
    chosen: HashSet<K>,
}

impl<K: Clone + Eq + Hash> Now<K> {
    fn at(&self, key: &K) -> Option<usize> {
        self.items.iter().position(|item| item.key == *key)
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
    renamed: State<Option<K>>,
    /// Eyes the pointer goes down over with its button held all become as the first did.
    sweeping: State<Option<bool>>,
    jump: State<Rc<RefCell<Jump>>>,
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

    fn press(self, key: K, adds: bool, runs: bool) {
        let now = self.now.get();
        self.cursor.set(Some(key.clone()));
        let mut chosen = HashSet::new();
        if adds {
            chosen.clone_from(&now.chosen);
        }
        if runs {
            let from = self.from.get().unwrap_or_else(|| key.clone());
            let from = now.at(&from).unwrap_or(0);
            let to = now.at(&key).unwrap_or(0);
            let run = &now.items[from.min(to)..=from.max(to)];
            chosen.extend(run.iter().map(|item| item.key.clone()));
        } else if !(adds && chosen.remove(&key)) {
            chosen.insert(key.clone());
        }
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
            self.press(key, false, extends);
        }
    }

    fn hears(self, event: &KeyEvent) -> bool {
        let now = self.now.get();
        if !event.is_key_down() || self.renamed.with(Option::is_some) || now.items.is_empty() {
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
                    Some(NamedKey::F2) if does.on_rename.is_some() => {
                        self.renamed.set(Some(own));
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
        if (event.is_ctrl_pressed() || event.is_meta_pressed()) || event.is_alt_pressed() {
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
#[compost]
pub fn tree<K: Clone + Eq + Hash + 'static>(
    items: Vec<TreeItem<K>>,
    chosen: HashSet<K>,
    on_choose: CallbackWith<HashSet<K>>,
    modifier: Option<Modifier>,
    on_open: Option<CallbackWith<(K, bool)>>,
    on_enter: Option<CallbackWith<K>>,
    on_rename: Option<CallbackWith<(K, String)>>,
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
) {
    let now = Now {
        items: items.into(),
        chosen,
    };
    let on_open = on_open.unwrap_or_else(CallbackWith::default_value);
    let does = Does {
        on_choose,
        on_open,
        on_enter: on_enter.unwrap_or_else(CallbackWith::default_value),
        on_rename,
        on_preview,
        on_hide: on_hide.unwrap_or_else(CallbackWith::default_value),
        on_light: on_light.unwrap_or_else(CallbackWith::default_value),
        menu,
        files: files.unwrap_or(false),
    };
    let walk = Walk {
        now: remember(|| now.clone()),
        does: remember(|| does.clone()),
        keys: remember(FocusRequester::new),
        from: remember(|| None),
        cursor: remember(|| None),
        renamed: remember(|| None),
        sweeping: remember(|| None),
        jump: remember(Rc::default),
    };
    walk.now.set_if_changed(now.clone());
    walk.does.set_if_changed(does);
    // What is chosen elsewhere scrolls into view here.
    let seen = (now.items.iter()).rposition(|item| now.chosen.contains(&item.key));
    launch(seen.filter(|_| lazy.is_some()), async move {
        let (Some(lazy), Some(at)) = (lazy, seen) else {
            return;
        };
        let shown = lazy.visible_items();
        let whole = shown.iter().any(|it| {
            it.index == at && it.offset >= 0.0 && it.offset + it.size <= lazy.viewport_end_offset()
        });
        if !shown.is_empty() && !whole {
            lazy.animate_scroll_to_item(at.saturating_sub(shown.len() / 2));
        }
    });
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
        });
    let rows: Vec<K> = now.items.iter().map(|item| item.key.clone()).collect();
    let own = refuses;
    let lit = lit.and_then(Shared::same);
    let chosen: Vec<K> = now.chosen.iter().cloned().collect();
    let indent = Ditto::sizes().indent.0;
    boxed().modifier(stands).children(move || {
        let lit = lit.clone();
        reorder_list(rows.clone(), move |key: K| {
            let lights = lit.as_ref() == Some(&key);
            tree_row(walk, key, lights);
        })
        .on_move_optional(on_move)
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
        .lazy_optional(lazy);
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

#[compost]
fn tree_row<K: Clone + Eq + Hash + 'static>(walk: Walk<K>, own: K, lit: bool) {
    let now = walk.now.get();
    let Some(at) = now.at(&own) else { return };
    let source = remember(InteractionState::new);
    let hovered = source.with(InteractionState::is_hovered);
    let told = remember(|| false);
    let row = own.clone();
    launch(hovered, async move {
        if hovered || told.get() {
            walk.does().on_light.call(hovered.then_some(row));
        }
        told.set_if_changed(hovered);
    });
    let is_chosen = |at: Option<usize>| {
        let item = at.and_then(|at| now.items.get(at));
        item.is_some_and(|item| now.chosen.contains(&item.key))
    };
    let chosen = is_chosen(Some(at));
    let round = Ditto::sizes().field_radius;
    // Chosen rows one under another are one block.
    let end = |joins: bool| if chosen && joins { Dp(2.0) } else { round };
    let (top, foot) = (
        end(is_chosen(at.checked_sub(1))),
        end(is_chosen(Some(at + 1))),
    );
    let colors = Ditto::colors();
    let ground = if chosen {
        colors.secondary_container
    } else if hovered || lit {
        colors.state_hover
    } else {
        Color::TRANSPARENT
    };
    let (chooses, enters, menus) = (own.clone(), own.clone(), own.clone());
    let look = SemanticsArgs {
        role: Some(Role::Button),
        selected: Some(chosen),
        ..SemanticsArgs::default()
    };
    let stands = Modifier::new()
        .fill_max_width()
        .semantics(look)
        .hoverable(source, true)
        .clip_shape(corners([top, top, foot, foot]))
        .background(ground);
    let taking = stands
        .pointer_input_once(move |scope| {
            let chooses = chooses.clone();
            async move {
                let mut scope = scope;
                scope
                    .await_each_gesture(move |mut scope| {
                        let chooses = chooses.clone();
                        async move {
                            let (pass, left) =
                                (PointerEventPass::Main, Some(PressKeyEventType::Left));
                            let unconsumed = DownRequirement::Unconsumed;
                            let Some(down) = scope.await_first_down(pass, left, unconsumed).await
                            else {
                                return;
                            };
                            let held = down.key_modifiers;
                            // Chosen as it is let go, so that dragging one of many takes them all.
                            loop {
                                let mut event = scope.await_pointer_event(pass).await;
                                if event.is_cancelled() || event.is_consumed() {
                                    return;
                                }
                                if !event.is_pressed(PressKeyEventType::Left) {
                                    event.consume();
                                    break;
                                }
                            }
                            walk.keys.get().request_focus();
                            let adds = held.control_key() || held.super_key();
                            walk.press(chooses.clone(), adds, held.shift_key());
                        }
                    })
                    .await
            }
        })
        .pointer_input_once(move |mut scope| {
            let enters = enters.clone();
            async move {
                // Two presses soon after one another; the first has chosen already.
                let mut last = None::<Instant>;
                loop {
                    let event = scope.await_pointer_event(PointerEventPass::Initial).await;
                    if event.is_cancelled() {
                        return;
                    }
                    if !event.is_press()
                        || !event.is_pointer_inside()
                        || event.is_pressed(PressKeyEventType::Right)
                    {
                        continue;
                    }
                    let time = event.changes[0].timestamp;
                    if last.is_some_and(|last| time - last < DOUBLE_TAP) {
                        last = None;
                        walk.does().on_enter.call(enters.clone());
                    } else {
                        last = Some(time);
                    }
                }
            }
        });
    let item = now.items[at].clone();
    context_menu(
        move || {
            // The menu speaks of what is chosen, so a right press outside it chooses first.
            if !walk.now.with(|now| now.chosen.contains(&menus)) {
                walk.press(menus.clone(), false, false);
            }
            let menu = walk.does().menu;
            menu.map_or_else(Vec::new, |menu| menu.call(menus.clone()))
        },
        move || {
            let item = item.clone();
            column().modifier(taking.clone()).children(move || {
                tree_line(walk, item.clone(), chosen, hovered);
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
        },
    );
}

#[compost]
fn tree_line<K: Clone + Eq + Hash + 'static>(
    walk: Walk<K>,
    item: TreeItem<K>,
    chosen: bool,
    hovered: bool,
) {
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
            let dim = item.hidden == Some(true) || item.suppressed;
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
            tree_name(walk, item.clone(), ink, chosen);
            if !item.wrong.is_empty() {
                icon(DittoIcons::ERROR)
                    .size(sizes.small_icon)
                    .tint(colors.error);
            }
            if let Some(hidden) = item.hidden {
                tree_eye(walk, item.key.clone(), item.name.clone(), hidden, hovered);
            }
        });
}

#[compost]
fn tree_name<K: Clone + Eq + Hash + 'static>(
    walk: Walk<K>,
    item: TreeItem<K>,
    ink: Color,
    chosen: bool,
) {
    row()
        .modifier(Modifier::new().weight(1.0))
        .item_spacing(Dp(4.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            let renaming = walk
                .renamed
                .with(|renamed| renamed.as_ref() == Some(&item.key));
            if renaming {
                let (own, ended) = (item.key.clone(), item.key.clone());
                inline_edit(
                    item.name.clone(),
                    move |name| {
                        if let Some(on_rename) = walk.does().on_rename {
                            on_rename.call((own.clone(), name));
                        }
                    },
                    move |next| {
                        let after = walk.now.with(|now| {
                            let at = now.at(&ended).filter(|_| next)?;
                            now.items.get(at + 1).map(|item| item.key.clone())
                        });
                        walk.renamed.set(after.clone());
                        match after {
                            Some(after) => walk.press(after, false, false),
                            None => walk.keys.get().request_focus(),
                        }
                    },
                )
                .modifier(Modifier::new().weight(1.0))
                .file(walk.does.with(|does| does.files));
                return;
            }
            // The name takes what it needs before the detail gets any.
            let style = TextStyle {
                italic: item.suppressed,
                ..Ditto::types().body
            };
            text(item.name.clone()).style(style).color(ink);
            for mark in &item.marks {
                icon(*mark).size(Dp(12.0));
            }
            if item.troubled {
                dot(Tone::Failed);
            }
            let detail = item.detail.clone();
            boxed()
                .modifier(Modifier::new().weight(1.0))
                .alignment(Alignment::CenterEnd)
                .children(move || {
                    if !detail.is_empty() {
                        text(detail.clone())
                            .style(Ditto::types().caption)
                            .color(if chosen {
                                ink
                            } else {
                                Ditto::colors().on_surface_variant
                            });
                    }
                });
        });
}

#[compost]
fn tree_eye<K: Clone + Eq + Hash + 'static>(
    walk: Walk<K>,
    own: K,
    name: String,
    hidden: bool,
    hovered: bool,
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
    boxed().modifier(watched).children(move || {
        if hovered || hidden || Ditto::touch() {
            let own = own.clone();
            eye(hidden, name.clone(), move || walk.hides(&own, !hidden));
        }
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
