//! Enter in a value's field keeps the value and gives the keyboard back to what is around it.

use crate::{
    Part, Refusal, axis_field, dialog, field,
    kit::*,
    number_field, on_model_field, one_off_panel, pair_field, path_field,
    room::{Heard, Room, notes},
};

type Says = std::rc::Rc<dyn Fn(String)>;

fn shown(content: impl Fn(Says) + Clone + 'static) -> (Room, Heard) {
    let (heard, says) = notes();
    let says: Says = std::rc::Rc::new(says);
    let room = Room::of(move || {
        let (says, content) = (says.clone(), content.clone());
        column()
            .modifier(Modifier::new().width(Dp(300.0)))
            .children(move || content(says.clone()));
    });
    (room, heard)
}

#[test]
fn every_values_field_is_left() {
    type Shows = fn(Says);
    let fields: [(&str, Shows); 6] = [
        ("Value", |says| {
            field("a", move |to| says(to), "Value");
        }),
        ("Value", |says| {
            field("a", move |to| says(to), "Value").live(true);
        }),
        ("Value", |says| {
            number_field(1.0, move |to: f64| says(format!("{to}")), "Value");
        }),
        ("At Y", |says| {
            let y = Part::new(2.0, move |to| says(format!("{to}")));
            axis_field("At", Part::new(1.0, |_| {}), y, Part::new(3.0, |_| {}));
        }),
        ("Size H", |says| {
            let high = Part::new(2.0, move |to| says(format!("{to}")));
            pair_field("Size", ["W", "H"], Part::new(1.0, |_| {}), high);
        }),
        ("Value", |says| {
            path_field("/a", move |to| says(to), || {}, "Value");
        }),
    ];
    for (at, (name, content)) in fields.into_iter().enumerate() {
        for typed in [true, false] {
            let (mut room, heard) = shown(content);
            room.click_on(name);
            assert!(room.typed_in().is_some(), "{at} {name} is entered");
            if typed {
                room.written_over("7");
            }
            room.key(NamedKey::Enter);
            assert_eq!(room.typed_in(), None, "{at} {name} is left");
            assert_eq!(heard.borrow().len(), usize::from(typed), "{at} {name}");
        }
    }
}

#[test]
fn a_refused_value_stays() {
    for live in [false, true] {
        let (mut room, _) = shown(move |says| {
            field("a", move |to| says(to), "Value")
                .live(live)
                .check(|typed: String| typed.contains('/').then(|| Refusal::new("No slash.")));
        });
        room.click_on("Value");
        room.written_over("a/b");
        room.key(NamedKey::Enter);
        assert!(room.typed_in().is_some() && room.says("No slash."));
    }
    let (mut room, heard) = shown(|says| {
        number_field(1.0, move |to: f64| says(format!("{to}")), "Value");
    });
    room.click_on("Value");
    room.written_over("2 +");
    room.key(NamedKey::Enter);
    assert!(room.typed_in().is_some() && heard.borrow().is_empty());
}

#[test]
fn a_drag_or_an_arrow_right_after() {
    let (mut room, heard) = shown(|says| {
        let value = remember(|| 10.0);
        let sets = move |to: f64| {
            value.set(to);
            says(format!("{to}"));
        };
        number_field(value.get(), sets, "Value").modifier(Modifier::new().width(Dp(150.0)));
    });
    room.click_on("Value");
    room.written_over("20");
    room.key(NamedKey::Enter);
    room.key(NamedKey::ArrowUp);
    room.key(NamedKey::ArrowUp);
    assert_eq!(*heard.borrow(), ["20"], "Up is no longer the field's");
    let [x, y] = room.middle("Value");
    room.press(x, y);
    for by in 1..=10 {
        room.move_to(x + by as f32 * 4.0, y);
    }
    room.let_go(x + 40.0, y);
    let last = heard.borrow().last().and_then(|to| to.parse::<f64>().ok());
    assert!(last.is_some_and(|to| to > 20.0), "dragged to {last:?}");
}

/// Edited, a kept sum is kept as a sum, and Enter with nothing typed leaves it as it is; a plain number takes its place.
#[test]
fn a_kept_sum_gives_way_only_to_a_number_typed() {
    let (mut room, heard) = shown(|says| {
        let value = remember(|| 3.0);
        let sum = remember(|| Some("1 + 2".to_owned()));
        let now = format!("{:?} {}", sum.get(), value.get());
        remember_with_key(now.clone(), move || says(now.clone()));
        number_field(value.get(), move |to: f64| value.set(to), "Value")
            .sum_optional(sum.get())
            .on_sum(move |to| sum.set(to));
    });
    let mut enters = |typed: &str| {
        room.click_on("Value");
        if !typed.is_empty() {
            room.written_over(typed);
        }
        room.key(NamedKey::Enter);
        assert_eq!(room.typed_in(), None);
        heard.borrow().last().cloned()
    };
    assert_eq!(enters("1 + 3").as_deref(), Some("Some(\"1 + 3\") 4"));
    assert_eq!(enters("").as_deref(), Some("Some(\"1 + 3\") 4"));
    assert_eq!(enters("5").as_deref(), Some("None 5"));
}

#[test]
fn a_one_off_panel_has_the_keys_next() {
    for leaving in [NamedKey::Enter, NamedKey::Escape] {
        let (mut room, heard) = shown(|says| {
            let (main, cancel) = (says.clone(), says.clone());
            one_off_panel(
                "Fillet",
                move || main("main".into()),
                move || {
                    let says = says.clone();
                    number_field(1.0, move |to: f64| says(format!("{to}")), "Value");
                },
            )
            .on_cancel(move || cancel("cancel".into()));
        });
        room.click_on("Value");
        room.written_over("2");
        room.key(leaving);
        if leaving == NamedKey::Escape {
            room.key(leaving);
        }
        assert_eq!(room.typed_in(), None);
        room.key(leaving);
        let expected: &[&str] = match leaving {
            NamedKey::Enter => &["2", "main"],
            _ => &["cancel"],
        };
        assert_eq!(*heard.borrow(), expected);
    }
}

#[test]
fn with_nothing_typed_enter_is_the_dialogs_at_once() {
    let (mut room, heard) = shown(|says| {
        let main = says.clone();
        dialog("Rename", "Rename", move || main("main".into()), || {}).content(move || {
            let says = says.clone();
            number_field(1.0, move |to: f64| says(format!("{to}")), "Value");
        });
    });
    room.click_on("Value");
    room.key(NamedKey::Enter);
    assert_eq!(*heard.borrow(), ["main"]);
}

/// What the program does with Enter itself, it also says where the keyboard goes.
#[test]
fn a_program_that_takes_enter_keeps_the_field() {
    let (mut room, heard) = shown(|says| {
        field("a", |_| {}, "Value").on_enter(move || {
            says("used".into());
            true
        });
    });
    room.click_on("Value");
    room.key(NamedKey::Enter);
    assert!(room.typed_in().is_some());
    assert_eq!(*heard.borrow(), ["used"]);
}

#[test]
fn a_number_on_the_model_keeps_the_keyboard() {
    let (mut room, heard) = shown(|says| {
        let applies = says.clone();
        on_model_field(1.0, move |to: f64| says(format!("{to}")), "Value")
            .on_apply(move || applies("apply".into()));
    });
    room.click_on("Value");
    room.written_over("2");
    room.key(NamedKey::Enter);
    assert!(room.typed_in().is_some());
    assert_eq!(*heard.borrow(), ["2", "apply"]);
}
