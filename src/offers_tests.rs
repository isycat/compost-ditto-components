//! Lists of offers that a program keeps the keys of.

use std::{cell::RefCell, rc::Rc};

use compost_ui::{FocusState, PxPosition, modifier::FocusModifierExt as _};

use crate::{
    MenuEntry, MenuItem, MenuPart, Suggestion,
    kit::*,
    menu, menu_choices, menu_content, number_field,
    room::{Kept, Room, notes},
    suggestion_list,
};

#[test]
fn an_open_menu_only_allows_switching_to_another_menu() {
    let (heard, say) = notes();
    let mut room = Room::of(move || {
        let say = say.clone();
        row().children(move || {
            for name in ["First", "Second"] {
                key(name, || {
                    let open = remember(|| false);
                    boxed().children(move || {
                        crate::chip(name, true, move |_| open.set(!open.get()))
                            .opens_menu(true)
                            .menu_open(open.get());
                        if open.get() {
                            menu(
                                move || open.set(false),
                                move || {
                                    vec![MenuEntry::from(MenuItem::new(
                                        format!("{name} item"),
                                        || {},
                                    ))]
                                },
                            );
                        }
                    });
                });
            }
            let say = say.clone();
            crate::chip("Ordinary", false, move |_| say("clicked".to_owned()));
        });
    });
    let [first, y] = room.middle("First");
    let [second, _] = room.middle("Second");
    let [ordinary, _] = room.middle("Ordinary");
    room.click(first, y);
    assert!(room.says("First item"));
    room.click(second, y);
    assert!(!room.says("First item"));
    assert!(room.says("Second item"));
    room.click(second, y);
    assert!(!room.says("Second item"));
    room.click(first, y);
    assert!(room.says("First item"));
    room.click(ordinary, y);
    assert!(!room.says("First item"));
    assert!(heard.borrow().is_empty());
    room.click(ordinary, y);
    assert_eq!(&*heard.borrow(), &["clicked"]);
}

/// What a list is shown with, changed from outside it.
#[derive(Clone, Copy)]
struct Shown {
    offers: State<Vec<Suggestion>>,
    lit: State<usize>,
}

fn listed(count: usize, lit: usize, taken: impl Fn(String) + 'static) -> (Room, Shown) {
    let kept: Rc<RefCell<Option<Shown>>> = Rc::default();
    let (keeps, taken) = (kept.clone(), Rc::new(taken));
    let room = Room::sized(900, 700, move || {
        let shown = Shown {
            offers: remember(move || named("offer", count)),
            lit: remember(move || lit),
        };
        *keeps.borrow_mut() = Some(shown);
        let taken = taken.clone();
        suggestion_list(shown.offers.get(), move |at: usize| {
            taken(shown.offers.with(|offers| offers[at].text.clone()));
        })
        .lit(shown.lit.get())
        .most(12);
    });
    let shown = kept.borrow().expect("it is shown");
    (room, shown)
}

fn named(name: &str, count: usize) -> Vec<Suggestion> {
    (0..count)
        .map(|at| Suggestion::new(format!("{name}{at}.")))
        .collect()
}

#[test]
fn only_the_rows_in_sight_are_made_and_the_lit_one_is_whole() {
    let (mut room, shown) = listed(5000, 0, |_| {});
    let rows = |room: &Room| {
        (0..5000)
            .filter(|at| room.says(&format!("offer{at}.")))
            .count()
    };
    assert!(rows(&room) <= 14, "{} rows made", rows(&room));
    for at in [11, 40, 4999, 2500, 0] {
        shown.lit.set(at);
        room.wait(100);
        let row = room.labelled(&format!("offer{at}.")).expect("it is lit");
        let bounds = row.bounds().expect("a place");
        assert!(
            (bounds.y1 - bounds.y0 - 32.0).abs() < 0.5,
            "offer {at} whole"
        );
        assert!(
            bounds.y0 >= 0.0 && bounds.y1 <= 12.0 * 32.0 + 16.0,
            "offer {at} in sight"
        );
    }
}

#[test]
fn new_offers_show_from_their_first() {
    let (mut room, shown) = listed(100, 80, |_| {});
    room.wait(100);
    assert!(room.says("offer80."));
    shown.offers.set(named("offer new", 100));
    shown.lit.set(0);
    room.wait(16);
    assert!(room.says("offer new0."));
}

#[test]
fn a_press_begun_on_an_offer_takes_no_other() {
    let (heard, says) = notes();
    let (mut room, shown) = listed(0, 0, says);
    let two = |other: &str| vec![Suggestion::new("one"), Suggestion::new(other)];
    shown.offers.set(two("two"));
    room.wait(100);
    let [x, y] = room.middle("two");
    room.press(x, y);
    shown.offers.set(two("three"));
    room.wait(100);
    room.let_go(x, y);
    assert!(heard.borrow().is_empty());
    room.click(x, y);
    assert_eq!(*heard.borrow(), ["three"]);
}

