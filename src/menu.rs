//! Menus.

use std::time::Duration;

use compost_components::md3::{modifier::ModifierExt as _, scrollable::remember_scroll_state};
use compost_ui::{
    PointerEventPass, PressKeyEventType, Px, PxPosition, PxRect, RenderSlotWith,
    modifier::FocusModifierExt as _,
    popup::{PopupPositionPolicy, PopupPositionProvider, popup},
    with_frame_time,
};

use crate::{
    Along, Handler, Side, floating_content,
    kit::*,
    place::{Beside, within},
    press::OFF,
    scroll_hints,
    theme::SEMI_BOLD,
    tooltip,
};

/// What a menu lists.
#[derive(Clone, PartialEq)]
pub enum MenuEntry {
    /// One thing to do.
    Item(MenuItem),
    /// Parts one group from the next. Never two in a row, and none at either end: the menu sees to it.
    Line,
    /// Names a group of a long menu, such as kinds of node. A menu has no title of its own.
    Heading(String),
}

impl From<MenuItem> for MenuEntry {
    fn from(item: MenuItem) -> Self {
        Self::Item(item)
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
    /// Its picture.
    pub icon: Option<Symbol>,
    /// Its shortcut, written at the right as the program binds it.
    pub keys: String,
    /// Whether it is what stands now.
    pub checked: bool,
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
    /// Its words in a face of its own, as a list of fonts shows them.
    pub font: Option<&'static str>,
    /// Does it.
    pub on_click: Handler,
}

impl MenuItem {
    /// `words`, doing `on_click`.
    pub fn new(words: impl Into<String>, on_click: impl Fn() + 'static) -> Self {
        Self {
            words: words.into(),
            icon: None,
            keys: String::new(),
            checked: false,
            enabled: true,
            why: String::new(),
            deletes: false,
            submenu: None,
            icon_color: None,
            on_lit: None,
            picture: None,
            font: None,
            on_click: Handler::new(move |()| on_click()),
        }
    }

