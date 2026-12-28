//! Naming, dragging and picking the rows of trees, nested lists and lists of pieces.

use std::{collections::HashSet, rc::Rc};

use compost_ui::{PressKeyEventType, winit::keyboard::ModifiersState};

use crate::{
    ListItem, MenuEntry, MenuItem, Moved, NestedItem, Shared, Takes, Thing, TreeItem, carriable,
    context_menu, item_list, item_list_of_many,
    kit::*,
    nested_list,
    room::{Heard, Kept, Room, notes},
    section, tree,
};

type Keys = HashSet<&'static str>;

fn items() -> Vec<TreeItem<&'static str>> {
    vec![
        TreeItem::new("a", "Alpha").open(true),
        TreeItem::new("b", "Beta").level(1),
        TreeItem::new("c", "Gamma").level(1).open(false),
        TreeItem::new("d", "Delta"),
    ]
}

fn drop_of(moved: &Moved<&'static str>) -> String {
    let rows = moved.rows.join(" ");
    format!("{rows} {:?} {}", moved.to.side, moved.to.at)
}

/// A tree whose chosen rows a test sees.
fn a_tree(first: &[&'static str]) -> (Room, Kept<Keys>, Heard) {
    let (kept, (heard, says)) = (Kept::new(), notes());
    let (keeps, first): (_, Keys) = (kept.clone(), first.iter().copied().collect());
    let room = Room::of(move || {
        let chosen = keeps.here(first.clone());
        let says = says.clone();
        tree(items(), chosen.get(), move |now| chosen.set(now))
            .on_move(move |moved| says(drop_of(&moved)));
    });
    (room, kept, heard)
}

#[test]
fn a_name_begun_by_two_presses_keeps_the_keyboard() {
    let (naming, chosen, (heard, says)) = (Kept::new(), Kept::<Keys>::new(), notes());
    let (names, chooses) = (naming.clone(), chosen.clone());
    let mut room = Room::of(move || {
        let (naming, chosen) = (names.here(None), chooses.here(HashSet::new()));
        let says = says.clone();
        tree(items(), chosen.get(), move |now| chosen.set(now))
            .on_enter(move |key| naming.set(Some(key)))
            .on_rename(move |(key, name)| says(format!("{key}={name}")))
            .on_naming(move |next| naming.set(next))
            .naming_optional(naming.get().map(Shared::Same))
            .on_move(|_| {});
    });
    let [x, y] = room.middle("Beta");
    room.double_click(x, y);
    room.ui.frames(3);
    assert_eq!(naming.get(), Some("b"));
    assert!(room.typed_in().is_some());
    room.written_over("Iota");
    // A press on another row keeps it, and is that row's.
    room.click_on("Delta");
    room.ui.frames(2);
    assert_eq!(*heard.borrow(), ["b=Iota"]);
    assert_eq!(naming.get(), None);
    assert_eq!(chosen.get(), HashSet::from(["d"]));
}

#[test]
fn the_keys_go_on_from_what_was_chosen_elsewhere() {
    let (mut room, chosen, _) = a_tree(&[]);
    room.click_on("Alpha");
    chosen.set(&mut room, HashSet::from(["c"]));
    room.holding(ModifiersState::SHIFT, |room| room.key(NamedKey::ArrowDown));
    assert_eq!(chosen.get(), HashSet::from(["c", "d"]));
    chosen.set(&mut room, HashSet::from(["b"]));
    room.key(NamedKey::ArrowDown);
    assert_eq!(chosen.get(), HashSet::from(["c"]));
}

/// Rows are 32 high and 1 apart.
#[test]
fn without_an_order_the_whole_row_takes_in() {
    let (heard, says) = notes();
    let mut room = Room::of(move || {
        let says = says.clone();
        tree(items(), HashSet::new(), |_| {})
            .ordered(false)
            .on_move(move |moved| says(drop_of(&moved)));
    });
    room.drag([100.0, 115.0], [100.0, 35.0]);
    assert_eq!(*heard.borrow(), ["d Into b"]);
    room.drag([100.0, 115.0], [100.0, 63.0]);
    assert_eq!(*heard.borrow(), ["d Into b", "d Into b"]);
}

#[test]
fn several_rows_dragged_stay_chosen() {
    let (mut room, chosen, heard) = a_tree(&["b", "c"]);
    room.drag([100.0, 49.0], [100.0, 127.0]);
    assert_eq!(*heard.borrow(), ["b c After d"]);
    assert_eq!(chosen.get(), HashSet::from(["b", "c"]));
    room.click_on("Beta");
    assert_eq!(chosen.get(), HashSet::from(["b"]));
}

#[test]
fn several_pieces_are_chosen_and_unfolded_by_their_arrows() {
    let (chosen, (heard, says)) = (Kept::<Keys>::new(), notes());
    let keeps = chosen.clone();
    let mut room = Room::of(move || {
        let chosen = keeps.here(HashSet::new());
        let items = vec![
            ListItem::new("a", "Alpha").open(false),
            ListItem::new("b", "Beta"),
            ListItem::new("c", "Gamma"),
        ];
        let says = says.clone();
        let now: Vec<_> = (["a", "b", "c"].into_iter())
            .filter(|key| chosen.with(|chosen| chosen.contains(key)))
            .collect();
        item_list_of_many(items, now, move |now: Vec<&'static str>| {
            chosen.set(now.into_iter().collect());
        })
        .on_open(move |(key, open)| says(format!("{key} {open}")));
    });
    room.click_on("Alpha");
    room.holding(ModifiersState::CONTROL, |room| room.click_on("Gamma"));
    assert_eq!(chosen.get(), HashSet::from(["a", "c"]));
    room.click_on("Unfold Alpha");
    assert_eq!(*heard.borrow(), ["a true"]);
    assert_eq!(chosen.get(), HashSet::from(["a", "c"]));
}

