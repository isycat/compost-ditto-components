//! A window's top row.

use std::{cell::Cell, rc::Rc};

use compost_components::{
    boxed::box_with_constraints,
    canvas::TextMeasurer,
    image::image,
    md3::text::{TextOverflow, TextSpan, text as basic_text},
    painter::Painter,
};
use compost_ui::{
    Constraint, CursorEventContent, DownRequirement, FloatRect, LayoutCoordinates,
    PointerEventPass, PressKeyEventType, PxPosition, modifier::FocusModifierExt as _,
    time::Instant,
};

use crate::{
    Handler, IconSize, MenuEntry, MenuItem, TabSet,
    bottom_bar::phone_title,
    carry::TOUCH_SLOP,
    icon_button, keycaps,
    kit::*,
    menu,
    press::DOUBLE_TAP,
    tabs::{Left, tabs, wished_width},
    tooltip,
};

/// The window a [`title_bar`] is the title bar of, given by the program where the system's own came off. Without one the
/// bar lies under the system's, and has no buttons for the window.
pub trait TitleWindow {
    /// Whether it fills the screen now. Read it from a state, so that the button follows the window.
    fn maximised(&self) -> bool;
    /// Puts it away.
    fn minimise(&self);
    /// Makes it large, or puts it back.
    fn toggle_maximised(&self);
    /// What the window's own close button would do: usually ask the program, which may ask to save first.
    fn close(&self);
    /// Starts the system's own move of the window from the pointer. Not called where it
    /// [handles the caption](Self::handles_caption).
    fn start_move(&self) {}
    /// The room the system's own buttons take at the left, as on a Mac. Where they take any the bar draws none itself.
    fn system_buttons(&self) -> Dp {
        Dp::ZERO
    }
    /// How wide each button the bar draws is: as Windows spaces its own, or closer where the person asks.
    fn button_width(&self) -> Dp {
        Dp(46.0)
    }
    /// True where the system moves and maximises the window from the bar by itself, as from its own caption. It is then
    /// told where the bar is and which parts of it take their own presses, in the window's pixels, or none once they are
    /// gone.
    fn handles_caption(&self) -> bool {
        false
    }
    /// Where the bar is.
    fn caption_at(&self, _area: Option<FloatRect>) {}
    /// Where a part that takes its own presses is. `part` is the same for as long as it stands.
    fn takes_presses_at(&self, _part: u64, _area: Option<FloatRect>) {}
    /// Drawn over the top 6 of the bar, where nothing of the window's own frame is left to size it by.
    fn top_edge(&self) {}
}

/// The same window, not one that is alike.
impl PartialEq for dyn TitleWindow {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::addr_eq(self, other)
    }
}

/// The steps that can be undone and done again, by name, the next one first.
#[derive(Clone, PartialEq)]
pub struct History {
    /// Those that can be undone.
    pub undo: Vec<String>,
    /// Those that can be done again.
    pub redo: Vec<String>,
    /// What undoes from the keys.
    pub undo_keys: Vec<String>,
    /// What redoes from the keys.
    pub redo_keys: Vec<String>,
    /// Undoes this many.
    pub on_undo: Handler<usize>,
    /// Redoes this many.
    pub on_redo: Handler<usize>,
    /// What the button that undoes is called while there is a step, where “Undo” and its name do not say it.
    pub undo_name: String,
    /// The same for the one that does again.
    pub redo_name: String,
    /// Marks the button of the list to undo for tests, and its rows as a [`menu`]'s tag does.
    pub undo_tag: Option<String>,
    /// The same for the list to do again.
    pub redo_tag: Option<String>,
}

impl History {
    /// These steps, with Ctrl Z and Ctrl Y.
    pub fn new(
        undo: Vec<String>,
        redo: Vec<String>,
        on_undo: impl Fn(usize) + 'static,
        on_redo: impl Fn(usize) + 'static,
    ) -> Self {
        let held = |key: &str| vec!["Ctrl".to_owned(), key.to_owned()];
        Self {
            undo,
            redo,
            undo_keys: held("Z"),
            redo_keys: held("Y"),
            on_undo: Handler::new(on_undo),
            on_redo: Handler::new(on_redo),
            undo_name: String::new(),
            redo_name: String::new(),
            undo_tag: None,
            redo_tag: None,
        }
    }