#[test]
fn a_press_takes_an_offer_and_leaves_the_keyboard() {
    let (heard, says) = notes();
    let focused = Rc::new(std::cell::Cell::new(false));
    let hears = focused.clone();
    let mut room = Room::sized(900, 700, move || {
        let keys = remember(FocusRequester::new).get();
        launch((), async move { keys.request_focus() });
        let (hears, says) = (hears.clone(), says.clone());
        column().children(move || {
            let hears = hears.clone();
            boxed().modifier(
                Modifier::new()
                    .size(Dp(10.0), Dp(10.0))
                    .focus_requester(keys)
                    .on_focus_changed(move |now: FocusState| hears.set(now.is_focused()))
                    .focusable(),
            );
            let (takes, a, b, lights) = (says.clone(), says.clone(), says.clone(), says.clone());
            let two = vec![Suggestion::new("one"), Suggestion::new("two")];
            suggestion_list(two, move |at: usize| takes(at.to_string())).lit(0);
            let entries = vec![
                MenuEntry::Heading("Expressions".into()),
                MenuItem::new("a", move || a("a".into())).into(),
                MenuItem::new("b", move || b("b".into())).into(),
            ];
            menu_choices(entries)
                .lit(0)
                .on_lit(move |at: usize| lights(format!("lit {at}")));
        });
    });
    room.click_on("two");
    let [x, y] = room.middle("b");
    room.move_to(x, y);
    room.move_to(x + 2.0, y);
    room.click(x + 2.0, y);
    let heard = heard.borrow();
    assert_eq!(heard.first().map(String::as_str), Some("1"));
    assert_eq!(heard.last().map(String::as_str), Some("b"));
    assert!(heard.contains(&"lit 1".to_owned()), "{heard:?}");
    assert!(focused.get(), "the keyboard stays where it was");
}

/// A menu of two rows, the second with a submenu, whose choices are heard.
fn with_submenu(first: &'static str, letters: bool) -> (Room, crate::room::Heard) {
    let (heard, says) = notes();
    let room = Room::sized(900, 700, move || {
        let item = |words: &str, said: &str| {
            let (says, said) = (says.clone(), said.to_owned());
            MenuItem::new(words, move || says(said.clone()))
        };
        let within = [item("Upper", "Upper"), item("Lower", "Lower")];
        let entries = vec![
            item(first, "outer").into(),
            MenuItem::new("Case", || {})
                .submenu(move || within.iter().cloned().map(Into::into).collect())
                .into(),
        ];
        let closes = says.clone();
        let first_letters = |words: Vec<String>| -> Vec<Option<char>> {
            words.iter().map(|words| words.chars().next()).collect()
        };
        menu_content(entries, move || closes("closed".into()))
            .letters_optional(letters.then(|| CallbackWith::new(first_letters)));
    });
    (room, heard)
}

#[test]
fn menu_checks_follow_names_and_precede_shortcuts() {
    let room = Room::sized(600, 400, || {
        menu_content(
            vec![
                MenuItem::new("Plain", || {}).into(),
                MenuItem::new("Page", || {}).checked(true).into(),
                MenuItem::new("Filter", || {}).toggle(true).count(2).into(),
                MenuItem::new("Modifier", || {})
                    .icon(DittoIcons::KEYBOARD)
                    .checked(true)
                    .keys("Ctrl+M")
                    .into(),
            ],
            || {},
        );
    });
    let tree = room.ui.inspect_components();
    let label = |words: &str| tree.matching_label(words).next().unwrap().bounds().unwrap();
    let plain = label("Plain");
    let page = label("Page");
    let filter = label("Filter");
    let modifier = label("Modifier");
    let shortcut = label("Ctrl+M");
    let icons: Vec<_> = tree
        .nodes()
        .iter()
        .filter(|node| node.name() == "icon")
        .map(|node| node.bounds().unwrap())
        .collect();
    let [single, multi, symbol, check] = icons.as_slice() else {
        panic!("Expected three checks and one icon")
    };
    assert_eq!(page.x, plain.x);
    assert_eq!(filter.x, plain.x);
    assert_eq!(single.x, multi.x);
    assert!(page.x + page.width < single.x);
    assert_eq!(symbol.x, plain.x);
    assert!(symbol.x + symbol.width < modifier.x);
    assert!(modifier.x + modifier.width < check.x);
    assert!(check.x + check.width < shortcut.x);
    let count = label("2");
    let badge = tree
        .nodes()
        .iter()
        .filter(|n| n.name() == "boxed")
        .filter_map(|n| n.bounds())
        .find(|b| b.x > filter.x && b.x < count.x && b.y == filter.y)
        .expect("count badge next to Filter");
    assert_eq!(badge.x - filter.x - filter.width, 8.);
    assert!(badge.x + badge.width < multi.x);
}

