//! Lists of offers that a program keeps the keys of.

use std::{cell::RefCell, rc::Rc};

use compost_ui::{FocusState, PxPosition, modifier::FocusModifierExt as _};

use crate::{
    MenuEntry, MenuItem, Suggestion,
    kit::*,
    menu_choices, menu_content,
    room::{Room, notes},
    suggestion_list,
};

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
