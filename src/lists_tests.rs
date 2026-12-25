//! Choosing, folding, dragging and editing in trees, lists and tables.

use std::{cell::RefCell, collections::HashSet, rc::Rc};

use compost_components::md3::lazy_list::remember_lazy_list_state;
use compost_ui::winit::keyboard::ModifiersState;

use crate::{
    ListItem, Moved, Shared, TableColumn, TreeItem, item_list,
    kit::*,
    room::{Heard, Room, notes},
    scrollbar, table, tree,
};

/// Rows are 28 high and 1 apart: a at 0, b at 29, c at 58, d at 87.
fn a_tree(chosen: &[&'static str]) -> (Room, Heard) {
    let (heard, says) = notes();
    let first: HashSet<&'static str> = chosen.iter().copied().collect();
    let room = Room::of(move || {
        let chosen = remember(|| first.clone());
        let items = vec![
            TreeItem::new("a", "Alpha").open(true),
            TreeItem::new("b", "Beta").level(1),
            TreeItem::new("c", "Gamma").level(1).open(false),
            TreeItem::new("d", "Delta"),
        ];
        let (opens, enters, renames, moves, chooses) = (
            says.clone(),
            says.clone(),
            says.clone(),
            says.clone(),
            says.clone(),
        );
        tree(items, chosen.get(), move |now: HashSet<&'static str>| {
            let mut names: Vec<_> = now.iter().copied().collect();
            names.sort_unstable();
            chooses(format!("chosen {}", names.join(" ")));
            chosen.set(now);
        })
        .on_open(move |(key, open)| opens(format!("{key} {open}")))
        .on_enter(move |key| enters(format!("enter {key}")))
        .on_rename(move |(key, name)| renames(format!("{key}={name}")))
        .on_move(move |moved: Moved<&'static str>| {
            let rows = moved.rows.join(" ");
            moves(format!("{rows} {:?} {}", moved.to.side, moved.to.at));
        });
    });
    (room, heard)
}

fn last(heard: &Heard) -> String {
    heard.borrow().last().cloned().unwrap_or_default()
}

fn moves(heard: &Heard) -> Vec<String> {
    let heard = heard.borrow();
    let moved = heard.iter().filter(|said| {
        ["Before", "Into", "After"]
            .iter()
            .any(|side| said.contains(side))
    });
    moved.cloned().collect()
}

#[test]
fn a_tree_is_walked_by_its_keys() {
    let (mut room, heard) = a_tree(&[]);
    room.click(100.0, 43.0);
    assert_eq!(last(&heard), "chosen b");
    room.key(NamedKey::ArrowDown);
    assert_eq!(last(&heard), "chosen c");
    room.key(NamedKey::ArrowRight);
    assert_eq!(last(&heard), "c true");
    room.key(NamedKey::ArrowLeft);
    assert_eq!(last(&heard), "chosen a");
    room.holding(ModifiersState::SHIFT, |room| room.key(NamedKey::ArrowDown));
    assert_eq!(last(&heard), "chosen a b");
    room.letter("d");
    assert_eq!(last(&heard), "chosen d");
    room.key(NamedKey::Enter);
    assert_eq!(last(&heard), "enter d");
}

#[test]
fn f2_renames_where_it_stands() {
    let (mut room, heard) = a_tree(&[]);
    room.click(100.0, 43.0);
    room.key(NamedKey::F2);
    room.typed("Bore");
    room.key(NamedKey::Enter);
    assert_eq!(last(&heard), "b=Bore");
    room.key(NamedKey::ArrowDown);
    assert_eq!(last(&heard), "chosen c");
}

#[test]
fn a_row_is_dragged_beside_another_or_into_it() {
    let (mut room, heard) = a_tree(&[]);
    room.drag([100.0, 101.0], [100.0, 32.0]);
    assert_eq!(moves(&heard), ["d Before b"]);
    room.drag([100.0, 101.0], [100.0, 72.0]);
    assert_eq!(moves(&heard)[1..], ["d Into c"]);
}

#[test]
fn a_row_never_goes_into_itself_and_escape_puts_it_back() {
    let (mut room, heard) = a_tree(&[]);
    room.drag([100.0, 14.0], [100.0, 43.0]);
    room.carry([100.0, 101.0], [100.0, 32.0]);
    room.key(NamedKey::Escape);
    room.let_go(100.0, 32.0);
    assert!(moves(&heard).is_empty());
}

