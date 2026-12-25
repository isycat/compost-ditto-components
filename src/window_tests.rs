//! Where panels and bars go when they are dragged, and what a held tool and a question do.

use std::{cell::RefCell, rc::Rc};

use compost_ui::PressKeyEventType;

use crate::{
    Answer, BarEdge, BarPlace, DittoIcons, Edge, PanelPlaces, PanelSpec, Side, Tool, action_bar,
    field,
    kit::*,
    one_off_panel, panel_area,
    panel_area::{Landing, Placed, Slot},
    prompt,
    room::{Heard, Room, notes},
    tool_button,
};

type Says = Rc<dyn Fn(String)>;

fn shown(content: impl Fn(Says) + 'static) -> (Room, Heard) {
    let (heard, says) = notes();
    let says: Says = Rc::new(says);
    let room = Room::sized(1000, 700, move || content(says.clone()));
    (room, heard)
}

/// Panels a and b at the left and c at the right, each saying what it is.
fn panels() -> (Room, Rc<RefCell<Option<PanelPlaces>>>) {
    let kept = Rc::new(RefCell::new(None));
    let keeps = kept.clone();
    let room = Room::sized(1000, 700, move || {
        let places = PanelPlaces::remember(&["a", "b"], &["c"], None);
        *keeps.borrow_mut() = Some(places);
        let specs = ["a", "b", "c"].map(|key| {
            let content = move || {
                text(format!("In {key}"));
            };
            PanelSpec::new(key, format!("Panel {key}"), content)
        });
        panel_area(places, specs.to_vec());
    });
    (room, kept)
}

fn slot_of(places: &Rc<RefCell<Option<PanelPlaces>>>, key: &str) -> Slot {
    let slots = places.borrow().expect("a place").slots();
    let has = |slot: &Slot| slot.keys.iter().any(|one| one == key);
    slots.into_iter().find(has).expect("a slot")
}

#[test]
fn a_heading_dragged_to_the_other_side_docks_there() {
    let (mut room, places) = panels();
    room.drag([100.0, 34.0], [930.0, 600.0]);
    let slots = places.borrow().expect("a place").slots();
    let right = slots.iter().filter(|slot| slot.side == Edge::Right);
    let keys: Vec<&str> = right
        .flat_map(|slot| &slot.keys)
        .map(String::as_str)
        .collect();
    assert_eq!(keys, ["c", "a"]);
    assert!(room.middle("Panel a")[0] > 600.0);
}

#[test]
fn a_heading_let_go_in_the_middle_floats_there() {
    let (mut room, places) = panels();
    room.drag([100.0, 34.0], [500.0, 400.0]);
    let [x, y] = slot_of(&places, "a").at.expect("it floats");
    assert!((x - 416.0).abs() < 2.0, "{x}");
    assert!((y - 382.0).abs() < 2.0, "{y}");
}

#[test]
fn a_heading_let_go_on_another_joins_it_as_a_tab() {
    let (mut room, places) = panels();
    room.drag([100.0, 34.0], [750.0, 34.0]);
    assert_eq!(slot_of(&places, "a").keys, ["c", "a"]);
    assert!(room.says("In a"));
    room.click_on("Panel c");
    assert!(room.says("In c"));
}

#[test]
fn a_tab_is_dragged_out_of_its_heading() {
    let (mut room, places) = panels();
    room.drag([100.0, 34.0], [750.0, 34.0]);
    let tab = room.middle("Panel a");
    room.drag(tab, [500.0, 400.0]);
    let [x, y] = slot_of(&places, "a").at.expect("it floats");
    // The pointer counts from the row of tabs, which stands a little inside the heading.
    assert!(
        (x - 500.0).abs() < 13.0 && (y - 400.0).abs() < 10.0,
        "{x} {y}"
    );
    assert_eq!(slot_of(&places, "c").keys, ["c"]);
}

#[test]
fn an_edge_sizes_its_column_until_a_double_press() {
    let (mut room, places) = panels();
    let width = |places: &Rc<RefCell<Option<PanelPlaces>>>| {
        places.borrow().expect("a place").width(Edge::Left)
    };
    room.drag([301.0, 60.0], [341.0, 60.0]);
    assert_eq!(width(&places), Dp(328.0));
    room.double_click(341.0, 60.0);
    assert_eq!(width(&places), Dp(288.0));
}

#[test]
fn what_is_saved_comes_back_and_unknown_panels_are_left_out() {
    let first = Placed::first(&["a", "b"], &["c"], &[]);
    let mut places = first.clone();
    places.land(&["a".to_owned()], &Landing::Onto("c".to_owned()));
    places.land(&["b".to_owned()], &Landing::Free([40.0, 50.0]));
    assert_eq!(first.read(&places.saved()), places);
    let fewer = Placed::first(&["a"], &["d"], &[]).read(&places.saved());
    let mut keys: Vec<String> = (fewer.slots.into_iter())
        .flat_map(|slot| slot.keys)
        .collect();
    keys.sort();
    assert_eq!(keys, ["a", "d"]);
    assert_eq!(first.read("nonsense\nwidth|Left\n|||"), first);
}

