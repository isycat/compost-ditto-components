//! A window's top row.

use compost_components::{boxed::box_with_constraints, canvas::TextMeasurer};
use compost_ui::{
    Constraint, CursorEventContent, FloatRect, LayoutCoordinates, PointerEventPass,
    PressKeyEventType, modifier::FocusModifierExt as _,
};

use crate::{
    Handler, IconSize, MenuEntry, MenuItem, TabSet,
    drags::Presses,
    icon_button, keycaps,
    kit::*,
    menu,
    tabs::{tabs, wished_width},
    tooltip,
};

/// A part of a bar that takes its own presses, and where it is in the window's pixels: nowhere once it is gone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PressedPart {
    /// Which part, the same for as long as it stands.
    pub part: u64,
    /// Where it is.
    pub area: Option<FloatRect>,
}

/// The window a [`title_bar`] is the title bar of, given by the program where the system's own came off. Without one the
/// bar lies under the system's, and has no buttons for the window.
#[derive(Clone, PartialEq)]
pub struct TitleWindow {
    /// Whether it fills the screen now.
    pub maximised: bool,
    /// Puts it away.
    pub on_minimise: Handler,
    /// Makes it large, or puts it back.
    pub on_toggle_maximised: Handler,
    /// What the window's own close button would do: usually ask the program, which may ask to save first.
    pub on_close: Handler,
    /// Starts the move of the window from the pointer, in place of the system's own.
    pub on_move: Option<Handler>,
    /// The room the system's own buttons take at the left, as on a Mac. Where they take any the bar draws none itself.
    pub system_buttons: Dp,
    /// Where the system moves and maximises the window from the bar by itself, as from its own caption: hears where the
    /// bar is, in the window's pixels, or nothing once it is gone.
    pub caption_at: Option<Handler<Option<FloatRect>>>,
    /// Hears which parts of such a caption take their own presses.
    pub takes_presses_at: Option<Handler<PressedPart>>,
    /// Drawn over the top 6 of the bar, where nothing of the window's own frame is left to size it by.
    pub top_edge: Option<Handler>,
}

impl TitleWindow {
    /// A window with these three buttons.
    pub fn new(
        maximised: bool,
        on_minimise: impl Fn() + 'static,
        on_toggle_maximised: impl Fn() + 'static,
        on_close: impl Fn() + 'static,
    ) -> Self {
        Self {
            maximised,
            on_minimise: Handler::new(move |()| on_minimise()),
            on_toggle_maximised: Handler::new(move |()| on_toggle_maximised()),
            on_close: Handler::new(move |()| on_close()),
            on_move: None,
            system_buttons: Dp::ZERO,
            caption_at: None,
            takes_presses_at: None,
            top_edge: None,
        }
    }

    /// Starts the move of the window from the pointer.
    pub fn on_move(mut self, moves: impl Fn() + 'static) -> Self {
        self.on_move = Some(Handler::new(move |()| moves()));
        self
    }

    /// The room the system's own buttons take.
    pub fn system_buttons(mut self, room: Dp) -> Self {
        self.system_buttons = room;
        self
    }

    /// Has the system move and maximise it.
    pub fn handles_caption(
        mut self,
        caption_at: impl Fn(Option<FloatRect>) + 'static,
        takes_presses_at: impl Fn(PressedPart) + 'static,
    ) -> Self {
        self.caption_at = Some(Handler::new(caption_at));
        self.takes_presses_at = Some(Handler::new(takes_presses_at));
        self
    }