#[test]
fn chosen_rows_are_dragged_together() {
    let (mut room, heard) = a_tree(&["b", "c"]);
    room.drag([100.0, 43.0], [100.0, 112.0]);
    assert_eq!(moves(&heard), ["b c After d"]);
}

#[test]
fn a_press_on_empty_space_clears_and_ctrl_adds() {
    let (mut room, heard) = a_tree(&[]);
    room.click(100.0, 14.0);
    room.holding(ModifiersState::CONTROL, |room| room.click(100.0, 101.0));
    assert_eq!(last(&heard), "chosen a d");
}

#[test]
fn an_eye_hides_its_row() {
    let (heard, says) = notes();
    let mut room = Room::of(move || {
        let says = says.clone();
        let items = ["a", "b", "c"].map(|key| TreeItem::new(key, key).hidden(false));
        tree(items.to_vec(), HashSet::new(), |_| {}).on_hide(
            move |(keys, hidden): (HashSet<&'static str>, bool)| {
                let keys: Vec<_> = keys.into_iter().collect();
                says(format!("{} {hidden}", keys.join(" ")));
            },
        );
    });
    room.click(384.0, 14.0);
    assert_eq!(*heard.borrow(), ["a true"]);
}

#[test]
fn items_are_switched_and_picked_apart() {
    let (heard, says) = notes();
    let mut room = Room::of(move || {
        let on = remember(|| true);
        let (picks, removes, switches) = (says.clone(), says.clone(), says.clone());
        let items = vec![ListItem::new("m", "Mirror").on(on.get())];
        item_list(items, Shared::Mixed, move |key: Option<&'static str>| {
            picks(format!("picked {key:?}"));
        })
        .on_switch(move |(_, now)| {
            on.set(now);
            switches(format!("on {now}"));
        })
        .on_remove(move |key| removes(format!("removed {key}")));
    });
    room.click_on("Remove Mirror");
    let [x, y] = room.middle("Remove Mirror");
    room.click(x - 40.0, y);
    room.click(40.0, y);
    let heard = heard.borrow();
    assert_eq!(*heard, ["removed m", "on false", "picked Some(\"m\")"]);
}

