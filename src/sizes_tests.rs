//! The one compact size, 32, in the places that have it, and a chip's sizes on a page, in a dialog and in a narrow window.

use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

use crate::{
    Crumb, DittoSizes, DocumentTab, MenuEntry, MenuSetting, TabSet, TableColumn, breadcrumbs, chip,
    dialog, dialog_row, ditto_page, ditto_sized, ditto_theme, field, icon_button, kit::*, menu,
    property_row, room::Room, table, tabs, tabular_list, title_bar,
};

/// How large the parts with a name are.
#[derive(Clone, Default)]
struct Sizes(Rc<RefCell<BTreeMap<&'static str, PxSize>>>);

impl Sizes {
    fn of(&self, name: &'static str) -> Modifier {
        let into = self.0.clone();
        Modifier::new().on_layout_size_changed(move |size: PxSize| {
            into.borrow_mut().insert(name, size);
        })
    }

    fn high(&self, name: &str) -> i32 {
        self.0.borrow()[name].height.0
    }

    fn wide(&self, name: &str) -> i32 {
        self.0.borrow()[name].width.0
    }
}

const CHIPS: [&str; 5] = ["Off", "On", "Icon", "Both", "Menu"];

fn chips(sizes: &Sizes) {
    let sizes = sizes.clone();
    row().children(move || {
        chip("Off", false, |_| {}).modifier(sizes.of("Off"));
        chip("On", true, |_| {}).modifier(sizes.of("On"));
        chip("Icon", false, |_| {})
            .modifier(sizes.of("Icon"))
            .icon(DittoIcons::WARNING);
        chip("Both", true, |_| {})
            .modifier(sizes.of("Both"))
            .icon(DittoIcons::WARNING);
        chip("Menu", false, |_| {})
            .modifier(sizes.of("Menu"))
            .opens_menu(true);
    });
}

/// Chips drawn in a place of theirs.
fn placed(place: impl Fn(&Sizes) + 'static, touch: bool) -> (Room, Sizes) {
    let (sizes, place) = (Sizes::default(), Rc::new(place));
    let into = sizes.clone();
    let mut room = Room::sized(1000, 700, move || {
        let (into, place) = (into.clone(), place.clone());
        ditto_theme(move || place(&into))
            .touch(touch)
            .reduce_motion(true);
    });
    room.ui.frames(2);
    (room, sizes)
}

/// How much wider the chip is than its word.
#[track_caller]
fn beside((room, sizes): &(Room, Sizes), name: &str, expected: f64) {
    let tree = room.ui.inspect_components();
    let word = (tree.matching_label(name))
        .filter_map(|node| node.bounds())
        .map(|bounds| bounds.width)
        .min_by(f32::total_cmp)
        .expect("a word");
    let more = f64::from(sizes.wide(name)) - f64::from(word);
    assert!((more - expected).abs() <= 1.0, "{name}: {more}");
}

#[test]
fn on_a_page_a_chip_is_materials() {
    let shown = placed(|sizes| ditto_page(|| chips(sizes)), false);
    for name in CHIPS {
        assert_eq!(shown.1.high(name), 32, "{name}");
    }
    beside(&shown, "Off", 16.0 + 16.0);
    // The icon, or the check in its place: 8 before it, 18 wide, 4 after it.
    for name in ["On", "Icon", "Both", "Menu"] {
        beside(&shown, name, 8.0 + 18.0 + 4.0 + 16.0);
    }
}

#[test]
fn a_compact_chip_and_one_by_touch_stay_as_they_were() {
    let shown = placed(chips, false);
    assert_eq!(shown.1.high("Off"), 32);
    beside(&shown, "Off", 20.0);
    beside(&shown, "On", 20.0 + 14.0 + 6.0);
    beside(&shown, "Both", 20.0 + 16.0 + 6.0);
    let shown = placed(|sizes| ditto_page(|| chips(sizes)), true);
    assert_eq!(shown.1.high("Off"), 40);
    beside(&shown, "Off", 32.0);
}

#[track_caller]
fn as_a_dialogs(shown: &(Room, Sizes)) {
    for name in CHIPS {
        assert_eq!(shown.1.high(name), 40, "{name}");
    }
    beside(shown, "Off", 20.0);
    beside(shown, "On", 20.0 + 14.0 + 6.0);
    beside(shown, "Both", 20.0 + 16.0 + 6.0);
}

fn in_a_dialog(sizes: &Sizes) {
    let sizes = sizes.clone();
    dialog("Import", "Import", || {}, || {})
        .width(Dp(700.0))
        .content(move || chips(&sizes));
}

#[test]
fn a_dialogs_own_chips_are_as_high_as_its_fields() {
    as_a_dialogs(&placed(in_a_dialog, false));
    // A dialog that is a window of a program's own.
    let own = |sizes: &Sizes| ditto_sized(DittoSizes::STANDARD, || chips(sizes));
    as_a_dialogs(&placed(own, false));
}

#[test]
fn a_dialog_opened_from_a_page_is_none_of_the_page() {
    as_a_dialogs(&placed(|sizes| ditto_page(|| in_a_dialog(sizes)), false));
    let compact = |sizes: &Sizes| ditto_page(|| ditto_sized(DittoSizes::COMPACT, || chips(sizes)));
    assert_eq!(placed(compact, false).1.high("Off"), 32);
}

#[test]
fn a_press_just_beside_the_pages_cross_removes() {
    let (heard, says) = crate::room::notes();
    let (mut room, sizes) = placed(
        move |sizes| {
            let (changes, removes) = (says.clone(), says.clone());
            ditto_page(|| {
                chip("panels", true, move |_| changes("changed".into()))
                    .modifier(sizes.of("chip"))
                    .on_remove(move || removes("removed".into()));
            });
        },
        false,
    );
    room.click(sizes.wide("chip") as f32 - 6.5, 16.0);
    room.click(20.0, 16.0);
    assert_eq!(*heard.borrow(), ["removed", "changed"]);
}

fn trees() -> (Vec<&'static str>, Vec<TableColumn<&'static str>>) {
    let wood = TableColumn::new("wood", "Wood", |wood: &&str| (*wood).to_owned());
    (vec!["Oak", "Elm"], vec![wood])
}

#[test]
fn rows_and_controls_are_32_high() {
    let (room, sizes) = placed(
        |sizes| {
            let sizes = sizes.clone();
            column().children(move || {
                field("Pine", |_| {}, "Name").modifier(sizes.of("field"));
                icon_button(DittoIcons::SEARCH, "Find", || {}).modifier(sizes.of("button"));
                breadcrumbs(vec![Crumb::new("parts", || {}), Crumb::new("bolt", || {})])
                    .modifier(sizes.of("path"))
                    .docked(true);
                title_bar("ditto").on_search(|| {});
                let place = |high: f64| Modifier::new().size(Dp(300.0), Dp(high));
                let (rows, columns) = trees();
                let none = std::collections::HashSet::new;
                tabular_list(rows, columns, |wood: &'static str| wood, none(), |_| {})
                    .modifier(place(200.0).then(sizes.of("list")));
                let (rows, columns) = (vec!["Ash", "Fir"], trees().1);
                table(rows, columns, |wood: &'static str| wood).modifier(place(200.0));
            });
        },
        false,
    );
    for name in ["field", "button", "path"] {
        assert_eq!(sizes.high(name), 32, "{name}");
    }
    let search = room.around("Search");
    assert_eq!(search.y1 - search.y0, 32.0);
    let middle = |name: &str| f64::from(room.middle(name)[1]);
    assert_eq!(middle("Elm") - middle("Oak"), 34.0);
    assert!((middle("Oak") - middle("Wood") - 32.0).abs() <= 0.5);
    assert_eq!(middle("Fir") - middle("Ash"), 32.0);
    let names = room.all("Wood");
    let under = names.last().unwrap().bounds().unwrap();
    let under = f64::midpoint(under.y0, under.y1);
    assert!((middle("Ash") - under - 32.0).abs() <= 0.5);
}

#[test]
fn settings_in_a_dialog_are_compact_but_not_its_own_fields() {
    let (_room, sizes) = placed(
        |sizes| {
            let sizes = sizes.clone();
            dialog("Export", "Export", || {}, || {}).content(move || {
                let (own, setting) = (sizes.of("own"), sizes.of("setting"));
                dialog_row("Name", move || {
                    field("bolt", |_| {}, "Name").modifier(own.clone());
                });
                property_row("Type", move || {
                    field("STL", |_| {}, "Type").modifier(setting.clone());
                });
            });
        },
        false,
    );
    assert_eq!([sizes.high("own"), sizes.high("setting")], [40, 32]);
}

#[test]
fn settings_in_a_menu_stand_apart() {
    let (room, sizes) = placed(
        |sizes| {
            let sizes = sizes.clone();
            menu(
                || {},
                move || -> Vec<MenuEntry> {
                    let setting = |name: &'static str| {
                        let place = sizes.of(name);
                        MenuSetting::new(name, move || {
                            field("1", |_| {}, format!("{name} field")).modifier(place.clone());
                        })
                    };
                    vec![setting("Radius").into(), setting("Strength").into()]
                },
            );
        },
        false,
    );
    assert_eq!(sizes.high("Radius"), 32);
    let top = |name: &str| room.bounds(name).y0;
    assert_eq!(top("Strength field") - top("Radius field"), 36.0);
}

#[test]
fn the_button_after_many_tabs_has_its_room() {
    for touch in [false, true] {
        let (room, _) = placed(
            |_| {
                boxed()
                    .modifier(Modifier::new().width(Dp(500.0)))
                    .children(|| {
                        let tab = |at: i32| {
                            let name = format!("Drawing number {at}");
                            DocumentTab::new(at.to_string(), name, DittoIcons::VIEW_IN_AR)
                        };
                        let many = (1..=12).map(tab).collect();
                        tabs(TabSet::new(many, Some("1"), |_| {}).on_add(|| {}));
                    });
            },
            touch,
        );
        let add = room.around("New tab");
        assert_eq!(add.x1 - add.x0, if touch { 48.0 } else { 32.0 });
        assert!(add.x1 <= 500.0, "{add:?}");
    }
}