    /// Drawn over the top of the bar.
    pub fn top_edge(mut self, draws: impl Fn() + 'static) -> Self {
        self.top_edge = Some(Handler::new(move |()| draws()));
        self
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

const SEARCH: f64 = 260.0;
const WINDOW_BUTTON: f64 = 46.0;
/// Kept free between the tabs and the search, to take hold of the window by.
const DRAG: f64 = 48.0;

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
    window: Option<TitleWindow>,
    menu: Option<CallbackWith<(), Vec<MenuEntry>>>,
    on_home: Option<Callback>,
    at_home: Option<bool>,
    tabs: Option<TabSet>,
    on_search: Option<Callback>,
    search_keys: Option<Vec<String>>,
    history: Option<History>,
    actions: Option<RenderSlot>,
) {
    let button = Ditto::sizes().control.0;
    let measurer = remember(TextMeasurer::default);
    let (named, tabs_wide) = measurer.with(|measurer| {
        let named = wide(measurer, &name, Ditto::types().label) + 1.0;
        let tabs = tabs
            .as_ref()
            .map_or(0.0, |tabs| wished_width(tabs, measurer));
        (Dp::from_pixels_f32(named).0 + 8.0, tabs)
    });
    let system = window
        .as_ref()
        .map_or(0.0, |window| window.system_buttons.0);
    let draws_buttons = window.is_some() && system == 0.0;
    let mut sides = system + 4.0 + if mark.is_some() { 36.0 } else { 16.0 } + 8.0;
    sides += button * (usize::from(menu.is_some()) + usize::from(on_home.is_some())) as f64;
    if history.is_some() {
        sides += (button + IconSize::Small.across().0) * 2.0 + 8.0;
    }
    if draws_buttons {
        sides += WINDOW_BUTTON * 3.0;
    }
    let search_wide = if on_search.is_some() {
        SEARCH + 12.0
    } else {
        0.0
    };
    let wished = sides + tabs_wide + search_wide + DRAG;

    let height = Dp(if Ditto::touch() { 48.0 } else { 40.0 });
    let mut stands = modifier
        .unwrap_or_default()
        .fill_max_width()
        .height(height)
        .background(Ditto::colors().surface_container);
    if let Some(window) = window.clone() {
        stands = match window.caption_at.clone() {
            Some(caption_at) => tells_where(stands, caption_at),
            None => moves(stands, window),
        };
    }
    let row_of = Bar {
        name,
        mark,
        window: window.clone(),
        draws_buttons,
        menu,
        on_home,
        at_home: at_home.unwrap_or(false),
        tabs,
        on_search,
        search_keys: search_keys.unwrap_or_else(|| vec!["Ctrl".into(), "Space".into()]),
        history,
        actions,
    };
    box_with_constraints(move |given: Constraint| {
        let room = given
            .width
            .max
            .map_or(f64::INFINITY, |most| Dp::from(most).0);
        let name_shows = row_of.mark.is_none() || room >= wished + named;
        bar_row(row_of.clone(), name_shows, room >= wished);
        if let Some(edge) = window.as_ref().and_then(|window| window.top_edge.as_ref()) {
            edge.call(());
        }
    })
    .modifier(stands);
}

#[derive(Clone, PartialEq)]
struct Bar {
    name: String,
    mark: Option<RenderSlot>,
    window: Option<TitleWindow>,
    draws_buttons: bool,
    menu: Option<CallbackWith<(), Vec<MenuEntry>>>,
    on_home: Option<Callback>,
    at_home: bool,
    tabs: Option<TabSet>,
    on_search: Option<Callback>,
    search_keys: Vec<String>,
    history: Option<History>,
    actions: Option<RenderSlot>,
}

#[compost]
fn bar_row(bar: Bar, name_shows: bool, search_shows: bool) {
    let system = (bar.window.as_ref()).map_or(Dp::ZERO, |window| window.system_buttons);
    row()
        .modifier(
            Modifier::new()
                .fill_max_size()
                .padding(room(system.0, 0.0, 0.0, 0.0)),
        )
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            let words = Ditto::words();
            // One at the most.
            let takes: Vec<_> = (bar.window.iter())
                .filter_map(|window| window.takes_presses_at.clone())
                .collect();
            let owned = |id: u8, content: RenderSlot, modifier: Modifier| {
                key(id, || {
                    owned_part(takes.clone(), modifier, move || content.render());
                });
            };
            program_name(bar.name.clone(), name_shows)
                .mark_shared(bar.mark.unwrap_or_else(RenderSlot::empty))
                .marked(bar.mark.is_some());
            if let Some(entries) = bar.menu {
                let opens = RenderSlot::new(move || {
                    menu_button(move || entries.call(()));
                });
                owned(0, opens, Modifier::new());
            }
            if let Some(on_home) = bar.on_home {
                let at_home = bar.at_home;
                let home = RenderSlot::new(move || {
                    icon_button(DittoIcons::HOME, Ditto::words().home(), move || {
                        on_home.call()
                    })
                    .on(at_home);
                });
                owned(1, home, Modifier::new());
            }
            spacer().modifier(Modifier::new().width(Dp(4.0)));
            // What the tabs leave is where the window is dragged by.
            let (set, takes) = (bar.tabs.clone(), takes.clone());
            boxed()
                .modifier(Modifier::new().weight(1.0))
                .children(move || {
                    if let Some(set) = set.clone() {
                        owned_part(takes.clone(), Modifier::new(), move || {
                            tabs(set.clone());
                        });
                    }
                });
            if let Some(actions) = bar.actions {
                let actions = RenderSlot::new(move || {
                    row()
                        .cross_axis_alignment(CrossAxisAlignment::Center)
                        .children_shared(actions);
                });
                owned(2, actions, Modifier::new());
            }
            if let Some(on_search) = bar.on_search {
                let keys = bar.search_keys.clone();
                let search = RenderSlot::new(move || {
                    if search_shows {
                        search_door(move || on_search.call(), keys.clone());
                    } else {
                        let says = Ditto::words().search();
                        icon_button(DittoIcons::SEARCH, says, move || on_search.call())
                            .keys(keys.clone());
                    }
                });
                owned(
                    3,
                    search,
                    Modifier::new().padding_symmetric(Dp(6.0), Dp::ZERO),
                );
            }
            if let Some(history) = bar.history.clone() {
                let says = [
                    (words.undo(), words.undo_history()),
                    (words.redo(), words.redo_history()),
                ];
                let steps = RenderSlot::new(move || {
                    let [undo, redo] = says.clone();
                    let history = history.clone();
                    row()
                        .cross_axis_alignment(CrossAxisAlignment::Center)
                        .children(move || {
                            history_steps(
                                DittoIcons::UNDO,
                                undo.clone(),
                                history.undo.clone(),
                                history.undo_keys.clone(),
                                history.on_undo.clone(),
                            );
                            history_steps(
                                DittoIcons::REDO,
                                redo.clone(),
                                history.redo.clone(),
                                history.redo_keys.clone(),
                                history.on_redo.clone(),
                            );
                        });
                });
                owned(4, steps, Modifier::new().padding(room(0.0, 0.0, 8.0, 0.0)));
            }
            if let Some(window) = bar.window.clone().filter(|_| bar.draws_buttons) {
                let buttons = RenderSlot::new(move || {
                    window_buttons(window.clone());
                });
                owned(5, buttons, Modifier::new());
            }
        });
}

