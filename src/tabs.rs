//! Open documents.

use std::rc::Rc;

use compost_components::{
    boxed::box_with_constraints,
    canvas::TextMeasurer,
    md3::{
        modifier::ModifierExt as _,
        scrollable::ScrollableController,
        text::{TextSpan, TextSpanStyle},
    },
};
use compost_platform::clipboard;
use compost_ui::{
    Constraint, CursorEventContent, LayoutCoordinates, PressKeyEventType, PxPosition,
    modifier::FocusModifierExt as _,
    popup::{PopupPositionInput, PopupPositionPolicy, popup},
    with_frame_time,
};

use crate::{
    Handler, IconSize, MenuEntry, MenuItem, context_menu,
    drags::{Carried, Lifts, Presses, on_carry},
    drawing::Elevation,
    icon_button,
    kit::*,
    lit_word::line_under,
    nav_rail::place_key,
    press::choosable,
    scroll_hints::into_view,
    tooltip,
};

/// An open document, or another thing with a tab of its own.
#[derive(Clone, PartialEq)]
pub struct DocumentTab {
    /// What tells it from the others.
    pub key: String,
    /// Its name.
    pub name: String,
    /// Its kind, in the colour of that kind where it has one.
    pub icon: Symbol,
    /// The colour of its kind.
    pub icon_color: Option<Color>,
    /// Where it lies, which follows its name while another tab has the same one.
    pub directory: String,
    /// Its whole path: its tooltip, and what “Copy path” takes.
    pub path: String,
    /// Whether it has changes that are not kept yet.
    pub unsaved: bool,
    /// Opened by a single press in a tree, and replaced by the next one: named in italics until it is kept.
    pub passing: bool,
    /// Drawn as its icon alone, its name being the tooltip.
    pub icon_only: bool,
    /// Shows it in the system's own file manager.
    pub on_reveal: Option<Handler>,
    /// The program's own entries, after those every tab has.
    pub menu: Option<Handler<(), Vec<MenuEntry>>>,
    /// By its cross, a middle press, or its menu. None of the three where it stays open.
    pub on_close: Option<Handler>,
}

impl DocumentTab {
    /// The tab of `key`, called `name`.
    pub fn new(key: impl Into<String>, name: impl Into<String>, icon: Symbol) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
            icon,
            icon_color: None,
            directory: String::new(),
            path: String::new(),
            unsaved: false,
            passing: false,
            icon_only: false,
            on_reveal: None,
            menu: None,
            on_close: None,
        }
    }

    /// The colour of its kind.
    pub fn icon_color(mut self, color: Color) -> Self {
        self.icon_color = Some(color);
        self
    }

    /// Where it lies.
    pub fn directory(mut self, directory: impl Into<String>) -> Self {
        self.directory = directory.into();
        self
    }

    /// Its whole path.
    pub fn path(mut self, path: impl Into<String>) -> Self {
        self.path = path.into();
        self
    }

    /// Whether it has changes that are not kept yet.
    pub fn unsaved(mut self, unsaved: bool) -> Self {
        self.unsaved = unsaved;
        self
    }

    /// Whether the next one opened replaces it.
    pub fn passing(mut self, passing: bool) -> Self {
        self.passing = passing;
        self
    }

    /// Draws its icon alone.
    pub fn icon_only(mut self) -> Self {
        self.icon_only = true;
        self
    }

    /// Shows it in the system's own file manager.
    pub fn on_reveal(mut self, reveals: impl Fn() + 'static) -> Self {
        self.on_reveal = Some(Handler::new(move |()| reveals()));
        self
    }

    /// The program's own entries.
    pub fn menu(mut self, menu: impl Fn() -> Vec<MenuEntry> + 'static) -> Self {
        self.menu = Some(Handler::new(move |()| menu()));
        self
    }

    /// Closes it.
    pub fn on_close(mut self, closes: impl Fn() + 'static) -> Self {
        self.on_close = Some(Handler::new(move |()| closes()));
        self
    }
}

/// How the tab in front is marked: a setting, the same for every bar of a program.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TabLook {
    /// Filled with the colour of what lies under it, with a line down its left edge.
    #[default]
    Filled,
    /// A lit name with a line under it.
    Underlined,
}

/// A tab let go off its bar.
#[derive(Clone, Debug, PartialEq)]
pub struct Torn {
    /// Which tab.
    pub key: String,
    /// Where, in pixels of this window.
    pub at: PxPosition,
}

