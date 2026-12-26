//! What dialogs, quick search and the date picker do with the keys and presses they get.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use compost_components::CompostComponents;
use compost_ui::testing::UiTest;

use crate::{
    Day, Days, SearchItem, SearchState, SearchUse, Status, behind_popups, date_field,
    date_range_picker, dialog, dialog_frame, dialog_layer, ditto_theme, field,
    kit::*,
    quick_search, quick_search_by,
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

/// The shade under a dialog dims what it blurs too: over a white page it is no lighter than the shaded page lets it be.
#[test]
fn a_dialog_over_white_is_as_dark_as_the_shade_makes_it() {
    let wanted = Rc::new(Cell::new([0.0; 3]));
    let told = wanted.clone();
    let mut test = UiTest::new()
        .viewport(500, 320)
        .scale_factor(1.0)
        .auto_advance(false)
        .rendered(CompostComponents)
        .content(move || {
            let told = told.clone();
            ditto_theme(move || {
                let colors = Ditto::colors();
                let over = |under: [f32; 3], color: Color| {
                    let own = color.to_srgba8().map(|part| f32::from(part) / 255.0);
                    [0, 1, 2].map(|at| under[at] * (1.0 - color.a) + own[at] * color.a)
                };
                told.set(over(over([1.0; 3], colors.scrim), colors.dialog));
                dialog_layer(
                    || {
                        dialog_frame(
                            "",
                            || {},
                            || {
                                spacer().modifier(Modifier::new().size(Dp(300.0), Dp(200.0)));
                            },
                        );
                    },
                    || {
                        let whole = Modifier::new().fill_max_size();
                        boxed().modifier(whole.background(Color::WHITE));
                    },
                );
            })
            .reduce_motion(true);
        });
    for _ in 0..12 {
        test.advance(Duration::from_millis(100));
        test.frame();
    }
    let pixels = test.read_pixels();
    let middle = (160 * 500 + 250) * 4;
    for (at, wanted) in wanted.get().into_iter().enumerate() {
        let off = f32::from(pixels[middle + at]) - wanted * 255.0;
        assert!(off.abs() <= 2.0, "{off} off");
    }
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

/// A program with an index of its own finds by it, says what it finds nothing by, and hears the keys the search has no
/// use for.
#[test]
fn quick_search_finds_by_a_programs_own_index() {
    let (heard, says) = notes();
    let mut room = Room::sized(900, 700, move || {
        let find = |query: String| {
            let names = ["Lamp", "Lantern"].into_iter();
            let found = names.filter(|name| name.contains(&query));
            found.map(|name| SearchItem::new(name, || {})).collect()
        };
        let says = says.clone();
        quick_search_by(find, || {})
            .query("La")
            .nothing(|query| format!("No {query}"))
            .on_preview_key(move |key: KeyEvent| {
                let f5 = key.is(NamedKey::F5);
                if f5 {
                    says("F5".into());
                }
                f5
            });
    });
    assert!(room.says("Lamp"));
    room.typed("n");
    assert!(!room.says("Lamp"));
    room.key(NamedKey::F5);
    room.typed("z");
    assert!(room.says("No Lanz"));
    assert_eq!(*heard.borrow(), ["F5"]);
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

/// Where a view is slow, whole words are typed between two frames: Enter runs what they find, never what the last frame
/// listed.
#[test]
fn quick_search_runs_what_is_typed_before_it_is_drawn() {
    let mut shown = searched(&["Extrude", "Export", "Fit to window"], &[]);
    shown.room.key(NamedKey::ArrowDown);
    shown.room.entered_at_once("fit");
    assert_eq!(*shown.heard.borrow(), ["closed", "Fit to window"]);
}

/// A program that holds the state opens it on one of its things, says which is chosen as a text is typed, and sets both
/// as its own search goes on.
#[test]
fn a_program_holds_what_quick_search_has_typed_and_chosen() {
    let (heard, says) = notes();
    let kept = Rc::new(RefCell::new(None));
    let keeps = kept.clone();
    let mut room = Room::sized(900, 700, move || {
        let state = SearchState::remember("", false, |query| if query == "3" { 2 } else { 0 });
        if keeps.borrow().is_none() {
            state.choose(30);
            *keeps.borrow_mut() = Some(state.clone());
        }
        let says = says.clone();
        let find = move |query: String| {
            let names = (0..40).map(|at| format!("Row {at}"));
            let found = names.filter(|name| name.contains(&query));
            found
                .map(|name| {
                    let (says, said) = (says.clone(), name.clone());
                    SearchItem::new(name, move || says(said.clone()))
                        .mark("f")
                        .icon_color(Color::RED)
                        .depth(1)
                        .matched(vec![0])
                })
                .collect()
        };
        quick_search_by(find, || {}).state(state);
    });
    let state = kept.borrow().clone().expect("a state");
    room.wait(100);
    assert!(room.says("Row 30"));
    room.typed("3");
    assert_eq!((state.query().as_str(), state.chosen()), ("3", 2));
    room.typed("9");
    room.key(NamedKey::Backspace);
    room.key(NamedKey::Backspace);
    state.choose(25);
    room.wait(100);
    assert!(room.says("Row 25"));
    room.typed("3");
    state.choose(1);
    room.key(NamedKey::Enter);
    assert_eq!(*heard.borrow(), ["Row 13"]);
}

/// The text it opens with, selected, is typed over.
#[test]
fn a_selected_text_is_typed_over() {
    let mut room = Room::sized(900, 700, || {
        let state = SearchState::remember("Lamp", true, |_| 0);
        quick_search_by(|_| Vec::new(), || {}).state(state);
    });
    room.typed("n");
    assert_eq!(room.typed_in().as_deref(), Some("n"));
}

/// Opened, typed in or stepped through under a mouse at rest, quick search keeps the row its keys chose; the mouse
/// chooses as it moves.
#[test]
fn a_resting_mouse_chooses_nothing_in_quick_search() {
    let open = Rc::new(RefCell::new(None));
    let kept = Rc::new(RefCell::new(None));
    let (opens, keeps) = (open.clone(), kept.clone());
    let mut room = Room::sized(900, 700, move || {
        let shown = remember(|| false);
        *opens.borrow_mut() = Some(shown);
        let state = SearchState::remember("", false, |_| 0);
        *keeps.borrow_mut() = Some(state.clone());
        if shown.get() {
            let find = |query: String| {
                let names = (0..40).map(|at| format!("Row {at}"));
                let found = names.filter(|name| name.contains(&query));
                found.map(|name| SearchItem::new(name, || {})).collect()
            };
            quick_search_by(find, || {}).state(state);
        }
    });
    let state = kept.borrow().clone().expect("a state");
    room.move_to(450.0, 300.0);
    open.borrow().expect("whether it is open").set(true);
    room.ui.frames(3);
    assert_eq!(state.chosen(), 0, "as it opens");
    room.typed("1");
    room.ui.frames(3);
    assert_eq!(state.chosen(), 0, "as a letter is typed");
    room.key(NamedKey::Backspace);
    for _ in 0..20 {
        room.key(NamedKey::ArrowDown);
    }
    room.ui.frames(3);
    assert_eq!(state.chosen(), 20, "as the list moves on under it");
    room.move_to(450.0, 301.0);
    room.move_to(450.0, 302.0);
    assert_ne!(state.chosen(), 20, "moved, it chooses the row it is on");
}