#[test]
fn a_row_is_dragged_from_one_list_into_another_and_an_element_too() {
    let (heard, says) = notes();
    let mut room = Room::of(move || {
        let (own, taken) = (says.clone(), says.clone());
        column().children(move || {
            let (own, taken) = (own.clone(), taken.clone());
            nested_list(
                vec![NestedItem::new("m", "Module", 0)],
                Shared::Mixed,
                |_| {},
            )
            .on_move(move |moved| own(format!("own {}", drop_of(&moved))));
            let takes = Takes::<&'static str>::new(move |(thing, to, _)| {
                let what = match (
                    thing.get::<&'static str>(),
                    thing.get::<Vec<&'static str>>(),
                ) {
                    (Some(tile), _) => (*tile).to_owned(),
                    (_, Some(rows)) => format!("[{}]", rows.join(" ")),
                    _ => "?".to_owned(),
                };
                taken(format!("{what} {:?} {}", to.side, to.at));
            });
            let items = vec![
                NestedItem::new("a", "Alpha", 0),
                NestedItem::new("b", "Beta", 0),
            ];
            nested_list(items, Shared::Mixed, |_| {}).takes(takes);
            carriable(
                Thing::new("tile"),
                || {
                    text("Face");
                },
                || {
                    text("Tile");
                },
            );
        });
    });
    // The rows are 32 high and 2 apart: Module at 0, Alpha at 32, Beta at 66, and the tile at 98.
    room.drag([100.0, 16.0], [100.0, 34.0]);
    assert_eq!(*heard.borrow(), ["[m] Before a"]);
    room.drag([10.0, 107.0], [100.0, 82.0]);
    assert_eq!(heard.borrow().last().unwrap(), "tile Into b");
    room.drag([10.0, 107.0], [100.0, 400.0]);
    assert_eq!(heard.borrow().len(), 2);
}