#[test]
fn menu_toggles_follow_the_callers_values_and_leave_the_menu_open() {
    use compost_ui::accesskit::Toggled;

    let (heard, says) = notes();
    let mut room = Room::sized(600, 400, move || {
        let filters = remember(|| [false, false]);
        let entries = ["Navigation", "Media"]
            .into_iter()
            .enumerate()
            .map(|(i, name)| {
                let clicked = says.clone();
                MenuItem::new(name, move || {
                    clicked(name.to_owned());
                    filters.with_mut(|values| values[i] = !values[i]);
                })
                .toggle(filters.get()[i])
                .into()
            })
            .collect();
        let close = says.clone();
        menu_content(entries, move || close("closed".to_owned()));
    });
    let checks = |room: &Room| {
        let mut rows = room
            .ui
            .accessibility_snapshot()
            .expect("a menu")
            .nodes
            .into_iter()
            .filter(|(_, row)| row.role() == Role::MenuItemCheckBox)
            .collect::<Vec<_>>();
        rows.sort_by(|(_, a), (_, b)| a.bounds().unwrap().y0.total_cmp(&b.bounds().unwrap().y0));
        rows.into_iter()
            .map(|(_, row)| row.toggled().expect("a check"))
            .collect::<Vec<_>>()
    };
    let first = room.middle("Navigation");
    room.click_on("Navigation");
    room.click_on("Media");
    assert_eq!(checks(&room), [Toggled::True, Toggled::True]);
    assert_eq!(room.middle("Navigation"), first);
    room.key(NamedKey::Home);
    room.key(NamedKey::Space);
    assert_eq!(*heard.borrow(), ["Navigation", "Media", "Navigation"]);
    assert_eq!(checks(&room), [Toggled::False, Toggled::True]);
    room.key(NamedKey::ArrowDown);
    room.key(NamedKey::Enter);
    assert_eq!(checks(&room), [Toggled::False, Toggled::False]);
    assert_eq!(
        *heard.borrow(),
        ["Navigation", "Media", "Navigation", "Media"]
    );
    room.key(NamedKey::Escape);
    assert_eq!(
        *heard.borrow(),
        ["Navigation", "Media", "Navigation", "Media", "closed"]
    );
}

#[test]
fn leaving_a_menu_clears_the_row_and_an_arrow_brings_it_back() {
    for arrow in [NamedKey::ArrowDown, NamedKey::ArrowUp] {
        let (mut room, heard) = with_submenu("Cut", false);
        let [x, y] = room.middle("Cut");
        room.move_to(x, y);
        room.move_to(x + 1., y);
        room.move_to(600., 500.);
        room.key(NamedKey::Enter);
        assert!(heard.borrow().is_empty(), "a hidden row must not run");
        room.key(arrow);
        room.key(NamedKey::Enter);
        assert_eq!(*heard.borrow(), ["closed", "outer"]);
    }
}

#[test]
fn a_submenu_only_opens_if_the_pointer_stays_and_survives_the_crossing() {
    let (mut room, _) = with_submenu("Cut", false);
    let [x, y] = room.middle("Case");
    room.move_to(x, y);
    room.move_to(x + 1., y);
    room.move_to(600., 500.);
    room.wait(200);
    assert!(!room.says("Upper"));
    room.move_to(x, y);
    room.move_to(x + 1., y);
    room.wait(200);
    let [x, y] = room.middle("Upper");
    room.move_to(x, y);
    room.wait(200);
    assert!(room.says("Upper"));
}

#[test]
fn the_keys_go_into_a_submenu_and_out_again() {
    let (mut room, heard) = with_submenu("Cut", false);
    for key in [
        NamedKey::ArrowDown,
        NamedKey::ArrowDown,
        NamedKey::ArrowRight,
    ] {
        room.key(key);
    }
    assert!(room.says("Upper"));
    room.key(NamedKey::ArrowLeft);
    room.wait(16);
    assert!(!room.says("Upper"));
    assert!(heard.borrow().is_empty(), "Left leaves the submenu alone");
    for key in [NamedKey::ArrowRight, NamedKey::ArrowDown, NamedKey::Enter] {
        room.key(key);
    }
    assert_eq!(*heard.borrow(), ["closed", "Lower"]);
}

