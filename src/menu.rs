//! Menus.

use std::{
    cell::{Cell, RefCell},
    cmp::Reverse,
    collections::HashMap,
    ops::Range,
    rc::Rc,
    time::Duration,
};

use compost_components::{
    canvas::TextMeasurer,
    md3::{
        lazy_list::{lazy_column, remember_lazy_list_state},
        modifier::ModifierExt as _,
        scrollable::{ScrollBarBehavior, ScrollState, remember_scroll_state},
        text::{TextSpan, TextSpanStyle},
    },
};
use compost_ui::{
    CursorEventContent, FocusProperties, FocusState, LayoutCoordinates, MOUSE_POINTER_ID,
    PointerChange, PointerEvent, PointerEventPass, PointerId, PointerInputScope, PressKeyEventType,
    Px, PxPosition, PxRect, RenderSlotWith,
    modifier::FocusModifierExt as _,
    popup::{PopupPositionPolicy, PopupPositionProvider},
    provide_context, use_context, with_frame_time,
};

use crate::{
    Along, Handler, IconSize, PointerMoves, Side,
    badge::{COUNT_GAP, count_label},
    bottom_bar::unsaved_dot,
    carry::TOUCH_SLOP,
    count_badge, floating_content, icon_button,
    keycap::{are_keys, caps_of, key_sequence, keys_written},
    kit::*,
    layers::layer,
    middle_scroll,
    place::{Beside, within},
    press::{OFF, switchable},
    reveal, scroll_hints,
    scroll_hints::FADE,
    theme::{BOLD, SEMI_BOLD},
    tooltip,
    tooltip::{tipped, tooltip_body},
};

/// What a menu lists.
#[derive(Clone, PartialEq)]
pub enum MenuEntry {
    /// One thing to do.
    Item(MenuItem),
    /// Parts one group from the next. Never two in a row, and none at either end: the menu sees to it.
    Line,
    /// Names a group of a long menu, such as kinds of node. A menu has no title of its own.
    Heading(MenuHeading),
    /// Sets something beside the choices.
    Setting(MenuSetting),
    /// A program's own content among the choices.
    Part(MenuPart),
    /// Says more under a [`Heading`](Self::Heading), in up to three lines, as why a choice is asked for.
    Note(String),
}

impl From<MenuItem> for MenuEntry {
    fn from(item: MenuItem) -> Self {
        Self::Item(item)
    }
}

impl From<MenuSetting> for MenuEntry {
    fn from(setting: MenuSetting) -> Self {
        Self::Setting(setting)
    }
}

impl From<MenuPart> for MenuEntry {
    fn from(part: MenuPart) -> Self {
        Self::Part(part)
    }
}

impl From<MenuHeading> for MenuEntry {
    fn from(heading: MenuHeading) -> Self {
        Self::Heading(heading)
    }
}

/// Names a group of a long menu, and says beside it what its choices are for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MenuHeading {
    /// The group's name.
    pub words: String,
    /// What they are for.
    pub about: String,
}

impl MenuHeading {
    /// A group called `words`.
    pub fn new(words: impl Into<String>) -> Self {
        Self {
            words: words.into(),
            about: String::new(),
        }
    }

    /// What its choices are for.
    pub fn about(mut self, about: impl Into<String>) -> Self {
        self.about = about.into();
        self
    }
}

impl<W: Into<String>> From<W> for MenuHeading {
    fn from(words: W) -> Self {
        Self::new(words)
    }
}

/// A program's own content among the choices of a menu, as wide as that, where a [`MenuSetting`] does not do: settings
/// that are each turned on by a box, a button that clears them. Using it leaves the menu open.
#[derive(Clone)]
pub struct MenuPart {
    content: Handler,
    tall: Rc<Cell<Px>>,
}

impl MenuPart {
    /// Draws `content`.
    pub fn new(content: impl Fn() + 'static) -> Self {
        Self {
            content: Handler::new(move |()| content()),
            tall: Rc::default(),
        }
    }
}

impl PartialEq for MenuPart {
    fn eq(&self, other: &Self) -> bool {
        self.content == other.content
    }
}

/// Sets something beside the choices of a menu, by its words: the radius of the tool whose menu it is. Using it leaves
/// the menu open, and while the keyboard is in it the menu has only Escape.
#[derive(Clone, PartialEq)]
pub struct MenuSetting {
    /// What it sets.
    pub words: String,
    /// How wide `value` stands after it at least.
    pub width: Dp,
    /// A field of a panel.
    pub value: Handler,
}

impl MenuSetting {
    /// Sets what `words` say with `value`, 110 wide.
    pub fn new(words: impl Into<String>, value: impl Fn() + 'static) -> Self {
        Self {
            words: words.into(),
            width: Dp(110.0),
            value: Handler::new(move |()| value()),
        }
    }

    /// How wide the value stands at least.
    pub fn width(mut self, width: Dp) -> Self {
        self.width = width;
        self
    }
}

/// What a menu lists, asked for as it opens.
pub type MenuEntries = Handler<(), Vec<MenuEntry>>;

/// One thing to do, by its words.
///
/// What deletes is red and stands last. One with a submenu opens it beside its row.
#[derive(Clone, PartialEq)]
pub struct MenuItem {
    /// What it does.
    pub words: String,
    /// Optional neutral count next to the name.
    pub count: Option<usize>,
    /// Its picture.
    pub icon: Option<Symbol>,
    /// Its shortcut, drawn as keys at the right, as the program binds it; other words there stay plain text.
    pub keys: String,
    /// Whether it is what is chosen, or on: its row is filled, with a check at the end, before its keys.
    pub checked: bool,
    /// An independent choice. Activating it keeps its menu open.
    multiple: bool,
    /// Whether it can run now.
    pub enabled: bool,
    /// Why it cannot.
    pub why: String,
    /// Whether it deletes.
    pub deletes: bool,
    /// What it opens beside its row.
    pub submenu: Option<MenuEntries>,
    /// A colour the icon has of its own, as an operation's.
    pub icon_color: Option<Color>,
    /// Heard as the row lights, so a list can show the choice on the model before it is made.
    pub on_lit: Option<Handler>,
    /// What it looks like, in place of an icon: a swatch, a line's own style, a small picture.
    pub picture: Option<Handler>,
    /// Quieter words straight after its own: what tells it from another of the same name, as the directory of a file, or
    /// how many there are of it.
    pub detail: String,
    /// Says more in a tooltip, as the whole path of a file. Why it cannot run now is [`why`](Self::why).
    pub about: String,
    /// Its words in a face of its own, as a list of fonts shows them.
    pub font: Option<&'static str>,
    /// The parts of its words that what is searched for matched, by their bytes: bold.
    pub matched: Vec<Range<usize>>,
    /// Does it.
    pub on_click: Handler,
    /// Closes what the row stands for, by a cross at its end that leaves the menu open.
    pub(crate) on_close: Option<Handler>,
    /// A mark at its row's end, and what that says.
    pub(crate) end: Option<(Symbol, String)>,
    /// Heard as its row is drawn.
    pub(crate) on_shown: Option<Handler>,
    pub(crate) unsaved: bool,
}