    /// What undoes and redoes from the keys.
    pub fn keys(mut self, undo: Vec<String>, redo: Vec<String>) -> Self {
        self.undo_keys = undo;
        self.redo_keys = redo;
        self
    }

    /// What the buttons are called while there is a step.
    pub fn names(mut self, undo: impl Into<String>, redo: impl Into<String>) -> Self {
        self.undo_name = undo.into();
        self.redo_name = redo.into();
        self
    }

    /// Marks the lists for tests.
    pub fn tags(mut self, undo: impl Into<String>, redo: impl Into<String>) -> Self {
        self.undo_tag = Some(undo.into());
        self.redo_tag = Some(redo.into());
        self
    }
}

/// A [`title_bar`]'s menu where the program opens it itself too, by a key or a tour.
#[derive(Clone, PartialEq)]
pub struct TitleMenu {
    /// Whether it is open.
    pub open: bool,
    /// Opens or closes it.
    pub on_open: Handler<bool>,
    /// As a [`menu`]'s own.
    pub letters: Option<Handler<Vec<String>, Vec<Option<char>>>>,
    /// As a [`menu`]'s own.
    pub tag: Option<String>,
    /// As a [`menu`]'s own.
    pub opened: Vec<String>,
}

impl TitleMenu {
    /// The menu while it is `open`.
    pub fn new(open: bool, on_open: impl Fn(bool) + 'static) -> Self {
        Self {
            open,
            on_open: Handler::new(on_open),
            letters: None,
            tag: None,
            opened: Vec::new(),
        }
    }

    /// The letter of each row, from the rows' words.
    pub fn letters(mut self, letters: impl Fn(Vec<String>) -> Vec<Option<char>> + 'static) -> Self {
        self.letters = Some(Handler::new(letters));
        self
    }

    /// Marks its rows for tests.
    pub fn tag(mut self, tag: impl Into<String>) -> Self {
        self.tag = Some(tag.into());
        self
    }

    /// The submenus open as it opens.
    pub fn opened(mut self, opened: Vec<String>) -> Self {
        self.opened = opened;
        self
    }
}

/// How tall a [`title_bar`] is.
pub fn title_bar_height() -> Dp {
    Dp(if Ditto::touch() { 56.0 } else { 40.0 })
}

const SEARCH: Dp = Dp(260.0);
/// As much of a program's name as the bar shows.
const MOST_NAME: Dp = Dp(320.0);
/// Kept free between the tabs and the search, to take hold of the window by.
pub(crate) const DRAG: Dp = Dp(48.0);

/// Between two of the window's own buttons.
const BETWEEN_BUTTONS: Dp = Dp(2.0);

