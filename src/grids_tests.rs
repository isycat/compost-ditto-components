//! Grids of pictures in groups, and what is carried out of them and by a program itself.

use std::collections::HashSet;

use compost_ui::PxPosition;

use crate::{
    Carry, DropSide, Pick, PickGroup, Takes, Thing, TreeItem, carried_label, carry_face,
    kit::*,
    pick_field, picker_groups,
    room::{Kept, Room, notes},
    takes_carried, tree,
};

fn element(name: &'static str, about: &str) -> Pick<&'static str> {
    Pick::new(name, name, || {}).about(about)
}

fn elements() -> Vec<PickGroup<&'static str>> {
    let controls = vec![
        element("Text", "Words on the screen"),
        element("Slider", "Sets a number"),
        element("Button", "Does something once pressed"),
        element("Switch", ""),
    ];
    let own = vec![
        element("Thumb", ""),
        element("HealthBar", "How well one is"),
    ];
    vec![
        PickGroup::new("Controls", controls),
        PickGroup::new("The game's", own),
    ]
}

#[test]
fn a_grid_of_elements_stays_open_is_searched_and_is_dragged_out() {
    let (heard, says) = notes();
    let mut room = Room::of(move || {
        let (picks, drops) = (says.clone(), says.clone());
        column().children(move || {
            let (picks, drops) = (picks.clone(), drops.clone());
            picker_groups(
                elements(),
                move |name: &str| picks(name.to_owned()),
                "Search elements",
            )
            .modifier(Modifier::new().height(Dp(400.0)))
            .carried(|name: &'static str| Thing::new(format!("a {name}")));
            let canvas = Modifier::new().size(Dp(200.0), Dp(60.0));
            boxed().modifier(takes_carried(
                canvas,
                |_| true,
                move |(thing, _): (Thing, PxPosition)| {
                    drops(thing.get::<String>().expect("a name").clone());
                },
                || {},
            ));
        });
    });
    room.click_on("Thumb");
    room.click_on("Button");
    assert_eq!(*heard.borrow(), ["Thumb", "Button"]);
    let slider = room.bounds("Slider");
    let from = [slider.x0 as f32 + 10.0, slider.y0 as f32 + 5.0];
    room.drag(from, [30.0, 430.0]);
    assert_eq!(heard.borrow().last().unwrap(), "a Slider");
    room.click_on("Search elements");
    room.typed("sli");
    assert!(!room.says("The game's"));
    room.key(NamedKey::Enter);
    assert_eq!(heard.borrow().last().unwrap(), "Slider");
}

#[test]
fn the_keys_go_about_a_grid_of_elements_across_its_groups() {
    let (heard, says) = notes();
    let mut room = Room::of(move || {
        let says = says.clone();
        picker_groups(
            elements(),
            move |name: &str| says(name.to_owned()),
            "Search elements",
        )
        .modifier(Modifier::new().width(Dp(300.0)))
        .focused(true)
        .columns(3)
        .height(Dp(300.0));
    });
    let mut picks = |keys: &[NamedKey]| {
        for key in keys {
            room.key(*key);
        }
        room.key(NamedKey::Enter);
        heard.borrow().last().cloned()
    };
    // Nothing is lit until the arrows are used, and nothing is picked by mistake.
    assert_eq!(picks(&[]), None);
    let (up, down, right) = (NamedKey::ArrowUp, NamedKey::ArrowDown, NamedKey::ArrowRight);
    assert_eq!(picks(&[down, right, right]).as_deref(), Some("Button"));
    // From the third column into a row of one, on into the next group, and no further than its last row.
    assert_eq!(picks(&[down]).as_deref(), Some("Switch"));
    assert_eq!(picks(&[down]).as_deref(), Some("Thumb"));
    assert_eq!(picks(&[right, down]).as_deref(), Some("HealthBar"));
    assert_eq!(picks(&[up, up]).as_deref(), Some("Text"));
}

#[test]
fn elements_are_found_by_name_then_by_capitals_then_by_what_is_said_of_them() {
    let (heard, says) = notes();
    let mut room = Room::of(move || {
        let says = says.clone();
        picker_groups(
            elements(),
            move |name: &str| says(name.to_owned()),
            "Search elements",
        )
        .modifier(Modifier::new().height(Dp(400.0)))
        .focused(true);
    });
    let mut first = |words: &str| {
        room.written_over(words);
        room.key(NamedKey::Enter);
        (heard.borrow().last().cloned().unwrap(), room.says("Text"))
    };
    // Thumb holds an h and a b too, and stands before it.
    assert_eq!(first("hb").0, "HealthBar");
    assert_eq!(first("number"), ("Slider".to_owned(), false));
    // By its name before what another has said about it.
    assert_eq!(first("w").0, "Switch");
    assert_eq!(first("something pressed").0, "Button");
}

#[test]
fn what_is_carried_from_a_grid_has_the_programs_face_which_changes() {
    // No screen reader is told of the face, so it says here what it shows.
    let (place, (heard, says)) = (Kept::new(), notes());
    let keeps = place.clone();
    let mut room = Room::of(move || {
        let (place, says) = (keeps.here("Nowhere"), says.clone());
        column().children(move || {
            let says = says.clone();
            picker_groups(elements(), |_| {}, "Search elements")
                .modifier(Modifier::new().height(Dp(260.0)))
                .carried(|name: &'static str| Thing::new(name))
                .face(move |name| {
                    says(format!("{name}: {}", place.get()));
                    carried_label(format!("{name}: {}", place.get()));
                });
            let canvas = Modifier::new().size(Dp(200.0), Dp(60.0));
            boxed().modifier(takes_carried(
                canvas,
                move |_| {
                    place.set("Before Counter");
                    true
                },
                |_| {},
                || {},
            ));
        });
    });
    let text = room.bounds("Text");
    let from = [text.x0 as f32 + 5.0, text.y0 as f32 + 5.0];
    room.carry(from, [100.0, 290.0]);
    room.ui.frames(3);
    assert_eq!(place.get(), "Before Counter");
    assert_eq!(heard.borrow().last().unwrap(), "Text: Before Counter");
    room.let_go(100.0, 290.0);
}

/// A drag that an engine hears, over the outline beside its picture.
#[test]
fn a_program_carries_by_itself_into_a_tree_and_is_told_where_the_pointer_is() {
    let (kept, (heard, says)) = (Kept::new(), notes());
    let keeps = kept.clone();
    let mut room = Room::of(move || {
        let carry = Carry::remember();
        keeps.here(carry);
        let says = says.clone();
        let outline = Takes::new(move |(thing, to, at): crate::Carried<&'static str>| {
            let thing = thing.get::<&str>().expect("a name");
            says(format!("{thing} {:?} {} {}", to.side, to.at, at.x));
        })
        .takes(|thing| thing.get::<&str>() == Some(&"element"))
        .refuses(|(_, to, at)| (to.at == "d").then(|| format!("Not at {}", at.x)));
        let items = ["a", "b", "c", "d"].map(|key| TreeItem::new(key, key));
        tree(items.to_vec(), HashSet::new(), |_| {}).takes(outline);
        carry_face(carry, |_| {
            carried_label("Carried");
        });
    });
    let carry = kept.get();
    let at = PxPosition::from_f32_xy;
    // Rows are 32 high and 1 apart: a at 0, b at 33, c at 66, d at 99.
    assert!(carry.over(Thing::new("element"), at(250.0, 49.0)));
    room.ui.frames(2);
    assert_eq!(
        carry.thing().and_then(|thing| thing.get::<&str>().copied()),
        Some("element")
    );
    assert_eq!(carry.refused(), None);
    assert!(carry.drop());
    assert_eq!(
        *heard.borrow(),
        [format!("element {:?} b 250", DropSide::Into)]
    );
    assert!(carry.thing().is_none());

    assert!(carry.over(Thing::new("element"), at(260.0, 115.0)));
    assert_eq!(carry.refused().as_deref(), Some("Not at 260"));
    assert!(!carry.drop(), "a place that refuses takes nothing");
    assert!(!carry.over(Thing::new("else"), at(250.0, 49.0)));
    carry.over(Thing::new("element"), at(250.0, 49.0));
    carry.leave();
    assert!(!carry.drop(), "taken back");
    assert_eq!(heard.borrow().len(), 1);
}

#[test]
fn a_pick_field_closes_with_escape_once_its_search_is_empty() {
    let mut room = Room::sized(500, 500, || {
        pick_field(
            vec![element("Soft", "")],
            None,
            |_| {},
            "Alpha",
            "Search alphas",
        )
        .modifier(Modifier::new().width(Dp(150.0)));
    });
    room.click(60.0, 14.0);
    room.ui.frames(3);
    assert!(room.says("Soft"));
    room.typed("z");
    assert!(!room.says("Soft"));
    room.key(NamedKey::Escape);
    assert!(room.says("Soft"), "emptied, and still open");
    room.key(NamedKey::Escape);
    room.ui.frames(3);
    assert!(!room.says("Soft"));
}