impl MenuItem {
    /// `words`, doing `on_click`.
    pub fn new(words: impl Into<String>, on_click: impl Fn() + 'static) -> Self {
        Self {
            words: words.into(),
            count: None,
            icon: None,
            keys: String::new(),
            checked: false,
            multiple: false,
            enabled: true,
            why: String::new(),
            deletes: false,
            submenu: None,
            icon_color: None,
            on_lit: None,
            picture: None,
            detail: String::new(),
            about: String::new(),
            font: None,
            matched: Vec::new(),
            on_click: Handler::new(move |()| on_click()),
            on_close: None,
            end: None,
            on_shown: None,
            unsaved: false,
        }
    }

    /// Its picture.
    pub fn icon(mut self, icon: Symbol) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Show a count beside the name, before any detail, check or shortcut.
    pub fn count(mut self, count: usize) -> Self {
        self.count = Some(count);
        self
    }

    /// Its shortcut.
    pub fn keys(mut self, keys: impl Into<String>) -> Self {
        self.keys = keys.into();
        self
    }

    /// Whether it is what stands now.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self.multiple = false;
        self
    }

    /// One of several choices that can be on together. Its check stands at the right.
    /// Update the value in the click handler. The menu stays open for the next choice.
    pub fn toggle(mut self, checked: bool) -> Self {
        self.checked = checked;
        self.multiple = true;
        self
    }

    /// Whether it can run now.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Why it cannot run now.
    pub fn why(mut self, why: impl Into<String>) -> Self {
        self.why = why.into();
        self
    }

    /// It deletes.
    pub fn deletes(mut self) -> Self {
        self.deletes = true;
        self
    }

    /// What it opens beside its row.
    pub fn submenu(mut self, entries: impl Fn() -> Vec<MenuEntry> + 'static) -> Self {
        self.submenu = Some(Handler::new(move |()| entries()));
        self
    }

    /// A colour the icon has of its own.
    pub fn icon_color(mut self, color: Color) -> Self {
        self.icon_color = Some(color);
        self
    }

    /// Heard as the row lights.
    pub fn on_lit(mut self, lit: impl Fn() + 'static) -> Self {
        self.on_lit = Some(Handler::new(move |()| lit()));
        self
    }

    /// What it looks like, drawn in place of an icon.
    pub fn picture(mut self, draws: impl Fn() + 'static) -> Self {
        self.picture = Some(Handler::new(move |()| draws()));
        self
    }

    /// Quieter words after its own.
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = detail.into();
        self
    }

    /// Says more in a tooltip.
    pub fn about(mut self, about: impl Into<String>) -> Self {
        self.about = about.into();
        self
    }

    /// Its words in a face of its own.
    pub fn font(mut self, family: &'static str) -> Self {
        self.font = Some(family);
        self
    }

    /// The parts of its words that what is searched for matched, by their bytes.
    pub fn matched(mut self, matched: Vec<Range<usize>>) -> Self {
        self.matched = matched;
        self
    }

    fn opens(&self) -> bool {
        self.submenu.is_some() && self.enabled
    }
}

/// # menu
///
/// A menu under the place it is called from.
///
/// ## Parameters
///
/// - `on_close` — closes it.
/// - `entries` — what it lists.
/// - `side` — where it opens, below unless said otherwise.
/// - `along` — how it stands along that side.
/// - `gap` — how clear of the place it stands, 4 dp unless said otherwise.
/// - `least` — the least width, 200 dp unless said otherwise.
/// - `most` — the most rows shown at once.
/// - `through` — lights every entry down to the one the pointer is on, where running one runs them all, as steps to
///   undo.
/// - `letters` — the letter of each row, from the rows' words: pressed, it runs its row, or opens its submenu, instead
///   of lighting it.
/// - `tag` — marks its rows for tests, the first `[tag]:0`.
/// - `opened` — the submenus open as it opens, by their rows' words, this menu's first, as a tour of the program opens
///   them.
#[compost]
pub fn menu(
    on_close: Callback,
    entries: CallbackWith<(), Vec<MenuEntry>>,
    side: Option<Side>,
    along: Option<Along>,
    gap: Option<Dp>,
    least: Option<Dp>,
    most: Option<usize>,
    through: Option<bool>,
    letters: Option<CallbackWith<Vec<String>, Vec<Option<char>>>>,
    tag: Option<String>,
    opened: Option<Vec<String>>,
) {
    menu_popup(
        Beside::new(
            side.unwrap_or_default(),
            along.unwrap_or_default(),
            gap.unwrap_or(Dp(4.0)).into(),
        ),
        on_close,
        move || entries.call(()),
        on_close,
    )
    .least_optional(least)
    .most_optional(most)
    .through(through.unwrap_or(false))
    .letters_optional(letters)
    .tag_optional(tag)
    .opened_optional(opened);
}

/// # menu_at
///
/// A [`menu`] where `place` says, for a program that hears the press itself.
///
/// ## Parameters
///
/// - `on_close` — closes it.
/// - `place` — where it stands.
/// - `entries` — what it lists.
/// - `on_done` — heard as a choice is made, in place of `on_close`.
/// - `least` — the least width, 200 dp unless said otherwise.
/// - `letters` — the letter of each row, as in [`menu`].
/// - `tag` — marks its rows for tests, the first `[tag]:0`.
/// - `opened` — the submenus open as it opens, as in [`menu`].
#[compost]
pub fn menu_at<P: PopupPositionPolicy + Copy + PartialEq + 'static>(
    on_close: Callback,
    place: P,
    entries: CallbackWith<(), Vec<MenuEntry>>,
    on_done: Option<Callback>,
    least: Option<Dp>,
    letters: Option<CallbackWith<Vec<String>, Vec<Option<char>>>>,
    tag: Option<String>,
    opened: Option<Vec<String>>,
) {
    menu_popup(
        place,
        on_close,
        move || entries.call(()),
        on_done.unwrap_or(on_close),
    )
    .least_optional(least)
    .letters_optional(letters)
    .tag_optional(tag)
    .opened_optional(opened);
}

/// # context_menu
///
/// Its content with a menu at the pointer on a right press. A right press never cancels anything. A finger that rests
/// half a second does the same as it is let go, and presses nothing.
///
/// ## Parameters
///
/// - `entries` — what the menu lists, asked for as it opens; none opens nothing.
/// - `content` — what is pressed.
/// - `modifier` — layout around it.
#[compost]
pub fn context_menu(
    entries: CallbackWith<(), Vec<MenuEntry>>,
    content: RenderSlot,
    modifier: Option<Modifier>,
) {
    context_menu_on(move || entries.call(()), || true, move || content.render())
        .modifier_optional(modifier);
}

