//! What a narrow window has at its foot, and what it has in its title bar.

use std::rc::Rc;

use compost_components::{image::image, painter::Painter};

use crate::{
    Handler, History, IconSize, MenuEntry, MenuItem, Side, TabSet, TitleMenu, TitleWindow,
    context_menu, icon_button,
    icon_button::{Face, icon_button_face, square},
    kit::*,
    menu,
    press::holdable,
    tabs::{entries_of, style_of},
    title_bar::{DRAG, takes_presses, title_menu_button},
};

/// # bottom_bar
///
/// The bar at the bottom of a window under 600 wide, which has what its [`title_bar`](crate::title_bar()) has no room for:
/// undo and redo at the left, where a long press opens the steps, then the program's own actions. A program places it under
/// what it shows.
///
/// ## Parameters
///
/// - `history` — what can be undone and redone.
/// - `modifier` — layout around it.
/// - `actions` — the program's own, at the right.
#[compost]
pub fn bottom_bar(
    history: Option<History>,
    modifier: Option<Modifier>,
    actions: Option<RenderSlot>,
) {
    row()
        .modifier(
            (modifier.unwrap_or_default().fill_max_width())
                .height(Dp(64.0))
                .background(Ditto::colors().surface_container)
                .padding_symmetric(Dp(8.0), Dp::ZERO),
        )
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            if let Some(history) = history.clone() {
                let words = Ditto::words();
                held_steps(
                    DittoIcons::UNDO,
                    [words.undo(), history.undo_name, words.undo_history()],
                    history.undo,
                    history.on_undo,
                )
                .tag_optional(history.undo_tag);
                held_steps(
                    DittoIcons::REDO,
                    [words.redo(), history.redo_name, words.redo_history()],
                    history.redo,
                    history.on_redo,
                )
                .tag_optional(history.redo_tag);
            }
            spacer().modifier(Modifier::new().weight(1.0));
            if let Some(actions) = actions {
                actions.render();
            }
        });
}

/// One step back or forward, and on a long press the list of them, over the bar.
#[compost]
fn held_steps(
    symbol: Symbol,
    says: [String; 3],
    steps: Vec<String>,
    on_steps: Handler<usize>,
    tag: Option<String>,
) {
    let open = remember(|| false);
    let [name, says, list] = says;
    let says = match steps.first() {
        Some(_) if !says.is_empty() => says,
        Some(first) => format!("{name} {first}"),
        None => name,
    };
    boxed().children(move || {
        let ground = if open.get() {
            Ditto::colors().primary_container
        } else {
            Color::TRANSPARENT
        };
        let look = Pressable::new(rounded(Dp(8.0)))
            .enabled(!steps.is_empty())
            .ground(ground);
        let mut stands = square(IconSize::Tool);
        if let Some(tag) = &tag {
            stands = stands.semantics(SemanticsArgs {
                test_tag: Some(tag.clone()),
                ..SemanticsArgs::default()
            });
        }
        let one = on_steps.clone();
        let pressed = holdable(
            stands,
            look,
            list.clone(),
            move || open.set(true),
            move || one.call(1),
        );
        let face = Face {
            symbol,
            name: says.clone(),
            size: IconSize::Tool,
            on: open.get(),
            opens_menu: false,
            tint: None,
            bare: false,
        };
        icon_button_face(face, pressed);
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
            .side(Side::Above)
            .most(12)
            .through(true)
            .tag_optional(tag.clone());
        }
    });
}

/// What a title bar holds in a window under 600 wide: the mark, the menu, the open document and the search.
#[compost]
pub(crate) fn phone_title(
    name: String,
    mark: Option<Painter>,
    mark_tint: Option<Color>,
    window: Option<Rc<dyn TitleWindow>>,
    menu: Option<CallbackWith<(), Vec<MenuEntry>>>,
    menu_state: Option<TitleMenu>,
    on_home: Option<Callback>,
    at_home: bool,
    tabs: Option<TabSet>,
    on_search: Option<Callback>,
    search_keys: Vec<String>,
    doors: Modifier,
    waiting: bool,
    buttons: RenderSlot,
) {
    let presses = window.clone().filter(|_| !waiting);
    let system = (window.as_ref()).map_or(Dp::ZERO, |window| window.system_buttons());
    let past = Padding::new(system, Dp::ZERO, Dp::ZERO, Dp::ZERO);
    let framed = window.is_some();
    row()
        .modifier(Modifier::new().fill_max_size().padding(past))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            if let Some(mark) = mark.clone() {
                let beside = Padding::new(Dp(12.0), Dp::ZERO, Dp(4.0), Dp::ZERO);
                image().painter(mark).tint_optional(mark_tint).modifier(
                    (Modifier::new().padding(beside).size(Dp(24.0), Dp(24.0))).semantics(
                        SemanticsArgs {
                            role: Some(Role::Image),
                            ..SemanticsArgs::labelled(name.clone())
                        },
                    ),
                );
            } else {
                spacer().modifier(Modifier::new().width(Dp(4.0)));
            }
            if menu.is_some() || on_home.is_some() {
                let home = Ditto::words().home();
                let entries = move || {
                    let mut entries = Vec::new();
                    if let Some(on_home) = on_home {
                        entries.push(MenuItem::new(home.clone(), move || on_home.call()).into());
                    }
                    entries.push(MenuEntry::Line);
                    if let Some(menu) = menu {
                        entries.extend(menu.call(()));
                    }
                    entries
                };
                let owned = takes_presses(Modifier::new(), &presses);
                title_menu_button(doors.clone(), owned, IconSize::Tool, entries)
                    .given_optional(menu_state.clone());
            }
            // The window's own frame is moved by what the name leaves; without one the name takes it all.
            let kept = if framed { DRAG } else { Dp::ZERO };
            let beside = Padding::new(Dp::ZERO, Dp::ZERO, kept, Dp::ZERO);
            let (name, tabs, of) = (name.clone(), tabs.clone(), presses.clone());
            boxed()
                .modifier(Modifier::new().weight(1.0).padding(beside))
                .children(move || {
                    let mut owned = takes_presses(Modifier::new(), &of);
                    if !framed {
                        owned = owned.fill_max_width();
                    }
                    open_document(name.clone(), at_home, owned).tabs_optional(tabs.clone());
                });
            if let Some(on_search) = on_search {
                let (keys, doors) = (search_keys.clone(), doors.clone());
                boxed()
                    .modifier(takes_presses(Modifier::new(), &presses))
                    .children(move || {
                        let says = Ditto::words().search();
                        icon_button(DittoIcons::SEARCH, says, move || on_search.call())
                            .modifier(doors.clone())
                            .size(IconSize::Tool)
                            .keys(keys.clone());
                    });
            }
            spacer().modifier(Modifier::new().width(Dp(4.0)));
            buttons.render();
        });
}