#[derive(Clone, PartialEq)]
struct Card(&'static str, i32);

#[test]
fn a_cell_is_edited_and_enter_goes_down() {
    let (heard, says) = notes();
    let now = Rc::new(RefCell::new(HashSet::new()));
    let shown = now.clone();
    let mut room = Room::of(move || {
        let chosen = remember(HashSet::<&'static str>::new);
        *shown.borrow_mut() = chosen.get();
        let (names, costs) = (says.clone(), says.clone());
        let columns = vec![
            TableColumn::new("name", "name", |card: &Card| card.0.to_owned())
                .on_edit(move |_, typed| names(typed)),
            TableColumn::new("cost", "cost", |card: &Card| card.1.to_string())
                .on_edit(move |_, typed| costs(typed)),
        ];
        let rows = vec![Card("Tide", 10), Card("Ember", 9)];
        table(rows, columns, |card: Card| card.0)
            .chosen(chosen.get())
            .on_choose(move |now| chosen.set(now));
    });
    // The head is 24 high and each row 28.
    room.click(40.0, 38.0);
    room.key(NamedKey::Enter);
    room.typed("Tidal");
    room.key(NamedKey::Tab);
    room.typed("11");
    room.key(NamedKey::Enter);
    assert_eq!(*heard.borrow(), ["Tidal", "11"]);
    assert_eq!(*now.borrow(), HashSet::from(["Ember"]));
}

#[test]
fn the_lane_of_a_scrollbar_goes_where_it_is_pressed() {
    let seen = Rc::new(RefCell::new(None));
    let kept = seen.clone();
    let mut room = Room::sized(400, 290, move || {
        let list = remember_lazy_list_state();
        *kept.borrow_mut() = Some(list);
        row().children(move || {
            let rows = (0..100).map(|at| TreeItem::new(at, format!("Row {at}")));
            tree(rows.collect(), HashSet::new(), |_| {})
                .modifier(Modifier::new().weight(1.0))
                .lazy(list);
            scrollbar(list);
        });
    });
    room.click(394.0, 285.0);
    room.ui.frames(3);
    let list = seen.borrow().expect("a list");
    let shown = room.ui.run(|| list.visible_items());
    let (first, last) = (shown[0].index, shown[shown.len() - 1].index);
    assert!(first > 80 && last == 99, "{first} {last}");
}

/// A plain press is told besides, at once where nothing can be dragged; one with Ctrl or another button is not.
#[test]
fn a_press_is_heard_once_and_only_without_ctrl_or_shift() {
    let (heard, says) = notes();
    let mut room = Room::of(move || {
        let chosen = remember(HashSet::new);
        let items = [
            ("a", "Alpha"),
            ("b", "Beta"),
            ("c", "Gamma"),
            ("d", "Delta"),
        ]
        .map(|(key, name)| TreeItem::new(key, name));
        let (presses, chooses) = (says.clone(), says.clone());
        tree(
            items.to_vec(),
            chosen.get(),
            move |now: HashSet<&'static str>| {
                let mut names: Vec<_> = now.iter().copied().collect();
                names.sort_unstable();
                chooses(format!("chosen {}", names.join(" ")));
                chosen.set(now);
            },
        )
        .on_press(move |key| presses(format!("press {key}")));
    });
    let [x, y] = room.middle("Beta");
    room.press(x, y);
    assert_eq!(*heard.borrow(), ["chosen b", "press b"]);
    room.let_go(x, y);
    room.key(NamedKey::ArrowDown);
    room.holding(ModifiersState::CONTROL, |room| room.click_on("Delta"));
    room.click_with(compost_ui::PressKeyEventType::Middle, x, y);
    assert_eq!(heard.borrow()[2..], ["chosen c", "chosen c d"]);
}

#[test]
fn the_program_says_whose_name_is_typed() {
    let kept = Rc::new(RefCell::new(None));
    let keeps = kept.clone();
    let (heard, says) = notes();
    let mut room = Room::of(move || {
        let (chosen, naming) = (remember(HashSet::new), remember(|| None::<&'static str>));
        *keeps.borrow_mut() = Some(naming);
        let items = vec![
            TreeItem::new("a", "Alpha").open(true),
            TreeItem::new("new", "").level(1).asks("Name it"),
            TreeItem::new("b", "Beta").level(1),
        ];
        let says = says.clone();
        tree(items, chosen.get(), move |now| chosen.set(now))
            .on_rename(move |(key, name)| says(format!("{key}={name}")))
            .on_naming(move |next| naming.set(next))
            .naming_optional(naming.get().map(Shared::Same))
            .files(true);
    });
    let naming = kept.borrow().expect("a state");
    let mut names = |naming: State<Option<&'static str>>, room: &mut Room| {
        naming.set(Some("new"));
        room.ui.frames(3);
    };
    room.click_on("Beta");
    room.key(NamedKey::F2);
    assert_eq!(naming.get(), None);
    names(naming, &mut room);
    assert!(room.says("Name it"));
    room.typed("Iota");
    room.key(NamedKey::Enter);
    assert_eq!(*heard.borrow(), ["new=Iota"]);
    assert_eq!(naming.get(), None);
    names(naming, &mut room);
    room.key(NamedKey::Escape);
    assert_eq!(naming.get(), None);
    assert_eq!(heard.borrow().len(), 1);
}

#[test]
fn a_row_cut_off_at_the_edge_comes_in_by_what_is_missing() {
    let kept = Rc::new(RefCell::new(None));
    let keeps = kept.clone();
    let mut room = Room::of(move || {
        let list = remember_lazy_list_state();
        *keeps.borrow_mut() = Some(list);
        boxed()
            .modifier(Modifier::new().height(Dp(280.0)))
            .children(move || {
                let chosen = remember(HashSet::new);
                let rows = (0..100).map(|at| TreeItem::new(at, format!("Row {at}")));
                tree(rows.collect(), chosen.get(), move |now| chosen.set(now)).lazy(list);
            });
    });
    let list = kept.borrow().expect("a list");
    let scrolled = || {
        let first = &list.visible_items()[0];
        first.index as f32 * 29.0 - first.offset
    };
    // Ten rows and gaps are 290 high: the tenth lacks its last 9.
    room.click(100.0, 270.0);
    room.wait(16);
    assert_eq!(scrolled(), 9.0);
    // By the keys the next is 28 and a gap further down, and clear of a fade of 40.
    room.key(NamedKey::ArrowDown);
    room.wait(16);
    assert_eq!(scrolled(), 9.0 + 29.0 + 40.0);
}