/// [`context_menu`] for many things at once, as the rows of a list: a press is only its business where one is `on` one of
/// them.
#[compost]
pub(crate) fn context_menu_on(
    entries: CallbackWith<(), Vec<MenuEntry>>,
    on: CallbackWith<(), bool>,
    content: RenderSlot,
    modifier: Option<Modifier>,
) {
    let hits = latest(on);
    let at = remember(|| None::<PxPosition>);
    let around = use_context::<LocalRested>().map(|around| around.get().0);
    let rested = remember(|| Rested::new(around)).get();
    let own = rested.clone();
    let heard = modifier
        .unwrap_or_default()
        .pointer_input_once(move |mut scope| {
            let rested = own.clone();
            async move {
                scope
                    .await_each_gesture(move |mut scope| {
                        let rested = rested.clone();
                        async move {
                            let mut event = scope.await_pointer_event(PointerEventPass::Main).await;
                            if !event.is_press()
                                || !event.is_pointer_inside()
                                || !hits.get().call(())
                            {
                                return;
                            }
                            let place = event.cursor_position.map(PxPosition::round);
                            let finger = (event.changes.iter())
                                .find(|change| change.pointer_id != MOUSE_POINTER_ID)
                                .cloned();
                            if let Some(finger) = finger {
                                // Heard before what lies around it, which leaves the finger to it.
                                if let Some(around) = &rested.0.around {
                                    around.leave(finger.pointer_id);
                                }
                                let rests = rests_until_let_go(scope, &finger).await;
                                if rests && rested.0.left.get() != Some(finger.pointer_id) {
                                    at.set(place);
                                }
                                return;
                            }
                            if event.is_pressed(PressKeyEventType::Right) && !event.is_consumed() {
                                event.consume();
                                at.set(place);
                            }
                        }
                    })
                    .await;
            }
        });
    boxed()
        .modifier(heard)
        .propagate_min_constraints(true)
        .children(move || {
            provide_context(LocalRested(rested.clone()), || content.render());
            if let Some(point) = at.get() {
                let shown =
                    remember_with_key([point.x, point.y].map(f32::to_bits), || entries.call(()))
                        .get();
                if shown.is_empty() {
                    at.set(None);
                } else {
                    menu_popup(
                        AtPoint(point),
                        move || at.set(None),
                        move || shown.clone(),
                        move || at.set(None),
                    );
                }
            }
        });
}

/// Which finger a [`context_menu`] has left to one that lies in it, and so do those around it.
#[derive(Clone)]
struct Rested(Rc<Left>);

struct Left {
    around: Option<Rested>,
    left: Cell<Option<PointerId>>,
}

impl Rested {
    fn new(around: Option<Self>) -> Self {
        Self(Rc::new(Left {
            around,
            left: Cell::new(None),
        }))
    }

    fn leave(&self, finger: PointerId) {
        self.0.left.set(Some(finger));
        if let Some(around) = &self.0.around {
            around.leave(finger);
        }
    }
}

