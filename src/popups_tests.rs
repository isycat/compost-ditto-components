//! What dialogs, quick search and the date picker do with the keys and presses they get.

use std::{cell::RefCell, rc::Rc};

use crate::{
    Day, Days, SearchItem, SearchUse, Status, behind_popups, date_field, date_range_picker, dialog,
    field,
    kit::*,
    quick_search,
    room::{Heard, Room, notes},
    status_bubble,
};

fn day(text: &str) -> Day {
    Day::read(text).expect("a day")
}

fn asked(with_field: bool) -> (Room, Heard) {
    let (heard, says) = notes();
    let room = Room::sized(900, 700, move || {
        let (mains, cancels) = (says.clone(), says.clone());
        let shown = dialog(
            "Rename branch",
            "Rename",
            move || mains("main".into()),
            move || cancels("cancel".into()),
        );
        if with_field {
            shown.content(|| {
                field("main".to_owned(), |_| {}, "Name");
            });
        }
    });
    (room, heard)
}

#[test]
fn a_dialog_hears_enter_and_escape_at_once() {
    let (mut room, heard) = asked(false);
    room.key(NamedKey::Enter);
    room.key(NamedKey::Escape);
    assert_eq!(*heard.borrow(), ["main", "cancel"]);
}

/// Drawn as part of what it would blur, where a program puts one straight in its window, it is drawn all the same.
#[test]
fn a_dialog_in_what_lies_behind_dialogs_blurs_nothing() {
    let (heard, says) = notes();
    let mut room = Room::sized(900, 700, move || {
        let says = says.clone();
        behind_popups(move || {
            let says = says.clone();
            dialog("Save changes?", "Save", move || says("main".into()), || {});
        });
    });
    room.click_on("Save");
    assert_eq!(*heard.borrow(), ["main"]);
}

#[test]
fn a_dialogs_buttons_are_pressed_with_the_keys_in_its_field() {
    let (mut room, heard) = asked(true);
    room.click_on("Name");
    room.click_on("Cancel");
    assert_eq!(heard.borrow().last().map(String::as_str), Some("cancel"));
}

#[test]
fn a_dialog_has_the_keys_again_once_its_field_lets_go() {
    let (mut room, heard) = asked(true);
    room.click_on("Name");
    room.typed("x");
    // Takes back what was typed, then leaves the field.
    room.key(NamedKey::Escape);
    room.key(NamedKey::Escape);
    assert!(heard.borrow().is_empty());
    room.key(NamedKey::Escape);
    assert_eq!(*heard.borrow(), ["cancel"]);
}

struct Searched {
    room: Room,
    heard: Heard,
    used: Rc<RefCell<Option<SearchUse>>>,
}

fn searched(names: &'static [&'static str], quick: &'static [&'static str]) -> Searched {
    let (heard, says) = notes();
    let used = Rc::new(RefCell::new(None));
    let keeps = used.clone();
    let room = Room::sized(900, 700, move || {
        let items = |names: &'static [&'static str]| -> Vec<_> {
            (names.iter())
                .map(|&name| {
                    let says = says.clone();
                    SearchItem::new(name, move || says(name.to_owned()))
                })
                .collect()
        };
        let used = SearchUse::remember(None);
        *keeps.borrow_mut() = Some(used);
        let closes = says.clone();
        quick_search(items(names), move || closes("closed".into()))
            .quick(items(quick))
            .used(used);
    });
    Searched { room, heard, used }
}

#[test]
fn quick_search_runs_what_is_typed_and_counts() {
    let mut shown = searched(&["Extrude", "Export", "Fit to window"], &[]);
    shown.room.typed("exp");
    shown.room.key(NamedKey::Enter);
    assert_eq!(*shown.heard.borrow(), ["closed", "Export"]);
    let used = shown.used.borrow().expect("a count");
    assert_eq!(used.saved(), "1|Export");
}

#[test]
fn quick_items_run_by_number_only_while_nothing_is_typed() {
    let mut shown = searched(&["Extrude"], &["Hide", "Show"]);
    shown.room.typed("e2");
    assert!(shown.heard.borrow().is_empty());
    shown.room.key(NamedKey::Backspace);
    shown.room.key(NamedKey::Backspace);
    shown.room.letter("2");
    assert_eq!(
        shown.heard.borrow().last().map(String::as_str),
        Some("Show")
    );
}

#[test]
fn escape_clears_quick_search_then_closes() {
    let mut shown = searched(&["Extrude"], &[]);
    shown.room.typed("zzz");
    assert!(shown.room.says("Nothing by that name."));
    shown.room.key(NamedKey::Escape);
    assert!(shown.heard.borrow().is_empty());
    shown.room.key(NamedKey::Escape);
    assert_eq!(*shown.heard.borrow(), ["closed"]);
}

#[test]
fn a_date_is_typed_or_picked() {
    let (heard, says) = notes();
    let mut room = Room::sized(900, 700, move || {
        let value = remember(|| day("2026-12-24"));
        let says = says.clone();
        date_field(
            value.get(),
            move |to: Option<Day>| {
                value.set(to.expect("a day"));
                says(format!("{to:?}"));
            },
            "Deadline",
            day("2026-12-24"),
        );
    });
    let kept = |text: &str| format!("{:?}", Some(day(text)));
    let [x, y] = room.middle("Deadline");
    room.click(x - 20.0, y);
    room.written_over("2027-01-09");
    room.key(NamedKey::Enter);
    assert_eq!(*heard.borrow(), [kept("2027-01-09")]);
    // The calendar's button is called as its field is.
    room.press_button("Deadline");
    room.click_on("2027-01-30");
    room.click_on("OK");
    assert_eq!(heard.borrow().last(), Some(&kept("2027-01-30")));
}

#[test]
fn a_range_may_be_picked_from_its_end() {
    let (heard, says) = notes();
    let mut room = Room::sized(900, 700, move || {
        let says = says.clone();
        date_range_picker(
            crate::Shared::Mixed,
            day("2026-12-24"),
            move |days: Days| says(format!("{days:?}")),
            || {},
        );
    });
    room.click_on("2026-12-20");
    room.click_on("Apply");
    assert!(heard.borrow().is_empty());
    room.click_on("2026-12-14");
    room.click_on("Apply");
    let days = Days {
        from: day("2026-12-14"),
        to: day("2026-12-20"),
    };
    assert_eq!(*heard.borrow(), [format!("{days:?}")]);
}

#[test]
fn a_status_goes_by_itself() {
    let kept = Rc::new(RefCell::new(None));
    let keeps = kept.clone();
    let mut room = Room::of(move || {
        let status = Status::remember();
        *keeps.borrow_mut() = Some(status);
        status_bubble(status, || {
            text("Copy link");
        });
    });
    let status = kept.borrow().expect("a status");
    status.say("Copied");
    room.ui.frames(2);
    room.wait(300);
    assert!(room.says("Copied"));
    for _ in 0..4 {
        room.wait(500);
    }
    assert!(!room.says("Copied"));
}