/// # title_bar
///
/// A window's top row: the program's mark and name, its menu, home, its documents, room to drag the window by, the one
/// search it has, undo and redo with their histories, and the window's own buttons.
///
/// As the window narrows the name goes first, then the search becomes an icon, then the tabs get narrower and scroll.
///
/// Under 600 wide, the theme's `touch`, it holds the mark, the menu, the open document's name and the search as an icon.
/// The name opens the list of the tabs, home is the menu's first entry, and the history and the actions are not in it: the
/// program gives them to a [`bottom_bar`](crate::bottom_bar()).
///
/// ## Parameters
///
/// - `name` — the program's.
/// - `name_spans` — parts of the name in faces of their own.
/// - `modifier` — layout around it.
/// - `mark` — the program's mark, drawn 20 wide and high.
/// - `mark_tint` — the colour of a mark that has none of its own.
/// - `window` — the window, where the system's own title bar came off.
/// - `menu` — what the document and the program can do: New, Open, Recent, Save, Export, Preferences, About, Quit.
/// - `menu_state` — whether the menu is open, where the bar doesn't open and close it itself.
/// - `on_home` — goes to the start page, in a program with one.
/// - `at_home` — whether that shows.
/// - `home_keys` — what goes there from the keys.
/// - `tabs` — the open documents, except in a program of pages.
/// - `on_search` — opens the search.
/// - `search_keys` — what opens it from the keys, Ctrl Space unless said otherwise.
/// - `history` — what can be undone and redone.
/// - `waiting` — while the program still opens what the window shows: the window's own buttons act and nothing else in the
///   bar does, where a press moves the window as one on its empty part.
/// - `doors` — on the menu's button and the search, which open what gives the keyboard back as it closes.
/// - `actions` — what a program adds before the search, only while it matters.
#[compost]
pub fn title_bar(
    #[prop(into)] name: String,
    name_spans: Option<Vec<TextSpan>>,
    modifier: Option<Modifier>,
    #[prop(into)] mark: Option<Painter>,
    mark_tint: Option<Color>,
    window: Option<Rc<dyn TitleWindow>>,
    menu: Option<CallbackWith<(), Vec<MenuEntry>>>,
    menu_state: Option<TitleMenu>,
    on_home: Option<Callback>,
    at_home: Option<bool>,
    home_keys: Option<Vec<String>>,
    tabs: Option<TabSet>,
    on_search: Option<Callback>,
    search_keys: Option<Vec<String>>,
    history: Option<History>,
    waiting: Option<bool>,
    doors: Option<Modifier>,
    actions: Option<RenderSlot>,
) {
    let button = Ditto::sizes().control;
    let measurer = remember(TextMeasurer::default);
    let label = Ditto::types().label;
    let name_spans = name_spans.unwrap_or_default();
    let named = measurer.with(|measurer| {
        let measured = measurer.measure_spans(&name, &name_spans, label, None);
        measured.metrics().size[0]
    });
    let named = Dp(Dp::from_pixels_f32((named + 1) as f32).0.min(MOST_NAME.0)) + Dp(8.0);
    let waiting = waiting.unwrap_or(false);
    // Where the window's own buttons lie, which a press reaches while the program is waiting.
    let own = remember(OwnButtons::default).get();
    let system = window
        .as_ref()
        .map_or(Dp::ZERO, |window| window.system_buttons());
    let draws_buttons = window.is_some() && system == Dp::ZERO;
    let room = |is: bool, room: Dp| if is { room } else { Dp::ZERO };
    let sides = system
        + Dp(4.0)
        + Dp(if mark.is_some() { 36.0 } else { 16.0 })
        + room(menu.is_some(), button)
        + room(on_home.is_some(), button)
        + Dp(8.0)
        + room(
            history.is_some(),
            (button + IconSize::Small.across()) * 2.0 + Dp(8.0),
        )
        + room(
            draws_buttons,
            window.as_ref().map_or(Dp::ZERO, |window| {
                window.button_width() * 3.0 + BETWEEN_BUTTONS * 2.0
            }),
        );
    let wished = sides + tabs.as_ref().map_or(Dp::ZERO, wished_width);
    let search_wide = room(on_search.is_some(), SEARCH + Dp(12.0));
    let mut stands = modifier
        .unwrap_or_default()
        .fill_max_width()
        .height(title_bar_height())
        .background(if Ditto::touch() {
            Ditto::colors().surface
        } else {
            Ditto::colors().surface_container
        });
    stands = match &window {
        Some(window) if window.handles_caption() => tells_caption(stands, window.clone()),
        None if !waiting => stands,
        _ => moves(stands, window.clone(), waiting, own.clone()),
    };
    let bar = Bar {
        name,
        name_spans,
        mark,
        mark_tint,
        window,
        draws_buttons,
        menu,
        menu_state,
        on_home,
        at_home: at_home.unwrap_or(false),
        home_keys: home_keys.unwrap_or_default(),
        tabs,
        on_search,
        search_keys: search_keys.unwrap_or_else(|| vec!["Ctrl".into(), "Space".into()]),
        history,
        waiting,
        own,
        doors: doors.unwrap_or_default(),
        actions: actions.unwrap_or_else(RenderSlot::empty),
    };
    box_with_constraints(move |given: Constraint| {
        let most = given.width.max.map_or(Dp(f64::INFINITY), Dp::from);
        if Ditto::touch() {
            narrow_bar(bar.clone());
        } else {
            let name_shows = bar.mark.is_none() || most >= wished + search_wide + named + DRAG;
            bar_row(bar.clone(), name_shows, most >= wished + search_wide + DRAG);
        }
        if let Some(window) = &bar.window {
            window.top_edge();
        }
    })
    .modifier(stands);
}

