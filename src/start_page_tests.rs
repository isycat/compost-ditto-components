//! The form of a start page, its columns and its pictures.

use compost_ui::{MOUSE_POINTER_ID, PxPosition};

use crate::{
    DittoIcons, Preset, PresetGroup, RecentDocument, StartAction, field,
    kit::*,
    picture_tile, property_row,
    room::{Kept, Room, notes},
    start_form, start_page,
};

#[test]
fn a_start_page_asks_for_something_new_above_what_is_recent() {
    let (heard, says) = notes();
    let mut room = Room::sized(1000, 700, move || {
        let name = remember(String::new);
        let hears = |what: &'static str| {
            let says = says.clone();
            move || says(what.to_owned())
        };
        let recent = vec![
            RecentDocument::new("Valley", "/work/Valley", hears("open")),
            RecentDocument::new("Test level", "/old/test", hears("open lost"))
                .missing(hears("find"))
                .on_remove(hears("remove")),
        ];
        let race = || {
            text("a real race");
        };
        let examples = PresetGroup {
            name: "Examples".into(),
            presets: vec![Preset::pictured("Racing", race, hears("race"))],
        };
        let (makes, cancels) = (says.clone(), says.clone());
        start_page(
            "ditto",
            "",
            DittoIcons::HOME,
            vec![],
            recent,
            vec![examples],
        )
        .form(move || {
            let (makes, cancels) = (makes.clone(), cancels.clone());
            let go = move || makes(format!("make {}", name.get()));
            start_form(
                "New project",
                "Create project",
                go,
                move || cancels("cancel".into()),
                move || {
                    property_row("Name", move || {
                        field(name.get(), move |to| name.set(to), "Its name").live(true);
                    });
                },
            )
            .ready(!name.get().is_empty());
        });
    });
    assert!(room.bounds("New project").y1 < room.bounds("Valley").y0);
    room.click_on("Its name");
    room.typed("m");
    room.key(NamedKey::Enter);
    assert!(room.says("Missing: /old/test"));
    for words in ["Test level", "Find it", "Remove", "a real race", "Cancel"] {
        room.click_on(words);
    }
    assert_eq!(
        *heard.borrow(),
        ["make m", "find", "remove", "race", "cancel"]
    );
}

#[test]
fn a_narrow_start_page_is_one_column_and_a_wide_one_two() {
    let shown = |wide: u32| {
        let room = Room::sized(wide, 500, || {
            let new = StartAction::new("New project", "", DittoIcons::ADD, || {});
            let recent = vec![RecentDocument::new("Valley", "/work/Valley", || {})];
            start_page("ditto", "", DittoIcons::HOME, vec![new], recent, vec![]);
        });
        (room.around("New project"), room.bounds("Recent"))
    };
    let (action, heading) = shown(600);
    assert!(heading.y0 > action.y1, "{heading:?} under {action:?}");
    assert_eq!(action.x0, heading.x0);
    let (action, heading) = shown(1000);
    assert!(heading.x0 > action.x1);
}

#[test]
fn a_preset_is_pressed_by_its_name_too() {
    let (heard, says) = notes();
    let mut room = Room::of(move || {
        let says = says.clone();
        picture_tile(
            "Laser",
            move || says("laser".into()),
            || {
                text("a wave");
            },
        )
        .line("A saw");
    });
    for words in ["Laser", "A saw", "a wave"] {
        room.click_on(words);
    }
    assert_eq!(*heard.borrow(), ["laser"; 3]);
}

#[test]
fn a_start_page_scrolls_to_its_form_as_that_comes() {
    for wide in [1000, 600] {
        let asks = Kept::new();
        let keeps = asks.clone();
        let mut room = Room::unclipped(wide, 500, move || {
            let asks = keeps.here(false);
            let recent =
                |at| RecentDocument::new(format!("Project {at}"), format!("/work/{at}"), || {});
            let page = start_page(
                "ditto",
                "",
                DittoIcons::HOME,
                vec![],
                (0..40).map(recent).collect(),
                vec![],
            );
            if asks.get() {
                page.form(|| {
                    start_form(
                        "New project",
                        "Create project",
                        || {},
                        || {},
                        || {
                            property_row("Name", || {
                                field("", |_| {}, "Its name");
                            });
                        },
                    );
                });
            }
        });
        let middle = PxPosition::from_f32_xy(wide as f32 * 0.7, 250.0);
        room.ui
            .pointer_scroll(MOUSE_POINTER_ID, middle, 0.0, -4000.0);
        room.ui.frames(4);
        assert!(room.bounds("Recent").y1 < 0.0, "scrolled down at {wide}");
        asks.set(&mut room, true);
        room.ui.frames(10);
        let form = room.bounds("New project");
        assert!(form.y0 >= 0.0 && form.y1 < 200.0, "{form:?} at {wide}");
    }
}