    /// Its picture.
    pub fn icon(mut self, icon: Symbol) -> Self {
        self.icon = Some(icon);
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

    /// Its words in a face of its own.
    pub fn font(mut self, family: &'static str) -> Self {
        self.font = Some(family);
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
    .through(through.unwrap_or(false));
}

/// # context_menu
///
/// Its content with a menu at the pointer on a right press. A right press never cancels anything.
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
    let at = remember(|| None::<PxPosition>);
    let heard = modifier
        .unwrap_or_default()
        .pointer_input_once(move |mut scope| async move {
            scope
                .await_each_gesture(|mut scope| async move {
                    let mut event = scope.await_pointer_event(PointerEventPass::Main).await;
                    if event.is_press()
                        && event.is_pressed(PressKeyEventType::Right)
                        && event.is_pointer_inside()
                        && !event.is_consumed()
                    {
                        event.consume();
                        at.set(event.cursor_position.map(PxPosition::round));
                    }
                })
                .await;
        });
    boxed()
        .modifier(heard)
        .propagate_min_constraints(true)
        .children(move || {
            content.render();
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
) {
    popup(place)
        .isolate_keyboard_input(true)
        .on_dismiss_request(move || on_close.call())
        .child(move || {
            let focus = remember(FocusRequester::new).get();
            launch((), async move { focus.request_focus() });
            menu_body(entries.call(()), on_done)
                .modifier(Modifier::new().focus_requester(focus))
                .least_optional(least)
                .most_optional(most)
                .through(through.unwrap_or(false))
                .on_leave_shared(on_close);
        });
}

const PADDING: Dp = Dp(4.0);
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
}

impl Keyed {
    fn item(&self, at: isize) -> Option<&MenuItem> {
        match self.entries.get(usize::try_from(at).ok()?) {
            Some(MenuEntry::Item(item)) => Some(item),
            _ => None,
        }
    }

    fn light(&self, to: isize) {
        self.lights.at.set_if_changed(to);
        if let Some(on_lit) = self.item(to).and_then(|item| item.on_lit.as_ref()) {
            on_lit.call(());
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
            self.on_done.call();
            item.on_click.call(());
        }
    }

    fn keyed(&self, event: &KeyEvent) -> bool {
        if !event.is_key_down() {
            return false;
        }
        let at = self.lights.at.get();
        match event.named() {
            Some(NamedKey::ArrowDown) => self.step(at, 1),
            Some(NamedKey::ArrowUp) => self.step(at.max(0), -1),
            Some(NamedKey::Home) if !self.headed => self.step(-1, 1),
            Some(NamedKey::End) if !self.headed => self.step(0, -1),
            Some(NamedKey::Enter) => self.run(at),
            Some(NamedKey::Space) if !self.headed => self.run(at),
            Some(NamedKey::ArrowRight) if self.item(at).is_some_and(MenuItem::opens) => {
                self.lights.open.set_if_changed(at);
            }
            Some(NamedKey::ArrowLeft) if !self.headed => self.on_leave.call(),
            Some(NamedKey::Escape) => self.on_leave.call(),
            Some(_) => return false,
            None => {
                let letter = event.character();
                let Some(letter) = letter.filter(|letter| *letter > ' ' && !self.headed) else {
                    return false;
                };
                let count = self.entries.len() as isize;
                let starts = |words: &str| {
                    (words.chars().next())
                        .is_some_and(|first| first.to_lowercase().eq(letter.to_lowercase()))
                };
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

/// What a menu draws, and its keys. `head` stands over the entries and has the keys, as a search does.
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
    head: Option<RenderSlotWith<CallbackWith<KeyEvent, bool>>>,
) {
    let entries = grouped(&given);
    let through = through.unwrap_or(false);
    let lights = Lights {
        at: remember_with_key(entries.len(), || {
            let ticked = |entry: &MenuEntry| matches!(entry, MenuEntry::Item(item) if item.checked && most.is_some());
            lit.or_else(|| entries.iter().position(ticked))
                .map_or(-1, |at| at as isize)
        }),
        open: remember(|| -1),
        keyed_at: remember(|| 0_u32),
    };
    let keys = Keyed {
        entries: entries.clone(),
        lights,
        headed: head.is_some(),
        on_done,
        on_leave: on_leave.unwrap_or(on_done),
    };
    let (at, open) = (lights.at.get(), lights.open.get());
    // Resting on a row opens its submenu, and closes another's.
    let resting = keys.clone();
    launch(at, async move {
        if at < 0 || at == lights.open.get() {
            return;
        }
        delay(SUBMENU_WAIT).await;
        let opens = resting.item(at).is_some_and(MenuItem::opens);
        lights.open.set_if_changed(if opens { at } else { -1 });
    });
    let scroll = remember_scroll_state();
    let row = Ditto::sizes().menu_row;
    // What the keys light is brought into view; what the pointer lights is there already.
    let before = entries.clone();
    launch(lights.keyed_at.get(), async move {
        let Ok(above) = usize::try_from(at) else {
            return;
        };
        let from: f64 = (before.iter().take(above))
            .map(|entry| match entry {
                MenuEntry::Item(_) => row.0,
                MenuEntry::Line => 7.0,
                MenuEntry::Heading(_) => 28.0,
            })
            .sum();
        let from = Dp(from).to_pixels_f32();
        let end = from + row.to_pixels_f32();
        // Clear of the fade at either end.
        let fade = Dp(40.0).to_pixels_f32();
        with_frame_time(|_| ()).await;
        if from - fade < scroll.value() {
            scroll.scroll_to((from - fade).max(0.0));
        } else if end + fade > scroll.value() + scroll.viewport_size() {
            scroll.scroll_to(end + fade - scroll.viewport_size());
        }
    });
    let modifier = modifier.unwrap_or_default();
    floating_content(move || {
        let (heard, handed) = (keys.clone(), keys.clone());
        let framed = modifier
            .clone()
            .floating(Floating::Menu)
            .size_in(Some(least.unwrap_or(Dp(200.0))), None, None, None)
            .max_intrinsic_width()
            .padding_all(PADDING)
            .on_key_event(move |event| heard.keyed(event));
        let framed = if head.is_none() {
            framed.focusable()
        } else {
            framed
        };
        let entries = entries.clone();
        let keys = keys.clone();
        column().modifier(framed).children(move || {
            if let Some(head) = head {
                let keys = handed.clone();
                head.render(CallbackWith::new(move |event: KeyEvent| keys.keyed(&event)));
            }
            let height = most.map(|most| Dp(row.0 * most as f64));
            let (entries, keys) = (entries.clone(), keys.clone());
            scroll_hints(scroll, move || {
                let (entries, keys) = (entries.clone(), keys.clone());
                column()
                    .modifier(
                        Modifier::new()
                            .size_in(None, None, None, height)
                            .fill_max_width()
                            .vertical_scroll(scroll.controller()),
                    )
                    .children(move || {
                        for (index, entry) in entries.iter().enumerate() {
                            let index = index as isize;
                            key(index, || match entry {
                                MenuEntry::Item(item) => {
                                    let (lit, run) = (keys.clone(), keys.clone());
                                    menu_row(
                                        item.clone(),
                                        index == at || index == open || through && index < at,
                                        index == open,
                                        move || lit.light(index),
                                        move || {
                                            lights.open.set_if_changed(-1);
                                        },
                                        on_done,
                                        move || run.run(index),
                                    );
                                }
                                MenuEntry::Heading(words) => {
                                    text(words.clone())
                                        .modifier(Modifier::new().padding(Padding::new(
                                            Dp(8.0),
                                            Dp(8.0),
                                            Dp(8.0),
                                            Dp(4.0),
                                        )))
                                        .style(TextStyle {
                                            font_weight: SEMI_BOLD,
                                            ..Ditto::types().caption
                                        })
                                        .color(Ditto::colors().on_surface_variant);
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
                            });
                        }
                    });
            });
        });
    });
}

#[compost]
fn menu_row(
    item: MenuItem,
    lit: bool,
    open: bool,
    on_light: Callback,
    on_fold: Callback,
    on_done: Callback,
    on_run: Callback,
) {
    let why = if item.enabled {
        String::new()
    } else {
        item.why.clone()
    };
    tooltip(why, move || {
        let item = item.clone();
        boxed().children(move || {
            menu_row_face(item.clone(), lit, on_light, on_run);
            if let Some(submenu) = item.submenu.clone().filter(|_| open) {
                popup(BesideRow(PADDING.into()))
                    .on_dismiss_request(move || on_fold.call())
                    .child(move || {
                        menu_body(submenu.call(()), on_done).on_leave_shared(on_fold);
                    });
            }
        });
    })
    .side(Side::Right);
}

#[compost]
fn menu_row_face(item: MenuItem, lit: bool, on_light: Callback, on_run: Callback) {
    let colors = Ditto::colors();
    let raised = lit || item.checked;
    let ink = if item.deletes {
        colors.error
    } else if raised {
        colors.on_primary_container
    } else {
        colors.on_surface
    };
    let quiet = if lit { ink } else { colors.on_surface_variant };
    let ground = if lit && item.enabled || item.checked {
        colors.primary_container
    } else {
        Color::TRANSPARENT
    };
    let strength = if item.enabled { 1.0 } else { OFF };
    let heard = Modifier::new()
        .fill_max_width()
        .height(Ditto::sizes().menu_row)
        .alpha(strength)
        .background_with_shape(ground, ROW)
        .pointer_input_once(move |mut scope| async move {
            // As the pointer moves over it, not as it lies under a menu that has just opened or scrolled.
            loop {
                let event = scope.await_pointer_event(PointerEventPass::Main).await;
                if event.is_cancelled() {
                    return;
                }
                if event.is_move() && event.is_pointer_inside() {
                    on_light.call();
                }
            }
        });
    let pressed = if item.enabled {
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
            let ticked = item.checked && item.picture.is_none();
            if let Some(symbol) = item.icon.or(ticked.then_some(DittoIcons::CHECK)) {
                let own = if item.deletes || raised {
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
            text(item.words.clone())
                .modifier(Modifier::new().weight(1.0))
                .style(style)
                .color(ink);
            if !item.keys.is_empty() {
                text(item.keys.clone())
                    .modifier(Modifier::new().padding(Padding::new(
                        Dp(12.0),
                        Dp::ZERO,
                        Dp::ZERO,
                        Dp::ZERO,
                    )))
                    .style(Ditto::types().small)
                    .color(quiet);
            }
            if item.submenu.is_some() {
                icon(DittoIcons::ARROW_RIGHT).size(Dp(18.0)).tint(quiet);
            }
        });
}