/// What a bar shows, whatever its width.
#[derive(Clone, PartialEq)]
struct Bar {
    name: String,
    name_spans: Vec<TextSpan>,
    mark: Option<Painter>,
    mark_tint: Option<Color>,
    window: Option<Rc<dyn TitleWindow>>,
    draws_buttons: bool,
    menu: Option<CallbackWith<(), Vec<MenuEntry>>>,
    menu_state: Option<TitleMenu>,
    on_home: Option<Callback>,
    at_home: bool,
    home_keys: Vec<String>,
    tabs: Option<TabSet>,
    on_search: Option<Callback>,
    search_keys: Vec<String>,
    history: Option<History>,
    waiting: bool,
    own: OwnButtons,
    doors: Modifier,
    actions: RenderSlot,
}

/// The bar of a window under 600 wide.
#[compost]
fn narrow_bar(bar: Bar) {
    let (window, own) = (bar.window.clone().filter(|_| bar.draws_buttons), bar.own);
    phone_title(
        bar.name,
        bar.at_home,
        bar.search_keys,
        bar.doors,
        bar.waiting,
        move || {
            if let Some(window) = window.clone() {
                window_buttons(window, own.clone());
            }
        },
    )
    .mark_optional(bar.mark)
    .mark_tint_optional(bar.mark_tint)
    .window_optional(bar.window)
    .menu_optional(bar.menu)
    .menu_state_optional(bar.menu_state)
    .on_home_optional(bar.on_home)
    .tabs_optional(bar.tabs)
    .on_search_optional(bar.on_search);
}

#[compost]
fn bar_row(bar: Bar, name_shows: bool, search_shows: bool) {
    let Bar {
        name,
        name_spans,
        mark,
        mark_tint,
        window,
        draws_buttons,
        menu: entries,
        menu_state,
        on_home,
        at_home,
        home_keys,
        tabs: set,
        on_search,
        search_keys,
        history,
        waiting,
        own,
        doors,
        actions,
    } = bar;
    let presses = window.clone().filter(|_| !waiting);
    let system = window
        .as_ref()
        .map_or(Dp::ZERO, |window| window.system_buttons());
    let past = Modifier::new().padding(Padding::new(system, Dp::ZERO, Dp::ZERO, Dp::ZERO));
    let middle = CrossAxisAlignment::Center;
    row()
        .modifier(Modifier::new().fill_max_size().then(past))
        .cross_axis_alignment(middle)
        .children(move || {
            let words = Ditto::words();
            let (name, name_spans, mark) = (name.clone(), name_spans.clone(), mark.clone());
            row()
                .modifier(Modifier::new().padding_symmetric(Dp(12.0), Dp::ZERO))
                .item_spacing(Dp(8.0))
                .cross_axis_alignment(middle)
                .children(move || {
                    if let Some(mark) = mark.clone() {
                        let mut stands = Modifier::new().size(Dp(20.0), Dp(20.0));
                        if !name_shows {
                            stands = stands.semantics(SemanticsArgs {
                                role: Some(Role::Image),
                                ..SemanticsArgs::labelled(name.clone())
                            });
                        }
                        image()
                            .painter(mark)
                            .tint_optional(mark_tint)
                            .modifier(stands);
                    }
                    if name_shows {
                        basic_text(name.clone())
                            .spans(name_spans.clone())
                            .modifier(Modifier::new().size_in(None, Some(MOST_NAME), None, None))
                            .style(Ditto::types().label)
                            .color(Ditto::colors().on_surface)
                            .overflow(TextOverflow::Ellipsis)
                            .single_line(true);
                    }
                });
            if let Some(entries) = entries {
                let owned = takes_presses(Modifier::new(), &presses);
                title_menu_button(doors.clone(), owned, IconSize::Normal, move || {
                    entries.call(())
                })
                .given_optional(menu_state.clone());
            }
            if let Some(on_home) = on_home {
                icon_button(DittoIcons::HOME, words.home(), move || on_home.call())
                    .modifier(takes_presses(Modifier::new(), &presses))
                    .keys(home_keys.clone())
                    .on(at_home);
            }
            spacer().modifier(Modifier::new().width(Dp(4.0)));
            // What the tabs leave is where the window is dragged by.
            let (set, of) = (set.clone(), presses.clone());
            let bar = (set.as_ref())
                .and_then(|set| Some(set.places.as_ref()?.bar.clone()))
                .unwrap_or_default();
            remember(|| Rc::new(Left(bar.clone())));
            boxed()
                .modifier(
                    Modifier::new()
                        .weight(1.0)
                        .fill_max_height()
                        .on_layout_coordinates(move |here: LayoutCoordinates| bar.set(Some(here))),
                )
                .children(move || {
                    if let Some(set) = set.clone() {
                        tabs(set).modifier(takes_presses(Modifier::new(), &of));
                    }
                });
            row()
                .modifier(takes_presses(Modifier::new(), &presses))
                .cross_axis_alignment(middle)
                .children_shared(actions);
            if let Some(on_search) = on_search {
                let (keys, doors) = (search_keys.clone(), doors.clone());
                let owned = takes_presses(Modifier::new(), &presses);
                boxed()
                    .modifier(owned.padding_symmetric(Dp(6.0), Dp::ZERO))
                    .children(move || {
                        if search_shows {
                            search_door(move || on_search.call(), keys.clone(), doors.clone());
                        } else {
                            let says = Ditto::words().search();
                            icon_button(DittoIcons::SEARCH, says, move || on_search.call())
                                .modifier(doors.clone())
                                .keys(keys.clone());
                        }
                    });
            }
            if let Some(history) = history.clone() {
                let owned = takes_presses(Modifier::new(), &presses);
                let end = Padding::new(Dp::ZERO, Dp::ZERO, Dp(8.0), Dp::ZERO);
                row()
                    .modifier(owned.padding(end))
                    .cross_axis_alignment(middle)
                    .children(move || {
                        let (words, history) = (Ditto::words(), history.clone());
                        history_steps(
                            DittoIcons::UNDO,
                            [words.undo(), history.undo_name, words.undo_history()],
                            history.undo,
                            history.undo_keys,
                            history.on_undo,
                        )
                        .tag_optional(history.undo_tag);
                        history_steps(
                            DittoIcons::REDO,
                            [words.redo(), history.redo_name, words.redo_history()],
                            history.redo,
                            history.redo_keys,
                            history.on_redo,
                        )
                        .tag_optional(history.redo_tag);
                    });
            }
            if let Some(window) = window.clone().filter(|_| draws_buttons) {
                window_buttons(window, own.clone());
            }
        });
}

