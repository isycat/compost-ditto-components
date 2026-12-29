//! Pages of settings: the pages under others, what is picked on one, lists in columns, and scrolling all of it by the middle button.

use compost_ui::{MOUSE_POINTER_ID, PxPosition};

use crate::{
    ListItem, MenuItem, Part, SearchItem, Setting, SettingsAside, SettingsPage, SettingsSection,
    as_setting_wide, axis_field, button, checkbox, field, item_list,
    item_list::column_starts,
    kit::*,
    menu::menu_body,
    panel, preferences, property_row,
    quick_search::quick_search_box,
    room::{Kept, Room, notes},
    scroll_column, section, settings_page_body, start_page, switch, switch_row,
};

fn page_with(key: &str, sections: Vec<SettingsSection>) -> SettingsPage {
    SettingsPage::new(key, key, DittoIcons::TUNE, sections)
}

fn page(key: &str) -> SettingsPage {
    let setting = Setting::new(format!("Setting of {key}"), || {});
    page_with(key, vec![SettingsSection::new("", vec![setting])])
}

/// Nothing but a place of this height, as wide as it may be.
fn stands(name: &str, high: f64) {
    let named = SemanticsArgs::labelled(name);
    let fills = Modifier::new().fill_max_width().height(Dp(high));
    boxed().modifier(fills.semantics(named));
}

#[test]
fn pages_under_a_page_show_only_while_it_or_one_of_them_is_open() {
    let open = Kept::new();
    let keeps = open.clone();
    let mut room = Room::sized(1000, 700, move || {
        let open = keeps.here("General".to_owned());
        let code = page("Code").pages(vec![page("Kotlin"), page("Rust")]);
        let pages = vec![page("General"), code, page("Files")];
        preferences(pages, open.get(), move |key| open.set(key));
    });
    assert!(!room.says("Kotlin"));
    room.click_on("Code");
    assert!(room.says("Rust"));
    room.click_on("Kotlin");
    assert_eq!(open.get(), "Kotlin");
    assert!(room.says("Rust"));
    room.click_on("Files");
    assert!(!room.says("Rust"));
    // From elsewhere, as by a command.
    open.set(&mut room, "Rust".to_owned());
    assert!(room.says("Kotlin"));
    open.set(&mut room, "Files".to_owned());
    room.click_on("Search settings");
    room.typed("of Kotlin");
    assert!(room.says("Setting of Kotlin"));
}

#[test]
fn the_middle_button_scrolls_the_list_of_pages_and_a_page() {
    let mut room = Room::unclipped(1000, 700, || {
        let setting = |at: i32| {
            Setting::new(format!("Setting {at}"), move || {
                switch(false, |_| {}, format!("Switch {at}"));
            })
        };
        let long = SettingsSection::new("", (0..60).map(setting).collect());
        let mut pages = vec![page_with("Page 0", vec![long])];
        pages.extend((1..=40).map(|at| page(&format!("Page {at}"))));
        preferences(pages, "Page 0", |_| {});
    });
    assert!(
        room.pulled("Page 20", [100.0, 200.0], 120.0) > 40.0,
        "the list"
    );
    let on_a_name = room.pulled("Setting 20", [300.0, 200.0], 120.0);
    assert!(on_a_name > 40.0, "a page, on a setting's name");
    let beside = room.pulled("Setting 20", [960.0, 200.0], 120.0);
    assert!(beside > 40.0, "a page, beside its column");
}

#[test]
fn the_middle_button_scrolls_a_list_under_six_hundred_wide() {
    let mut room = Room::sized(390, 700, || {
        let pages = (0..40).map(|at| page(&format!("Page {at}"))).collect();
        preferences(pages, "Page 0", |_| {});
    });
    assert!(room.pulled("Page 20", [200.0, 300.0], 120.0) > 40.0);
}