impl PartialEq for Rested {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

#[derive(Clone, PartialEq)]
struct LocalRested(Rested);

/// How long a press is that opens a menu.
pub(crate) const LONG_PRESS: Duration = Duration::from_millis(500);

/// Whether `finger` rests where it came down for as long as a long press takes, and is then let go there. What it lies
/// on does not hear it let go.
async fn rests_until_let_go(mut scope: PointerInputScope, finger: &PointerChange) -> bool {
    let slop = TOUCH_SLOP.to_pixels_f32();
    // Whether it has strayed, or another finger has joined it, or it scrolls.
    let strays = |event: &PointerEvent| {
        event.is_cancelled()
            || event.changes.iter().any(|change| {
                // A mouse that lies still is told of again as things under it change.
                if change.pointer_id == MOUSE_POINTER_ID {
                    return false;
                }
                change.pointer_id != finger.pointer_id
                    || matches!(change.content, CursorEventContent::Scroll(_))
                    || (change.position().zip(finger.position()))
                        .is_some_and(|(at, from)| at.distance_to(from) > slop)
            })
    };
    let ends = finger.timestamp + LONG_PRESS;
    while let Some(event) = (scope.await_pointer_event_until(PointerEventPass::Main, ends)).await {
        if strays(&event) || event.is_release() || event.is_consumed() {
            return false;
        }
    }
    loop {
        let mut event = scope.await_pointer_event(PointerEventPass::Initial).await;
        if strays(&event) {
            return false;
        }
        if event.is_release() {
            event.consume();
            return true;
        }
    }
}

/// At the pointer, turned away from the window's edges.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct AtPoint(pub PxPosition);

impl PopupPositionProvider for AtPoint {
    fn calculate_position(
        &self,
        anchor_bounds: PxRect,
        window_size: PxSize,
        popup_content_size: PxSize,
    ) -> PxPosition {
        let at = anchor_bounds.translate(self.0);
        let turned = |from: Px, length: Px, room: Px| {
            let from = if from + length <= room {
                from
            } else {
                from - length
            };
            within(from, length, room, Px::ZERO)
        };
        PxPosition::new(
            turned(at.x, popup_content_size.width, window_size.width),
            turned(at.y, popup_content_size.height, window_size.height),
        )
    }
}

/// Where a submenu opens: its edge on the edge of the row that opened it, its first row level with that row, so the
/// menu's own padding higher; to the right, or to the left where the window has no room there; and up only as far as
/// the window's end asks for.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct BesideRow(pub Px);

impl PopupPositionProvider for BesideRow {
    fn calculate_position(
        &self,
        anchor_bounds: PxRect,
        window_size: PxSize,
        popup_content_size: PxSize,
    ) -> PxPosition {
        let width = popup_content_size.width;
        let right = anchor_bounds.right() + width <= window_size.width || anchor_bounds.x < width;
        let x = if right {
            anchor_bounds.right()
        } else {
            anchor_bounds.x - width
        };
        PxPosition::new(
            within(x, width, window_size.width, Px::ZERO),
            within(
                anchor_bounds.y - self.0,
                popup_content_size.height,
                window_size.height,
                Px::ZERO,
            ),
        )
    }
}

#[compost]
pub(crate) fn menu_popup<P: PopupPositionPolicy + Copy>(
    place: P,
    on_close: Callback,
    entries: CallbackWith<(), Vec<MenuEntry>>,
    on_done: Callback,
    least: Option<Dp>,
    most: Option<usize>,
    through: Option<bool>,
    letters: Option<CallbackWith<Vec<String>, Vec<Option<char>>>>,
    tag: Option<String>,
    opened: Option<Vec<String>>,
) {
    layer(place, move || {
        menu_content(entries.call(()), on_close)
            .on_done_shared(on_done)
            .least_optional(least)
            .most_optional(most)
            .through(through.unwrap_or(false))
            .letters_optional(letters)
            .tag_optional(tag.clone())
            .opened_optional(opened.clone());
    })
    .on_close(move || on_close.call())
    .focusable(true);
}

/// # menu_content
///
/// What a [`menu`] shows, for a program that opens its popups in a way of its own: put it in one that takes the
/// keyboard.
///
/// ## Parameters
///
/// - `entries` — what it lists.
/// - `on_close` — heard as the keys leave the menu.
/// - `on_done` — heard as an entry runs, before it does.
/// - `least` — the least width, 200 dp unless said otherwise.
/// - `most` — the most rows shown at once.
/// - `through` — lights every entry down to the one the pointer is on, as in [`menu`].
/// - `letters` — the letter of each row, as in [`menu`].
/// - `tag` — marks its rows for tests, the first `[tag]:0`.
/// - `opened` — the submenus open as it opens, as in [`menu`].
#[compost]
pub fn menu_content(
    entries: Vec<MenuEntry>,
    on_close: Callback,
    on_done: Option<Callback>,
    least: Option<Dp>,
    most: Option<usize>,
    through: Option<bool>,
    letters: Option<CallbackWith<Vec<String>, Vec<Option<char>>>>,
    tag: Option<String>,
    opened: Option<Vec<String>>,
) {
    let focus = remember(FocusRequester::new).get();
    launch((), async move { focus.request_focus() });
    menu_body(entries, on_done.unwrap_or(on_close))
        .modifier(Modifier::new().focus_requester(focus))
        .least_optional(least)
        .most_optional(most)
        .through(through.unwrap_or(false))
        .letters_optional(letters)
        .tag_optional(tag)
        .opened_optional(opened)
        .on_leave_shared(on_close);
}

/// # menu_choices
///
/// Choices drawn as a menu while something else keeps the keyboard, as the actions at a caret are listed under it: the
/// program has the keys and says which of the items is lit, and a press runs one.
///
/// ## Parameters
///
/// - `entries` — what it lists.
/// - `lit` — which of the items is lit, counted without headings and lines; kept in sight.
/// - `modifier` — layout around it.
/// - `on_lit` — hears the pointer come over one.
/// - `least` — the least width, 200 dp unless said otherwise.
#[compost]
pub fn menu_choices(
    entries: Vec<MenuEntry>,
    lit: Option<usize>,
    modifier: Option<Modifier>,
    on_lit: Option<CallbackWith<usize>>,
    least: Option<Dp>,
) {
    let scroll = remember_scroll_state();
    let items: Vec<usize> = (entries.iter().enumerate())
        .filter(|(_, entry)| matches!(entry, MenuEntry::Item(_)))
        .map(|(at, _)| at)
        .collect();
    let at = lit.and_then(|lit| items.get(lit).copied());
    let mouse = PointerMoves::remember();
    let row = Ditto::sizes().menu_row;
    // Kept for new entries: one that stands where another did is not told of its place again.
    let places = remember(Places::default).get();
    let stand = places.clone();
    launch((turns_of(&entries), at), async move {
        let Some(at) = at else { return };
        with_frame_time(|_| ()).await;
        let from = stand.0.borrow().get(&at).copied().unwrap_or(0.0);
        show(scroll, from, from + row.to_px().to_f32());
    });
    let framed = modifier
        .unwrap_or_default()
        .floating(Floating::Menu)
        .then(mouse.over())
        .size_in(Some(least.unwrap_or(Dp(200.0))), None, None, None)
        .max_intrinsic_width()
        .padding_all(PADDING)
        .focus_properties(FocusProperties::new().can_focus(false));
    floating_content(move || {
        let (entries, items, places) = (entries.clone(), items.clone(), places.clone());
        boxed().modifier(framed.clone()).children(move || {
            let (entries, items, places) = (entries.clone(), items.clone(), places.clone());
            scroll_hints(scroll, move || {
                let (entries, items, places) = (entries.clone(), items.clone(), places.clone());
                column()
                    .modifier(
                        middle_scroll(Modifier::new().fill_max_width(), scroll)
                            .vertical_scroll(scroll.controller()),
                    )
                    .children(move || {
                        for (index, entry) in entries.iter().enumerate() {
                            let (entry, places) = (entry.clone(), places.clone());
                            let nth = items.iter().position(|item| *item == index);
                            let placed = move |now: LayoutCoordinates| {
                                let down = now.parent_layout_coordinates().map_or(0.0, |around| {
                                    around.local_position_of(now, PxPosition::ZERO).y
                                });
                                places.0.borrow_mut().insert(index, down.trunc());
                            };
                            boxed()
                                .modifier(Modifier::new().on_layout_coordinates(placed))
                                .children(move || match &entry {
                                    MenuEntry::Item(item) => {
                                        let runs = item.clone();
                                        menu_row(
                                            item.clone(),
                                            mouse,
                                            Some(index) == at,
                                            false,
                                            move || {
                                                if let (Some(on_lit), Some(nth)) = (on_lit, nth) {
                                                    on_lit.call(nth);
                                                }
                                            },
                                            || {},
                                            || {},
                                            move || {
                                                if runs.enabled {
                                                    runs.on_click.call(());
                                                }
                                            },
                                        );
                                    }
                                    aside => {
                                        menu_aside(aside.clone());
                                    }
                                });
                        }
                    });
            });
        });
    });
}

/// How far down each entry stands, by its place in the list.
#[derive(Clone, Default)]
struct Places(Rc<RefCell<HashMap<usize, f32>>>);

/// Scrolls as little as shows `from` to `to`, clear of the fade at either end.
fn show(scroll: ScrollState, from: f32, to: f32) {
    let fade = FADE.to_px().to_f32();
    if from - fade < scroll.value() {
        scroll.scroll_to((from - fade).max(0.0));
    } else if to + fade > scroll.value() + scroll.viewport_size() {
        scroll.scroll_to(to + fade - scroll.viewport_size());
    }
}

/// What a menu lists that is no choice: a line, a heading, a note, a setting.
#[compost]
fn menu_aside(entry: MenuEntry) {
    match entry {
        MenuEntry::Setting(setting) => {
            row()
                .modifier(
                    Modifier::new()
                        .fill_max_width()
                        .height(setting_row())
                        .padding(Padding::new(Dp(12.0), Dp::ZERO, Dp(6.0), Dp::ZERO)),
                )
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    let beside = Padding::new(Dp::ZERO, Dp::ZERO, Dp(8.0), Dp::ZERO);
                    text(setting.words.clone())
                        .modifier(Modifier::new().width(Ditto::sizes().label).padding(beside))
                        .color(Ditto::colors().on_surface_variant);
                    let value = setting.value.clone();
                    let rest = Modifier::new().weight(1.0);
                    boxed()
                        .modifier(rest.size_in(Some(setting.width), None, None, None))
                        .propagate_min_constraints(true)
                        .children(move || value.call(()));
                });
        }
        MenuEntry::Part(part) => {
            let (tall, content) = (part.tall, part.content);
            boxed()
                .modifier(
                    Modifier::new()
                        .on_layout_size_changed(move |size: PxSize| tall.set(size.height))
                        .fill_max_width()
                        .padding_symmetric(Dp(8.0), Dp(4.0)),
                )
                .children(move || content.call(()));
        }
        MenuEntry::Heading(MenuHeading { words, about }) => {
            let edges = Padding::new(Dp(8.0), Dp(8.0), Dp(8.0), Dp(4.0));
            row()
                .modifier(Modifier::new().padding(edges))
                .item_spacing(Dp(16.0))
                .children(move || {
                    let (caption, ink) =
                        (Ditto::types().caption, Ditto::colors().on_surface_variant);
                    text(words.clone())
                        .style(TextStyle {
                            font_weight: SEMI_BOLD,
                            ..caption
                        })
                        .color(ink);
                    if !about.is_empty() {
                        text(about.clone()).style(caption).color(ink);
                    }
                });
        }
        MenuEntry::Note(words) => {
            text(words)
                .modifier(Modifier::new().padding(Padding::new(
                    Dp(8.0),
                    Dp::ZERO,
                    Dp(8.0),
                    Dp(4.0),
                )))
                .lines(3);
        }
        MenuEntry::Line => {
            spacer().modifier(
                Modifier::new()
                    .fill_max_width()
                    .padding_symmetric(Dp(10.0), Dp(3.0))
                    .height(Dp(1.0))
                    .background(Ditto::colors().outline_variant),
            );
        }
        MenuEntry::Item(_) => {}
    }
}