/// Opens the menu, by the program's own `given` state where it opens it itself too.
#[compost]
pub(crate) fn title_menu_button(
    doors: Modifier,
    owned: Modifier,
    size: IconSize,
    entries: CallbackWith<(), Vec<MenuEntry>>,
    given: Option<TitleMenu>,
) {
    let opened = remember(|| false);
    let state = given.unwrap_or_else(|| TitleMenu::new(opened.get(), move |to| opened.set(to)));
    boxed().modifier(owned).children(move || {
        let TitleMenu {
            open,
            on_open,
            letters,
            tag,
            opened,
        } = state.clone();
        let turns = on_open.clone();
        icon_button(DittoIcons::MENU, Ditto::words().menu(), move || {
            turns.call(!open);
        })
        .menu_open(open)
        .modifier(doors.clone())
        .size(size)
        .on(open);
        if open {
            let letters =
                letters.map(|letters| CallbackWith::new(move |words| letters.call(words)));
            menu(move || on_open.call(false), move || entries.call(()))
                .letters_optional(letters)
                .tag_optional(tag)
                .opened(opened);
        }
    });
}

/// The buttons the bar draws for the window.
#[compost]
fn window_buttons(window: Rc<dyn TitleWindow>, own: OwnButtons) {
    let stands = own.0.clone();
    let owned = takes_presses(Modifier::new(), &Some(window.clone()))
        .on_layout_coordinates(move |here: LayoutCoordinates| stands.set(Some(here)));
    let apart = row().modifier(owned).item_spacing(BETWEEN_BUTTONS);
    apart.children(move || {
        let wide = window.button_width();
        let words = Ditto::words();
        let (puts, turns, ends) = (window.clone(), window.clone(), window.clone());
        let away = move || puts.minimise();
        window_button(wide, DittoIcons::REMOVE, words.minimise(), away);
        let (symbol, says) = if window.maximised() {
            (DittoIcons::FILTER_NONE, words.put_back())
        } else {
            (DittoIcons::CROP_SQUARE, words.maximise())
        };
        window_button(wide, symbol, says, move || turns.toggle_maximised()).size(Dp(14.0));
        let close = move || ends.close();
        window_button(wide, DittoIcons::CLOSE, words.close(), close).closes(true);
    });
}