#[test]
fn the_middle_button_scrolls_menus_search_start_pages_and_columns() {
    for each in 0..5 {
        let (heard, says) = notes();
        let mut room = Room::sized(1000, 700, move || {
            let names = |many: i32| (0..many).map(|at| format!("Row {at}"));
            let says = says.clone();
            let ran = move |name: &str| {
                let (says, name) = (says.clone(), name.to_owned());
                move || says(name.clone())
            };
            let rows = |many| {
                let item = |name: String| MenuItem::new(name.clone(), ran(&name)).into();
                names(many).map(item).collect()
            };
            let texts = || {
                for at in 0..80 {
                    text(format!("Row {at}"));
                }
            };
            match each {
                0 => {
                    menu_body(rows(50), || {}).most(10);
                }
                1 => {
                    menu_body(rows(80), || {}).most(10);
                }
                2 => {
                    let items: Vec<_> = names(80)
                        .map(|name| SearchItem::new(name.clone(), ran(&name)))
                        .collect();
                    quick_search_box(move |_: String| items.clone(), || {}, "Search".to_owned());
                }
                3 => {
                    let place = Modifier::new().height(Dp(300.0)).fill_max_width();
                    scroll_column(texts).modifier(place);
                }
                _ => {
                    start_page("App", "", DittoIcons::TUNE, vec![], vec![], vec![]).below(texts);
                }
            }
        });
        let across = if each == 4 { 700.0 } else { 100.0 };
        let went = room.pulled("Row 9", [across, 150.0], 60.0);
        assert!(went > 10.0, "{each}: {went}");
        assert!(heard.borrow().is_empty(), "a middle press runs nothing");
    }
}

#[test]
fn what_is_picked_on_a_page_is_set_beside_it_until_a_press_elsewhere() {
    let (picked, fog, on) = (
        Kept::<Option<&'static str>>::new(),
        Kept::new(),
        Kept::new(),
    );
    let keeps = (picked.clone(), fog.clone(), on.clone());
    let (heard, says) = notes();
    let mut room = Room::sized(1000, 700, move || {
        let picked = keeps.0.here(None);
        let (fog, on) = (keeps.1.here(false), keeps.2.here(true));
        let (switches, closes, opens) = (says.clone(), says.clone(), says.clone());
        let rules = SettingsSection::new("Rules", vec![]).more(move || {
            let says = switches.clone();
            // So narrow that what is set beside it covers none of its switches.
            boxed()
                .modifier(Modifier::new().width(Dp(400.0)))
                .children(move || {
                    let says = says.clone();
                    let items = vec![
                        ListItem::new("a", "First rule").on(true),
                        ListItem::new("b", "Second rule").on(on.get()),
                    ];
                    item_list(items, picked.get(), move |to| picked.set(to)).on_switch(
                        move |(key, to)| {
                            if key == "b" {
                                on.set(to);
                            } else {
                                says(format!("switched {key}"));
                            }
                        },
                    );
                });
        });
        let look = Setting::new("Fog", move || {
            switch(fog.get(), move |to| fog.set(to), "Fog on");
        });
        let aside = picked.get().map(|key| {
            let says = closes.clone();
            let close = move || {
                says("closed".to_owned());
                picked.set(None);
            };
            SettingsAside::new(format!("Settings of {key}"), close, || {
                property_row("Width", || {
                    field("", |_| {}, "Its width");
                });
            })
        });
        let sections = vec![rules, SettingsSection::new("Look", vec![look])];
        let first = page_with("Page of rules", sections).aside(aside);
        preferences(vec![first, page("Files")], "Page of rules", move |key| {
            opens(format!("opened {key}"));
        });
    });
    let stand = |room: &Room| ["Fog", "First rule"].map(|name| room.bounds(name));
    let stood = stand(&room);
    room.click_on("First rule");
    // Its words end 8 inside the field, and the field 12 inside the panel.
    assert_eq!(
        room.bounds("Its width").x1 + 20.0,
        1000.0,
        "flush at the right"
    );
    assert_eq!(stood, stand(&room), "the page stays");
    // What the pick opened belongs to it.
    room.click_on("Its width");
    assert!(room.says("Settings of a"));
    // Another takes its place, with nothing closed between.
    room.click_on("Second rule");
    assert!(room.says("Settings of b"));
    assert!(heard.borrow().is_empty());
    // Its own switch leaves it, another's is a press elsewhere, and still switches.
    let switch_of = |room: &Room, name: &str| {
        let switch = (room.all(name).into_iter())
            .filter_map(|node| node.bounds())
            .max_by(|one, other| one.x0.total_cmp(&other.x0))
            .expect("a switch");
        let middle = [
            f64::midpoint(switch.x0, switch.x1),
            f64::midpoint(switch.y0, switch.y1),
        ];
        middle.map(|at| at as f32)
    };
    let [x, y] = switch_of(&room, "Second rule");
    room.click(x, y);
    assert_eq!((picked.get(), on.get()), (Some("b"), false));
    let [x, y] = switch_of(&room, "First rule");
    room.click(x, y);
    assert_eq!(picked.get(), None);
    assert_eq!(*heard.borrow(), ["closed", "switched a"]);
    heard.borrow_mut().clear();

    picked.set(&mut room, Some("a"));
    room.click_on("Fog on");
    assert_eq!((picked.get(), fog.get()), (None, true));
    picked.set(&mut room, Some("a"));
    room.click(400.0, 650.0);
    assert_eq!(picked.get(), None, "empty space");
    room.click_on("First rule");
    room.click_on("First rule");
    assert_eq!(picked.get(), None, "pressed again");
    room.click_on("First rule");
    room.key(NamedKey::Escape);
    assert_eq!(picked.get(), None, "Escape");
    picked.set(&mut room, Some("a"));
    heard.borrow_mut().clear();
    room.click_on("Files");
    assert_eq!(*heard.borrow(), ["closed", "opened Files"]);
}