/// The keys of the menu a submenu opened from, which has the keyboard for both: the submenu's own while they are
/// `within` it.
#[derive(Clone)]
pub(crate) struct SubmenuKeys {
    within: State<bool>,
    /// While a field in the submenu is typed in, which only a popup that takes the keyboard lets it be.
    typed: State<bool>,
    menu: Rc<RefCell<Option<Keyed>>>,
}

impl PartialEq for SubmenuKeys {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.menu, &other.menu)
    }
}

impl SubmenuKeys {
    fn remember() -> Self {
        Self {
            within: remember(|| false),
            typed: remember(|| false),
            menu: remember(Rc::default).get(),
        }
    }

    fn menu(&self) -> Option<Keyed> {
        self.menu.borrow().clone()
    }
}

const PADDING: Dp = Dp(4.0);

/// Between a row's words and the quieter ones after them.
const DETAIL: Dp = Dp(8.0);

/// A control's height, and 4 between two of them; by touch as high as the rows round it.
fn setting_row() -> Dp {
    let sizes = Ditto::sizes();
    if Ditto::touch() {
        sizes.menu_row
    } else {
        Dp(sizes.control.0 + 4.0)
    }
}

const ROW: Shape = rounded(Dp(12.0));

/// The rest a pointer takes on a row before its submenu opens, or another's closes, so it can cross rows on its way
/// there.
const SUBMENU_WAIT: Duration = Duration::from_millis(150);

/// What of a menu is lit, and what is open.
#[derive(Clone, Copy)]
struct Lights {
    /// The row that is lit, or -1.
    at: State<isize>,
    /// The row whose submenu is open, or -1.
    open: State<isize>,
    keyed_at: State<u32>,
    /// Whether the keyboard is in a [`MenuSetting`].
    setting: State<bool>,
    /// Whether the keys lit a row last, and not the pointer.
    by_keys: State<bool>,
    /// Whether the pointer lit a row last.
    pointed: State<bool>,
    /// Whether the pointer has left the menu since: no row is lit then, but the keys go on from that one.
    left: State<bool>,
}

impl Lights {
    /// The row that shows as lit, or -1.
    fn seen(self) -> isize {
        let at = self.at.get();
        if self.left.get() && at != self.open.get() {
            -1
        } else {
            at
        }
    }
}

/// What a menu's keys do.
#[derive(Clone)]
struct Keyed {
    entries: Vec<MenuEntry>,
    lights: Lights,
    /// Whether something over the entries has the keys.
    headed: bool,
    on_done: Callback,
    on_leave: Callback,
    letters: Option<CallbackWith<Vec<String>, Vec<Option<char>>>>,
    /// Those of the submenu that is open.
    inner: SubmenuKeys,
}

impl Keyed {
    /// Goes into the submenu of the row that is lit.
    fn enter(&self) {
        self.lights.open.set_if_changed(self.lights.at.get());
        self.inner.within.set_if_changed(true);
        if let Some(menu) = self.inner.menu() {
            menu.entered();
        }
    }

    /// Lights the first row as the keys come in.
    fn entered(&self) {
        if self.lights.at.get() < 0 {
            self.step(-1, 1);
        } else {
            self.lights.left.set_if_changed(false);
        }
    }

    fn item(&self, at: isize) -> Option<&MenuItem> {
        match self.entries.get(usize::try_from(at).ok()?) {
            Some(MenuEntry::Item(item)) => Some(item),
            _ => None,
        }
    }

    fn light(&self, to: isize) {
        self.lights.at.set_if_changed(to);
        self.lights.left.set_if_changed(false);
        if let Some(on_lit) = self.item(to).and_then(|item| item.on_lit.as_ref()) {
            on_lit.call(());
        }
    }

    /// Up or Down. Once the pointer has left, the first press only lights the row it was on.
    fn arrow(&self, by: isize) {
        let at = self.lights.at.get();
        if self.lights.seen() < 0 && self.item(at).is_some_and(|item| item.enabled) {
            self.light(at);
        } else {
            self.step(if by < 0 { at.max(0) } else { at }, by);
        }
    }

    fn step(&self, from: isize, by: isize) {
        let mut to = from;
        for _ in &self.entries {
            to = (to + by).rem_euclid(self.entries.len() as isize);
            if self.item(to).is_some_and(|item| item.enabled) {
                return self.light(to);
            }
        }
    }

    fn run(&self, index: isize) {
        let Some(item) = self.item(index).filter(|item| item.enabled) else {
            return;
        };
        if item.submenu.is_some() {
            self.lights.open.set_if_changed(index);
        } else {
            if !item.multiple {
                self.on_done.call();
            }
            item.on_click.call(());
        }
    }

    fn keyed(&self, event: &KeyEvent) -> bool {
        if !event.is_key_down() {
            return false;
        }
        if self.lights.setting.get() && !event.is(NamedKey::Escape) {
            return false;
        }
        if self.inner.within.get()
            && self.lights.open.get() >= 0
            && let Some(menu) = self.inner.menu()
        {
            return menu.keyed(event);
        }
        let at = self.lights.seen();
        let opens = self.item(at).is_some_and(MenuItem::opens);
        match event.named() {
            Some(NamedKey::ArrowDown) => self.arrow(1),
            Some(NamedKey::ArrowUp) => self.arrow(-1),
            Some(NamedKey::Home) if !self.headed => self.step(-1, 1),
            Some(NamedKey::End) if !self.headed => self.step(0, -1),
            Some(NamedKey::Space) if self.headed => return false,
            Some(NamedKey::Enter | NamedKey::Space | NamedKey::ArrowRight) if opens => self.enter(),
            Some(NamedKey::Enter | NamedKey::Space) => self.run(at),
            Some(NamedKey::ArrowLeft) if !self.headed => self.on_leave.call(),
            Some(NamedKey::Escape) => self.on_leave.call(),
            Some(_) => return false,
            None => {
                let letter = event.character();
                let Some(letter) = letter.filter(|letter| *letter > ' ' && !self.headed) else {
                    return false;
                };
                if let Some(letters) = self.letters {
                    if event.is_ctrl_pressed() || event.is_alt_pressed() || event.is_meta_pressed()
                    {
                        return false;
                    }
                    let rows: Vec<_> = (self.entries.iter().enumerate())
                        .filter_map(|(at, entry)| match entry {
                            MenuEntry::Item(item) => Some((at as isize, item)),
                            _ => None,
                        })
                        .collect();
                    let words = rows.iter().map(|(_, item)| item.words.clone()).collect();
                    let upper = letter.to_uppercase().next();
                    let row = (letters.call(words).iter())
                        .position(|own| *own == upper)
                        .and_then(|nth| rows.get(nth));
                    let Some(&(row, item)) = row else {
                        return false;
                    };
                    self.light(row);
                    if item.opens() {
                        self.enter();
                    } else {
                        self.run(row);
                    }
                    return true;
                }
                let count = self.entries.len() as isize;
                let starts = |words: &str| {
                    (words.chars().next())
                        .is_some_and(|first| first.to_lowercase().eq(letter.to_lowercase()))
                };
                let at = self.lights.at.get();
                let next = (0..count)
                    .map(|on| (at + 1 + on).rem_euclid(count))
                    .find(|&on| {
                        self.item(on)
                            .is_some_and(|item| item.enabled && starts(&item.words))
                    });
                let Some(next) = next else { return false };
                self.light(next);
            }
        }
        self.lights.keyed_at.with_mut(|keyed| *keyed += 1);
        self.lights.by_keys.set_if_changed(true);
        self.lights.pointed.set_if_changed(false);
        true
    }
}