/// The documents [`tabs`] shows, and what can be done with them.
#[derive(Clone, PartialEq)]
pub struct TabSet {
    /// The open ones, in order.
    pub tabs: Vec<DocumentTab>,
    /// The key of the one in front.
    pub front: Option<String>,
    /// Brings one to the front.
    pub on_front: Handler<String>,
    /// Hears that a tab was dragged to stand at this place in the row.
    pub on_move: Option<Handler<(String, usize)>>,
    /// Hears that a tab was let go off the bar: the program makes a window of it there, or puts it in the other window
    /// it was let go over.
    pub on_tear: Option<Handler<Torn>>,
    /// Keeps a passing tab, on a double press.
    pub on_keep: Option<Handler<String>>,
    /// Opens a new one.
    pub on_add: Option<Handler>,
    /// How the one in front is marked.
    pub look: TabLook,
    /// The colour of what lies under the bar, the window's own unless said otherwise.
    pub ground: Option<Color>,
}

impl TabSet {
    /// These tabs, with this one in front.
    pub fn new(
        tabs: Vec<DocumentTab>,
        front: Option<&str>,
        on_front: impl Fn(String) + 'static,
    ) -> Self {
        Self {
            tabs,
            front: front.map(str::to_owned),
            on_front: Handler::new(on_front),
            on_move: None,
            on_tear: None,
            on_keep: None,
            on_add: None,
            look: TabLook::Filled,
            ground: None,
        }
    }

    /// Lets them be put in order by dragging.
    pub fn on_move(mut self, moves: impl Fn(String, usize) + 'static) -> Self {
        self.on_move = Some(Handler::new(move |(key, to)| moves(key, to)));
        self
    }

    /// Lets them be pulled off the bar.
    pub fn on_tear(mut self, tears: impl Fn(Torn) + 'static) -> Self {
        self.on_tear = Some(Handler::new(tears));
        self
    }

    /// Keeps a passing tab.
    pub fn on_keep(mut self, keeps: impl Fn(String) + 'static) -> Self {
        self.on_keep = Some(Handler::new(keeps));
        self
    }

    /// Opens a new one.
    pub fn on_add(mut self, adds: impl Fn() + 'static) -> Self {
        self.on_add = Some(Handler::new(move |()| adds()));
        self
    }

    /// How the one in front is marked.
    pub fn look(mut self, look: TabLook) -> Self {
        self.look = look;
        self
    }

    /// The colour of what lies under the bar.
    pub fn ground(mut self, ground: Color) -> Self {
        self.ground = Some(ground);
        self
    }

    /// Where `tab` lies, while another goes by the same name.
    fn placed(&self, tab: &DocumentTab) -> String {
        let shared = (self.tabs.iter()).any(|one| one.key != tab.key && one.name == tab.name);
        if shared {
            tab.directory.clone()
        } else {
            String::new()
        }
    }

    fn natural(&self, tab: &DocumentTab, measurer: &TextMeasurer) -> f64 {
        if tab.icon_only {
            return SIDE * 2.0 + ICON;
        }
        // A pixel over, as a layout's width is cut to whole ones.
        let long = |words: &str, style| Dp::from_pixels_f32(wide(measurer, words, style) + 1.0).0;
        let label = Ditto::types().label;
        let directory = self.placed(tab);
        let more = if directory.is_empty() {
            0.0
        } else {
            let mut small = label;
            small.font_size = Dp(small.font_size.0 * 0.85);
            long(&directory, small) + 6.0
        };
        let named = long(&tab.name, label);
        (SIDE + ICON + GAP + named + more + 4.0 + END + 6.0).clamp(LEAST, MOST)
    }
}

const LEAST: f64 = 96.0;
const MOST: f64 = 220.0;
const SIDE: f64 = 12.0;
const ICON: f64 = 14.0;
const GAP: f64 = 7.0;
const END: f64 = 24.0;
/// The button after the last tab, with the room before it.
const ADD: f64 = 32.0;
/// How far off the bar a tab is pulled before it comes loose.
const TEAR: f64 = 28.0;

/// The room all of `set`'s tabs would like, in dp.
pub(crate) fn wished_width(set: &TabSet, measurer: &TextMeasurer) -> f64 {
    let tabs: f64 = (set.tabs.iter())
        .map(|tab| set.natural(tab, measurer))
        .sum();
    tabs + if set.on_add.is_some() { ADD } else { 0.0 }
}

