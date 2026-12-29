//! What dialogs, quick search and the date picker do with the keys and presses they get.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use compost_components::CompostComponents;
use compost_ui::testing::UiTest;

use crate::{
    Day, Days, MenuEntry, MenuHeading, MenuItem, SearchItem, SearchState, SearchUse, Status,
    behind_popups, date_field, date_range_picker, dialog, dialog_frame, dialog_layer, ditto_theme,
    field,
    keycap::caps_of,
    kit::*,
    quick_search, quick_search_by,
    room::{Heard, Room, notes},
    search_menu, status_bubble, title_bar,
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
fn dialog_controls_are_full_size_except_for_settings() {
    let heights = Rc::new(RefCell::new(std::collections::BTreeMap::new()));
    let into = heights.clone();
    let measure = move |name: &'static str| {
        let into = into.clone();
        Modifier::new().on_layout_size_changed(move |size: PxSize| {
            into.borrow_mut().insert(name, size.height.0);
        })
    };
    let _room = Room::sized(900, 700, move || {
        field("main", |_| {}, "Page field").modifier(measure("page"));
        crate::chip("Ctrl", false, |_| {}).modifier(measure("modifier"));
        crate::search_field("", |_| {}, "Find a key").modifier(measure("filter"));
        let measure = measure.clone();
        dialog("Export", "Save", || {}, || {}).content(move || {
            field("part", |_| {}, "File name").modifier(measure("name"));
            crate::search_field("", |_| {}, "Find a file").modifier(measure("search"));
            crate::chip("Include notes", false, |_| {}).modifier(measure("chip"));
            crate::button_group(
                vec![crate::Choice::new(0, "One"), crate::Choice::new(1, "All")],
                0,
                |_| {},
            )
            .modifier(measure("choice"));
            let setting = measure.clone();
            crate::property_row("Scale", move || {
                field("1", |_| {}, "Scale factor").modifier(setting("value"));
            })
            .modifier(measure("property"));
            let setting = measure.clone();
            crate::property_row("Format", move || {
                crate::button_group(
                    vec![crate::Choice::new(0, "One"), crate::Choice::new(1, "All")],
                    0,
                    |_| {},
                )
                .modifier(setting("format"));
            });
            crate::switch_row("Use layers", true, |_| {}).modifier(measure("switch"));
        });
    });
    let heights = heights.borrow();
    for name in ["name", "search", "chip", "choice"] {
        assert_eq!(heights[name], 40, "{name}");
    }
    for name in [
        "page", "modifier", "filter", "property", "value", "format", "switch",
    ] {
        assert_eq!(heights[name], 32, "{name}");
    }
}