/// Without lines at the ends or two together, as an entry left out between them would leave.
fn grouped(given: &[MenuEntry]) -> Vec<MenuEntry> {
    let line = |entry: &MenuEntry| *entry == MenuEntry::Line;
    given
        .iter()
        .enumerate()
        .filter(|&(at, entry)| {
            !line(entry)
                || at > 0
                    && !line(&given[at - 1])
                    && !given[at + 1..].iter().all(line)
                    && !given[..at].iter().all(line)
        })
        .map(|(_, entry)| entry.clone())
        .collect()
}

/// What a menu draws, and its keys. `head` stands over the entries and has the keys, as a search does. `handed` is of a
/// submenu: where the menu it opened from finds its keys. `asked` is what was searched for: another begins again at the
/// `lit` row.
///
/// No row stays lit once the pointer has left, but the one whose submenu is open, and one the keys lit; under a search one
/// does, for Enter.
#[compost]
pub(crate) fn menu_body(
    given: Vec<MenuEntry>,
    on_done: Callback,
    modifier: Option<Modifier>,
    least: Option<Dp>,
    most: Option<usize>,
    lit: Option<usize>,
    through: Option<bool>,
    on_leave: Option<Callback>,
    letters: Option<CallbackWith<Vec<String>, Vec<Option<char>>>>,
    tag: Option<String>,
    opened: Option<Vec<String>>,
    head: Option<RenderSlotWith<CallbackWith<KeyEvent, bool>>>,
    handed: Option<SubmenuKeys>,
    on_row: Option<Handler<MenuItem, Modifier>>,
    asked: Option<String>,
) {
    let entries = grouped(&given);
    let through = through.unwrap_or(false);
    let opened = opened.unwrap_or_default();
    let opened_at = remember(|| {
        let named = |name: &String| {
            (entries.iter())
                .position(|entry| matches!(entry, MenuEntry::Item(item) if item.words == *name))
        };
        opened.first().and_then(named).map_or(-1, |at| at as isize)
    })
    .get();
    let inner = SubmenuKeys::remember();
    let lights = Lights {
        at: remember_with_key((entries.len(), asked.clone()), || {
            let ticked = |entry: &MenuEntry| matches!(entry, MenuEntry::Item(item) if item.checked && !item.multiple && most.is_some());
            lit.or_else(|| entries.iter().position(ticked))
                .map_or(-1, |at| at as isize)
        }),
        open: remember(|| opened_at),
        keyed_at: remember(|| 0_u32),
        setting: remember(|| false),
        by_keys: remember(|| false),
        pointed: remember(|| false),
        left: remember(|| false),
    };
    let keys = Keyed {
        entries: entries.clone(),
        lights,
        headed: head.is_some(),
        on_done,
        on_leave: on_leave.unwrap_or(on_done),
        letters,
        inner: inner.clone(),
    };
    if let Some(handed) = &handed {
        *handed.menu.borrow_mut() = Some(keys.clone());
        let (within, keys) = (handed.within, keys.clone());
        launch((), async move {
            if within.get() {
                keys.entered();
            }
        });
    }
    let (at, open) = (lights.at.get(), lights.open.get());
    // Resting on a row opens its submenu, and closes another's. One lit under a search that has just opened was not chosen
    // yet.
    let resting = keys.clone();
    let (left, headed) = (lights.left.get(), head.is_some());
    launch((at, left), async move {
        let first = lit.is_some_and(|lit| lit as isize == at);
        let unasked = headed && first && !lights.by_keys.get() && !lights.pointed.get();
        if left || at < 0 || at == lights.open.get() || unasked {
            return;
        }
        delay(SUBMENU_WAIT).await;
        let opens = resting.item(at).is_some_and(MenuItem::opens);
        lights.open.set_if_changed(if opens { at } else { -1 });
    });
    let long = most.is_some() && entries.len() > ALL_DRAWN;
    let scroll = remember_scroll_state();
    // Another list, as after a letter typed, begins at its own lit row.
    let rows = key((entries.len(), asked), || {
        let rows = remember_lazy_list_state();
        remember(|| {
            let half = most.unwrap_or(0) / 2;
            rows.scroll_to_item(usize::try_from(at).unwrap_or(0).saturating_sub(half));
        });
        rows
    });
    let row = Ditto::sizes().menu_row;
    let setting_row = setting_row();
    // What the keys light is brought into view; what the pointer lights is there already.
    let before = entries.clone();
    launch(lights.keyed_at.get(), async move {
        let Ok(above) = usize::try_from(at) else {
            return;
        };
        if long {
            with_frame_time(|_| ()).await;
            return reveal(rows, above, true);
        }
        let from: f64 = (before.iter().take(above))
            .map(|entry| match entry {
                MenuEntry::Item(_) => row.0,
                MenuEntry::Line => 7.0,
                MenuEntry::Setting(_) => setting_row.0,
                MenuEntry::Part(part) => Dp::from(part.tall.get()).0,
                _ => 28.0,
            })
            .sum();
        let from = Dp(from).to_pixels_f32();
        let end = from + row.to_pixels_f32();
        with_frame_time(|_| ()).await;
        show(scroll, from, end);
    });
    let modifier = modifier.unwrap_or_default();
    let least = least.unwrap_or(Dp(200.0));
    let widest = if long {
        Some(Dp(least.0.max(widest_of(&entries).0)))
    } else {
        None
    };
    let count = entries.len();
    let mouse = PointerMoves::remember();
    let (heard, handed_on) = (keys.clone(), keys.clone());
    let seen = lights.seen();
    let typed = handed.map(|handed| handed.typed);
    let each = CallbackWith::new(move |index: usize| {
        let entry = &entries[index];
        let place = index as isize;
        match entry {
            MenuEntry::Item(item) => {
                let (lit, run) = (keys.clone(), keys.clone());
                let count = (entries[..index].iter())
                    .filter(|entry| matches!(entry, MenuEntry::Item(_)))
                    .count();
                let within = inner.within;
                menu_row(
                    item.clone(),
                    mouse,
                    place == seen || place == open || through && place < seen,
                    place == open,
                    move || {
                        within.set_if_changed(false);
                        lights.by_keys.set_if_changed(false);
                        lights.pointed.set_if_changed(true);
                        lit.light(place);
                    },
                    move || {
                        within.set_if_changed(false);
                        lights.open.set_if_changed(-1);
                    },
                    on_done,
                    move || run.run(place),
                )
                .told_optional((headed && lights.by_keys.get()).then_some(place == at))
                .modifier_optional(on_row.as_ref().map(|on_row| on_row.call(item.clone())))
                .inner(inner.clone())
                .tag_optional(tag.as_ref().map(|tag| format!("{tag}:{count}")))
                .letters_optional(letters)
                .opened(if place == opened_at {
                    opened.iter().skip(1).cloned().collect()
                } else {
                    Vec::new()
                });
            }
            MenuEntry::Setting(_) | MenuEntry::Part(_) => {
                let (entry, lit) = (entry.clone(), keys.clone());
                boxed()
                    .modifier(setting_hears(lit, place, typed))
                    .children(move || {
                        menu_aside(entry.clone());
                    });
            }
            aside => {
                menu_aside(aside.clone());
            }
        }
    });
    floating_content(move || {
        let (heard, handed) = (heard.clone(), handed_on.clone());
        let mut framed = modifier.clone().floating(Floating::Menu).then(mouse.over());
        if head.is_none() {
            framed = pointer_left(framed, lights);
        }
        let framed = framed.size_in(Some(least), None, None, None);
        let framed = match widest {
            Some(widest) => framed.width(widest),
            None => framed.max_intrinsic_width(),
        };
        let framed = framed.padding_all(PADDING);
        // A toggle keeps the menu open. Activation must follow the lit row
        // after an arrow key, even when a previous click focused another row.
        let framed = if head.is_none()
            && heard
                .entries
                .iter()
                .any(|entry| matches!(entry, MenuEntry::Item(item) if item.multiple))
        {
            framed.on_preview_key_event(move |event| heard.keyed(event))
        } else {
            framed.on_key_event(move |event| heard.keyed(event))
        };
        let framed = if head.is_none() {
            framed.focusable()
        } else {
            framed
        };
        column().modifier(framed).children(move || {
            if let Some(head) = head {
                let keys = handed.clone();
                head.render(CallbackWith::new(move |event: KeyEvent| keys.keyed(&event)));
            }
            let height = most.map(|most| Dp(row.0 * most as f64));
            if long {
                scroll_hints(rows, move || {
                    // The bar has a lane beside the rows.
                    let lane = if Ditto::touch() { Dp::ZERO } else { LANE };
                    lazy_column()
                        .modifier(
                            middle_scroll(Modifier::new().fill_max_width(), rows)
                                .padding(Padding::new(Dp::ZERO, Dp::ZERO, lane, Dp::ZERO)),
                        )
                        .state(rows)
                        .estimated_item_size(row)
                        .scrollbar_behavior(ScrollBarBehavior::Hidden)
                        .max_viewport_main(height.unwrap_or(Dp::ZERO).to_px())
                        .items(count, move |index| each.call(index));
                });
                return;
            }
            scroll_hints(scroll, move || {
                column()
                    .modifier(
                        middle_scroll(
                            Modifier::new()
                                .size_in(None, None, None, height)
                                .fill_max_width(),
                            scroll,
                        )
                        .vertical_scroll(scroll.controller()),
                    )
                    .children(move || {
                        for index in 0..count {
                            key(index, || each.call(index));
                        }
                    });
            });
        });
    });
}