/// A row's letter goes into its submenu, whose rows have letters too.
#[test]
fn a_menus_letters_go_into_its_submenus() {
    let (mut room, heard) = with_submenu("Upper", true);
    room.letter("c");
    assert!(room.says("Lower"));
    room.letter("u");
    assert_eq!(*heard.borrow(), ["closed", "Upper"]);
}

#[test]
fn a_long_list_of_choices_keeps_the_lit_one_in_sight() {
    let kept: Rc<RefCell<Option<State<usize>>>> = Rc::default();
    let keeps = kept.clone();
    let mut room = Room::sized(900, 700, move || {
        let lit = remember(|| 0);
        *keeps.borrow_mut() = Some(lit);
        let entries = (0..60).map(|at| MenuItem::new(format!("choice {at}."), || {}).into());
        menu_choices(entries.collect()).lit(lit.get());
    });
    let lit = kept.borrow().expect("it is shown");
    for at in [59, 30, 0] {
        lit.set(at);
        room.wait(100);
        let [_, y] = room.middle(&format!("choice {at}."));
        assert!((0.0..700.0).contains(&y), "choice {at} stands at {y}");
    }
}

/// The offer under a finger goes with it as the list is scrolled, and is not what the finger came for.
#[test]
fn a_finger_scrolls_the_list_and_takes_nothing() {
    let (heard, says) = notes();
    let (mut room, _) = listed(100, 0, says);
    let [x, _] = room.middle("offer0.");
    // Low in its row, which it is then still on when the list begins to go with it.
    let at = |y: f32| PxPosition::from_f32_xy(x, y);
    room.ui.touch_start(1, at(228.0));
    room.ui.frames(1);
    for step in 1..=10 {
        room.ui.touch_move(1, at(228.0 - 10.0 * step as f32));
        room.ui.frames(1);
    }
    room.wait(300);
    room.ui.touch_end(1);
    room.ui.frames(2);
    assert!(heard.borrow().is_empty(), "{heard:?}");
    assert!(!room.says("offer0."));
    room.ui.touch_start(1, at(200.0));
    room.ui.frames(1);
    room.ui.touch_end(1);
    room.ui.frames(2);
    assert_eq!(heard.borrow().len(), 1);
}

/// The next arrow goes on from the row the pointer left, and Enter before that runs nothing.
#[test]
fn no_row_of_a_menu_stays_lit_once_the_pointer_has_left() {
    let (heard, says) = notes();
    let mut room = Room::sized(900, 700, move || {
        let item = |words: &'static str| {
            let says = says.clone();
            MenuItem::new(words, move || says(words.to_owned()))
        };
        let within = || vec![MenuItem::new("Lower", || {}).into()];
        let entries = vec![
            item("Cut").into(),
            item("Copy").into(),
            MenuItem::new("Case", || {}).submenu(within).into(),
        ];
        menu_content(entries, || {});
    });
    let point = |room: &mut Room, name: &str| {
        let [x, y] = room.middle(name);
        room.move_to(x - 4.0, y);
        room.move_to(x, y);
    };
    let leave = |room: &mut Room| {
        room.move_to(700.0, 600.0);
        room.ui.frames(2);
    };
    point(&mut room, "Copy");
    leave(&mut room);
    room.key(NamedKey::Enter);
    assert!(heard.borrow().is_empty());
    room.key(NamedKey::ArrowDown);
    leave(&mut room);
    room.key(NamedKey::ArrowUp);
    room.key(NamedKey::Enter);
    assert_eq!(*heard.borrow(), ["Cut"]);

    point(&mut room, "Case");
    room.wait(400);
    point(&mut room, "Lower");
    leave(&mut room);
    // The keys go on from the row whose submenu is open.
    room.key(NamedKey::ArrowUp);
    room.key(NamedKey::Enter);
    assert_eq!(heard.borrow().last().unwrap(), "Copy");
}

#[test]
fn a_field_in_a_submenu_is_typed_in() {
    let snow = Kept::new();
    let keeps = snow.clone();
    let mut room = Room::sized(700, 300, move || {
        let snow = keeps.here(0.2);
        let within = move || {
            vec![
                MenuPart::new(move || {
                    number_field(snow.get(), move |now| snow.set(now), "Snow")
                        .modifier(Modifier::new().width(Dp(150.0)));
                })
                .into(),
            ]
        };
        let season = MenuItem::new("Season", || {}).submenu(within);
        menu(
            || {},
            move || -> Vec<MenuEntry> {
                vec![season.clone().into(), MenuItem::new("Stats", || {}).into()]
            },
        );
    });
    room.click_on("Season");
    room.ui.frames(3);
    room.click_on("Snow");
    room.key(NamedKey::End);
    room.key(NamedKey::Backspace);
    room.key(NamedKey::Enter);
    assert_eq!(snow.get(), 0.0);
}