/// What opens the search, drawn as the field it leads to.
#[compost]
fn search_door(on_search: Callback, keys: Vec<String>, modifier: Modifier) {
    let shape = rounded(Dp(8.0));
    let colors = Ditto::colors();
    let height = if Ditto::touch() {
        Dp(40.0)
    } else {
        Ditto::sizes().control
    };
    let look = Pressable::new(shape).ground(colors.well);
    row()
        .modifier(
            pressable(modifier.size(SEARCH, height), look, move || {
                on_search.call()
            })
            .inside_line(Dp(1.0), colors.edge, shape)
            .padding(Padding::new(Dp(12.0), Dp::ZERO, Dp(6.0), Dp::ZERO)),
        )
        .item_spacing(Dp(8.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            icon(DittoIcons::SEARCH).size(Dp(14.0));
            text(Ditto::words().search())
                .modifier(Modifier::new().weight(1.0))
                .style(Ditto::types().small)
                .color(Ditto::colors().on_surface_variant);
            if !Ditto::touch() && !keys.is_empty() {
                keycaps(keys.clone());
            }
        });
}

/// One step back or forward, and beside it the list of them, where running one runs every step above it too.
#[compost]
fn history_steps(
    symbol: Symbol,
    says: [String; 3],
    steps: Vec<String>,
    keys: Vec<String>,
    tag: Option<String>,
    on_steps: Handler<usize>,
) {
    let open = remember(|| false);
    let [name, says, list] = says;
    let says = match steps.first() {
        Some(_) if !says.is_empty() => says,
        Some(first) => format!("{name} {first}"),
        None => name,
    };
    let any = !steps.is_empty();
    let one = on_steps.clone();
    icon_button(symbol, says, move || one.call(1))
        .keys(keys)
        .enabled(any);
    boxed().children(move || {
        icon_button(DittoIcons::KEYBOARD_ARROW_DOWN, list.clone(), move || {
            open.set(!open.get());
        })
        .menu_open(open.get())
        .modifier(match &tag {
            Some(tag) => Modifier::new().semantics(SemanticsArgs {
                test_tag: Some(tag.clone()),
                ..SemanticsArgs::default()
            }),
            None => Modifier::new(),
        })
        .size(IconSize::Small)
        .on(open.get())
        .enabled(any);
        if open.get() {
            let (steps, on_steps) = (steps.clone(), on_steps.clone());
            menu(
                move || open.set(false),
                move || -> Vec<MenuEntry> {
                    (steps.iter().enumerate())
                        .map(|(at, step)| {
                            let on_steps = on_steps.clone();
                            MenuItem::new(step.clone(), move || on_steps.call(at + 1)).into()
                        })
                        .collect()
                },
            )
            .most(12)
            .through(true)
            .tag_optional(tag.clone());
        }
    });
}

#[compost]
fn window_button(
    wide: Dp,
    symbol: Symbol,
    name: String,
    on_click: Callback,
    size: Option<Dp>,
    closes: Option<bool>,
) {
    let size = size.unwrap_or(Dp(16.0));
    let source = remember(InteractionState::new);
    let reddens = closes.unwrap_or(false);
    tooltip(name.clone(), move || {
        let red = reddens && source.with(InteractionState::is_hovered);
        let ground = if red { close_red() } else { Color::TRANSPARENT };
        let look = Pressable::new(Shape::RECTANGLE).source(source);
        let name = name.clone();
        boxed()
            .modifier(pressable(
                Modifier::new()
                    .width(wide)
                    .fill_max_height()
                    .background(ground),
                look,
                move || on_click.call(),
            ))
            .alignment(Alignment::Center)
            .children(move || {
                icon(symbol).label(name.clone()).size(size).tint(if red {
                    Color::WHITE
                } else {
                    Ditto::colors().on_surface_variant
                });
            });
    });
}