/// Tells the menu as the mouse leaves; a finger let go leaves nothing.
fn pointer_left(under: Modifier, lights: Lights) -> Modifier {
    under.pointer_input_once(move |mut scope| async move {
        loop {
            let event = scope.await_pointer_event(PointerEventPass::Initial).await;
            if event.is_cancelled() {
                return;
            }
            let finger = (event.changes.iter()).any(|one| one.pointer_id != MOUSE_POINTER_ID);
            if event.is_exit() && !finger && lights.pointed.get() {
                lights.left.set_if_changed(true);
            }
        }
    })
}

/// How many entries a menu that scrolls has all drawn; of more, only those in view are.
pub(crate) const ALL_DRAWN: usize = 60;

/// The room of a long menu's bar.
const LANE: Dp = Dp(12.0);

/// How wide a menu of many `entries` is, as its rows are not all there to be measured: the longest few tell.
pub(crate) fn widest_of(entries: &[MenuEntry]) -> Dp {
    let measurer = TextMeasurer::default();
    let types = Ditto::types();
    let picture = Ditto::sizes().small_icon.0 + 12.0;
    let lane = if Ditto::touch() { 0.0 } else { LANE.0 };
    let wide = |words: &str, style: TextStyle, beside: f64| {
        if words.is_empty() {
            return 0.0;
        }
        let across = measurer.measure_style(words, style).metrics().size[0];
        Dp::from_pixels_f32(across as f32).0 + beside
    };
    let keys = |words: &str| {
        let steps = caps_of(words);
        if !are_keys(&steps) {
            return wide(words, types.small, 24.0);
        }
        // As the keycaps and their sequence draw them.
        let across = |step: &Vec<String>| {
            let caps = step.iter().map(|key| wide(key, types.key, 10.0).max(20.0));
            caps.sum::<f64>() + 3.0 * (step.len() - 1) as f64
        };
        steps.iter().map(across).sum::<f64>() + 8.0 * (steps.len() - 1) as f64 + 24.0
    };
    let letters = |item: &&MenuItem| {
        let each = [&item.words, &item.detail, &item.keys];
        Reverse(
            each.map(|words| words.chars().count())
                .iter()
                .sum::<usize>(),
        )
    };
    let mut items: Vec<&MenuItem> = (entries.iter())
        .filter_map(|entry| match entry {
            MenuEntry::Item(item) => Some(item),
            _ => None,
        })
        .collect();
    items.sort_by_key(letters);
    let widest = (items.into_iter().take(8))
        .map(|item| {
            let before = item.icon.is_some() || item.picture.is_some();
            let after = u8::from(item.checked || item.multiple) + u8::from(item.end.is_some());
            let count = item.count.map_or(0.0, |n| {
                let style = TextStyle {
                    font_weight: SEMI_BOLD,
                    ..types.caption
                };
                COUNT_GAP.0 + wide(&count_label(n), style, 10.0).max(18.0)
            });
            wide(&item.words, types.body, if before { picture } else { 0.0 })
                + count
                + wide(&item.detail, types.small, DETAIL.0)
                + f64::from(after) * picture
                + keys(&item.keys)
                + if item.submenu.is_some() { 30.0 } else { 0.0 }
        })
        .reduce(f64::max);
    Dp(widest.map_or(0.0, |widest| widest + 24.0 + PADDING.0 * 2.0 + lane + 1.0))
}

/// What the [`MenuSetting`] at `index` tells its menu: that the keyboard is in it, and that the pointer moves over it.
fn setting_hears(keys: Keyed, index: isize, typed: Option<State<bool>>) -> Modifier {
    let setting = keys.lights.setting;
    Modifier::new()
        .on_focus_changed(move |now: FocusState| {
            if setting.get() != now.has_focus() {
                setting.set(now.has_focus());
                if let Some(typed) = typed {
                    typed.set_if_changed(now.has_focus());
                }
            }
        })
        .pointer_input_once(move |mut scope| {
            let keys = keys.clone();
            async move {
                loop {
                    let event = scope.await_pointer_event(PointerEventPass::Main).await;
                    if event.is_cancelled() {
                        return;
                    }
                    let over = event.is_move() && event.is_pointer_inside();
                    if over && keys.lights.at.get() != index {
                        keys.inner.within.set_if_changed(false);
                        keys.lights.pointed.set_if_changed(true);
                        keys.light(index);
                    }
                }
            }
        })
}