#[test]
fn a_row_made_anew_does_what_it_now_does_and_only_rows_have_the_trees_menu() {
    let (turn, chosen, (heard, says)) = (Kept::new(), Kept::<Keys>::new(), notes());
    let (turns, chooses) = (turn.clone(), chosen.clone());
    let mut room = Room::of(move || {
        let (now, chosen) = (turns.here(1).get(), chooses.here(HashSet::new()));
        let says = says.clone();
        context_menu(
            || vec![MenuItem::new("Around", || {}).into()],
            move || {
                let says = says.clone();
                let alpha = TreeItem::new("a", "Alpha")
                    .locked(false)
                    .on_lock(move |_| says(format!("lock {now}")));
                tree(vec![alpha], chosen.get(), move |now| chosen.set(now))
                    .modifier(Modifier::new().size(Dp(300.0), Dp(200.0)))
                    .menu(move |key| -> Vec<MenuEntry> {
                        vec![MenuItem::new(format!("Of {key} {now}"), || {}).into()]
                    });
            },
        );
    });
    turn.set(&mut room, 2);
    room.click_on("Lock Alpha");
    assert_eq!(*heard.borrow(), ["lock 2"]);
    let [x, y] = room.middle("Alpha");
    room.click_with(PressKeyEventType::Right, x, y);
    room.ui.frames(3);
    assert!(room.says("Of a 2"));
    assert_eq!(chosen.get(), HashSet::from(["a"]));
    room.click_on("Of a 2");
    room.wait(400);
    room.click_with(PressKeyEventType::Right, 100.0, 150.0);
    room.ui.frames(3);
    assert!(room.says("Around"));
}

#[test]
fn a_nested_list_is_walked_by_its_keys() {
    let (picked, (heard, says)) = (Kept::new(), notes());
    let keeps = picked.clone();
    let mut room = Room::of(move || {
        let picked = keeps.here("");
        let items = vec![
            NestedItem::new("a", "Alpha", 0).open(true),
            NestedItem::new("b", "Beta", 1),
            NestedItem::new("c", "Gamma", 0).open(false),
        ];
        let (opens, enters) = (says.clone(), says.clone());
        nested_list(items, picked.get(), move |key| picked.set(key))
            .on_open(move |(key, open)| opens(format!("{key} {open}")))
            .on_enter(move |key| enters(format!("enter {key}")));
    });
    room.click_on("Beta");
    room.key(NamedKey::ArrowDown);
    room.key(NamedKey::ArrowRight);
    room.key(NamedKey::Enter);
    assert_eq!(picked.get(), "c");
    assert_eq!(*heard.borrow(), ["c true", "enter c"]);
    picked.set(&mut room, "b");
    room.key(NamedKey::ArrowLeft);
    assert_eq!(picked.get(), "a");
}

type Naming = State<Option<&'static str>>;

/// Names the second of two in the list that `draws` shows, in every way the typing can end.
fn named(draws: impl Fn(Naming, Rc<dyn Fn(String)>) + 'static) {
    let (naming, (heard, says)) = (Kept::new(), notes());
    let (keeps, says): (_, Rc<dyn Fn(String)>) = (naming.clone(), Rc::new(says));
    let mut room = Room::of(move || draws(keeps.here(None), says.clone()));
    let mut typed = |ends: &dyn Fn(&mut Room)| {
        naming.set(&mut room, Some("b"));
        assert_eq!(room.typed_in().as_deref(), Some("Beta"));
        room.written_over("Bore hole");
        ends(&mut room);
        room.ui.frames(3);
        assert_eq!(room.typed_in(), None);
        heard.borrow_mut().pop().expect("an answer")
    };
    assert_eq!(typed(&|room| room.key(NamedKey::Enter)), "b=Bore hole");
    assert_eq!(typed(&|room| room.key(NamedKey::Escape)), "b=-");
    assert_eq!(typed(&|room| room.click_on("Alpha")), "b=Bore hole");
    let as_it_was = |room: &mut Room| {
        room.written_over("Beta");
        room.key(NamedKey::Enter);
    };
    assert_eq!(typed(&as_it_was), "b=-");
    // The keys go to the field alone, and a drag in it chooses text.
    let goes_about = |room: &mut Room| {
        room.key(NamedKey::ArrowUp);
        room.key(NamedKey::ArrowLeft);
        let [x, y] = room.middle("Bore hole");
        room.drag([x, y], [x - 10.0, y - 60.0]);
        assert!(room.typed_in().is_some());
        room.key(NamedKey::Enter);
    };
    assert_eq!(typed(&goes_about), "b=Bore hole");
    assert!(heard.borrow().is_empty());
}

