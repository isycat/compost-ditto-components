//! Open documents.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
};

use compost_components::{
    boxed::box_with_constraints,
    bring_into_view::{BringIntoViewModifierExt as _, BringIntoViewRequester},
    canvas::{DrawScope, TextMeasurer},
    md3::{modifier::ModifierExt as _, scrollable::remember_scroll_state},
    popup_alignment::AlignedPopup,
};
use compost_platform::clipboard;
use compost_ui::{
    Constraint, FloatRect, LayoutCoordinates, PointerEventPass, PointerInputScope,
    PressKeyEventType, PxPosition, modifier::FocusModifierExt as _, popup::popup, time::frame_time,
};

use crate::{
    Escapes, Handler, IconSize, MenuEntry, MenuItem,
    bottom_bar::unsaved_dot,
    carry::carries,
    context_menu,
    drawing::Elevation,
    icon_button,
    kit::*,
    lit_word::line_under,
    middle::middle_pressed,
    nav_rail::place_key,
    press::{DOUBLE_TAP, choosable},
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
    /// Drawn as its icon alone, its name being the tooltip; with the room of its cross where it closes.
    pub icon_only: bool,
    /// Shows it in the system's own file manager.
    pub on_reveal: Option<Handler>,
    /// Why it cannot be shown there yet, as before it is first saved: the entry then stands grey, and says so.
    pub why_no_reveal: String,
    /// The program's own entries, after those every tab has.
    pub menu: Option<Handler<(), Vec<MenuEntry>>>,
    /// What its tooltip says, its path unless said otherwise.
    pub about: Option<String>,
    /// Keeps its place at either end of the row, past which none is dragged.
    pub fixed: bool,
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
            why_no_reveal: String::new(),
            menu: None,
            about: None,
            fixed: false,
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

    /// Why it cannot be shown in the system's own file manager yet.
    pub fn why_no_reveal(mut self, why: impl Into<String>) -> Self {
        self.why_no_reveal = why.into();
        self
    }

    /// What its tooltip says, where that is not its path.
    pub fn about(mut self, about: impl Into<String>) -> Self {
        self.about = Some(about.into());
        self
    }

    /// Keeps its place at either end of the row.
    pub fn fixed(mut self) -> Self {
        self.fixed = true;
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

    /// An icon alone is named first, unless what more there is to say names it too.
    pub(crate) fn tip(&self) -> String {
        let (name, about) = (&self.name, self.about.as_ref().unwrap_or(&self.path));
        if !self.icon_only || about.contains(name.as_str()) {
            about.clone()
        } else if about.is_empty() {
            name.clone()
        } else {
            format!("{name}\n{about}")
        }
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
    /// The keys that close the one in front, as its menu writes them.
    pub close_keys: String,
    /// Told where the tabs lie, for a program that puts a tab torn off another window's bar into this one.
    pub places: Option<TabPlaces>,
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
            close_keys: String::new(),
            places: None,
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

    /// The keys that close the one in front.
    pub fn close_keys(mut self, keys: impl Into<String>) -> Self {
        self.close_keys = keys.into();
        self
    }

    /// Told where the tabs lie.
    pub fn places(mut self, places: TabPlaces) -> Self {
        self.places = Some(places);
        self
    }

    /// Where `tab` lies, while another goes by the same name.
    pub(crate) fn placed(&self, tab: &DocumentTab) -> String {
        let shared = (self.tabs.iter()).any(|one| one.key != tab.key && one.name == tab.name);
        if shared {
            tab.directory.clone()
        } else {
            String::new()
        }
    }

    fn natural_width(&self, tab: &DocumentTab, style: TextStyle, measurer: &TextMeasurer) -> f64 {
        if tab.icon_only {
            return if tab.on_close.is_none() {
                SIDE * 2.0 + ICON
            } else {
                SIDE + ICON + 4.0 + END + 6.0
            };
        }
        // A pixel over, as a layout's width is cut to whole ones.
        let wide = |words: &str, style| {
            let size = measurer.measure_style(words, style).metrics().size;
            Dp::from_pixels_f32(size[0] as f32 + 1.0).0
        };
        let text = wide(&tab.name, style_of(style, tab));
        let directory = self.placed(tab);
        let more = if directory.is_empty() {
            0.0
        } else {
            let small = TextStyle {
                font_size: style.font_size * 0.85,
                ..style
            };
            wide(&directory, small) + 6.0
        };
        (SIDE + ICON + GAP + text + more + 4.0 + END + 6.0).clamp(LEAST, MOST)
    }
}

/// Slanted while the next one opened replaces it.
pub(crate) fn style_of(style: TextStyle, tab: &DocumentTab) -> TextStyle {
    TextStyle {
        italic: tab.passing,
        ..style
    }
}

const LEAST: f64 = 96.0;
const MOST: f64 = 220.0;
const SIDE: f64 = 12.0;
const ICON: f64 = 16.0;
const GAP: f64 = 7.0;
const END: f64 = 24.0;
/// The button after the last tab, with the room before it.
fn add_width() -> f64 {
    Ditto::sizes().control.0 + 4.0
}
/// How far off the bar a tab is pulled before it comes loose.
const TEAR: f64 = 28.0;

/// The room all of `set`'s tabs would like, and the least they take before they scroll.
pub(crate) fn wished_width(set: &TabSet) -> Dp {
    let measurer = remember(TextMeasurer::default);
    let style = Ditto::types().label;
    let each = set.tabs.iter();
    let tabs: f64 = measurer.with(|measurer| {
        each.map(|tab| set.natural_width(tab, style, measurer))
            .sum()
    });
    Dp(tabs
        + if set.on_add.is_some() {
            add_width()
        } else {
            0.0
        })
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

/// The tab `key` on its way: it `stood` here, was taken hold of at `press` and is now `at`, `off` the bar or to be put at
/// `to`.
#[derive(Clone, Debug, PartialEq)]
struct Pulled {
    key: String,
    stood: PxPosition,
    at: PxPosition,
    press: PxPosition,
    off: bool,
    to: Option<usize>,
}

/// Where a [`TabSet`]'s tabs lie in their window, in its pixels.
#[derive(Clone, Default)]
pub struct TabPlaces {
    pub(crate) bar: Rc<Cell<Option<LayoutCoordinates>>>,
    row: Rc<Cell<Option<LayoutCoordinates>>>,
    tabs: Rc<RefCell<HashMap<String, LayoutCoordinates>>>,
}

/// The same places, not ones that are alike.
impl PartialEq for TabPlaces {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.tabs, &other.tabs)
    }
}

impl TabPlaces {
    /// The part of the window where a tab let go joins these: the row, and in a [`title_bar`](crate::title_bar()) what
    /// they leave of it too.
    pub fn area(&self) -> Option<FloatRect> {
        let area = self.bar.get().or(self.row.get())?.bounds_in_window();
        Some(area).filter(|area| area.width > 0.0 && area.height > 0.0)
    }

    /// How many of the tabs lie before `x`: where in the row one let go there goes.
    pub fn index_at(&self, x: f32) -> usize {
        let middle = |tab: &LayoutCoordinates| {
            let half = PxPosition::from_f32_xy(tab.local_size.width.to_f32() / 2.0, 0.0);
            tab.local_to_window.map_point(half).x
        };
        let tabs = self.tabs.borrow();
        tabs.values().filter(|tab| middle(tab) < x).count()
    }

    fn rect_of(&self, key: &str) -> Option<FloatRect> {
        let from = self.row.get()?;
        let placed = self.tabs.borrow();
        Some(from.local_bounding_box_of(*placed.get(key)?))
    }
}

/// Takes the tab out as what draws it goes.
struct Gone(TabPlaces, String);

impl Drop for Gone {
    fn drop(&mut self) {
        self.0.tabs.borrow_mut().remove(&self.1);
    }
}

/// Forgets where something stood as what draws it goes.
pub(crate) struct Left(pub Rc<Cell<Option<LayoutCoordinates>>>);

impl Drop for Left {
    fn drop(&mut self) {
        self.0.set(None);
    }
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
    let style = Ditto::types().label;
    let natural: Vec<f64> = measurer.with(|measurer| {
        let each = set.tabs.iter();
        each.map(|tab| set.natural_width(tab, style, measurer))
            .collect()
    });
    let now = remember(|| set.clone());
    now.set_if_changed(set.clone());
    let own = remember(TabPlaces::default).get();
    let stands = set.places.clone().unwrap_or(own);
    remember(|| Rc::new(Left(stands.row.clone())));
    let pulled = remember(|| None::<Pulled>);
    // Read by the drag, which may be let go before its last move was drawn.
    let held = remember(|| None::<Pulled>);
    let escapes = Escapes::current();
    let mut takes = Modifier::new();
    if set.on_move.is_some() || set.on_tear.is_some() {
        let stands = stands.clone();
        takes = takes.pointer_input_once(move |scope| {
            let (escapes, stands) = (escapes.clone(), stands.clone());
            carried(scope, escapes, now, stands, pulled, held)
        });
    }
    let line = Ditto::colors().primary;
    box_with_constraints(move |given: Constraint| {
        let room = (given.width.max).map_or(f64::INFINITY, |most| Dp::from(most).0)
            - if set.on_add.is_some() {
                add_width()
            } else {
                0.0
            };
        let fixed: Vec<bool> = set.tabs.iter().map(|tab| tab.icon_only).collect();
        let widths: Rc<[f64]> = shared(&fixed, &natural, room).into();
        let (all, each) = (set.clone(), widths.clone());
        let (takes, stood) = (takes.clone(), stands.clone());
        // As high as the bar whatever stands in it: with no tab open the button alone would set the height.
        row()
            .modifier(Modifier::new().fill_max_height())
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .children(move || {
                let (set, widths) = (all.clone(), each.clone());
                let (takes, stands) = (takes.clone(), stood.clone());
                boxed()
                    .modifier(
                        Modifier::new()
                            .weight_with_fill(1.0, false)
                            .horizontal_scroll(remember_scroll_state().controller()),
                    )
                    .children(move || {
                        let placed = stands.clone();
                        let (over, drawn) = (set.clone(), stands.clone());
                        let modifier = Modifier::new()
                            .semantics(SemanticsArgs {
                                role: Some(Role::TabList),
                                ..SemanticsArgs::default()
                            })
                            .on_layout_coordinates(move |it: LayoutCoordinates| {
                                placed.row.set(Some(it));
                            })
                            .then(takes.clone())
                            .draw_over(move |scope: DrawScope| {
                                draw_place(scope, &over, &drawn, pulled, line);
                            });
                        let (set, widths, stands) = (set.clone(), widths.clone(), stands.clone());
                        row().modifier(modifier).children(move || {
                            for (index, tab) in set.tabs.iter().enumerate() {
                                key(tab.key.clone(), || {
                                    let own = tab.key.clone();
                                    remember(|| Rc::new(Gone(stands.clone(), own.clone())));
                                    let up = pulled
                                        .with(|up| up.as_ref().is_some_and(|up| up.key == tab.key));
                                    let placed = stands.tabs.clone();
                                    let modifier = Modifier::new()
                                        .width(Dp(widths[index]))
                                        .fill_max_height()
                                        .on_layout_coordinates(move |it: LayoutCoordinates| {
                                            placed.borrow_mut().insert(own.clone(), it);
                                        })
                                        .alpha(if up { 0.38 } else { 1.0 });
                                    tab_of(tab.clone(), set.clone(), modifier);
                                });
                            }
                        });
                    });
                if let Some(add) = all.on_add.clone() {
                    let start = Padding::new(Dp(2.0), Dp::ZERO, Dp::ZERO, Dp::ZERO);
                    icon_button(DittoIcons::ADD, Ditto::words().new_tab(), move || {
                        add.call(());
                    })
                    .modifier(Modifier::new().padding(start));
                }
            });
        // Above everything, so that no window part cuts it.
        if let Some(up) = pulled.get()
            && let Some(index) = set.tabs.iter().position(|tab| tab.key == up.key)
        {
            let tab = set.tabs[index].clone();
            let at = PxPosition::from_f32_xy(up.stood.x, 0.0) + up.at - up.press;
            let origin = (stands.row.get())
                .and_then(|row| {
                    let parent = row.parent_layout_coordinates()?;
                    Some(parent.local_position_of(row, PxPosition::ZERO))
                })
                .unwrap_or(PxPosition::ZERO);
            let offset = PxPosition::from_f32_xy((at.x + origin.x).round(), at.y.round());
            let (width, directory) = (Dp(widths[index]), set.placed(&tab));
            popup(AlignedPopup::new(Alignment::TopStart, offset)).child(move || {
                let (tab, directory) = (tab.clone(), directory.clone());
                boxed()
                    .modifier(
                        Modifier::new()
                            .clear_and_set_semantics(SemanticsArgs::default())
                            .width(width)
                            .height(height)
                            .outer_shadow(Elevation::Popup, Shape::RECTANGLE)
                            .background(Ditto::colors().surface_bright),
                    )
                    .children(move || {
                        let ink = Ditto::colors().on_surface;
                        tab_face(tab.clone(), directory.clone(), ink, || {});
                    });
            });
        }
    })
    .modifier(modifier.unwrap_or_default().height(height));
}

/// Carries a tab along the bar, or off it.
fn carried(
    scope: PointerInputScope,
    escapes: Escapes,
    now: State<TabSet>,
    stands: TabPlaces,
    pulled: State<Option<Pulled>>,
    held: State<Option<Pulled>>,
) -> impl Future<Output = ()> {
    let from = Rc::new(RefCell::new(None::<String>));
    let (goes, stood) = (from.clone(), stands.clone());
    let on_move = move |by: PxPosition, press: PxPosition| {
        let set = now.get();
        let found = goes.borrow().clone().or_else(|| {
            let mut each = set.tabs.iter();
            let hit = each.find(|tab| {
                let rect = stood.rect_of(&tab.key);
                !tab.fixed && rect.is_some_and(|rect| rect.contains(press))
            });
            hit.map(|tab| tab.key.clone())
        });
        let Some(key) = found else { return };
        *goes.borrow_mut() = Some(key.clone());
        let at = press + by;
        let height = (stood.row.get()).map_or(0.0, |row| row.local_size.height.to_f32());
        let tear = Dp(TEAR).to_pixels_f32();
        let off = set.on_tear.is_some() && (at.y > height + tear || at.y < -tear);
        let to = if off || set.on_move.is_none() {
            None
        } else {
            let others: Vec<_> = set.tabs.iter().filter(|tab| tab.key != key).collect();
            let first = others.iter().take_while(|tab| tab.fixed).count();
            let last = (others[first..].iter().rev())
                .take_while(|tab| tab.fixed)
                .count();
            let before = others.iter().filter(|other| {
                let rect = stood.rect_of(&other.key);
                rect.is_some_and(|rect| rect.x + rect.width / 2.0 < at.x)
            });
            let to = before.count().clamp(first, others.len() - last);
            Some(to).filter(|&to| Some(to) != set.tabs.iter().position(|tab| tab.key == key))
        };
        let before = held.with(|held| held.as_ref().map(|held| held.stood));
        let corner = |rect: FloatRect| PxPosition::from_f32_xy(rect.x, rect.y);
        let Some(stood) = before.or_else(|| stood.rect_of(&key).map(corner)) else {
            return;
        };
        held.set(Some(Pulled {
            key,
            stood,
            at,
            press,
            off,
            to,
        }));
        pulled.set(held.get());
    };
    let on_end = move |kept: bool| {
        let end = held.get();
        *from.borrow_mut() = None;
        held.set(None);
        pulled.set(None);
        let Some(end) = end.filter(|_| kept) else {
            return;
        };
        let set = now.get();
        if end.off {
            if let (Some(row), Some(on_tear)) = (stands.row.get(), &set.on_tear) {
                on_tear.call(Torn {
                    key: end.key,
                    at: row.local_to_window.map_point(end.at),
                });
            }
        } else if let (Some(to), Some(on_move)) = (end.to, &set.on_move) {
            on_move.call((end.key, to));
        }
    };
    carries(scope, escapes, true, true, on_move, on_end)
}

/// The line where the tab on its way would be put.
fn draw_place(
    scope: DrawScope,
    set: &TabSet,
    stands: &TabPlaces,
    pulled: State<Option<Pulled>>,
    line: Color,
) {
    let Some(at) = pulled.get() else { return };
    let Some(to) = at.to else { return };
    let others: Vec<_> = set.tabs.iter().filter(|tab| tab.key != at.key).collect();
    let next = others.get(to).and_then(|tab| stands.rect_of(&tab.key));
    let last = others.last().and_then(|tab| stands.rect_of(&tab.key));
    let Some(x) = next
        .map(|rect| rect.x)
        .or(last.map(|rect| rect.x + rect.width))
    else {
        return;
    };
    let left = (x - Dp(1.0).to_pixels_f32()).max(0.0);
    scope.draw_rect([left, 0.0], [Dp(2.0).to_pixels_f32(), scope.height], line);
}

#[compost]
fn tab_of(tab: DocumentTab, set: TabSet, modifier: Modifier) {
    let front = set.front.as_ref() == Some(&tab.key);
    let colors = Ditto::colors();
    let source = remember(InteractionState::new);
    let seen = remember(BringIntoViewRequester::new).get();
    let asks = seen.clone();
    launch(front, async move {
        if front {
            asks.bring_into_view().await;
        }
    });
    let entries = entries_of(tab.clone(), set.clone());
    let filled = front && set.look == TabLook::Filled;
    let ink = match (front, filled) {
        (false, _) => colors.on_surface_variant,
        (true, true) => colors.on_surface,
        (true, false) => colors.accent_text,
    };
    let ground = set.ground.unwrap_or(colors.surface);
    tooltip(tab.tip(), move || {
        let (entries, tab, set, seen) = (entries.clone(), tab.clone(), set.clone(), seen.clone());
        context_menu(
            move || entries.call(()),
            move || {
                let on_close = tab.on_close.clone();
                let mut heard = middle_pressed(
                    Modifier::new()
                        .fill_max_height()
                        .bring_into_view_requester(seen.clone())
                        .hoverable(source, true),
                    on_close.map(|on_close| Callback::new(move || on_close.call(()))),
                );
                if tab.passing {
                    let (on_keep, own) = (set.on_keep.clone(), tab.key.clone());
                    heard = heard.pointer_input_once(move |mut scope| {
                        let (on_keep, own) = (on_keep.clone(), own.clone());
                        async move {
                            // Watches only: the first press chooses the tab as any other does.
                            let mut last = None;
                            loop {
                                let event =
                                    scope.await_pointer_event(PointerEventPass::Initial).await;
                                if event.is_cancelled() {
                                    return;
                                }
                                if !event.is_press()
                                    || !event.is_pointer_inside()
                                    || !event.is_pressed(PressKeyEventType::Left)
                                {
                                    continue;
                                }
                                let time = frame_time();
                                if last.is_some_and(|last| time - last < DOUBLE_TAP)
                                    && let Some(on_keep) = &on_keep
                                {
                                    on_keep.call(own.clone());
                                }
                                last = Some(time);
                            }
                        }
                    });
                }
                let look = Pressable::new(Shape::RECTANGLE)
                    .role(Role::Tab)
                    .ground(if filled { ground } else { Color::TRANSPARENT });
                let (on_front, own) = (set.on_front.clone(), tab.key.clone());
                let modifier = choosable(heard, look, front, move || on_front.call(own.clone()))
                    .draw_behind(move |scope: DrawScope| {
                        if filled {
                            let size = [Dp(2.0).to_pixels_f32(), scope.height];
                            scope.draw_rect([0.0, 0.0], size, colors.primary);
                        }
                    });
                let (tab, directory) = (tab.clone(), set.placed(&tab));
                boxed().modifier(modifier).children(move || {
                    let own = tab.clone();
                    tab_face(tab.clone(), directory.clone(), ink, move || {
                        let hovered = source.with(InteractionState::is_hovered);
                        if own.unsaved && !(hovered && own.on_close.is_some()) {
                            unsaved_dot(ink);
                        } else if let Some(on_close) =
                            own.on_close.clone().filter(|_| front || hovered)
                        {
                            let says = Ditto::words().close_named(&own.name);
                            icon_button(DittoIcons::CLOSE, says, move || on_close.call(()))
                                .size(IconSize::Small);
                        }
                    });
                    if front && !filled {
                        boxed().modifier(line_under(
                            Modifier::new().align(Alignment::BottomCenter),
                            colors.primary,
                            Dp(12.0),
                        ));
                    }
                });
            },
        );
    })
    .modifier(modifier);
}

/// What a right press on `tab` offers.
pub(crate) fn entries_of(tab: DocumentTab, set: TabSet) -> Handler<(), Vec<MenuEntry>> {
    Handler::new(move |()| {
        let words = Ditto::words();
        let mut entries = Vec::new();
        let closing = |says: String, closes: Vec<Handler>| {
            MenuItem::new(says, move || closes.iter().for_each(|one| one.call(())))
        };
        if let Some(on_close) = &tab.on_close {
            let front = set.front.as_ref() == Some(&tab.key);
            let keys = if front { set.close_keys.as_str() } else { "" };
            let item = closing(words.close(), vec![on_close.clone()]).keys(keys);
            entries.push(item.into());
        }
        let at = (set.tabs.iter()).position(|one| one.key == tab.key);
        let others: Vec<_> = (set.tabs.iter())
            .filter(|one| one.key != tab.key)
            .filter_map(|one| one.on_close.clone())
            .collect();
        if !others.is_empty() {
            entries.push(closing(words.close_others(), others).into());
        }
        let right: Vec<_> = (set.tabs.iter())
            .skip(at.map_or(0, |at| at + 1))
            .filter_map(|one| one.on_close.clone())
            .collect();
        if !right.is_empty() {
            entries.push(closing(words.close_right(), right).into());
        }
        entries.push(MenuEntry::Line);
        if !tab.path.is_empty() {
            let path = tab.path.clone();
            entries
                .push(MenuItem::new(words.copy_path(), move || clipboard::set_text(&path)).into());
        }
        if let Some(on_reveal) = tab.on_reveal.clone() {
            entries.push(MenuItem::new(words.reveal(), move || on_reveal.call(())).into());
        } else if !tab.why_no_reveal.is_empty() {
            let item = MenuItem::new(words.reveal(), || {}).enabled(false);
            entries.push(item.why(tab.why_no_reveal.clone()).into());
        }
        entries.push(MenuEntry::Line);
        if let Some(menu) = &tab.menu {
            entries.extend(menu.call(()));
        }
        entries
    })
}

#[compost]
fn tab_face(tab: DocumentTab, directory: String, ink: Color, end: RenderSlot) {
    let tint = tab.icon_color.unwrap_or(ink);
    if tab.icon_only && tab.on_close.is_none() {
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
                if tab.unsaved {
                    boxed().modifier(
                        Modifier::new()
                            .align(Alignment::Center)
                            .offset(Dp(8.0), Dp(-8.0))
                            .size(Dp(6.0), Dp(6.0))
                            .background_with_shape(ink, Shape::CAPSULE),
                    );
                }
            });
        return;
    }
    row()
        .modifier(Modifier::new().fill_max_height().padding(Padding::new(
            Dp(SIDE),
            Dp::ZERO,
            Dp(6.0),
            Dp::ZERO,
        )))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            icon(tab.icon)
                .label_optional(tab.icon_only.then(|| tab.name.clone()))
                .size(Dp(ICON))
                .tint(tint);
            let (tab, directory) = (tab.clone(), directory.clone());
            if tab.icon_only {
                spacer().modifier(Modifier::new().width(Dp(4.0)));
            } else {
                row()
                    .modifier(Modifier::new().weight(1.0).padding(Padding::new(
                        Dp(GAP),
                        Dp::ZERO,
                        Dp(4.0),
                        Dp::ZERO,
                    )))
                    .item_spacing(Dp(6.0))
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .children(move || {
                        text(tab.name.clone())
                            .modifier(Modifier::new().weight_with_fill(1.0, false))
                            .style(style_of(Ditto::types().label, &tab))
                            .color(ink);
                        if !directory.is_empty() {
                            text(directory.clone())
                                .style(Ditto::types().caption)
                                .color(Ditto::colors().on_surface_variant);
                        }
                    });
            }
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
    under.on_preview_key_event(move |event| {
        if !event.is_key_down() {
            if event.is(NamedKey::Control) {
                turns.0.with_mut(Turns::settle);
            }
            return false;
        }
        if !(event.is_ctrl_pressed() || event.is_meta_pressed()) {
            return false;
        }
        let letter = event.character().map(|letter| letter.to_ascii_lowercase());
        if event.is(NamedKey::Tab) {
            let open: Vec<_> = set.tabs.iter().map(|tab| tab.key.clone()).collect();
            let to = (turns.0).with_mut(|turns| turns.step(&open, event.is_shift_pressed()));
            if let Some(to) = to {
                set.on_front.call(to);
            }
        } else if letter == Some('t') && event.is_shift_pressed() {
            on_reopen();
        } else if let Some(at) = place_key(event).filter(|_| !event.is_shift_pressed()) {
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