/// How wide each tab is in `room`: as wide as it would be, until the widest have to give, and never under the least.
pub(crate) fn shared(fixed: &[bool], natural: &[f64], room: f64) -> Vec<f64> {
    if natural.iter().sum::<f64>() <= room {
        return natural.to_vec();
    }
    let of = |wanted: bool| {
        let each = natural.iter().zip(fixed);
        each.filter(move |(_, fixed)| **fixed == wanted)
            .map(|(width, _)| *width)
    };
    let mut left = room - of(true).sum::<f64>();
    let mut giving: Vec<f64> = of(false).collect();
    giving.sort_by(f64::total_cmp);
    let mut most = LEAST;
    for (at, width) in giving.iter().enumerate() {
        most = left / (giving.len() - at) as f64;
        if *width > most {
            break;
        }
        left -= width;
    }
    let held = |(width, fixed): (&f64, &bool)| {
        if *fixed {
            *width
        } else {
            width.min(most.max(LEAST))
        }
    };
    natural.iter().zip(fixed).map(held).collect()
}

/// A tab on its way.
#[derive(Clone, Debug, PartialEq)]
struct Pulled {
    key: String,
    /// Its left edge before, in pixels of the row.
    stood: f32,
    /// Where it was taken hold of, and where the pointer is now.
    press: PxPosition,
    at: PxPosition,
    /// Whether it is off the bar.
    off: bool,
    /// The place it is to be put at.
    to: Option<usize>,
}

/// # tabs
///
/// A row of open documents: in the [`title_bar`](crate::title_bar()), over a split editor, or over docked panels that
/// share a place.
///
/// Tabs are 96 to 220 wide, share what room there is, and scroll once they are all as narrow as they get. Choosing one
/// moves nothing. They are put in order by dragging, and pulled 28 off the bar become a window of their own.
///
/// ## Parameters
///
/// - `set` — the documents.
/// - `modifier` — layout around it.
#[compost]
pub fn tabs(set: TabSet, modifier: Option<Modifier>) {
    let height = Dp(if Ditto::touch() { 48.0 } else { 40.0 });
    let measurer = remember(TextMeasurer::default);
    let natural: Vec<f64> = measurer.with(|measurer| {
        set.tabs
            .iter()
            .map(|tab| set.natural(tab, measurer))
            .collect()
    });
    let fixed: Vec<bool> = set.tabs.iter().map(|tab| tab.icon_only).collect();
    let now = remember(|| set.clone());
    now.set_if_changed(set.clone());
    let widths = remember(Vec::<f32>::new);
    let row = remember(|| None::<LayoutCoordinates>);
    let pulled = remember(|| None::<Pulled>);
    let on_drag = drag_of(now, widths, row, pulled);
    box_with_constraints(move |given: Constraint| {
        let add = set.on_add.clone();
        let room = (given.width.max).map_or(f64::INFINITY, |most| Dp::from(most).0)
            - if add.is_some() { ADD } else { 0.0 };
        let each: Rc<[f64]> = shared(&fixed, &natural, room).into();
        widths.set_if_changed(each.iter().map(|&width| px(width)).collect());
        let scroll = remember(ScrollableController::new);
        let front = (set.tabs.iter()).position(|tab| Some(&tab.key) == set.front.as_ref());
        show_front(front, widths, scroll);
        let set = set.clone();
        crate::kit::row()
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .children(move || {
                let (set, each) = (set.clone(), each.clone());
                boxed()
                    .modifier(
                        Modifier::new()
                            .weight_with_fill(1.0, false)
                            .horizontal_scroll(scroll),
                    )
                    .children(move || {
                        let mut stands = Modifier::new().on_layout_coordinates(
                            move |here: LayoutCoordinates| row.set(Some(here)),
                        );
                        if set.on_move.is_some() || set.on_tear.is_some() {
                            let lifts = Lifts {
                                within: true,
                                by_touch: Ditto::touch(),
                            };
                            stands = on_carry(stands, lifts, on_drag);
                        }
                        let (set, each) = (set.clone(), each.clone());
                        boxed()
                            .modifier(choice_group(stands, Role::TabList))
                            .children(move || {
                                let (tabs, each) = (set.clone(), each.clone());
                                crate::kit::row().children(move || {
                                    for (tab, width) in tabs.tabs.iter().zip(each.iter()) {
                                        key(tab.key.clone(), || {
                                            tab_of(
                                                tab.clone(),
                                                tabs.clone(),
                                                Dp(*width),
                                                height,
                                                pulled,
                                            );
                                        });
                                    }
                                });
                                put_line(set.clone(), widths, pulled, height);
                            });
                    });
                if let Some(add) = &add {
                    let add = add.clone();
                    icon_button(DittoIcons::ADD, Ditto::words().new_tab(), move || {
                        add.call(());
                    })
                    .modifier(Modifier::new().padding(room_before(2.0)));
                }
            });
    })
    .modifier(modifier.unwrap_or_default().height(height));
}