/// A row of a menu, whose submenu has its keys by `inner`; none where the menu never has the keyboard
/// ([`menu_choices`]). `told` is whether the keys of a search over the menu lit it, whose tooltip then shows as if pointed
/// at, and no other's; none where they lit nothing.
#[compost]
fn menu_row(
    item: MenuItem,
    mouse: PointerMoves,
    lit: bool,
    open: bool,
    on_light: Callback,
    on_fold: Callback,
    on_done: Callback,
    on_run: Callback,
    modifier: Option<Modifier>,
    inner: Option<SubmenuKeys>,
    tag: Option<String>,
    letters: Option<CallbackWith<Vec<String>, Vec<Option<char>>>>,
    opened: Option<Vec<String>>,
    told: Option<bool>,
) {
    if let Some(on_shown) = item.on_shown.clone() {
        launch(item.words.clone(), async move { on_shown.call(()) });
    }
    let tip = if item.enabled || item.why.is_empty() {
        item.about.clone()
    } else {
        item.why.clone()
    };
    let shows = !tip.is_empty() && told != Some(false);
    let says = move || {
        tooltip_body(tip.clone(), Vec::new());
    };
    tipped(Side::Right, shows, says, move || {
        let (item, inner, modifier) = (item.clone(), inner.clone(), modifier.clone());
        let (tag, opened) = (tag.clone(), opened.clone());
        boxed().children(move || {
            menu_row_face(item.clone(), mouse, lit, inner.is_some(), on_light, on_run)
                .modifier(modifier.clone().unwrap_or_default())
                .tag_optional(tag.clone());
            if let Some(submenu) = item.submenu.clone().filter(|_| open) {
                let (inner, opened) = (inner.clone(), opened.clone());
                let typed = inner.as_ref().map(|inner| inner.typed);
                remember(|| Rc::new(Folded(typed)));
                layer(BesideRow(PADDING.into()), move || {
                    menu_body(submenu.call(()), on_done)
                        .on_leave_shared(on_fold)
                        .letters_optional(letters)
                        .opened_optional(opened.clone())
                        .handed_optional(inner.clone());
                })
                .on_close(move || on_fold.call())
                .focusable(typed.is_some_and(|typed| typed.get()));
            }
        });
    })
    .modifier(Modifier::new().fill_max_width())
    .told(told == Some(true));
}

/// Nothing is typed in a submenu that has gone.
struct Folded(Option<State<bool>>);

impl Drop for Folded {
    fn drop(&mut self) {
        if let Some(typed) = self.0 {
            typed.try_with_mut(|typed| *typed = false);
        }
    }
}

#[compost]
fn menu_row_face(
    item: MenuItem,
    mouse: PointerMoves,
    lit: bool,
    takes_keys: bool,
    on_light: Callback,
    on_run: Callback,
    modifier: Option<Modifier>,
    tag: Option<String>,
) {
    let colors = Ditto::colors();
    let raised = lit || item.checked;
    let selected = item.multiple && item.checked;
    let ink = if selected {
        colors.on_secondary_container
    } else if item.deletes {
        colors.error
    } else if raised {
        colors.on_primary_container
    } else {
        colors.on_surface
    };
    let quiet = if lit || selected {
        ink
    } else {
        colors.on_surface_variant
    };
    let ground = if selected {
        colors.secondary_container
    } else if lit && item.enabled || item.checked {
        colors.primary_container
    } else {
        Color::TRANSPARENT
    };
    let strength = if item.enabled { 1.0 } else { OFF };
    let modifier = modifier.unwrap_or_default();
    let modifier = if item.checked && !item.multiple {
        modifier.semantics(SemanticsArgs {
            selected: Some(true),
            ..SemanticsArgs::default()
        })
    } else {
        modifier
    };
    let tagged = match tag {
        Some(tag) => modifier.semantics(SemanticsArgs {
            test_tag: Some(tag),
            ..SemanticsArgs::default()
        }),
        None => modifier,
    };
    let heard = tagged
        .fill_max_width()
        .height(Ditto::sizes().menu_row)
        .alpha(strength)
        .background_with_shape(ground, ROW)
        .then(mouse.row(on_light));
    let heard = if takes_keys {
        heard
    } else {
        heard.focus_properties(FocusProperties::new().can_focus(false))
    };
    let pressed = if item.multiple && item.enabled {
        switchable(
            heard,
            Pressable::new(ROW).role(Role::MenuItemCheckBox),
            item.checked,
            move |_| on_run.call(),
        )
    } else if item.enabled {
        pressable(heard, Pressable::new(ROW), on_run)
    } else {
        heard
    };
    row()
        .modifier(pressed.padding_symmetric(Dp(12.0), Dp::ZERO))
        .item_spacing(Dp(12.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            if let Some(picture) = &item.picture {
                picture.call(());
            }
            if let Some(symbol) = item.icon {
                let own = if selected || item.deletes || raised {
                    ink
                } else {
                    colors.on_surface_variant
                };
                icon(symbol)
                    .size(Ditto::sizes().small_icon)
                    .tint(item.icon_color.unwrap_or(own));
            }
            let mut style = Ditto::types().body;
            if let Some(font) = item.font {
                style.font_family = Some(font);
            }
            let named = item.clone();
            row()
                .modifier(Modifier::new().weight(1.0))
                .item_spacing(DETAIL)
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    text(named.words.clone())
                        .spans(bold(&named.matched))
                        .style(style)
                        .color(ink);
                    if let Some(count) = named.count {
                        count_badge(count).asks(false);
                    }
                    if !named.detail.is_empty() {
                        text(named.detail.clone())
                            .modifier(Modifier::new().weight(1.0))
                            .style(Ditto::types().small)
                            .color(quiet);
                    }
                });
            // Before the keys, so that those stay in line with the other rows'.
            if item.checked {
                icon(DittoIcons::CHECK)
                    .size(Ditto::sizes().small_icon)
                    .tint(ink);
            } else if item.multiple {
                spacer().modifier(Modifier::new().width(Ditto::sizes().small_icon));
            }
            if !item.keys.is_empty() {
                let before = Padding::new(Dp(12.0), Dp::ZERO, Dp::ZERO, Dp::ZERO);
                let steps = caps_of(&item.keys);
                if are_keys(&steps) {
                    let says = SemanticsArgs::labelled(keys_written(&item.keys));
                    key_sequence(steps).modifier(
                        Modifier::new()
                            .padding(before)
                            .clear_and_set_semantics(says),
                    );
                } else {
                    text(item.keys.clone())
                        .modifier(Modifier::new().padding(before))
                        .style(Ditto::types().small)
                        .color(quiet);
                }
            }
            if item.submenu.is_some() {
                icon(DittoIcons::ARROW_RIGHT).size(Dp(18.0)).tint(ink);
            }
            if let Some((mark, says)) = item.end.clone() {
                tooltip(says.clone(), move || {
                    icon(mark)
                        .label(says.clone())
                        .size(Ditto::sizes().small_icon)
                        .tint(quiet);
                });
            }
            if item.unsaved {
                unsaved_dot(ink);
            }
            if let Some(on_close) = item.on_close.clone() {
                let says = Ditto::words().close_named(&item.words);
                icon_button(DittoIcons::CLOSE, says, move || on_close.call(()))
                    .size(IconSize::Small)
                    .tint(quiet);
            }
        });
}

/// Parts of a text in bold.
pub(crate) fn bold(parts: &[Range<usize>]) -> Vec<TextSpan> {
    let style = TextSpanStyle {
        font_weight: Some(BOLD),
        ..TextSpanStyle::default()
    };
    (parts.iter())
        .map(|part| TextSpan::new(part.clone(), style))
        .collect()
}