#[test]
fn under_six_hundred_wide_what_is_picked_takes_the_pages_place() {
    let picked = Kept::new();
    let keeps = picked.clone();
    let mut room = Room::sized(390, 700, move || {
        let picked = keeps.here(true);
        let sections = vec![SettingsSection::new("", vec![Setting::new("Fog", || {})])];
        let aside = (picked.get()).then(|| {
            SettingsAside::new(
                "Rule",
                move || picked.set(false),
                || {
                    text("Width");
                },
            )
        });
        let page = page_with("Rules", sections).aside(aside);
        preferences(vec![page], "Rules", |_| {}).listed(false);
    });
    assert!(room.says("Width") && !room.says("Fog"));
    room.click_on("Back");
    assert!(room.says("Fog"));
}

#[test]
fn a_list_stands_in_as_many_equal_columns_as_fit() {
    assert_eq!(column_starts(7, 3), [0, 3, 5]);
    let shown = |wide: f64, about: &'static str, moves: bool| {
        Room::sized(1000, 700, move || {
            boxed()
                .modifier(Modifier::new().width(Dp(wide)))
                .children(move || {
                    let item = |at| ListItem::new(at, format!("Item {at}")).about(about);
                    let list = item_list((0..7).map(item).collect(), None::<i32>, |_| {});
                    if moves {
                        list.on_move(|_| {});
                    }
                });
        })
    };
    let columns = |room: &Room| {
        let mut lefts: Vec<_> = (0..7)
            .map(|at| room.bounds(&format!("Item {at}")).x0 as i32)
            .collect();
        lefts.sort_unstable();
        lefts.dedup();
        lefts.len()
    };
    let two = shown(600.0, "", false);
    assert_eq!(columns(&two), 2);
    let (first, fifth) = (two.bounds("Item 0"), two.bounds("Item 4"));
    assert_eq!(first.y0, fifth.y0, "down, then across");
    assert_eq!(fifth.x0 - first.x0, 308.0, "16 apart");
    assert_eq!(columns(&shown(632.0, "", false)), 3);
    assert_eq!(
        columns(&shown(632.0, "More", false)),
        1,
        "two lines need 320"
    );
    assert_eq!(columns(&shown(656.0, "More", false)), 2);
    assert_eq!(
        columns(&shown(656.0, "More", true)),
        1,
        "one that is put in order"
    );
}

#[test]
fn a_chosen_row_keeps_its_icon_and_has_its_check_before_its_keys() {
    let room = Room::sized(1000, 700, || {
        let bug = MenuItem::new("Bug", || {}).keys("Ctrl+B").checked(true);
        let task = MenuItem::new("Task", || {}).keys("Ctrl+T").detail("3");
        let idea = MenuItem::new("Idea", || {});
        menu_body(
            vec![bug.detail("12").into(), task.into(), idea.into()],
            || {},
        );
    });
    // The words themselves stand after what holds the row, which is as wide as the menu.
    let at = |words: &str| {
        let named = room.all(words).into_iter().filter_map(|node| node.bounds());
        named
            .min_by(|one, other| (one.x1 - one.x0).total_cmp(&(other.x1 - other.x0)))
            .unwrap_or_else(|| panic!("no {words}"))
    };
    let bug = at("Bug");
    assert_eq!(at("Task").x0, bug.x0, "no room for a check at the left");
    assert_eq!(at("Idea").x0, bug.x0);
    assert_eq!(
        at("12").x0 - bug.x1,
        8.0,
        "the count straight after the name"
    );
    assert_eq!(at("Ctrl+B").x1, at("Ctrl+T").x1, "the keys in line");
}