fn answer((key, name): (&'static str, Option<String>)) -> String {
    format!("{key}={}", name.unwrap_or_else(|| "-".to_owned()))
}

#[test]
fn a_nested_lists_row_is_named_where_it_stands() {
    let picked = Kept::new();
    let keeps = picked.clone();
    named(move |naming, says| {
        let picked = keeps.here("a");
        let items = vec![
            NestedItem::new("a", "Alpha", 0),
            NestedItem::new("b", "Beta", 1),
        ];
        let moves = says.clone();
        nested_list(items, picked.get(), move |key| picked.set(key))
            .on_rename(move |key| naming.set(Some(key)))
            .on_move(move |moved| moves(drop_of(&moved)))
            .naming_optional(naming.get())
            .on_name(move |named| {
                says(answer(named));
                naming.set(None);
            });
    });
}

#[test]
fn a_nested_list_has_its_keys_back_after_a_name() {
    let picked = Kept::new();
    let keeps = picked.clone();
    let mut room = Room::of(move || {
        let (picked, naming) = (keeps.here("b"), remember(|| None::<&'static str>));
        let items = vec![
            NestedItem::new("a", "Alpha", 0),
            NestedItem::new("b", "Beta", 0),
        ];
        nested_list(items, picked.get(), move |key| picked.set(key))
            .on_rename(move |key| naming.set(Some(key)))
            .naming_optional(naming.get())
            .on_name(move |_| naming.set(None));
    });
    room.click_on("Beta");
    room.key(NamedKey::F2);
    room.ui.frames(3);
    assert!(room.typed_in().is_some());
    room.key(NamedKey::Escape);
    room.ui.frames(3);
    room.key(NamedKey::ArrowUp);
    assert_eq!(picked.get(), "a");
}

#[test]
fn a_piece_is_named_where_it_stands() {
    for about in ["", "Another line"] {
        named(move |naming, says| {
            let picked = remember(|| Some("a"));
            let items = vec![
                ListItem::new("a", "Alpha"),
                ListItem::new("b", "Beta").value("12 mm").about(about),
            ];
            let moves = says.clone();
            item_list(items, one(picked.get()), move |key| picked.set(key))
                .on_move(move |moved| moves(drop_of(&moved)))
                .naming_optional(naming.get())
                .on_name(move |named| {
                    says(answer(named));
                    naming.set(None);
                });
        });
    }
}

/// The one picked, or none.
fn one(picked: Option<&'static str>) -> Shared<&'static str> {
    picked.map_or(Shared::Mixed, Shared::Same)
}

#[test]
fn a_piece_has_the_keyboard_back_after_its_name() {
    let (naming, picked) = (Kept::new(), Kept::new());
    let (names, keeps) = (naming.clone(), picked.clone());
    let mut room = Room::of(move || {
        let (naming, picked) = (names.here(None), keeps.here(None));
        let items = vec![ListItem::new("a", "Alpha"), ListItem::new("b", "Beta")];
        item_list(items, one(picked.get()), move |key| picked.set(key))
            .naming_optional(naming.get())
            .on_name(move |_| naming.set(None));
    });
    naming.set(&mut room, Some("b"));
    room.key(NamedKey::Enter);
    room.ui.frames(3);
    assert_eq!(picked.get(), None);
    // The keyboard is on the piece again, so Enter picks it.
    room.key(NamedKey::Enter);
    assert_eq!(picked.get(), Some("b"));
}

#[test]
fn a_program_keeps_its_letters_and_hears_a_middle_press() {
    let (chosen, (heard, says)) = (Kept::<Keys>::new(), notes());
    let keeps = chosen.clone();
    let mut room = Room::of(move || {
        let chosen = keeps.here(HashSet::new());
        let says = says.clone();
        tree(items(), chosen.get(), move |now| chosen.set(now))
            .on_middle(move |key| says(format!("middle {key}")))
            .letters(false);
    });
    room.click_on("Beta");
    room.letter("d");
    assert_eq!(chosen.get(), HashSet::from(["b"]));
    room.key(NamedKey::ArrowDown);
    assert_eq!(chosen.get(), HashSet::from(["c"]));
    let [x, y] = room.middle("Delta");
    room.click_with(PressKeyEventType::Middle, x, y);
    assert_eq!(*heard.borrow(), ["middle d"]);
    assert_eq!(chosen.get(), HashSet::from(["c"]));
}

#[test]
fn what_cannot_be_picked_stays_unpicked() {
    let (picked, (heard, says)) = (Kept::new(), notes());
    let keeps = picked.clone();
    let mut room = Room::of(move || {
        let picked = keeps.here(None);
        let items = vec![
            ListItem::new("a", "Grass"),
            ListItem::new("b", "Ferns")
                .value("No model")
                .pickable(false),
        ];
        let says = says.clone();
        item_list(items, one(picked.get()), move |key| picked.set(key))
            .on_remove(move |key| says(format!("remove {key}")));
    });
    room.click_on("Ferns");
    assert_eq!(picked.get(), None);
    room.click_on("Remove Ferns");
    assert_eq!(*heard.borrow(), ["remove b"]);
    room.click_on("Grass");
    assert_eq!(picked.get(), Some("a"));
}

#[test]
fn a_rows_eye_and_lock_stand_at_one_height() {
    let room = Room::of(|| {
        let alpha = TreeItem::new("a", "Alpha").locked(false).hidden(false);
        tree(vec![alpha], HashSet::new(), |_| {});
    });
    assert_eq!(room.middle("Lock Alpha")[1], room.middle("Hide Alpha")[1]);
}

#[test]
fn a_trees_rows_stand_as_far_apart_as_the_program_says() {
    let gap = Kept::new();
    let keeps = gap.clone();
    let mut room = Room::of(move || {
        let gap = keeps.here(Dp(1.0));
        let items = vec![TreeItem::new("a", "Alpha"), TreeItem::new("b", "Beta")];
        tree(items, HashSet::new(), |_| {}).gap(gap.get());
    });
    let apart = |room: &Room| room.bounds("Beta").y0 - room.bounds("Alpha").y0;
    assert_eq!(apart(&room), 33.0);
    gap.set(&mut room, Dp::ZERO);
    assert_eq!(apart(&room), 32.0);
}

#[test]
fn a_list_stays_in_one_column_where_it_is_asked() {
    let alone = Kept::new();
    let keeps = alone.clone();
    let mut room = Room::sized(720, 200, move || {
        let alone = keeps.here(false);
        let items = vec![ListItem::new("a", "Alpha"), ListItem::new("b", "Beta")];
        item_list(items, Shared::Mixed, |_| {}).one_column(alone.get());
    });
    assert!(room.bounds("Alpha").x0 < room.bounds("Beta").x0);
    alone.set(&mut room, true);
    assert_eq!(room.bounds("Alpha").x0, room.bounds("Beta").x0);
}

#[test]
fn a_sections_arrow_is_the_last_in_its_heading_and_its_icon_stands_clear() {
    let sized = |name: &'static str, across: f64| {
        let named = compost_foundation::modifier::SemanticsArgs::labelled(name);
        boxed().modifier(
            Modifier::new()
                .size(Dp(across), Dp(across))
                .semantics(named),
        );
    };
    let room = Room::sized(300, 100, move || {
        section("Brush", || {})
            .icon(DittoIcons::EDIT)
            .open(false)
            .on_fold(|_| {})
            .lead(move || sized("lead", 4.0))
            .actions(move || sized("own", 20.0));
    });
    // 16 and 14 after it; and at the right the arrow's 14 and 6 before it.
    assert_eq!(room.bounds("lead").x0, 30.0);
    assert_eq!(room.bounds("own").x1, 280.0);
}

#[test]
fn a_pieces_own_button_stands_before_its_eye_and_that_before_its_cross() {
    let room = Room::of(|| {
        let alpha = ListItem::new("a", "Alpha").hidden(false).trail(|| {
            text("own");
        });
        item_list(vec![alpha], Shared::Mixed, |_| {}).on_remove(|_| {});
    });
    let lefts = ["own", "Hide Alpha", "Remove Alpha"].map(|name| room.bounds(name).x0);
    assert!(lefts.is_sorted(), "{lefts:?}");
}
