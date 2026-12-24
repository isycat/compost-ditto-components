//! Menus.

use std::time::Duration;

use compost_ui::{
    CursorEventContent, PressKeyEventType, PxPosition,
    modifier::FocusModifierExt as _,
    popup::{PopupPositionInput, PopupPositionPolicy, popup},
    remember_with_key, with_frame_time,
};

use crate::{
    Along, Handler, Scroll, Side, floating_content,
    kit::*,
    place::{Beside, in_window, measured, pixels, within},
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
        Beside {
            side: side.unwrap_or_default(),
            along: along.unwrap_or_default(),
            gap: gap.unwrap_or(Dp(4.0)),
            margin: Dp::ZERO,
        },
        on_close,
        entries.call(()),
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
    let open = remember(|| None::<[i32; 2]>);
    let times = remember(|| 0_u32);
    let heard = on_pointer(modifier.unwrap_or_default(), move |mut input| {
        let Some(at) = inside(&input) else { return };
        let pressed = input.pointer_changes.iter().any(|change| {
            !change.is_consumed()
                && matches!(
                    change.content,
                    CursorEventContent::Pressed(PressKeyEventType::Right)
                )
        });
        if pressed {
            input.consume_pointer_changes();
            times.set(times.get().wrapping_add(1));
            open.set(Some([at.x.round() as i32, at.y.round() as i32]));
        }
    });
    boxed()
        .modifier(heard)
        .propagate_min_constraints(true)
        .children(move || {
            content.render();
            if let Some(at) = open.get() {
                key(times.get(), || {
                    // Listed as it is pressed, and not again while it stands open.
                    let entries = remember(|| entries.call(())).get();
                    if !entries.is_empty() {
                        menu_popup(
                            AtPoint(at),
                            move || open.set(None),
                            entries,
                            move || open.set(None),
                        );
                    }
                });
            }
        });
}

/// At the pointer, turned away from the window's edges.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct AtPoint(pub [i32; 2]);

impl PopupPositionPolicy for AtPoint {
    fn position(&self, input: &PopupPositionInput) -> PxPosition {
        let (owner, size, window) = measured(input);
        let turned = |from: i32, length: i32, room: i32| {
            let from = if from + length <= room {
                from
            } else {
                from - length
            };
            within(from, length, room, 0)
        };
        in_window(
            input,
            [
                turned(owner.left + self.0[0], size[0], window[0]),
                turned(owner.top + self.0[1], size[1], window[1]),
            ],
        )
    }
}

/// Where a submenu opens: its edge on the edge of the row that opened it, its first row level with that row, so the
/// menu's own padding higher; to the right, or to the left where the window has no room there; and up only as far as
/// the window's end asks for.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct BesideRow {
    pub lift: Dp,
}

impl PopupPositionPolicy for BesideRow {
    fn position(&self, input: &PopupPositionInput) -> PxPosition {
        let (owner, size, window) = measured(input);
        let right = owner.right + size[0] <= window[0] || owner.left < size[0];
        let x = if right {
            owner.right
        } else {
            owner.left - size[0]
        };
        in_window(
            input,
            [
                within(x, size[0], window[0], 0),
                within(owner.top - pixels(self.lift), size[1], window[1], 0),
            ],
        )
    }
}