/// Scrolls the tab in front into view as it comes there.
fn show_front(front: Option<usize>, widths: State<Vec<f32>>, scroll: State<ScrollableController>) {
    launch(front, async move {
        // Once the row has its size.
        with_frame_time(|_| ()).await;
        let Some(at) = front else { return };
        let (left, right) = widths.with(|widths| {
            let left: f32 = widths.iter().take(at).sum();
            (left, left + widths.get(at).copied().unwrap_or_default())
        });
        let (from, room) = scroll.with(|now| {
            let room = now.visible_size().width.to_f32();
            (-now.child_position().x, room)
        });
        let by = into_view(left - from, right - from, room);
        if by == 0.0 {
            return;
        }
        let to = from + by;
        scroll.with_mut(|now| now.set_scroll_position(PxPosition::from_f32_xy(-to, 0.0)));
    });
}

fn room_before(left: f64) -> compost_foundation::modifier::Padding {
    room(left, 0.0, 0.0, 0.0)
}

/// What dragging in the row of tabs does.
fn drag_of(
    set: State<TabSet>,
    widths: State<Vec<f32>>,
    row: State<Option<LayoutCoordinates>>,
    pulled: State<Option<Pulled>>,
) -> CallbackWith<Carried> {
    CallbackWith::new(move |now: Carried| match now {
        Carried::Gone { by, press } => {
            let set = set.get();
            let widths = widths.get();
            // The left edge and the middle of each tab, in pixels of the row.
            let mut left = 0.0;
            let mut found = None;
            let mut middles = Vec::new();
            for (at, (tab, width)) in set.tabs.iter().zip(&widths).enumerate() {
                let before = pulled.with(|pulled| pulled.as_ref().map(|up| up.key == tab.key));
                let hit = before.unwrap_or(press.x >= left && press.x < left + width);
                if hit {
                    found = Some((at, tab.key.clone(), left));
                }
                middles.push(left + width / 2.0);
                left += width;
            }
            let Some((from, key, stood)) = found else {
                return;
            };
            let at = PxPosition::from_f32_xy(press.x + by[0], press.y + by[1]);
            let height = row.with(|row| row.map_or(0.0, |row| row.local_size.height.to_f32()));
            let off = set.on_tear.is_some() && (at.y > height + px(TEAR) || at.y < -px(TEAR));
            let to = (middles.iter().enumerate())
                .filter(|&(one, middle)| one != from && *middle < at.x)
                .count();
            pulled.set(Some(Pulled {
                key,
                stood,
                press,
                at,
                off,
                to: (!off && set.on_move.is_some() && to != from).then_some(to),
            }));
        }
        Carried::Ends { kept } => {
            let Some(end) = pulled.get() else { return };
            pulled.set(None);
            if !kept {
                return;
            }
            let set = set.get();
            if end.off {
                if let (Some(on_tear), Some(row)) = (&set.on_tear, row.get()) {
                    let bounds = row.window_bounds();
                    on_tear.call(Torn {
                        key: end.key,
                        at: PxPosition::from_f32_xy(bounds.x + end.at.x, bounds.y + end.at.y),
                    });
                }
            } else if let (Some(on_move), Some(to)) = (&set.on_move, end.to) {
                on_move.call((end.key, to));
            }
        }
    })
}