#[compost]
fn program_name(name: String, shows: bool, mark: Option<RenderSlot>, marked: Option<bool>) {
    row()
        .modifier(Modifier::new().padding_symmetric(Dp(12.0), Dp::ZERO))
        .item_spacing(Dp(8.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            if let Some(mark) = mark.filter(|_| marked.unwrap_or(false)) {
                let mut stands = Modifier::new().size(Dp(20.0), Dp(20.0));
                if !shows {
                    stands = named(stands, name.clone());
                }
                boxed()
                    .modifier(stands)
                    .propagate_min_constraints(true)
                    .children_shared(mark);
            }
            if shows {
                text(name.clone())
                    .style(Ditto::types().label)
                    .color(Ditto::colors().on_surface);
            }
        });
}

#[compost]
fn menu_button(entries: CallbackWith<(), Vec<MenuEntry>>) {
    let open = remember(|| false);
    boxed().children(move || {
        icon_button(DittoIcons::MENU, Ditto::words().menu(), move || {
            open.set(!open.get());
        })
        .on(open.get());
        if open.get() {
            menu(move || open.set(false), move || entries.call(()));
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
            pressable(Modifier::new().size(Dp(SEARCH), height), look, move || {
                on_search.call()
            })
            .inside_line(Dp(1.0), colors.edge, shape)
            .padding(room(12.0, 0.0, 6.0, 0.0)),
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
fn window_buttons(window: TitleWindow) {
    row().children(move || {
        let words = Ditto::words();
        window_button(
            DittoIcons::REMOVE,
            words.minimise(),
            Dp(16.0),
            window.on_minimise.clone(),
        );
        let (symbol, says) = if window.maximised {
            (DittoIcons::FILTER_NONE, words.put_back())
        } else {
            (DittoIcons::CROP_SQUARE, words.maximise())
        };
        window_button(symbol, says, Dp(14.0), window.on_toggle_maximised.clone());
        window_button(
            DittoIcons::CLOSE,
            words.close(),
            Dp(16.0),
            window.on_close.clone(),
        )
        .closes(true);
    });
}

#[compost]
fn window_button(symbol: Symbol, name: String, size: Dp, on_click: Handler, closes: Option<bool>) {
    let source = remember(InteractionState::new);
    let reddens = closes.unwrap_or(false);
    tooltip(name.clone(), move || {
        let red = reddens && source.with(InteractionState::is_hovered);
        let ground = if red { close_red() } else { Color::TRANSPARENT };
        let look = Pressable::new(Shape::RECTANGLE).source(source);
        let on_click = on_click.clone();
        let name = name.clone();
        boxed()
            .modifier(pressable(
                Modifier::new()
                    .width(Dp(WINDOW_BUTTON))
                    .fill_max_height()
                    .background(ground),
                look,
                move || on_click.call(()),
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
fn moves(under: Modifier, window: TitleWindow) -> Modifier {
    let now = remember(|| window.clone());
    now.set_if_changed(window);
    let presses = Presses::remember();
    under.pointer_input_once(move |mut scope| async move {
        let pass = PointerEventPass::Main;
        loop {
            let left = Some(PressKeyEventType::Left);
            let unconsumed = compost_ui::DownRequirement::Unconsumed;
            let Some(down) = scope.await_first_down(pass, left, unconsumed).await else {
                continue;
            };
            if presses.twice() {
                let window = now.get();
                window.on_toggle_maximised.call(());
                continue;
            }
            let Some(from) = down.position else { continue };
            loop {
                let event = scope.await_pointer_event(pass).await;
                let ends = event.is_cancelled()
                    || event.changes.iter().any(|change| {
                        change.pointer_id == down.change.pointer_id
                            && (change.is_consumed()
                                || !matches!(change.content, CursorEventContent::Moved(_)))
                    });
                if ends {
                    break;
                }
                let moved = (event.window_cursor_position)
                    .is_some_and(|at| (at.x - from.x).hypot(at.y - from.y) > px(4.0));
                if moved {
                    presses.forget();
                    match now.with(|window| window.on_move.clone()) {
                        Some(on_move) => on_move.call(()),
                        None => event.drag_window(),
                    }
                    break;
                }
            }
        }
    })
}

/// Hears where something is for as long as it stands.
struct Placed(Handler<Option<FloatRect>>);

impl Drop for Placed {
    fn drop(&mut self) {
        self.0.call(None);
    }
}

fn tells_where(under: Modifier, hears: Handler<Option<FloatRect>>) -> Modifier {
    remember(|| Placed(hears.clone()));
    under.on_layout_coordinates(move |here: LayoutCoordinates| {
        hears.call(Some(here.window_bounds()));
    })
}

/// A part of the bar that takes its own presses, which a system that moves the window by itself is told of.
#[compost]
fn owned_part(takes: Vec<Handler<PressedPart>>, modifier: Modifier, content: RenderSlot) {
    let mut stands = modifier;
    if let Some(hears) = takes.into_iter().next() {
        let part = remember(next_part).get();
        let tells = Handler::new(move |area| hears.call(PressedPart { part, area }));
        stands = tells_where(stands, tells);
    }
    boxed().modifier(stands).children_shared(content);
}

fn next_part() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// The red Windows gives a close button under the pointer.
fn close_red() -> Color {
    Color::from_srgba8(0xC4, 0x2B, 0x1C, 0xFF)
}