/// A press where nothing else takes it moves the window, once the pointer moves; two make it large or put it back. Begun
/// at the press itself, the system's own move would keep the second press from ever getting here. While `waiting` every
/// press but one on the window's `own` buttons is such a press, wherever in the bar it falls; without a `window` it does
/// nothing.
fn moves(
    under: Modifier,
    window: Option<Rc<dyn TitleWindow>>,
    waiting: bool,
    own: OwnButtons,
) -> Modifier {
    under.pointer_input((window.clone(), waiting), move |scope| {
        let (window, own) = (window.clone(), own.clone());
        let last = Rc::new(Cell::new(None::<Instant>));
        async move {
            let mut scope = scope;
            scope
                .await_each_gesture(move |mut scope| {
                    let (window, own, last) = (window.clone(), own.clone(), last.clone());
                    async move {
                        let pass = if waiting {
                            PointerEventPass::Initial
                        } else {
                            PointerEventPass::Main
                        };
                        let unconsumed = DownRequirement::Unconsumed;
                        let Some(mut down) = scope.await_first_down(pass, None, unconsumed).await
                        else {
                            return;
                        };
                        if waiting {
                            if down.position.is_some_and(|at| own.contains(at)) {
                                return;
                            }
                            down.consume();
                        }
                        let left = CursorEventContent::Pressed(PressKeyEventType::Left);
                        let Some(window) = window.filter(|_| down.change.content == left) else {
                            return;
                        };
                        let time = down.change.timestamp;
                        if last.get().is_some_and(|last| time - last < DOUBLE_TAP) {
                            last.set(None);
                            window.toggle_maximised();
                            return;
                        }
                        loop {
                            let mut event = scope.await_pointer_event(pass).await;
                            if event.is_cancelled() {
                                return;
                            }
                            if let Some(change) = event.changes.first() {
                                last.set(Some(change.timestamp));
                            }
                            if !event.is_pressed(PressKeyEventType::Left) || event.is_consumed() {
                                return;
                            }
                            if waiting {
                                event.consume();
                            }
                            let gone = (event.window_cursor_position)
                                .zip(down.position)
                                .map_or(0.0, |(at, from): (PxPosition, _)| at.distance_to(from));
                            if gone > TOUCH_SLOP.to_pixels_f32() {
                                last.set(None);
                                window.start_move();
                                return;
                            }
                        }
                    }
                })
                .await
        }
    })
}

/// Where the buttons the bar draws for the window lie.
#[derive(Clone, Default)]
struct OwnButtons(Rc<Cell<Option<LayoutCoordinates>>>);

impl PartialEq for OwnButtons {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl OwnButtons {
    /// Whether `at` in the window is on one of them.
    fn contains(&self, at: PxPosition) -> bool {
        let stands = self.0.get();
        stands.is_some_and(|stands| stands.window_bounds().contains(at))
    }
}

/// Says that something is gone as what drew it goes.
struct Gone(Handler);

impl Drop for Gone {
    fn drop(&mut self) {
        self.0.call(());
    }
}

fn tells_caption(under: Modifier, window: Rc<dyn TitleWindow>) -> Modifier {
    let gone = window.clone();
    remember(|| Gone(Handler::new(move |()| gone.caption_at(None))));
    under.on_layout_coordinates(move |here: LayoutCoordinates| {
        window.caption_at(Some(here.bounds_in_window()));
    })
}

pub(crate) fn takes_presses(under: Modifier, window: &Option<Rc<dyn TitleWindow>>) -> Modifier {
    let Some(window) = window.clone().filter(|window| window.handles_caption()) else {
        return under;
    };
    let part = remember(next_part).get();
    let gone = window.clone();
    remember(|| Gone(Handler::new(move |()| gone.takes_presses_at(part, None))));
    under.on_layout_coordinates(move |here: LayoutCoordinates| {
        window.takes_presses_at(part, Some(here.bounds_in_window()));
    })
}

fn next_part() -> u64 {
    thread_local!(static NEXT: Cell<u64> = const { Cell::new(0) });
    NEXT.replace(NEXT.get() + 1)
}

/// The red Windows gives a close button under the pointer.
fn close_red() -> Color {
    Color::from_srgba8(0xC4, 0x2B, 0x1C, 0xFF)
}
