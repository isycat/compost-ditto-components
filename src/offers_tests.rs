//! Lists of offers that a program keeps the keys of.

use std::{cell::RefCell, rc::Rc};

use crate::{
    Suggestion,
    kit::*,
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
