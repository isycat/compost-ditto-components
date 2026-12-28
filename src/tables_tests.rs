//! Picking cells of a table and rows of a tabular list.

use std::collections::HashSet;

use compost_ui::winit::keyboard::ModifiersState;

use crate::{
    TableColumn, TabularGroup, TabularState, grouped_tabular_list,
    kit::*,
    room::{Kept, Room},
    table, tabular_list,
};

type Keys = HashSet<&'static str>;

fn parts() -> Vec<&'static str> {
    vec!["C12", "C2", "C4", "C8"]
}

fn columns() -> Vec<TableColumn<&'static str>> {
    vec![
        TableColumn::new("part", "Part", |part: &&str| (*part).to_owned()),
        TableColumn::new("value", "Value", |part: &&str| format!("value of {part}")),
    ]
}

#[test]
fn a_press_picks_a_cell_and_a_drag_or_shift_all_up_to_another() {
    let chosen = Kept::<Keys>::new();
    let keeps = chosen.clone();
    let mut room = Room::sized(400, 200, move || {
        let chosen = keeps.here(HashSet::new());
        table(parts(), columns(), |part: &'static str| part)
            .modifier(Modifier::new().size(Dp(400.0), Dp(200.0)))
            .chosen(chosen.get())
            .on_choose(move |now| chosen.set(now))
            .numbers(true);
    });
    room.click_on("C2");
    assert_eq!(chosen.get(), HashSet::from(["C2"]));
    let [x, y] = room.middle("C2");
    room.drag([x, y], [x + 170.0, y + 32.0]);
    assert_eq!(chosen.get(), HashSet::from(["C2", "C4"]));
    // The number picks the row whole.
    room.click_on("4");
    assert_eq!(chosen.get(), HashSet::from(["C8"]));
    room.holding(ModifiersState::SHIFT, |room| room.click_on("C2"));
    assert_eq!(chosen.get(), HashSet::from(["C2", "C4", "C8"]));
}

#[test]
fn a_tabular_list_picks_whole_rows_and_a_drag_beside_them_those_it_touches() {
    let (picked, state) = (Kept::<Keys>::new(), Kept::new());
    let (keeps, states) = (picked.clone(), state.clone());
    let mut room = Room::sized(400, 260, move || {
        let picked = keeps.here(HashSet::new());
        let sorting = TabularState::remember();
        states.here(sorting);
        tabular_list(
            parts(),
            columns(),
            |part: &'static str| part,
            picked.get(),
            move |now| picked.set(now),
        )
        .modifier(Modifier::new().size(Dp(400.0), Dp(260.0)))
        .state(sorting)
        .pickable(|part| part != "C4");
    });
    room.click_on("Part");
    room.click_on("value of C8");
    assert_eq!(picked.get(), HashSet::from(["C8"]));
    // C4 can't be picked: C2 comes before C8, and after neither stands C12.
    room.key(NamedKey::ArrowUp);
    assert_eq!(picked.get(), HashSet::from(["C2"]));
    room.click_on("C4");
    assert_eq!(picked.get(), HashSet::from(["C2"]));
    room.wait(400);
    room.press(200.0, 240.0);
    room.move_to(180.0, 230.0);
    room.move_to(160.0, 80.0);
    room.let_go(160.0, 80.0);
    assert_eq!(picked.get(), HashSet::from(["C8", "C12"]));
    room.click(200.0, 240.0);
    assert_eq!(picked.get(), HashSet::new());
    room.click_on("Part");
    let downwards = ["C12", "C8", "C4", "C2"].map(|part| room.bounds(part).y0);
    assert!(downwards.is_sorted(), "{downwards:?}");
    assert!(state.get().descending());
}

#[test]
fn a_group_folds_away_under_its_name() {
    let state = Kept::new();
    let keeps = state.clone();
    let mut room = Room::sized(400, 300, move || {
        let folds = TabularState::remember();
        keeps.here(folds);
        let groups = vec![
            TabularGroup::new("Capacitors", parts()),
            TabularGroup::new("Resistors", vec!["R1"]),
        ];
        grouped_tabular_list(
            groups,
            columns(),
            |part: &'static str| part,
            HashSet::new(),
            |_| {},
        )
        .modifier(Modifier::new().size(Dp(400.0), Dp(300.0)))
        .state(folds);
    });
    room.click_on("Capacitors");
    assert!(!room.says("C2"));
    assert!(room.says("R1"));
    assert_eq!(
        state.get().folded(),
        HashSet::from(["Capacitors".to_owned()])
    );
}
