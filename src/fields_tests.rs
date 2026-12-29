//! What the fields do when they are typed in, dragged and pressed.

use std::{
    cell::{Cell, RefCell},
    collections::HashSet,
    rc::Rc,
};

use compost_ui::{
    KeyboardEvent, PointerEventPass, PressKeyEventType, PxPosition,
    modifier::FocusModifierExt as _,
    popup::{WindowOrigin, popup},
    winit::{event::ElementState, keyboard::ModifiersState},
};

use crate::{
    Anchor, AnyMaths, Choice, LightColour, Limits, Measure, Parameters, Part, Pick, Pickable,
    Refusal, Shared, Sums, anchor_picker, axis_field, chip, choice_tiles, colour_field,
    colour_field_of_light, dial,
    drawing::floating_content,
    field, inline_edit, key_field,
    kit::*,
    light_colour_field, number_field, panel, picker_grid, property_row,
    room::{Kept, Room, notes, takes_moves},
    search_field, select_field, single_reference_field, slider, tag_field, triple_field,
    with_maths, with_parameters, with_typed_in,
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
        stepped: false,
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

#[test]
fn a_number_typed_and_left_within_one_frame_is_kept() {
    let (heard, says) = notes();
    let kept = Rc::new(Cell::new(None));
    let keeps = kept.clone();
    let mut room = Room::of(move || {
        let value = remember(|| 8.0);
        keeps.set(Some(value));
        let says = says.clone();
        column().children(move || {
            let says = says.clone();
            let sets = move |to: f64| {
                value.set(to);
                says(to.to_string());
            };
            number_field(value.get(), sets, "Width").modifier(wide(150.0));
            let other = Modifier::new().size(Dp(10.0), Dp(10.0));
            boxed().modifier(other.focusable());
        });
    });
    let value = kept.get().expect("it is shown");
    room.click_on("Width");
    room.holding(ModifiersState::CONTROL, |room| room.letter("a"));
    room.ui.inject_text("12");
    let tab = KeyboardEvent::named(NamedKey::Tab, ElementState::Pressed);
    room.ui.inject_key_event(tab);
    room.ui.frames(3);
    assert_eq!(room.typed_in(), None);
    assert_eq!(*heard.borrow(), ["12"]);
    assert_eq!(value.get(), 12.0);
}

#[test]
fn a_search_emptied_is_left_by_the_next_escape() {
    let left = Rc::new(Cell::new(0));
    let leaves = left.clone();
    let mut room = Room::of(move || {
        let words = remember(String::new);
        let leaves = leaves.clone();
        search_field(words.get(), move |to: String| words.set(to), "Find")
            .modifier(wide(200.0))
            .focused(true)
            .on_escape(move || {
                leaves.set(leaves.get() + 1);
                true
            });
    });
    room.typed("oak");
    room.key(NamedKey::Escape);
    assert_eq!((left.get(), room.typed_in()), (0, Some(String::new())));
    room.key(NamedKey::Escape);
    assert_eq!(left.get(), 1);
    room.typed("a");
    room.key(NamedKey::Backspace);
    room.key(NamedKey::Escape);
    assert_eq!(left.get(), 2);
}

/// The number under the pointer, wherever it started: the same way always multiplies by the same.
#[test]
fn a_wide_range_is_dragged_by_what_it_multiplies() {
    fn after(from: f64, limits: Limits) -> f64 {
        let kept = Rc::new(Cell::new(from));
        let keeps = kept.clone();
        let mut room = Room::of(move || {
            let value = remember(|| from);
            let keeps = keeps.clone();
            let sets = move |to: f64| {
                value.set(to);
                keeps.set(to);
            };
            number_field(value.get(), sets, "Width")
                .modifier(wide(150.0))
                .limits(limits);
        });
        let [x, y] = room.middle("Width");
        room.press(x, y);
        for step in 1..=10 {
            room.move_to(x + 4.0 * step as f32, y);
        }
        room.let_go(x + 40.0, y);
        kept.get()
    }
    let straight = Limits::new(0.0, 100.0);
    let wide = Limits {
        min: 0.01,
        logarithmic: true,
        ..straight
    };
    // At 115 of 150, its fill ending within 2 of either side.
    let to = after(0.1, wide);
    assert_eq!(to, after(10.0, wide));
    let share = f64::from(wide.filled(Some(to)));
    assert!((share - 113.0 / 146.0).abs() < 0.01, "{to}");
    // With nothing to multiply from, it is straight.
    let nothing = Limits {
        logarithmic: true,
        ..straight
    };
    assert_eq!(after(10.0, straight), after(10.0, nothing));
    assert_eq!(wide.filled(Some(1.0)), 0.5);
}

/// What is around takes a press at once, or a later movement, in either pass: the number stays as it was, and is not
/// entered.
#[test]
fn a_gesture_of_what_is_around_leaves_the_number() {
    let early = (0..=8).map(|from| (PointerEventPass::Initial, from));
    // In the Main pass what the field drags is used already, so only what comes before the drag can be taken.
    for (pass, from) in early.chain([(PointerEventPass::Main, 1)]) {
        let (heard, says) = notes();
        let live = Rc::new(Cell::new(10.0));
        let shows = live.clone();
        let mut room = Room::of(move || {
            let (says, shows) = (says.clone(), shows.clone());
            let around = Modifier::new().pointer_input_once(move |mut scope| async move {
                let mut heard = -1;
                loop {
                    let mut event = scope.await_pointer_event(pass).await;
                    if event.is_pressed(PressKeyEventType::Left) {
                        heard += 1;
                    }
                    if heard >= from {
                        event.consume();
                    }
                }
            });
            boxed().modifier(around).children(move || {
                let (says, shows) = (says.clone(), shows.clone());
                number_field(10.0, move |to: f64| says(to.to_string()), "Width")
                    .modifier(wide(150.0))
                    .on_live(move |to: f64| shows.set(to));
            });
        });
        let [x, y] = room.middle("Width");
        let at = |by: f32| PxPosition::from_f32_xy(x + by, y);
        room.ui.touch_start(1, at(0.0));
        room.ui.frames(1);
        for by in std::iter::once(2.0).chain((1..=10).map(|step| 2.0 + 8.0 * step as f32)) {
            room.ui.touch_move(1, at(by));
            room.ui.frames(1);
        }
        room.ui.touch_end(1);
        room.ui.frames(2);
        assert!(heard.borrow().is_empty(), "{pass:?} from {from}: {heard:?}");
        assert_eq!(live.get(), 10.0, "{pass:?} from {from}");
        assert_eq!(room.typed_in(), None, "{pass:?} from {from}");
    }
}

#[test]
fn a_slider_dragged_by_what_is_around_goes_back() {
    let (heard, says) = notes();
    let kept = Rc::new(Cell::new(None));
    let keeps = kept.clone();
    let mut room = Room::of(move || {
        let value = remember(|| 5.0);
        keeps.set(Some(value));
        let moves = Rc::new(Cell::new(0));
        let taking = move || {
            moves.set(moves.get() + 1);
            moves.get() > 4
        };
        let says = says.clone();
        boxed()
            .modifier(takes_moves(Modifier::new(), taking))
            .children(move || {
                let says = says.clone();
                let sets = move |to: f64| says(to.to_string());
                slider(value.get(), sets, Limits::new(0.0, 10.0), "Wear", "")
                    .modifier(wide(200.0))
                    .on_live(move |to: f64| value.set(to));
            });
    });
    let at = room.bounds("Wear");
    let y = f64::midpoint(at.y0, at.y1) as f32;
    let at = |by: f32| PxPosition::from_f32_xy(at.x0 as f32 + by, y);
    room.ui.touch_start(1, at(0.0));
    room.ui.frames(1);
    for step in 1..=8 {
        room.ui.touch_move(1, at(4.0 * step as f32));
        room.ui.frames(1);
    }
    room.ui.touch_end(1);
    room.ui.frames(2);
    assert!(heard.borrow().is_empty(), "{heard:?}");
    assert_eq!(kept.get().expect("a value").get(), 5.0);
}

/// Undone, refused, or held to what it was: typed in again, a number begins from its value, not from what was typed
/// last.
#[test]
fn a_number_is_typed_in_again_from_its_value() {
    for takes in [(|to| to) as fn(f64) -> f64, |_| 2.0] {
        let kept = Rc::new(Cell::new(None));
        let keeps = kept.clone();
        let mut room = Room::of(move || {
            let value = remember(|| 2.0);
            keeps.set(Some(value));
            number_field(value.get(), move |to: f64| value.set(takes(to)), "Width")
                .modifier(wide(150.0));
        });
        let value = kept.get().expect("a value");
        room.click_on("Width");
        room.written_over("5");
        room.key(NamedKey::Enter);
        assert_eq!(value.get(), takes(5.0));
        value.set(2.0);
        room.ui.frames(2);
        room.click_on("Width");
        assert_eq!(room.typed_in().as_deref(), Some("2"));
    }
}

/// One the program does not take, and stays as it was.
#[test]
fn a_text_not_taken_goes_back_to_its_value() {
    let (heard, says) = notes();
    let mut room = Room::of(move || {
        field("Bore", says.clone(), "Name").modifier(wide(150.0));
    });
    room.click_on("Bore");
    room.written_over("Shaft");
    room.key(NamedKey::Enter);
    assert_eq!(*heard.borrow(), ["Shaft"]);
    assert!(room.says("Bore") && !room.says("Shaft"));
}

#[test]
fn a_line_stands_between_the_groups_of_a_select() {
    let (heard, says) = notes();
    let mut room = Room::of(move || {
        let under = |value, name: &str| Pickable {
            line: true,
            ..Pickable::new(value, name)
        };
        let blends = vec![
            Pickable::new(0, "Normal"),
            under(1, "Darken"),
            Pickable::new(2, "Multiply"),
            under(3, "Lighten"),
        ];
        let says = says.clone();
        select_field(blends, 0, move |to: i32| says(to.to_string()), "Blend").modifier(wide(150.0));
    });
    room.click_on("Blend");
    let y = |room: &Room, name: &str| room.middle(name)[1];
    let over = y(&room, "Lighten") - y(&room, "Multiply");
    let plain = y(&room, "Multiply") - y(&room, "Darken");
    assert!(over > plain, "no line over Lighten");
    room.click_on("Lighten");
    assert_eq!(*heard.borrow(), ["3"]);
}

/// Letters and Enter that come within one frame: what the last frame listed is no longer what was asked for.
#[test]
fn a_searched_choice_takes_what_is_typed_before_it_is_drawn() {
    let (heard, says) = notes();
    let mut room = Room::of(move || {
        let fonts = ('a'..='t').map(|name| Pickable::new(name, format!("Font {name}")));
        let says = says.clone();
        select_field(
            fonts.collect(),
            'a',
            move |to: char| says(to.into()),
            "Font",
        )
        .modifier(wide(150.0));
    });
    room.click_on("Font");
    room.ui.frames(2);
    room.entered_at_once("font k");
    assert_eq!(*heard.borrow(), ["k"]);
}

/// Thousands of fonts: only the rows in view are there, the keys and letters go about all of them, and filters narrow
/// them.
#[test]
fn a_long_list_of_choices_draws_only_what_is_in_view() {
    let kept = Rc::new(Cell::new(None));
    let keeps = kept.clone();
    let drawn = Rc::new(RefCell::new(HashSet::new()));
    let draws = drawn.clone();
    let mut room = Room::of(move || {
        let (chosen, even) = (remember(|| 1500), remember(|| false));
        keeps.set(Some(chosen));
        let fonts = (0..2000).map(|at| {
            let draws = draws.clone();
            Pickable::new(at, format!("Font {at}")).picture(move || {
                draws.borrow_mut().insert(at);
            })
        });
        select_field(
            fonts.collect(),
            chosen.get(),
            move |to| chosen.set(to),
            "Font",
        )
        .modifier(wide(150.0))
        .filters(move || {
            chip("Even", even.get(), move |now| even.set(now));
        })
        .passes(move |at| !even.get() || at % 2 == 0);
    });
    room.click_on("Font");
    room.ui.frames(3);
    let count = drawn.borrow().len();
    assert!(count < 60, "{count} rows drawn");
    assert_eq!(room.all("Font 1500").len(), 1, "only the open list");
    for _ in 0..20 {
        room.key(NamedKey::ArrowDown);
    }
    room.ui.frames(3);
    assert!(room.says("Font 1520"));
    room.click_on("Even");
    room.ui.frames(3);
    assert!(!room.says("Font 1501"));
    // The press left the keys with the search.
    assert_eq!(room.typed_in().as_deref(), Some(""));
    room.typed("199");
    room.ui.frames(3);
    assert!(room.says("Font 1990"));
    assert!(!room.says("Font 1991"));
    room.key(NamedKey::Enter);
    let chosen = kept.get().expect("a choice").get();
    assert!(chosen % 2 == 0 && chosen != 1500, "{chosen}");
}

#[test]
fn three_lettered_numbers_fit_beside_their_name_and_stay_there_while_typed() {
    let kept = Rc::new(Cell::new(None));
    let keeps = kept.clone();
    let mut room = Room::of(move || {
        let across = remember(|| 200.0);
        keeps.set(Some(across));
        // A panel 308 wide, with 12 at its sides.
        boxed().modifier(wide(284.0)).children(move || {
            let first = Part::new(across.get(), move |to| across.set(to));
            let (second, third) = (Part::new(52.0, |_| {}), Part::new(148.0, |_| {}));
            triple_field("Inside", ["W", "H", "D"], first, second, third)
                .unit(Measure::MILLIMETRES);
        });
    });
    let tops = ["W", "H", "D"].map(|word| room.bounds(&format!("Inside {word}")).y0);
    assert!(tops.iter().all(|top| *top == tops[0]), "{tops:?}");
    assert!(tops[0] < 14.0, "beside the name: {tops:?}");
    room.click_on("Inside W");
    room.written_over("200 + 1000000");
    room.ui.frames(2);
    assert_eq!(room.bounds("Inside W").y0, tops[0]);
    room.key(NamedKey::Enter);
    assert_eq!(kept.get().map(|across| across.get()), Some(1_000_200.0));
}

#[test]
fn a_picture_stands_in_a_reference_only_where_it_points() {
    let kept = Rc::new(Cell::new(None));
    let keeps = kept.clone();
    let mut room = Room::of(move || {
        let value = remember(|| Some("Steel".to_owned()));
        keeps.set(Some(value));
        single_reference_field(value.get(), || {}, "Material")
            .modifier(wide(200.0))
            .picture(|| {
                boxed().modifier(Modifier::new().semantics(SemanticsArgs::labelled("ball")));
            });
    });
    assert!(room.says("ball"));
    kept.get().expect("a value").set(None);
    room.ui.frames(2);
    assert!(!room.says("ball"));
}

/// Beside its field alone it would lie over the names of the panel's other values.
#[test]
fn a_colours_picker_opens_clear_of_the_panel_it_is_in() {
    let mut room = Room::sized(1000, 700, || {
        let place = Modifier::new().padding(Padding::new(Dp(500.0), Dp::ZERO, Dp::ZERO, Dp::ZERO));
        let rows = || {
            property_row("Base colour", || {
                colour_field(Color::RED, |_| {}, "Its colour")
                    .modifier(Modifier::new().weight(1.0));
            });
        };
        panel("Material", rows).modifier(place.width(Dp(288.0)));
    });
    room.click_on("Its colour");
    room.wait(100);
    let field = room.bounds("Strength and light");
    assert_eq!(field.x1, 500.0 - 10.0 - 12.0);
}

/// A dialog opened from a panel is no part of it.
#[test]
fn a_colours_picker_in_a_dialog_opens_beside_its_field() {
    let mut room = Room::sized(1000, 700, || {
        let place = |left: f64| {
            let clear = Padding::new(Dp(left), Dp::ZERO, Dp::ZERO, Dp::ZERO);
            Modifier::new().padding(clear).width(Dp(288.0))
        };
        let within = move || {
            popup(WindowOrigin).child(move || {
                let dialog = place(500.0).floating(Floating::Dialog);
                boxed().modifier(dialog).children(|| {
                    floating_content(|| {
                        colour_field(Color::RED, |_| {}, "Its colour");
                    });
                });
            });
        };
        panel("Material", within).modifier(place(100.0));
    });
    let anchor = room.bounds("Its colour");
    room.click_on("Its colour");
    room.wait(100);
    let field = room.bounds("Strength and light");
    assert_eq!(field.x1, anchor.x0 - 10.0 - 12.0);
}

#[test]
fn a_light_is_typed_by_numbers_above_one_or_as_a_colour() {
    let light = LightColour::new;
    let typed = LightColour::typed;
    assert_eq!(typed("4, 0.5, 0", false), Some(light(4.0, 0.5, 0.0)));
    assert_eq!(typed("2", false), Some(light(2.0, 2.0, 2.0)));
    assert_eq!(typed("#FF0000", true), Some(light(1.0, 0.0, 0.0)));
    assert_eq!(typed("1, 2", false), None);
    assert_eq!(typed("-1, 0, 0", false), None);
    let half = light(4.0, 1.0, 0.0).alpha(0.5);
    assert_eq!(typed("4, 1, 0, 0.5", false), Some(half));
    assert_eq!(typed("#FF0000 ×4", true), Some(light(4.0, 0.0, 0.0)));
    assert_eq!(typed("×4", true), None);
    // Drawn as bright as a screen is, whatever it is.
    let bright = light(4.0, 2.0, 0.0);
    assert_eq!(bright.drawn(false).to_srgba8(), [255, 128, 0, 255]);
    assert_eq!(
        bright.alpha(0.5).drawn(false).to_srgba8(),
        [255, 128, 0, 128]
    );
}

#[test]
fn a_colour_above_white_is_its_code_and_its_strength() {
    let (colour, set) = (Kept::new(), Kept::new());
    let keeps = (colour.clone(), set.clone());
    let mut room = Room::sized(900, 700, move || {
        let colour = keeps.0.here(LightColour::new(1.0, 0.0, 0.0));
        let set = keeps.1.here(Vec::new());
        let place = Modifier::new().padding(Padding::new(Dp(300.0), Dp::ZERO, Dp::ZERO, Dp::ZERO));
        boxed().modifier(place).children(move || {
            colour_field_of_light(
                colour.get(),
                move |now| {
                    colour.set(now);
                    set.with_mut(|set| set.push(now));
                },
                "Glow",
            )
            .modifier(wide(200.0))
            .on_live(move |now| colour.set(now))
            .linear(true);
        });
    });
    assert!(room.says("#FF0000"));
    let [x, y] = room.middle("Glow");
    room.click(x, y);
    room.ui.frames(3);
    let typed = |room: &mut Room, words: &str, into: &str| {
        room.click_field(into);
        room.written_over(words);
        room.key(NamedKey::Enter);
        colour.get()
    };
    let light = LightColour::new;
    assert_eq!(typed(&mut room, "4", "Intensity"), light(4.0, 0.0, 0.0));
    // Another colour is as strong; numbers and a strength typed behind a code say it themselves.
    assert_eq!(typed(&mut room, "#00FF00", "Hex"), light(0.0, 4.0, 0.0));
    assert_eq!(typed(&mut room, "3, 1.5, 0", "Hex"), light(3.0, 1.5, 0.0));
    assert_eq!(
        typed(&mut room, "#0000FF x2.5", "Hex"),
        light(0.0, 0.0, 2.5)
    );
    assert!(set.get().is_empty());
    room.click(x, y);
    assert_eq!(set.get(), [light(0.0, 0.0, 2.5)]);
    assert!(room.says("#0000FF ×2.5"));
}

/// The program is told of the last colour picked though its window closes with the picker open.
#[test]
fn a_colour_picked_is_kept_as_the_window_closes() {
    let (heard, says) = notes();
    let mut room = Room::sized(900, 700, move || {
        let says = says.clone();
        let place = Modifier::new().padding(Padding::new(Dp(300.0), Dp::ZERO, Dp::ZERO, Dp::ZERO));
        boxed().modifier(place).children(move || {
            let says = says.clone();
            colour_field(
                Color::RED,
                move |now: Color| says(format!("{:?}", now.to_srgba8())),
                "Glow",
            )
            .modifier(wide(200.0));
        });
    });
    room.click_on("Glow");
    room.ui.frames(3);
    room.click_field("Hex");
    room.written_over("#00FF00");
    room.key(NamedKey::Enter);
    assert!(heard.borrow().is_empty());
    drop(room);
    assert_eq!(*heard.borrow(), ["[0, 255, 0, 255]"]);
}

#[test]
fn a_lights_opacity_is_its_fourth_number_where_it_has_one() {
    let (colour, opacity) = (Kept::new(), Kept::new());
    let keeps = (colour.clone(), opacity.clone());
    let mut room = Room::of(move || {
        let colour = keeps.0.here(LightColour::new(3.0, 1.0, 0.0).alpha(0.5));
        let opacity = keeps.1.here(true);
        light_colour_field(colour.get(), move |now| colour.set(now), "Glow").opacity(opacity.get());
    });
    let typed = |room: &mut Room, words: &str| {
        room.click(100.0, 16.0);
        room.written_over(words);
        room.key(NamedKey::Enter);
        colour.get()
    };
    let now = typed(&mut room, "2, 1, 0, 0.25");
    assert_eq!(now, LightColour::new(2.0, 1.0, 0.0).alpha(0.25));
    opacity.set(&mut room, false);
    let now = typed(&mut room, "4, 1, 0");
    assert_eq!(now, LightColour::new(4.0, 1.0, 0.0).alpha(0.25));
}

#[test]
fn a_press_on_anything_else_ends_a_name() {
    let (heard, says) = notes();
    let mut room = Room::of(move || {
        let (names, ends) = (says.clone(), says.clone());
        column().children(move || {
            let (names, ends) = (names.clone(), ends.clone());
            let named = move |name| names(format!("named {name}"));
            inline_edit("Seat", named, move |_| ends("ended".into()))
                .modifier(wide(200.0))
                .takes_empty(true);
        });
    });
    room.written_over(" ");
    room.key(NamedKey::Backspace);
    room.click(100.0, 14.0);
    assert!(heard.borrow().is_empty());
    room.click(100.0, 100.0);
    assert_eq!(*heard.borrow(), ["named ", "ended"]);
}

#[test]
fn a_program_sees_the_keys_of_every_text_typed_in() {
    let (heard, says) = notes();
    let mut room = Room::of(move || {
        let says = says.clone();
        let hears = Modifier::new().on_preview_key_event(move |event| {
            if event.is_key_down() {
                says("down".into());
            }
            false
        });
        with_typed_in(hears, || {
            inline_edit("Seat", |_| {}, |_| {}).modifier(wide(200.0));
        });
    });
    room.letter("b");
    assert_eq!(heard.borrow().len(), 1);
}

#[test]
fn tiles_are_walked_across_and_down() {
    let shape = Kept::new();
    let keeps = shape.clone();
    let mut room = Room::of(move || {
        let shape = keeps.here('A');
        let tile = |of| Choice::new(of, format!("Shape {of}")).enabled(of != 'C');
        let tiles = "ABCDE".chars().map(tile).collect();
        choice_tiles(tiles, shape.get(), move |now| shape.set(now));
    });
    room.click_on("Shape A");
    let mut press = |key| {
        room.key(key);
        shape.get()
    };
    assert_eq!(press(NamedKey::ArrowDown), 'D');
    assert_eq!(press(NamedKey::ArrowDown), 'D');
    press(NamedKey::ArrowUp);
    press(NamedKey::ArrowRight);
    assert_eq!(press(NamedKey::ArrowRight), 'D');
}

#[test]
fn a_point_goes_back() {
    let (heard, says) = notes();
    let mut room = Room::of(move || {
        let says = says.clone();
        let part = || Part::new(1.0, |_| {});
        axis_field("Place", part(), part(), part())
            .changed("0, 0, 0".to_owned())
            .on_back(move || says("back".into()));
    });
    assert!(room.says("Place Y"));
    room.click_on("Back to the default: 0, 0, 0");
    assert_eq!(*heard.borrow(), ["back"]);
}

#[test]
fn a_stepped_range_fills_but_drags_by_its_step() {
    let spacing = Kept::new();
    let keeps = spacing.clone();
    let mut room = Room::of(move || {
        let spacing = keeps.here(1.0);
        number_field(spacing.get(), move |now| spacing.set(now), "Spacing")
            .modifier(wide(100.0))
            .step(0.1)
            .limits(Limits::new(0.0, 100.0).stepped());
    });
    room.press(20.0, 10.0);
    for at in 1..=43u8 {
        room.move_to(20.0 + f32::from(at), 10.0);
    }
    room.let_go(63.0, 10.0);
    assert!((spacing.get() - 2.0).abs() < 1e-9, "{}", spacing.get());
}

/// A field 104 wide, its fill 100, from `from`, that is dragged as `drags` does: what is set.
fn slid(from: f64, limits: Limits, step: f64, drags: impl FnOnce(&mut Room)) -> f64 {
    let kept = Kept::new();
    let keeps = kept.clone();
    let mut room = Room::of(move || {
        let value = keeps.here(from);
        number_field(value.get(), move |now| value.set(now), "Size")
            .modifier(wide(104.0))
            .step(step)
            .limits(limits);
    });
    drags(&mut room);
    kept.get()
}

/// Past 3 px, wherever it was pressed and whatever it stood at.
#[test]
fn a_fills_end_is_dragged_under_the_pointer() {
    let ranges = [
        (0.0, 100.0, 1.0),
        (-100.0, 100.0, 1.0),
        (0.0, 1.0, 0.1),
        (0.0, 25.0, 1.0),
    ];
    for (min, max, step) in ranges {
        let limits = Limits::new(min, max);
        for pressed in [10.0, 90.0] {
            let to = slid(max, limits, step, |room| {
                room.drag([pressed, 10.0], [52.0, 10.0])
            });
            let share = limits.filled(Some(to));
            assert!(
                (share - 0.5).abs() <= 0.025,
                "{min} to {max}, {pressed}: {to}"
            );
        }
    }
    let limits = Limits::new(0.0, 100.0);
    let ends = |x: f32| slid(40.0, limits, 1.0, |room| room.drag([50.0, 10.0], [x, 10.0]));
    assert_eq!([ends(150.0), ends(-20.0)], [100.0, 0.0]);
    // Less is a press, which types.
    assert_eq!(ends(53.0), 40.0);
    let wide = Limits::new(0.01, 100.0).logarithmic();
    let to = slid(100.0, wide, 1.0, |room| {
        room.drag([10.0, 10.0], [52.0, 10.0])
    });
    assert!((wide.filled(Some(to)) - 0.5).abs() < 0.01, "{to}");
}

#[test]
fn shift_drags_a_fill_from_where_it_stands() {
    let limits = Limits::new(0.0, 100.0);
    let to = slid(80.0, limits, 1.0, |room| {
        room.press(20.0, 10.0);
        room.holding(ModifiersState::SHIFT, |room| {
            for x in 21..=60 {
                room.move_to(x as f32, 10.0);
            }
        });
        // It doesn't leap as Shift is let go.
        room.move_to(61.0, 10.0);
        room.let_go(61.0, 10.0);
    });
    assert!((82.0..=86.0).contains(&to), "{to}");
}

/// From 20, pressed at 35% and dragged to 85% of the way.
#[test]
fn a_fill_goes_to_the_pointer_and_with_shift_a_tenth_as_far() {
    let drags = |room: &mut Room| {
        room.press(37.0, 10.0);
        room.move_to(40.0, 10.0);
        for x in [41.0, 60.0, 87.0] {
            room.move_to(x, 10.0);
        }
        room.let_go(87.0, 10.0);
    };
    let limits = Limits::new(0.0, 100.0);
    assert_eq!(slid(20.0, limits, 1.0, drags), 85.0);
    let slowly = |room: &mut Room| room.holding(ModifiersState::SHIFT, drags);
    let to = slid(20.0, limits, 1.0, slowly);
    assert!((24.5..=25.0).contains(&to), "{to}");
}

/// With the pointer lying still.
#[test]
fn escape_puts_a_dragged_number_back_at_once() {
    let (heard, says) = notes();
    let mut room = Room::keyed(400, 500, move || {
        let lives = says.clone();
        number_field(40.0, |_| {}, "Size")
            .modifier(wide(104.0))
            .on_live(move |now: f64| lives(format!("{now}")))
            .limits(Limits::new(0.0, 100.0));
    });
    room.carry([20.0, 10.0], [82.0, 10.0]);
    assert_eq!(heard.borrow().last().map(String::as_str), Some("80"));
    room.key(NamedKey::Escape);
    assert_eq!(heard.borrow().last().map(String::as_str), Some("40"));
    let count = heard.borrow().len();
    room.move_to(60.0, 10.0);
    room.let_go(60.0, 10.0);
    assert_eq!(heard.borrow().len(), count);
}

#[test]
fn a_long_list_of_fonts_reads_only_what_is_seen_of_it() {
    let (heard, says) = notes();
    let mut room = Room::sized(400, 600, move || {
        let font = |at: i32| {
            let says = says.clone();
            let font =
                Pickable::new(at, format!("Font {at}")).on_shown(move || says(at.to_string()));
            if at == 1 {
                font.end(DittoIcons::CLOUD_DOWNLOAD, "Fetched when chosen")
            } else {
                font
            }
        };
        select_field((0..200).map(font).collect(), Shared::Mixed, |_| {}, "Font")
            .modifier(wide(200.0))
            .placeholder("Not set")
            .warns(true);
    });
    assert!(heard.borrow().is_empty());
    room.click(100.0, 14.0);
    room.ui.frames(3);
    let seen = heard.borrow();
    assert!(
        seen.contains(&"0".to_owned()) && seen.len() < 40,
        "{seen:?}"
    );
    assert!(room.says("Fetched when chosen"));
}