#[test]
fn a_first_heading_stands_as_high_with_an_action_as_without() {
    let top = |acts: bool| {
        let room = Room::sized(1000, 700, move || {
            let mut section = SettingsSection::new("Targets", vec![Setting::new("Name", || {})]);
            if acts {
                section = section.action(|| {
                    button("Add", || {});
                });
            }
            settings_page_body(page_with("A page", vec![section]));
        });
        assert_eq!(room.says("Add"), acts);
        room.bounds("Targets").y0
    };
    assert_eq!(top(false), top(true));
}

#[test]
fn a_value_taken_from_elsewhere_says_whose_it_goes_back_to() {
    let back = Kept::new();
    let keeps = back.clone();
    let (heard, says) = notes();
    let mut room = Room::sized(1000, 700, move || {
        let (back, says) = (keeps.here("Back to the project’s"), says.clone());
        property_row("Frame rate", || {})
            .changed("30 fps")
            .back(back.get())
            .on_back(move || says("back".to_owned()));
    });
    room.click_on("Back to the project’s: 30 fps");
    assert_eq!(*heard.borrow(), ["back"]);
    back.set(&mut room, "");
    assert!(room.says("Back to the default: 30 fps"));
}

/// In a panel's part that folds too, in a row that is pressed whole, and on a page.
#[test]
fn the_name_of_a_changed_value_stays_in_place() {
    let places = |changed: Option<String>| {
        let room = Room::sized(1000, 700, move || {
            let changed = changed.clone();
            let rows = move || {
                let changed = changed.clone();
                property_row("Clearance", || {}).changed_optional(changed.clone());
                switch_row("Shadows", true, |_| {}).changed_optional(changed.clone());
                let part = || Part::new(0.0, |_| {});
                axis_field("Place", part(), part(), part()).changed_optional(changed.clone());
                property_row("On a page", || {})
                    .changed_optional(changed)
                    .on_page(true);
            };
            panel("Bolt", move || {
                section("Size", rows.clone());
            })
            .modifier(Modifier::new().width(Dp(300.0)));
        });
        ["Clearance", "Shadows", "Place", "On a page"].map(|name| {
            let at = room.bounds(name);
            (at.x0, at.y0)
        })
    };
    assert_eq!(places(None), places(Some("0.1 mm".to_owned())));
}

#[test]
fn under_six_hundred_wide_the_list_of_preferences_comes_first() {
    let open = Kept::new();
    let keeps = open.clone();
    let (heard, says) = notes();
    let mut room = Room::sized(390, 700, move || {
        let open = keeps.here("General".to_owned());
        let page = |key: &'static str| {
            let says = says.clone();
            let fog = Setting::new(format!("Fog of {key}"), || {
                switch(false, |_| {}, "Fog");
            });
            let path = Setting::new(format!("Path of {key}"), || {
                field("", |_| {}, "Path").modifier(as_setting_wide(Modifier::new()));
            });
            let section = SettingsSection::new(format!("Section of {key}"), vec![fog, path]);
            page_with(key, vec![section])
                .on_reset(move || says(format!("reset {key}")))
                .changed(true)
        };
        let pages = ["General", "Look", "Code"].map(page).to_vec();
        preferences(pages, open.get(), move |key| open.set(key));
    });
    assert!(!room.says("Fog of General"));
    room.click_on("Look");
    assert_eq!(open.get(), "Look");
    assert!(!room.says("Code"));
    let (name, switch) = (room.bounds("Fog of Look"), room.bounds("Fog"));
    let ends = switch.x0 > name.x1 && switch.y0 < name.y1;
    assert!(ends, "a switch ends its name's line: {name:?}, {switch:?}");
    let (path, over) = (room.bounds("Path"), room.bounds("Path of Look"));
    let below = path.y0 >= over.y1 && path.x1 + 8.0 == switch.x1;
    assert!(below, "a field has the width below its name: {path:?}");
    room.click_on("Restore defaults");
    assert_eq!(*heard.borrow(), ["reset Look"]);
    room.click_on("Back");
    assert!(room.says("Code"));
    // Asked for from elsewhere, a page shows at once.
    open.set(&mut room, "Code".to_owned());
    assert!(room.says("Fog of Code"));
}

