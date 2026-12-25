//! What the fields do when they are typed in, dragged and pressed.

use compost_ui::winit::keyboard::ModifiersState;

use crate::{
    Anchor, AnyMaths, Limits, Measure, Parameters, Pick, Pickable, Refusal, Sums, anchor_picker,
    dial, field, inline_edit, key_field, kit::*, number_field, picker_grid, room::Room,
    room::notes, search_field, select_field, tag_field, with_maths, with_parameters,
};

fn wide(width: f64) -> Modifier {
    Modifier::new().width(Dp(width))
}

/// A field for a number of 12.5 at first, that writes down all that is set.
fn number(unit: Option<Measure>, limits: Option<Limits>) -> (Room, crate::room::Heard) {
    let (heard, says) = notes();
    let room = Room::of(move || {
        let value = remember(|| 12.5);
        let (sets, lives) = (says.clone(), says.clone());
        number_field(
            value.get(),
            move |to: f64| {
                value.set(to);
                sets(format!("{to}"));
            },
            "Width",
        )
        .modifier(wide(150.0))
        .unit_optional(unit.clone())
        .limits_optional(limits)
        .on_live(move |_| lives("live".into()));
    });
    (room, heard)
}

#[test]
fn a_sum_is_worked_out_and_kept_once() {
    let (mut room, heard) = number(Some(Measure::MILLIMETRES), None);
    room.click_on("Width");
    room.written_over("2 cm + 5");
    room.key(NamedKey::Enter);
    assert_eq!(*heard.borrow(), ["25"]);
}

#[test]
fn escape_brings_the_old_number_back() {
    let (mut room, heard) = number(None, None);
    room.click_on("Width");
    room.written_over("99");
    room.key(NamedKey::Escape);
    assert!(heard.borrow().is_empty());
}

#[test]
fn a_number_is_held_to_its_limits() {
    let limits = Limits {
        min: 0.0,
        max: 30.0,
        soft: false,
        fills: true,
        logarithmic: false,
    };
    let (mut room, heard) = number(None, Some(limits));
    room.click_on("Width");
    room.written_over("400");
    room.key(NamedKey::Enter);
    assert_eq!(*heard.borrow(), ["30"]);
}

#[test]
fn dragging_a_number_is_one_step() {
    let (mut room, heard) = number(None, None);
    let [x, y] = room.middle("Width");
    room.press(x, y);
    for by in 1..=10 {
        room.move_to(x + by as f32 * 4.0, y);
    }
    room.let_go(x + 40.0, y);
    let heard = heard.borrow();
    let (live, set): (Vec<_>, Vec<_>) = heard.iter().partition(|one| *one == "live");
    assert!(live.len() > 1, "{live:?}");
    assert_eq!(set.len(), 1, "{set:?}");
    assert!(set[0].parse::<f64>().is_ok_and(|to| to > 12.5), "{set:?}");
}

#[test]
fn a_refused_name_is_not_kept() {
    let (heard, says) = notes();
    let mut room = Room::of(move || {
        field("Bore".to_owned(), says.clone(), "Name")
            .modifier(wide(150.0))
            .check(|name: String| {
                name.contains('/')
                    .then(|| Refusal::new("A name cannot hold a slash."))
            });
    });
    room.click_on("Name");
    room.written_over("Bore/2");
    room.key(NamedKey::Enter);
    assert!(room.says("A name cannot hold a slash."));
    assert!(heard.borrow().is_empty());
}

#[test]
fn a_select_opens_and_is_chosen_from_by_keys() {
    let (heard, says) = notes();
    let mut room = Room::of(move || {
        let chosen = remember(|| 0);
        let options = ["Smooth", "Linear", "Sharp"];
        let options = (options.iter().enumerate())
            .map(|(at, name)| Pickable::new(at, *name))
            .collect();
        let says = says.clone();
        select_field(
            options,
            chosen.get(),
            move |to: usize| {
                chosen.set(to);
                says(to.to_string());
            },
            "Falloff",
        )
        .modifier(wide(150.0));
    });
    room.click_on("Falloff");
    room.click_on("Linear");
    assert_eq!(*heard.borrow(), ["1"]);
    assert!(!room.says("Sharp"));
    room.focus_on("Falloff");
    room.key(NamedKey::ArrowDown);
    assert_eq!(*heard.borrow(), ["1", "2"]);
}

#[test]
fn a_tag_is_added_by_a_comma_and_taken_out_by_backspace() {
    let (heard, says) = notes();
    let mut room = Room::of(move || {
        let tags = remember(|| vec!["panels".to_owned()]);
        let says = says.clone();
        tag_field(
            tags.get(),
            move |to: Vec<String>| {
                says(to.join(" "));
                tags.set(to);
            },
            "Tags",
        )
        .modifier(wide(300.0));
    });
    room.click_on("Tags");
    room.typed("ux,");
    assert_eq!(*heard.borrow(), ["panels ux"]);
    room.key(NamedKey::Backspace);
    assert_eq!(heard.borrow().len(), 1);
    room.key(NamedKey::Backspace);
    assert_eq!(*heard.borrow(), ["panels ux", "panels"]);
}