/// The line where the tab on its way would be put, and that tab under the pointer.
#[compost]
fn put_line(set: TabSet, widths: State<Vec<f32>>, pulled: State<Option<Pulled>>, height: Dp) {
    let Some(up) = pulled.get() else { return };
    let widths = widths.get();
    let mut left = 0.0;
    let mut others = Vec::new();
    let mut lifted = None;
    for (tab, width) in set.tabs.iter().zip(&widths) {
        if tab.key == up.key {
            lifted = Some((tab.clone(), *width));
        } else {
            others.push((left, left + width));
        }
        left += width;
    }
    let line = up.to.and_then(|to| {
        let next = others.get(to).map(|other| other.0);
        next.or(others.last().map(|other| other.1))
    });
    if let Some(x) = line {
        let x = Dp::from_pixels_f32((x - px(1.0)).max(0.0));
        spacer().modifier(
            Modifier::new()
                .offset(x, Dp::ZERO)
                .size(Dp(2.0), height)
                .background(Ditto::colors().primary),
        );
    }
    // Above everything, so that no window part cuts it.
    if let Some((tab, width)) = lifted {
        let directory = set.placed(&tab);
        let at = [up.stood + up.at.x - up.press.x, up.at.y - up.press.y];
        popup(Lifted(at)).child(move || {
            let (tab, directory) = (tab.clone(), directory.clone());
            boxed()
                .modifier(
                    Modifier::new()
                        .size(Dp::from_pixels_f32(width), height)
                        .outer_shadow(Elevation::Popup, Shape::RECTANGLE)
                        .background(Ditto::colors().surface_bright),
                )
                .children(move || {
                    let ink = Ditto::colors().on_surface;
                    tab_face(tab.clone(), directory.clone(), ink, || {});
                });
        });
    }
}

/// This far from the corner of what calls it, in pixels.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Lifted(pub [f32; 2]);

impl PopupPositionPolicy for Lifted {
    fn position(&self, input: &PopupPositionInput) -> PxPosition {
        let owner = input.anchor.window_bounds();
        PxPosition::from_f32_xy((owner.x + self.0[0]).round(), (owner.y + self.0[1]).round())
    }
}

#[compost]
fn tab_of(tab: DocumentTab, set: TabSet, width: Dp, height: Dp, pulled: State<Option<Pulled>>) {
    let front = set.front.as_ref() == Some(&tab.key);
    let up = pulled.with(|pulled| pulled.as_ref().is_some_and(|up| up.key == tab.key));
    let stands = Modifier::new()
        .size(width, height)
        .alpha(if up { 0.38 } else { 1.0 });
    let tip = if !tab.path.is_empty() {
        tab.path.clone()
    } else if tab.icon_only {
        tab.name.clone()
    } else {
        String::new()
    };
    tooltip(tip, move || {
        let entries = entries_of(tab.clone(), set.clone());
        let (tab, set) = (tab.clone(), set.clone());
        context_menu(
            move || entries.call(()),
            move || {
                pressed_tab(tab.clone(), set.clone(), front);
            },
        );
    })
    .modifier(stands);
}

/// What a right press on `tab` offers.
fn entries_of(tab: DocumentTab, set: TabSet) -> Handler<(), Vec<MenuEntry>> {
    Handler::new(move |()| {
        let words = Ditto::words();
        let mut entries = Vec::new();
        let closing = |says: String, closes: Vec<Handler>| {
            let item = MenuItem::new(says, move || closes.iter().for_each(|one| one.call(())));
            MenuEntry::from(item)
        };
        if let Some(on_close) = &tab.on_close {
            entries.push(closing(words.close(), vec![on_close.clone()]));
        }
        let at = (set.tabs.iter()).position(|one| one.key == tab.key);
        let others: Vec<_> = (set.tabs.iter())
            .filter(|one| one.key != tab.key)
            .filter_map(|one| one.on_close.clone())
            .collect();
        if !others.is_empty() {
            entries.push(closing(words.close_others(), others));
        }
        let right: Vec<_> = (set.tabs.iter())
            .skip(at.map_or(0, |at| at + 1))
            .filter_map(|one| one.on_close.clone())
            .collect();
        if !right.is_empty() {
            entries.push(closing(words.close_right(), right));
        }
        entries.push(MenuEntry::Line);
        if !tab.path.is_empty() {
            let path = tab.path.clone();
            entries
                .push(MenuItem::new(words.copy_path(), move || clipboard::set_text(&path)).into());
        }
        if let Some(on_reveal) = tab.on_reveal.clone() {
            entries.push(MenuItem::new(words.reveal(), move || on_reveal.call(())).into());
        }
        entries.push(MenuEntry::Line);
        if let Some(menu) = &tab.menu {
            entries.extend(menu.call(()));
        }
        entries
    })
}