fn tool(name: &'static str, says: &Says, as_what: &'static str) -> Tool {
    let says = says.clone();
    Tool::new(name, DittoIcons::EDIT, move || says(as_what.to_owned()))
}

#[test]
fn a_bar_dragged_by_its_grip_docks_at_the_nearest_edge() {
    let (mut room, heard) = shown(|says| {
        let place = BarPlace::remember(None);
        action_bar(
            vec![vec![tool("One", &says, "One"), tool("Two", &says, "Two")]],
            place,
        );
        let docked = place.at() == BarEdge::Left;
        let again = BarPlace::remember(Some("Left|0|0")).at() == BarEdge::Left;
        if docked && again && place.saved().starts_with("Left|") {
            says("docked".to_owned());
        }
    });
    let one = room
        .labelled("One")
        .expect("a tool")
        .bounds()
        .expect("a place");
    let grip = [one.x0 as f32 - 16.0, f64::midpoint(one.y0, one.y1) as f32];
    room.drag(grip, [20.0, 350.0]);
    assert!(heard.borrow().contains(&"docked".to_owned()));
    let bounds = |label: &str| {
        room.labelled(label)
            .expect("a tool")
            .bounds()
            .expect("a place")
    };
    assert!(
        bounds("Two").y0 > bounds("One").y1 - 1.0,
        "it stands upright"
    );
}

#[test]
fn a_bar_too_long_puts_its_last_groups_under_more() {
    let (mut room, _) = shown(|says| {
        boxed()
            .modifier(Modifier::new().width(Dp(200.0)).height(Dp(300.0)))
            .children(move || {
                let group = |one, other| vec![tool(one, &says, one), tool(other, &says, other)];
                let groups = vec![group("One", "Two"), group("Three", "Four")];
                action_bar(groups, BarPlace::remember(None));
            });
    });
    assert!(!room.says("Three"));
    room.click_on("More");
    assert!(room.says("Three"));
}

#[test]
fn a_held_tool_opens_its_family_and_sliding_picks_from_it() {
    let (mut room, heard) = shown(|says| {
        let family = ["Fillet", "Chamfer", "Draft"].map(|name| tool(name, &says, name));
        tool_button(tool("Fillet", &says, "button").family(family.to_vec())).side(Side::Below);
    });
    room.click_on("Fillet");
    assert_eq!(*heard.borrow(), ["button"]);
    let [x, y] = room.middle("Fillet");
    room.press(x, y);
    room.wait(400);
    let row = room.middle("Chamfer")[1];
    room.move_to(30.0, row);
    room.let_go(30.0, row);
    room.wait(200);
    assert_eq!(*heard.borrow(), ["button", "Chamfer"]);
    assert!(!room.says("Chamfer"));
}

#[test]
fn a_right_press_opens_the_family_and_picks_nothing() {
    let (mut room, heard) = shown(|says| {
        let family = ["Fillet", "Chamfer"].map(|name| tool(name, &says, name));
        tool_button(tool("Fillet", &says, "button").family(family.to_vec())).side(Side::Below);
    });
    let [x, y] = room.middle("Fillet");
    room.click_with(PressKeyEventType::Right, x, y);
    assert!(room.says("Chamfer"));
    assert!(heard.borrow().is_empty());
}

#[test]
fn a_question_is_answered_by_enter_and_escape() {
    for (pressed, said) in [(NamedKey::Enter, "Yes"), (NamedKey::Escape, "No")] {
        let (mut room, heard) = shown(|says| {
            let answers = ["No", "Yes"].map(|answer| {
                let says = says.clone();
                Answer::new(answer, move || says(answer.to_owned()))
            });
            prompt("Create link?", answers.to_vec());
        });
        room.wait(50);
        room.key(pressed);
        assert_eq!(*heard.borrow(), [said]);
    }
}

#[test]
fn a_one_off_panel_applies_by_enter_and_cancels_by_its_button() {
    let (mut room, heard) = shown(|says| {
        let cancels = says.clone();
        let content = || {
            field("x", |_| {}, "Name");
        };
        one_off_panel("Bevel", move || says("apply".to_owned()), content)
            .on_cancel(move || cancels("cancel".to_owned()));
    });
    room.click_on("x");
    room.key(NamedKey::Enter);
    room.click_on("Cancel");
    assert_eq!(heard.borrow().last().map(String::as_str), Some("cancel"));
}
