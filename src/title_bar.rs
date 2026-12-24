//! A window's top row.

use std::{cell::Cell, rc::Rc};

use compost_components::{boxed::box_with_constraints, canvas::TextMeasurer};
use compost_ui::{
    Constraint, DownRequirement, FloatRect, LayoutCoordinates, PointerEventPass, PressKeyEventType,
    PxPosition, modifier::FocusModifierExt as _, time::Instant,
};

use crate::{
    Handler, IconSize, MenuEntry, MenuItem, TabSet,
    carry::TOUCH_SLOP,
    icon_button, keycaps,
    kit::*,
    menu,
    press::DOUBLE_TAP,
    tabs::{tabs, wished_width},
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
        }
    }

    /// What undoes and redoes from the keys.
    pub fn keys(mut self, undo: Vec<String>, redo: Vec<String>) -> Self {
        self.undo_keys = undo;
        self.redo_keys = redo;
        self
    }
}

const SEARCH: Dp = Dp(260.0);
const WINDOW_BUTTON: Dp = Dp(46.0);
/// Kept free between the tabs and the search, to take hold of the window by.
const DRAG: Dp = Dp(48.0);

/// # title_bar
///
/// A window's top row: the program's mark and name, its menu, home, its documents, room to drag the window by, the one
/// search it has, undo and redo with their histories, and the window's own buttons.
///
/// As the window narrows the name goes first, then the search becomes an icon, then the tabs get narrower and scroll.
///
/// ## Parameters
///
/// - `name` — the program's.
/// - `modifier` — layout around it.
/// - `mark` — the program's mark, drawn 20 wide and high.
/// - `window` — the window, where the system's own title bar came off.
/// - `menu` — what the document and the program can do: New, Open, Recent, Save, Export, Preferences, About, Quit.
/// - `on_home` — goes to the start page, in a program with one.
/// - `at_home` — whether that shows.
/// - `tabs` — the open documents, except in a program of pages.
/// - `on_search` — opens the search.
/// - `search_keys` — what opens it from the keys, Ctrl Space unless said otherwise.
/// - `history` — what can be undone and redone.
/// - `actions` — what a program adds before the search, only while it matters.
#[compost]
pub fn title_bar(
    #[prop(into)] name: String,
    modifier: Option<Modifier>,
    mark: Option<RenderSlot>,
    window: Option<Rc<dyn TitleWindow>>,
    menu: Option<CallbackWith<(), Vec<MenuEntry>>>,
    on_home: Option<Callback>,
    at_home: Option<bool>,
    tabs: Option<TabSet>,
    on_search: Option<Callback>,
    search_keys: Option<Vec<String>>,
    history: Option<History>,
    actions: Option<RenderSlot>,
) {
    let height = Dp(if Ditto::touch() { 48.0 } else { 40.0 });
    let button = Ditto::sizes().control;
    let measurer = remember(TextMeasurer::default);
    let label = Ditto::types().label;
    let named = measurer.with(|measurer| measurer.measure_style(&name, label).metrics().size[0]);
    let named = Dp::from_pixels_f32((named + 1) as f32) + Dp(8.0);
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
        + room(draws_buttons, WINDOW_BUTTON * 3.0);
    let wished = sides + tabs.as_ref().map_or(Dp::ZERO, wished_width);
    let search_wide = room(on_search.is_some(), SEARCH + Dp(12.0));
    let mut stands = modifier
        .unwrap_or_default()
        .fill_max_width()
        .height(height)
        .background(Ditto::colors().surface_container);
    if let Some(window) = &window {
        stands = if window.handles_caption() {
            tells_caption(stands, window.clone())
        } else {
            moves(stands, window.clone())
        };
    }
    let bar = Bar {
        name,
        mark,
        window,
        draws_buttons,
        menu,
        on_home,
        at_home: at_home.unwrap_or(false),
        tabs,
        on_search,
        search_keys: search_keys.unwrap_or_else(|| vec!["Ctrl".into(), "Space".into()]),
        history,
        actions: actions.unwrap_or_else(RenderSlot::empty),
    };
    box_with_constraints(move |given: Constraint| {
        let most = given.width.max.map_or(Dp(f64::INFINITY), Dp::from);
        let name_shows = bar.mark.is_none() || most >= wished + search_wide + named + DRAG;
        bar_row(bar.clone(), name_shows, most >= wished + search_wide + DRAG);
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
    mark: Option<RenderSlot>,
    window: Option<Rc<dyn TitleWindow>>,
    draws_buttons: bool,
    menu: Option<CallbackWith<(), Vec<MenuEntry>>>,
    on_home: Option<Callback>,
    at_home: bool,
    tabs: Option<TabSet>,
    on_search: Option<Callback>,
    search_keys: Vec<String>,
    history: Option<History>,
    actions: RenderSlot,
}

#[compost]
fn bar_row(bar: Bar, name_shows: bool, search_shows: bool) {
    let Bar {
        name,
        mark,
        window,
        draws_buttons,
        menu: entries,
        on_home,
        at_home,
        tabs: set,
        on_search,
        search_keys,
        history,
        actions,
    } = bar;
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
            let name = name.clone();
            row()
                .modifier(Modifier::new().padding_symmetric(Dp(12.0), Dp::ZERO))
                .item_spacing(Dp(8.0))
                .cross_axis_alignment(middle)
                .children(move || {
                    if let Some(mark) = mark {
                        let mut stands = Modifier::new().size(Dp(20.0), Dp(20.0));
                        if !name_shows {
                            stands = stands.semantics(SemanticsArgs {
                                role: Some(Role::Image),
                                ..SemanticsArgs::labelled(name.clone())
                            });
                        }
                        boxed()
                            .modifier(stands)
                            .propagate_min_constraints(true)
                            .children_shared(mark);
                    }
                    if name_shows {
                        text(name.clone())
                            .style(Ditto::types().label)
                            .color(Ditto::colors().on_surface);
                    }
                });
            if let Some(entries) = entries {
                let open = remember(|| false);
                let owned = takes_presses(Modifier::new(), &window);
                boxed().modifier(owned).children(move || {
                    icon_button(DittoIcons::MENU, Ditto::words().menu(), move || {
                        open.set(!open.get());
                    })
                    .on(open.get());
                    if open.get() {
                        menu(move || open.set(false), move || entries.call(()));
                    }
                });
            }
            if let Some(on_home) = on_home {
                icon_button(DittoIcons::HOME, words.home(), move || on_home.call())
                    .modifier(takes_presses(Modifier::new(), &window))
                    .on(at_home);
            }
            spacer().modifier(Modifier::new().width(Dp(4.0)));
            // What the tabs leave is where the window is dragged by.
            let (set, of) = (set.clone(), window.clone());
            boxed()
                .modifier(Modifier::new().weight(1.0))
                .children(move || {
                    if let Some(set) = set.clone() {
                        tabs(set).modifier(takes_presses(Modifier::new(), &of));
                    }
                });
            row()
                .modifier(takes_presses(Modifier::new(), &window))
                .cross_axis_alignment(middle)
                .children_shared(actions);
            if let Some(on_search) = on_search {
                let keys = search_keys.clone();
                let owned = takes_presses(Modifier::new(), &window);
                boxed()
                    .modifier(owned.padding_symmetric(Dp(6.0), Dp::ZERO))
                    .children(move || {
                        if search_shows {
                            search_door(move || on_search.call(), keys.clone());
                        } else {
                            let says = Ditto::words().search();
                            icon_button(DittoIcons::SEARCH, says, move || on_search.call())
                                .keys(keys.clone());
                        }
                    });
            }
            if let Some(history) = history.clone() {
                let owned = takes_presses(Modifier::new(), &window);
                let end = Padding::new(Dp::ZERO, Dp::ZERO, Dp(8.0), Dp::ZERO);
                row()
                    .modifier(owned.padding(end))
                    .cross_axis_alignment(middle)
                    .children(move || {
                        let (words, history) = (Ditto::words(), history.clone());
                        history_steps(
                            DittoIcons::UNDO,
                            (words.undo(), words.undo_history()),
                            history.undo,
                            history.undo_keys,
                            history.on_undo,
                        );
                        history_steps(
                            DittoIcons::REDO,
                            (words.redo(), words.redo_history()),
                            history.redo,
                            history.redo_keys,
                            history.on_redo,
                        );
                    });
            }
            if let Some(window) = window.clone().filter(|_| draws_buttons) {
                let owned = takes_presses(Modifier::new(), &Some(window.clone()));
                row().modifier(owned).children(move || {
                    let words = Ditto::words();
                    let (puts, turns, ends) = (window.clone(), window.clone(), window.clone());
                    let away = move || puts.minimise();
                    window_button(DittoIcons::REMOVE, words.minimise(), away);
                    let (symbol, says) = if window.maximised() {
                        (DittoIcons::FILTER_NONE, words.put_back())
                    } else {
                        (DittoIcons::CROP_SQUARE, words.maximise())
                    };
                    window_button(symbol, says, move || turns.toggle_maximised()).size(Dp(14.0));
                    let close = move || ends.close();
                    window_button(DittoIcons::CLOSE, words.close(), close).closes(true);
                });
            }
        });
}