#[compost]
fn pressed_tab(tab: DocumentTab, set: TabSet, front: bool) {
    let colors = Ditto::colors();
    let source = remember(InteractionState::new);
    let filled = front && set.look == TabLook::Filled;
    let ink = match (front, filled) {
        (false, _) => colors.on_surface_variant,
        (true, true) => colors.on_surface,
        (true, false) => colors.accent_text,
    };
    let ground = if filled {
        set.ground.unwrap_or(colors.surface)
    } else {
        Color::TRANSPARENT
    };
    let mut stands = Modifier::new().fill_max_size();
    if let Some(on_close) = tab.on_close.clone() {
        stands = middle_pressed(stands, Callback::new(move || on_close.call(())));
    }
    let presses = Presses::remember();
    if let Some(on_keep) = set.on_keep.clone().filter(|_| tab.passing) {
        let key = tab.key.clone();
        // Watches only: the first press chooses the tab as any other does.
        stands = on_pointer_first(stands, move |input| {
            let pressed = (input.pointer_changes.iter()).any(|change| {
                matches!(
                    change.content,
                    CursorEventContent::Pressed(PressKeyEventType::Left)
                )
            });
            if pressed && inside(&input).is_some() && presses.twice() {
                on_keep.call(key.clone());
            }
        });
    }
    let look = Pressable::new(Shape::RECTANGLE)
        .role(Role::Tab)
        .source(source)
        .ground(ground);
    let (on_front, own) = (set.on_front.clone(), tab.key.clone());
    let directory = set.placed(&tab);
    boxed()
        .modifier(choosable(stands, look, front, move || {
            on_front.call(own.clone());
        }))
        .children(move || {
            if filled {
                spacer().modifier(
                    Modifier::new()
                        .width(Dp(2.0))
                        .fill_max_height()
                        .background(colors.primary),
                );
            }
            let shown = tab.clone();
            tab_face(tab.clone(), directory.clone(), ink, move || {
                let hovered = source.with(InteractionState::is_hovered);
                if shown.unsaved && !(hovered && shown.on_close.is_some()) {
                    spacer().modifier(
                        Modifier::new()
                            .size(Dp(8.0), Dp(8.0))
                            .background_with_shape(ink, Shape::CAPSULE),
                    );
                } else if let Some(on_close) = shown.on_close.clone().filter(|_| front || hovered) {
                    let says = Ditto::words().close_named(&shown.name);
                    icon_button(DittoIcons::CLOSE, says, move || on_close.call(()))
                        .size(IconSize::Small);
                }
            });
            if front && !filled {
                spacer().modifier(line_under(
                    Modifier::new().align(Alignment::BottomCenter),
                    colors.primary,
                    Dp(12.0),
                ));
            }
        });
}

/// Its name, in italics while the next one opened replaces it.
fn name_spans(tab: &DocumentTab) -> Vec<TextSpan> {
    let style = TextSpanStyle {
        italic: true,
        ..TextSpanStyle::default()
    };
    (tab.passing)
        .then(|| TextSpan::new(0..tab.name.len(), style))
        .into_iter()
        .collect()
}

#[compost]
fn tab_face(tab: DocumentTab, directory: String, ink: Color, end: RenderSlot) {
    let tint = tab.icon_color.unwrap_or(ink);
    if tab.icon_only {
        boxed()
            .modifier(
                Modifier::new()
                    .padding_symmetric(Dp(SIDE), Dp::ZERO)
                    .fill_max_height(),
            )
            .alignment(Alignment::Center)
            .children(move || {
                icon(tab.icon)
                    .label(tab.name.clone())
                    .size(Dp(ICON))
                    .tint(tint);
            });
        return;
    }
    row()
        .modifier(
            Modifier::new()
                .fill_max_height()
                .padding(room(SIDE, 0.0, 6.0, 0.0)),
        )
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            icon(tab.icon).size(Dp(ICON)).tint(tint);
            let (tab, directory) = (tab.clone(), directory.clone());
            row()
                .modifier(
                    Modifier::new()
                        .weight(1.0)
                        .padding(room(GAP, 0.0, 4.0, 0.0)),
                )
                .item_spacing(Dp(6.0))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    text(tab.name.clone())
                        .modifier(Modifier::new().weight_with_fill(1.0, false))
                        .spans(name_spans(&tab))
                        .style(Ditto::types().label)
                        .color(ink);
                    if !directory.is_empty() {
                        text(directory.clone())
                            .style(Ditto::types().caption)
                            .color(Ditto::colors().on_surface_variant);
                    }
                });
            // Its room is kept, so that nothing moves as the pointer comes over it.
            boxed()
                .modifier(Modifier::new().size(Dp(END), Dp(END)))
                .alignment(Alignment::Center)
                .children_shared(end);
        });
}