#[compost]
pub(crate) fn menu_popup<P: PopupPositionPolicy + Copy>(
    place: P,
    on_close: Callback,
    entries: Vec<MenuEntry>,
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
            menu_body(entries.clone(), on_done)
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

/// Which row is lit, which submenu stands open, and what the keys do to both.
#[derive(Clone, Copy)]
struct Lights {
    at: State<Option<usize>>,
    open: State<Option<usize>>,
    /// Counts the keys, as what they light is brought into view; what the pointer lights is there already.
    keyed: State<u32>,
}

fn item(entries: &[MenuEntry], at: Option<usize>) -> Option<&MenuItem> {
    match entries.get(at?) {
        Some(MenuEntry::Item(item)) => Some(item),
        _ => None,
    }
}

impl Lights {
    fn light(self, entries: &[MenuEntry], to: usize) {
        if self.at.get() == Some(to) {
            return;
        }
        self.at.set(Some(to));
        if let Some(lit) = item(entries, Some(to)).and_then(|item| item.on_lit.as_ref()) {
            lit.call(());
        }
    }

    /// Lights the next that can run, `from` where it stands, on or back.
    fn step(self, entries: &[MenuEntry], from: Option<usize>, back: bool) {
        let count = entries.len();
        let mut to = from.unwrap_or(if back { 0 } else { count.saturating_sub(1) });
        for _ in 0..count {
            to = (to + if back { count - 1 } else { 1 }) % count;
            if item(entries, Some(to)).is_some_and(|item| item.enabled) {
                return self.light(entries, to);
            }
        }
    }

    fn run(self, item: &MenuItem, index: usize, on_done: Callback) {
        if !item.enabled {
            return;
        }
        if item.submenu.is_some() {
            self.open.set(Some(index));
        } else {
            on_done.call();
            item.on_click.call(());
        }
    }

    /// Up, Down, Home, End, Enter, first letters, Right into a submenu, Left or Escape out. Under a search the keys it
    /// has a use for are left to it.
    fn hear(
        self,
        stroke: &Stroke<'_>,
        entries: &[MenuEntry],
        searched: bool,
        on_done: Callback,
        on_leave: Callback,
    ) -> bool {
        if !stroke.down() {
            return false;
        }
        let at = self.at.get();
        let lit = item(entries, at);
        let run = || {
            if let (Some(item), Some(at)) = (lit, at) {
                self.run(item, at, on_done);
            }
        };
        match stroke.named() {
            Some(NamedKey::ArrowDown) => self.step(entries, at, false),
            Some(NamedKey::ArrowUp) => self.step(entries, at, true),
            Some(NamedKey::Home) if !searched => self.step(entries, None, false),
            Some(NamedKey::End) if !searched => self.step(entries, None, true),
            Some(NamedKey::Enter) => run(),
            Some(NamedKey::Space) if !searched => run(),
            Some(NamedKey::ArrowRight) if lit.is_some_and(MenuItem::opens) => self.open.set(at),
            Some(NamedKey::ArrowLeft) if !searched => on_leave.call(),
            Some(NamedKey::Escape) => on_leave.call(),
            Some(_) => return false,
            None => {
                let Some(letter) = stroke.letter().filter(|_| !searched) else {
                    return false;
                };
                if letter == ' ' {
                    run();
                } else {
                    let starts = |index: usize| {
                        item(entries, Some(index)).is_some_and(|item| {
                            item.enabled
                                && item
                                    .words
                                    .to_lowercase()
                                    .starts_with(&letter.to_lowercase().to_string())
                        })
                    };
                    let from = at.map_or(0, |at| at + 1);
                    let next = (0..entries.len())
                        .map(|on| (from + on) % entries.len())
                        .find(|&index| starts(index));
                    let Some(next) = next else { return false };
                    self.light(entries, next);
                }
            }
        }
        self.keyed.set(self.keyed.get().wrapping_add(1));
        true
    }
}

/// Without lines at the ends or two together, as an entry left out between them would leave.
fn grouped(entries: Vec<MenuEntry>) -> Vec<MenuEntry> {
    let mut kept: Vec<MenuEntry> = Vec::with_capacity(entries.len());
    for entry in entries {
        if entry != MenuEntry::Line || kept.last().is_some_and(|last| *last != MenuEntry::Line) {
            kept.push(entry);
        }
    }
    if kept.last() == Some(&MenuEntry::Line) {
        kept.pop();
    }
    kept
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
    head: Option<RenderSlot>,
) {
    let entries = grouped(given);
    let on_leave = on_leave.unwrap_or(on_done);
    let through = through.unwrap_or(false);
    let searched = head.is_some();
    let lights = Lights {
        at: remember_with_key(entries.len(), || {
            lit.or_else(|| {
                most?;
                entries
                    .iter()
                    .position(|entry| matches!(entry, MenuEntry::Item(item) if item.checked))
            })
        }),
        open: remember(|| None),
        keyed: remember(|| 0),
    };
    let at = lights.at.get();
    // Resting on a row opens its submenu, and closes another's.
    let opens = item(&entries, at).is_some_and(MenuItem::opens);
    launch(at, async move {
        if at.is_none() || at == lights.open.get() {
            return;
        }
        delay(SUBMENU_WAIT).await;
        lights.open.set_if_changed(at.filter(|_| opens));
    });
    let scroll = Scroll::remember();
    let row = Ditto::sizes().menu_row;
    let keyed = lights.keyed.get();
    let above: f64 = entries
        .iter()
        .take(at.unwrap_or(0))
        .map(|entry| match entry {
            MenuEntry::Item(_) => row.0,
            MenuEntry::Line => 7.0,
            MenuEntry::Heading(_) => 28.0,
        })
        .sum();
    launch(keyed, async move {
        if at.is_none() {
            return;
        }
        with_frame_time(|_| ()).await;
        let from = Dp(above).to_pixels_f32();
        let end = from + row.to_pixels_f32();
        // Clear of the fade at either end.
        let fade = Dp(40.0).to_pixels_f32();
        if from - fade < scroll.offset() {
            scroll.to(from - fade);
        } else if end + fade > scroll.offset() + scroll.viewport() {
            scroll.to(end + fade - scroll.viewport());
        }
    });
    let modifier = modifier.unwrap_or_default();
    floating_content(move || {
        let framed = modifier
            .clone()
            .floating(Floating::Menu)
            .size_in(Some(least.unwrap_or(Dp(200.0))), None, None, None)
            .max_intrinsic_width()
            .padding_all(PADDING);
        let heard = entries.clone();
        let hears =
            move |stroke: &Stroke<'_>| lights.hear(stroke, &heard, searched, on_done, on_leave);
        let keyed = if searched {
            on_keys_first(framed, hears)
        } else {
            reachable(on_keys(framed, hears))
        };
        let entries = entries.clone();
        column().modifier(keyed).children(move || {
            if let Some(head) = head {
                head.render();
            }
            let entries = entries.clone();
            scroll_hints(scroll, move || {
                let height = most.map(|most| Dp(row.0 * most as f64));
                let entries = entries.clone();
                column()
                    .modifier(
                        scroll.scrolls(
                            Modifier::new()
                                .size_in(None, None, None, height)
                                .fill_max_width(),
                        ),
                    )
                    .children(move || {
                        for (index, entry) in entries.iter().enumerate() {
                            key(index, || match entry {
                                MenuEntry::Item(given) => {
                                    let open = lights.open.get() == Some(index);
                                    let at = lights.at.get();
                                    let lit = at == Some(index)
                                        || open
                                        || through && at.is_some_and(|at| index < at);
                                    let all = entries.clone();
                                    let does = given.clone();
                                    menu_row(
                                        given.clone(),
                                        lit,
                                        open,
                                        move || lights.light(&all, index),
                                        move || lights.open.set(None),
                                        on_done,
                                        move || lights.run(&does, index, on_done),
                                    );
                                }
                                MenuEntry::Heading(words) => {
                                    text(words.clone())
                                        .modifier(Modifier::new().padding(room(8.0, 8.0, 8.0, 4.0)))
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
                popup(BesideRow { lift: PADDING })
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
    let heard = on_pointer(
        Modifier::new()
            .fill_max_width()
            .height(Ditto::sizes().menu_row)
            .alpha(strength)
            .background_with_shape(ground, ROW),
        move |input| {
            // As the pointer moves over it, not as it lies under a menu that has just opened or scrolled.
            let moved = input
                .pointer_changes
                .iter()
                .any(|change| matches!(change.content, CursorEventContent::Moved(_)));
            if moved && inside(&input).is_some() {
                on_light.call();
            }
        },
    );
    let pressed = if item.enabled {
        pressable(heard, Pressable::new(ROW).role(Role::MenuItem), on_run)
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
                    .modifier(Modifier::new().padding(room(12.0, 0.0, 0.0, 0.0)))
                    .style(Ditto::types().small)
                    .color(quiet);
            }
            if item.submenu.is_some() {
                icon(DittoIcons::ARROW_RIGHT).size(Dp(18.0)).tint(quiet);
            }
        });
}