/// What opens the search, drawn as the field it leads to.
#[compost]
fn search_door(on_search: Callback, keys: Vec<String>) {
    let shape = rounded(Dp(8.0));
    let colors = Ditto::colors();
    let height = Dp(if Ditto::touch() { 40.0 } else { 28.0 });
    let look = Pressable::new(shape).ground(colors.well);
    row()
        .modifier(
            pressable(Modifier::new().size(SEARCH, height), look, move || {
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
            if !Ditto::touch() {
                keycaps(keys.clone());
            }
        });
}

/// One step back or forward, and beside it the list of them, where running one runs every step above it too.
#[compost]
fn history_steps(
    symbol: Symbol,
    says: (String, String),
    steps: Vec<String>,
    keys: Vec<String>,
    on_steps: Handler<usize>,
) {
    let open = remember(|| false);
    let (name, list) = says;
    let says = match steps.first() {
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
            .through(true);
        }
    });
}

#[compost]
fn window_button(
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
                    .width(WINDOW_BUTTON)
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
/// at the press itself, the system's own move would keep the second press from ever getting here.
fn moves(under: Modifier, window: Rc<dyn TitleWindow>) -> Modifier {
    under.pointer_input(window.clone(), move |scope| {
        let window = window.clone();
        let last = Rc::new(Cell::new(None::<Instant>));
        async move {
            let mut scope = scope;
            scope
                .await_each_gesture(move |mut scope| {
                    let (window, last) = (window.clone(), last.clone());
                    async move {
                        let (pass, left) = (PointerEventPass::Main, Some(PressKeyEventType::Left));
                        let unconsumed = DownRequirement::Unconsumed;
                        let Some(down) = scope.await_first_down(pass, left, unconsumed).await
                        else {
                            return;
                        };
                        let time = down.change.timestamp;
                        if last.get().is_some_and(|last| time - last < DOUBLE_TAP) {
                            last.set(None);
                            window.toggle_maximised();
                            return;
                        }
                        loop {
                            let event = scope.await_pointer_event(pass).await;
                            if event.is_cancelled() {
                                return;
                            }
                            if let Some(change) = event.changes.first() {
                                last.set(Some(change.timestamp));
                            }
                            if !event.is_pressed(PressKeyEventType::Left) || event.is_consumed() {
                                return;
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

fn takes_presses(under: Modifier, window: &Option<Rc<dyn TitleWindow>>) -> Modifier {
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