/// The order tabs were last used in, for Ctrl Tab: while Ctrl is held each step goes one further back, and letting go
/// makes the one it stopped at the latest.
#[derive(Clone, Copy, PartialEq)]
pub struct TabTurns(State<Turns>);

#[derive(Default)]
struct Turns {
    used: Vec<String>,
    at: usize,
}

impl TabTurns {
    /// Keeps it for as long as what calls this stands.
    pub fn remember() -> Self {
        Self(remember(Turns::default))
    }

    /// Told of the tab in front whenever that changes.
    pub fn front(self, key: Option<&str>) {
        self.0.with_mut(|turns| turns.front(key));
    }
}

impl Turns {
    fn front(&mut self, key: Option<&str>) {
        if let Some(key) = key.filter(|_| self.at == 0) {
            self.used.retain(|one| one != key);
            self.used.insert(0, key.to_owned());
        }
    }

    fn step(&mut self, open: &[String], back: bool) -> Option<String> {
        self.used.retain(|one| open.contains(one));
        for one in open {
            if !self.used.contains(one) {
                self.used.push(one.clone());
            }
        }
        let count = self.used.len();
        if count == 0 {
            return None;
        }
        self.at = (self.at + if back { count - 1 } else { 1 }) % count;
        self.used.get(self.at).cloned()
    }

    fn settle(&mut self) {
        let key = self.used.get(self.at).cloned();
        self.at = 0;
        self.front(key.as_deref());
    }
}

/// Ctrl Tab goes through `set` by last use, Ctrl 1 to 9 by place, and Ctrl Shift T is `on_reopen`. For the whole
/// window's content, and called where it is drawn.
pub fn tab_keys(
    under: Modifier,
    set: &TabSet,
    turns: TabTurns,
    on_reopen: impl Fn() + 'static,
) -> Modifier {
    let front = set.front.clone();
    launch(front.clone(), async move { turns.front(front.as_deref()) });
    let set = set.clone();
    on_keys_first(under, move |stroke| {
        if !stroke.down() {
            if stroke.is(NamedKey::Control) {
                turns.0.with_mut(Turns::settle);
            }
            return false;
        }
        if !stroke.command() {
            return false;
        }
        let letter = stroke.letter().map(|letter| letter.to_ascii_lowercase());
        if stroke.is(NamedKey::Tab) {
            let open: Vec<_> = set.tabs.iter().map(|tab| tab.key.clone()).collect();
            let to = (turns.0).with_mut(|turns| turns.step(&open, stroke.shift()));
            if let Some(to) = to {
                set.on_front.call(to);
            }
        } else if letter == Some('t') && stroke.shift() {
            on_reopen();
        } else if let Some(at) = place_key(stroke).filter(|_| !stroke.shift()) {
            if let Some(tab) = set.tabs.get(at) {
                set.on_front.call(tab.key.clone());
            }
        } else {
            return false;
        }
        true
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_widest_tabs_give_first_and_none_goes_under_the_least() {
        let loose = [false; 3];
        assert_eq!(
            shared(&loose, &[100.0, 200.0, 150.0], 500.0),
            [100.0, 200.0, 150.0]
        );
        assert_eq!(
            shared(&loose, &[100.0, 200.0, 150.0], 360.0),
            [100.0, 130.0, 130.0]
        );
        assert_eq!(shared(&loose, &[100.0, 200.0, 150.0], 90.0), [96.0; 3]);
        assert_eq!(shared(&[true, false], &[38.0, 200.0], 160.0), [38.0, 122.0]);
    }

    #[test]
    fn letting_go_of_ctrl_makes_the_tab_it_stopped_at_the_latest() {
        let open = ["a", "b", "c"].map(str::to_owned);
        let mut turns = Turns::default();
        for key in ["a", "b", "c"] {
            turns.front(Some(key));
        }
        assert_eq!(turns.step(&open, false).as_deref(), Some("b"));
        assert_eq!(turns.step(&open, false).as_deref(), Some("a"));
        turns.settle();
        assert_eq!(turns.step(&open, false).as_deref(), Some("c"));
    }
}