/// The document in front by name, which opens the list of them all.
#[compost]
fn open_document(program: String, at_home: bool, modifier: Modifier, tabs: Option<TabSet>) {
    let front = tabs.as_ref().and_then(|set| {
        let key = set.front.as_ref()?;
        set.tabs.iter().find(|tab| tab.key == *key).cloned()
    });
    let (words, home) = match &front {
        Some(front) => (front.name.clone(), None),
        None if at_home => (Ditto::words().home(), Some(DittoIcons::HOME)),
        None => (program, None),
    };
    let symbol = front.as_ref().map(|front| front.icon).or(home);
    let mut style = Ditto::types().label;
    style.font_size = Dp(16.0);
    style.line_height = Some(Dp(24.0));
    if let Some(front) = &front {
        style = style_of(style, front);
    }
    let listed = tabs.filter(|set| !set.tabs.is_empty() || set.on_add.is_some());
    let open = remember(|| false);
    let entries = (front.clone().zip(listed.clone())).map(|(tab, set)| entries_of(tab, set));
    context_menu(
        move || (entries.as_ref()).map_or_else(Vec::new, |entries| entries.call(())),
        move || {
            let colors = Ditto::colors();
            let mut stands = Modifier::new().height(Dp(48.0));
            if listed.is_some() {
                let ground = if open.get() {
                    colors.state_hover
                } else {
                    Color::TRANSPARENT
                };
                let look = Pressable::new(rounded(Dp(8.0))).ground(ground);
                stands = pressable(menu_trigger(stands, open.get()), look, move || {
                    open.set(true)
                })
                .semantics(SemanticsArgs::labelled(Ditto::words().open_documents()));
            }
            let lists = listed.is_some();
            let (words, front) = (words.clone(), front.clone());
            row()
                .modifier(stands.padding_symmetric(Dp(8.0), Dp::ZERO))
                .item_spacing(Dp(6.0))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    let quiet = colors.on_surface_variant;
                    if let Some(symbol) = symbol {
                        let own = front.as_ref().and_then(|front| front.icon_color);
                        icon(symbol).size(Dp(20.0)).tint(own.unwrap_or(quiet));
                    }
                    text(words.clone())
                        .modifier(Modifier::new().weight_with_fill(1.0, false))
                        .style(style)
                        .color(colors.on_surface);
                    if front.as_ref().is_some_and(|front| front.unsaved) {
                        unsaved_dot(colors.on_surface);
                    }
                    if lists {
                        icon(DittoIcons::KEYBOARD_ARROW_DOWN)
                            .size(Dp(20.0))
                            .tint(quiet);
                    }
                });
            if let Some(set) = listed.clone().filter(|_| open.get()) {
                let add = Ditto::words().new_document();
                menu(move || open.set(false), move || documents_of(&set, &add)).least(Dp(300.0));
            }
        },
    )
    .modifier(modifier);
}

/// The rows of the list of `set`'s documents, and what adds one.
fn documents_of(set: &TabSet, add: &str) -> Vec<MenuEntry> {
    let mut entries: Vec<MenuEntry> = (set.tabs.iter())
        .map(|tab| {
            let (on_front, key) = (set.on_front.clone(), tab.key.clone());
            let mut item = MenuItem::new(tab.name.clone(), move || on_front.call(key.clone()))
                .icon(tab.icon)
                .checked(set.front.as_ref() == Some(&tab.key))
                .detail(set.placed(tab));
            item.icon_color = tab.icon_color;
            item.unsaved = tab.unsaved;
            item.on_close = tab.on_close.clone();
            item.into()
        })
        .collect();
    entries.push(MenuEntry::Line);
    if let Some(on_add) = set.on_add.clone() {
        let item = MenuItem::new(add, move || on_add.call(())).icon(DittoIcons::ADD);
        entries.push(item.into());
    }
    entries
}

/// Says that a document has changes that are not saved.
#[compost]
pub(crate) fn unsaved_dot(ink: Color) {
    boxed().modifier(
        Modifier::new()
            .size(Dp(8.0), Dp(8.0))
            .background_with_shape(ink, Shape::CAPSULE),
    );
}