/// Under the last row at the column's left, at the end of what scrolls, and only while there is something to put back.
#[test]
fn what_puts_a_page_back_stands_at_its_end() {
    for (wide, high) in [(1000, 32.0), (500, 48.0)] {
        let changed = Kept::new();
        let (keeps, (heard, says)) = (changed.clone(), notes());
        let mut room = Room::unclipped(wide, 700, move || {
            let (changed, says) = (keeps.here(true), says.clone());
            let fog = Setting::new("Fog", || stands("first", 3000.0));
            let grid = Setting::new("Grid", || stands("last", 32.0));
            let sections = vec![
                SettingsSection::new("", vec![fog]),
                SettingsSection::new("Shading", vec![grid]),
            ];
            let page = page_with("View", sections)
                .on_reset(move || says("reset".to_owned()))
                .changed(changed.get());
            preferences(vec![page], "View", |_| {}).listed(false);
        });
        let button = room.around("Restore defaults");
        let (name, last) = (room.bounds("Grid"), room.bounds("last"));
        // The icon stands 14 inside the button.
        assert_eq!([button.y0, button.x0], [last.y1 + 16.0, name.x0 - 14.0]);
        assert_eq!(button.y1 - button.y0, high);
        assert!(button.y0 > 700.0, "out of sight");
        let middle = PxPosition::from_f32_xy(wide as f32 * 0.7, 350.0);
        for _ in 0..4 {
            (room.ui).pointer_scroll(MOUSE_POINTER_ID, middle, 0.0, -5000.0);
            room.ui.frames(4);
        }
        room.click_on("Restore defaults");
        assert_eq!(*heard.borrow(), ["reset"]);
        changed.set(&mut room, false);
        assert!(!room.says("Restore defaults"));
    }
}

#[test]
fn a_switch_lines_up_with_the_text_of_fields() {
    let room = Room::sized(1000, 700, || {
        let rows = vec![
            Setting::new("Path", || {
                field("", |_| {}, "A path");
            }),
            Setting::new("Fog", || {
                switch(true, |_| {}, "Fog on");
            }),
            Setting::new("Grid", || {
                checkbox(true, |_| {}, "Grid on");
            }),
            Setting::new("Detail", || {
                field("", |_| {}, "A detail").modifier(Modifier::new().width(Dp(100.0)));
                switch(true, |_| {}, "Detail on");
            }),
        ];
        preferences(
            vec![page_with("View", vec![SettingsSection::new("", rows)])],
            "View",
            |_| {},
        );
    });
    // Where its words begin: 8 inside the field.
    let edge = room.bounds("A path").x0;
    let beside = ["Fog on", "Grid on", "Detail on"].map(|name| room.bounds(name).x0 - edge);
    assert_eq!(beside, [0.0, 0.0, 98.0]);
}

#[test]
fn a_sections_note_stands_between_its_heading_and_its_settings() {
    let room = Room::sized(1000, 700, || {
        let buttons = SettingsSection::new("Buttons", vec![Setting::new("Menu", || {})])
            .note("Press one to set it.")
            .more(|| {
                text("More of them");
            });
        let page = page_with(
            "Mouse",
            vec![buttons, SettingsSection::new("Speed", vec![])],
        );
        preferences(vec![page], "Mouse", |_| {});
    });
    let headings = room
        .all("Buttons")
        .into_iter()
        .filter_map(|node| node.bounds());
    let heading = headings
        .max_by(|one, other| one.x0.total_cmp(&other.x0))
        .unwrap();
    let parts = ["Press one to set it.", "Menu", "More of them"].map(|name| room.bounds(name));
    assert_eq!(heading.x0, parts[0].x0);
    let down = [heading, parts[0], parts[1], parts[2]];
    assert!(
        down.windows(2).all(|two| two[0].y1 <= two[1].y0),
        "{down:?}"
    );
}

#[test]
fn a_pages_column_is_640_wide_and_that_of_commands_760() {
    let wide = |commands: bool| {
        let room = Room::sized(1000, 700, move || {
            let fog = Setting::new("Fog", || {}).row(|_| stands("row", 28.0));
            let mut page = page_with("View", vec![SettingsSection::new("Look", vec![fog])]);
            if commands {
                page = page.top(|_| {
                    text("Keys by");
                });
            }
            settings_page_body(page);
        });
        let row = room.bounds("row");
        row.x1 - row.x0
    };
    assert_eq!([wide(false), wide(true)], [640.0, 760.0]);
}