#[test]
fn a_touch_dialog_keeps_the_larger_field() {
    let height = Rc::new(Cell::new(0));
    let into = height.clone();
    let _room = Room::sized(480, 700, move || {
        let into = into.clone();
        ditto_theme(move || {
            let into = into.clone();
            dialog("Export", "Save", || {}, || {}).content(move || {
                let into = into.clone();
                field("part", |_| {}, "File name").modifier(
                    Modifier::new().on_layout_size_changed(move |size: PxSize| {
                        into.set(size.height.0);
                    }),
                );
            });
        })
        .touch(true)
        .reduce_motion(true);
    });
    assert_eq!(height.get(), 48);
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

#[test]
fn a_searched_menu_runs_what_is_found_and_clears_before_it_closes() {
    let (heard, says) = notes();
    let mut room = Room::sized(900, 700, move || {
        let (says, closes) = (says.clone(), says.clone());
        search_menu(
            "Find a node",
            move || closes("close".into()),
            Dp(300.0),
            move |typed: String| {
                let mut entries = vec![MenuEntry::Heading(
                    MenuHeading::new("Nodes").about("To add"),
                )];
                let typed = typed.to_lowercase();
                let all = ["Noise", "Oscillator", "Filter"].into_iter();
                entries.extend(all.filter(|name| name.to_lowercase().contains(&typed)).map(
                    |name| {
                        let says = says.clone();
                        MenuItem::new(name, move || says(name.to_owned())).into()
                    },
                ));
                entries
            },
        );
    });
    room.ui.frames(3);
    assert_eq!(room.typed_in().as_deref(), Some(""), "it has the keys");
    // Before it is drawn: Enter takes what is typed.
    room.entered_at_once("fil");
    assert_eq!(*heard.borrow(), ["close", "Filter"]);
    room.key(NamedKey::Escape);
    assert_eq!(heard.borrow().len(), 2);
    assert!(room.says("Noise"));
    room.key(NamedKey::ArrowDown);
    room.key(NamedKey::Enter);
    assert_eq!(heard.borrow().last().unwrap(), "Oscillator");
    room.key(NamedKey::Escape);
    assert_eq!(heard.borrow().last().unwrap(), "close");
}

#[test]
fn a_searched_menu_opens_with_its_first_entry_lit_but_not_its_submenu() {
    let (heard, says) = notes();
    let mut room = Room::sized(900, 700, move || {
        let says = says.clone();
        search_menu(
            "Find a node",
            || {},
            Dp(300.0),
            move |_: String| {
                let says = says.clone();
                let lerp = move || {
                    let says = says.clone();
                    vec![MenuItem::new("Lerp", move || says("Lerp".into())).into()]
                };
                vec![
                    MenuEntry::Heading(MenuHeading::new("Nodes")),
                    MenuItem::new("Gone", || {}).enabled(false).into(),
                    MenuItem::new("Maths", || {}).submenu(lerp).into(),
                    MenuItem::new("Noise", || {}).into(),
                ]
            },
        );
    });
    room.wait(1000);
    assert!(!room.says("Lerp"));
    room.key(NamedKey::Enter);
    room.key(NamedKey::Enter);
    assert_eq!(*heard.borrow(), ["Lerp"]);
}

#[test]
fn enter_in_a_field_keeps_what_is_typed_and_then_is_the_dialogs() {
    let (heard, says) = notes();
    let mut room = Room::sized(900, 700, move || {
        let (mains, sets) = (says.clone(), says.clone());
        dialog(
            "Rename branch",
            "Rename",
            move || mains("main".into()),
            || {},
        )
        .content(move || {
            let sets = sets.clone();
            field("old", sets, "Name");
        });
    });
    room.ui.frames(3);
    room.click_on("old");
    room.written_over("new");
    room.key(NamedKey::Enter);
    room.key(NamedKey::Enter);
    assert_eq!(*heard.borrow(), ["new", "main"]);
}

#[test]
fn a_shortcuts_text_is_the_caps_of_its_steps() {
    let steps = |text: &str| {
        let steps = caps_of(text).into_iter().map(|caps| caps.join("|"));
        steps.collect::<Vec<_>>().join(", ")
    };
    assert_eq!(steps("Ctrl+Shift+F"), "Ctrl|Shift|F");
    assert_eq!(steps("Ctrl E"), "Ctrl|E");
    assert_eq!(steps("⇧⌘F"), "⇧|⌘|F");
    assert_eq!(steps("Ctrl++"), "Ctrl|+");
    assert_eq!(steps("Ctrl+Num +"), "Ctrl|Num +");
    assert_eq!(steps("Shift+Page Up"), "Shift|Page Up");
    assert_eq!(steps("Ctrl+K Ctrl+S"), "Ctrl|K, Ctrl|S");
    assert_eq!(steps("Page Up"), "Page Up");
}

/// The box 600 wide and 80 down, its keys before what the thing is, and what it is in one column.
#[test]
fn quick_search_stands_under_the_windows_top_with_its_kinds_in_one_column() {
    let mut room = Room::sized(900, 700, || {
        let find = SearchItem::new("Find", || {})
            .kind("Command")
            .keys("Ctrl+F");
        let file = SearchItem::new("Find.kt", || {}).kind("File");
        quick_search(vec![find.detail("Code editor"), file], || {});
    });
    room.ui.frames(3);
    let field = room.around("Search commands and files");
    let middle = f64::midpoint(field.y0, field.y1);
    assert!((middle - (80.0 + 28.0)).abs() <= 1.0, "{field:?}");
    let kinds = ["Command", "File"].map(|kind| room.bounds(kind));
    assert!((kinds[0].x1 - kinds[1].x1).abs() <= 0.5, "{kinds:?}");
    let end = 150.0 + 600.0 - 8.0 - 12.0;
    assert!((kinds[0].x1 - end).abs() <= 1.0, "{kinds:?}");
}

#[test]
fn quick_search_shows_whole_what_its_keys_reach() {
    let mut room = Room::sized(900, 700, || {
        let row = |at: i32| SearchItem::new(format!("Row {}", 100 + at), || {});
        quick_search((0..40).map(row).collect(), || {});
    });
    room.ui.frames(3);
    let (first, field) = (
        room.bounds("Row 100"),
        room.around("Search commands and files"),
    );
    let tall = first.y1 - first.y0;
    // Ten rows of 44 stand under the field, and no more.
    let (down, up) = (NamedKey::ArrowDown, NamedKey::ArrowUp);
    let ways = (101..140).map(|row| (down, row));
    for (key, row) in ways.chain((100..139).rev().map(|row| (up, row))) {
        room.key(key);
        room.ui.frames(2);
        let at = room.bounds(&format!("Row {row}"));
        assert_eq!(at.y1 - at.y0, tall, "row {row}");
        assert!(at.y0 >= field.y1 && at.y1 <= 660.0, "row {row}: {at:?}");
    }
}

/// A title bar with a menu of three, open, that writes down which is lit and which is chosen.
fn opened_title_menu() -> (Room, Heard) {
    let (heard, says) = notes();
    let mut room = Room::of(move || {
        let says = says.clone();
        title_bar("ditto").menu(move || {
            let entries = ["Keymap", "Typing", "Device", "Firmware tools"].map(|name| {
                let (runs, lights) = (says.clone(), says.clone());
                MenuItem::new(name, move || runs(format!("run {name}")))
                    .on_lit(move || lights(name.to_owned()))
                    .into()
            });
            entries.to_vec()
        });
    });
    room.click_on("Menu");
    room.ui.frames(3);
    heard.borrow_mut().clear();
    (room, heard)
}

#[test]
fn a_letter_goes_to_the_entry_it_begins() {
    let (mut room, heard) = opened_title_menu();
    room.letter("t");
    room.key(NamedKey::Enter);
    assert_eq!(*heard.borrow(), ["Typing", "run Typing"]);
}

#[test]
fn the_mouse_takes_the_light_from_the_keys() {
    let (mut room, heard) = opened_title_menu();
    room.key(NamedKey::ArrowUp);
    let [x, y] = room.middle("Device");
    room.move_to(x, y);
    room.move_to(x + 3.0, y + 1.0);
    assert_eq!(heard.borrow()[..2], ["Firmware tools", "Device"]);
    room.key(NamedKey::Enter);
    assert_eq!(
        heard.borrow().last().map(String::as_str),
        Some("run Device")
    );
}