#[test]
fn a_key_field_takes_a_chord() {
    let (heard, says) = notes();
    let mut room = Room::of(move || {
        let says = says.clone();
        key_field(
            Vec::new(),
            move |keys: crate::Shortcut| says(format!("{keys:?}")),
            "Extrude",
        )
        .sequences(false);
    });
    room.click_on("Extrude");
    room.holding(ModifiersState::SHIFT, |room| room.letter("E"));
    assert_eq!(*heard.borrow(), [r#"[["Shift", "E"]]"#]);
}

#[test]
fn an_inline_edit_keeps_its_name_on_enter_and_drops_it_on_escape() {
    for (key, expected) in [
        (NamedKey::Enter, &["Rib", "ended"][..]),
        (NamedKey::Escape, &["ended"][..]),
    ] {
        let (heard, says) = notes();
        let mut room = Room::of(move || {
            let ends = says.clone();
            inline_edit("Seat", says.clone(), move |_: bool| ends("ended".into()))
                .modifier(wide(200.0));
        });
        room.written_over("Rib");
        room.key(key);
        assert_eq!(*heard.borrow(), expected);
    }
}

#[test]
fn a_pick_is_found_by_name_and_taken_with_enter() {
    let (heard, says) = notes();
    let mut room = Room::of(move || {
        let names = ["Soft", "Hard", "Horn"];
        let picks = (names.iter().enumerate())
            .map(|(at, name)| Pick::new(at, *name, || {}))
            .collect();
        let says = says.clone();
        picker_grid(picks, 0, move |to: usize| says(to.to_string()), "Search")
            .modifier(wide(280.0));
    });
    room.typed("hor");
    room.key(NamedKey::Enter);
    assert_eq!(*heard.borrow(), ["2"]);
}

#[test]
fn an_anchor_is_pressed_and_then_moved_by_the_arrows() {
    let (heard, says) = notes();
    let mut room = Room::of(move || {
        let at = remember(|| Anchor::Centre);
        let says = says.clone();
        anchor_picker(
            at.get(),
            move |to: Anchor| {
                at.set(to);
                says(format!("{to:?}"));
            },
            "Held by",
        );
    });
    room.click_on("Bottom");
    room.focus_on("Held by");
    room.key(NamedKey::ArrowUp);
    room.key(NamedKey::ArrowLeft);
    assert_eq!(*heard.borrow(), ["Bottom", "Centre", "Left"]);
}

#[test]
fn a_dial_turns_to_where_it_is_pressed() {
    let (heard, says) = notes();
    let mut room = Room::of(move || {
        let angle = remember(|| 0.0);
        let says = says.clone();
        dial(
            angle.get(),
            move |to: f64| {
                angle.set(to);
                says(format!("{to}"));
            },
            "Angle",
        );
    });
    let [x, _] = room.middle("Angle");
    room.click(x, 2.0);
    assert_eq!(*heard.borrow(), ["90"]);
}

#[test]
fn a_search_is_emptied_by_its_cross_and_by_escape_while_it_is_typed_in() {
    let (heard, says) = notes();
    let mut room = Room::of(move || {
        let words = remember(String::new);
        let says = says.clone();
        search_field(
            words.get(),
            move |to: String| {
                words.set(to.clone());
                says(to);
            },
            "Find",
        )
        .modifier(wide(200.0))
        .focused(true);
    });
    room.typed("oak");
    room.press_button("Clear");
    room.wait(300);
    assert_eq!(heard.borrow().last().map(String::as_str), Some(""));
    room.typed("ash");
    assert_eq!(heard.borrow().last().map(String::as_str), Some("ash"));
    room.key(NamedKey::Escape);
    room.typed("elm");
    assert_eq!(heard.borrow().last().map(String::as_str), Some("elm"));
}

/// Those that share a row ask each how wide its number is: at rest it is still that of its text.
#[test]
fn a_number_at_rest_is_as_wide_as_its_text() {
    let room = Room::of(|| {
        row()
            .modifier(Modifier::new().max_intrinsic_width())
            .children(|| {
                number_field(-1200.5, |_| {}, "Width").unit(Measure::CENTIMETRES);
            });
    });
    let bounds = room.labelled("Width").and_then(|node| node.bounds());
    let wide = bounds.map(|at| at.x1 - at.x0).expect("a place");
    assert!(wide > 40.0, "its number has no room: {wide}");
}

#[test]
fn a_parameters_name_is_pressed_without_entering_the_field() {
    let (heard, says) = notes();
    let mut room = Room::of(move || {
        let maths = AnyMaths::new(Sums::new(|name, _| (name == "seat").then_some(96.0)));
        let parameters = Parameters::new(["seat"], says.clone());
        with_maths(maths, || {
            with_parameters(parameters, || {
                number_field(48.0, |_| {}, "Width")
                    .modifier(wide(230.0))
                    .sum("seat / 2")
                    .on_sum(|_| {});
            });
        });
    });
    room.holding(ModifiersState::CONTROL, |room| {
        room.click_in("Width", 8.0, 16.0)
    });
    assert_eq!(*heard.borrow(), ["seat"]);
}
