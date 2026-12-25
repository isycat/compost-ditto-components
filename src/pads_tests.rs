//! What tells how it is pressed, code that is typed, and the field a program's own list fills.

use compost_ui::{MOUSE_POINTER_ID, PressKeyEventType, PxPosition, accesskit::Action};

use crate::{
    Syntax, code_editor,
    kit::*,
    press_pad,
    room::{Heard, Room, notes},
    rust_syntax,
    samples::fields::RUST,
    single_reference_field,
    time_ruler::{cell_at, cells_before},
};

fn pad(enabled: impl Fn() -> bool + 'static) -> (Room, Heard) {
    let (heard, says) = notes();
    let room = Room::of(move || {
        let (down, up) = (says.clone(), says.clone());
        press_pad(
            "Pad",
            move |since: Option<i64>| down(format!("down {since:?}")),
            move |held: i64| up(format!("up {held}")),
        )
        .enabled(enabled());
    });
    (room, heard)
}

/// The number at the end of what was heard.
fn last(said: &str) -> i64 {
    let digits = said.trim_end_matches(')');
    let at = digits.rfind(|here: char| !here.is_ascii_digit());
    digits[at.map_or(0, |at| at + 1)..]
        .parse()
        .expect("a number")
}

#[test]
fn a_pad_tells_how_long_it_was_held_and_how_long_after_the_last() {
    let (mut room, heard) = pad(|| true);
    let [x, y] = room.middle("Pad");
    room.press(x, y);
    room.wait(290);
    room.let_go(x, y);
    room.press(x, y);
    room.wait(50);
    // Held wherever the pointer goes.
    room.move_to(x + 300.0, y + 200.0);
    room.wait(50);
    room.let_go(x + 300.0, y + 200.0);
    let said = heard.borrow();
    assert_eq!(said.len(), 4, "{said:?}");
    assert_eq!(said[0], "down None");
    let (held, after, again) = (last(&said[1]), last(&said[2]), last(&said[3]));
    assert!((290..1000).contains(&held), "{said:?}");
    assert!(after >= held, "{said:?}");
    assert!((100..1000).contains(&again), "{said:?}");
}

#[test]
fn a_key_held_on_the_pad_is_one_press_and_a_screen_reader_presses_it() {
    use compost_ui::{KeyboardEvent, winit::event::ElementState};
    let (mut room, heard) = pad(|| true);
    room.focus_on("Pad");
    for state in [
        ElementState::Pressed,
        ElementState::Pressed,
        ElementState::Released,
    ] {
        room.ui
            .inject_key_event(KeyboardEvent::named(NamedKey::Space, state));
        room.ui.frames(1);
    }
    assert_eq!(heard.borrow().len(), 2, "{:?}", heard.borrow());
    let tree = room.ui.accessibility_snapshot().expect("a tree");
    let (id, _) = (tree.nodes.iter())
        .find(|(_, node)| node.supports_action(Action::Click))
        .expect("the pad");
    assert!(room.ui.accessibility_action(*id, Action::Click));
    assert_eq!(heard.borrow().len(), 4, "{:?}", heard.borrow());
}

#[test]
fn a_pad_that_is_off_is_not_pressed() {
    let (mut room, heard) = pad(|| false);
    room.click_on("Pad");
    assert!(heard.borrow().is_empty());
}

#[test]
fn a_pad_turned_off_while_held_is_not_released() {
    use std::{cell::Cell, rc::Rc};
    let kept: Rc<Cell<Option<State<bool>>>> = Rc::default();
    let given = kept.clone();
    let (mut room, heard) = pad(move || {
        let on = remember(|| true);
        given.set(Some(on));
        on.get()
    });
    let [x, y] = room.middle("Pad");
    room.press(x, y);
    let on = kept.get().expect("shown");
    room.ui.run(|| on.set(false));
    room.ui.frames(2);
    room.let_go(x, y);
    assert_eq!(*heard.borrow(), ["down None"]);
}

#[test]
fn a_rulers_cells_are_those_of_the_boards() {
    assert_eq!([200, 300].map(|limit| cells_before(limit, 1200)), [5, 8]);
    assert_eq!([0, 120, 290].map(|time| cell_at(time, 1200)), [0, 3, 7]);
    assert_eq!(cell_at(9_000_000, 1200), 31);
    assert_eq!(cells_before(5000, 1200), 32);
}

#[test]
fn a_programs_own_picker_is_opened_by_press_and_by_key() {
    let (heard, says) = notes();
    let mut room = Room::of(move || {
        let says = says.clone();
        single_reference_field("Oak", move || says("open".into()), "Finish")
            .modifier(Modifier::new().width(Dp(200.0)));
    });
    room.click_on("Oak");
    room.key(NamedKey::Enter);
    assert_eq!(*heard.borrow(), ["open", "open"]);
}

/// An editor over `code`, and what it holds.
fn editor(code: &str, height: Option<f64>) -> (Room, impl Fn(&mut Room) -> String) {
    use std::{cell::Cell, rc::Rc};
    let kept: Rc<Cell<Option<State<String>>>> = Rc::default();
    let given = kept.clone();
    let code = code.to_owned();
    let room = Room::sized(500, 400, move || {
        let code = remember(|| code.clone());
        given.set(Some(code));
        let mut stands = Modifier::new().width(Dp(300.0));
        if let Some(height) = height {
            stands = stands.height(Dp(height));
        }
        code_editor(code.get(), move |now| code.set(now), "Code")
            .modifier(stands)
            .syntax(rust_syntax);
    });
    let code = kept.get().expect("shown");
    (room, move |room: &mut Room| room.ui.run(|| code.get()))
}

#[test]
fn a_tab_is_four_spaces_and_the_caret_stays_behind_them() {
    let (mut room, code) = editor("fn a() {\n}", Some(120.0));
    // At the end of its first line.
    room.click(250.0, 20.0);
    room.key(NamedKey::Enter);
    room.key(NamedKey::Tab);
    room.typed("b();");
    assert_eq!(code(&mut room), "fn a() {\n    b();\n}");
    room.typed("\n\tc();");
    assert_eq!(code(&mut room), "fn a() {\n    b();\n    c();\n}");
}

#[test]
fn escape_leaves_the_code_as_typed() {
    let (mut room, code) = editor("fn a() {\n}", Some(120.0));
    room.click(250.0, 42.0);
    room.typed("!");
    room.key(NamedKey::Escape);
    room.typed("?");
    assert_eq!(code(&mut room), "fn a() {\n}!");
}

#[test]
fn code_scrolls_in_its_room_and_grows_where_it_has_none() {
    let long: Vec<String> = (0..40).map(|line| format!("line {line}")).collect();
    let long = long.join("\n");
    let bottom = |room: &Room| {
        let at = room.labelled("Code").and_then(|node| node.bounds());
        at.expect("the code").y1
    };
    let (room, _) = editor(&long, None);
    assert!(bottom(&room) >= 380.0, "{}", bottom(&room));
    let (mut room, _) = editor(&long, Some(120.0));
    let top = |room: &Room| room.middle("Code")[1];
    let before = top(&room);
    room.ui.pointer_scroll(
        MOUSE_POINTER_ID,
        PxPosition::from_f32_xy(150.0, 60.0),
        0.0,
        -3000.0,
    );
    (0..10).for_each(|_| room.wait(100));
    room.click_with(PressKeyEventType::Left, 280.0, 100.0);
    room.typed("!");
    assert!(top(&room) <= before);
    assert!(room.says("Code"));
}

fn found(code: &str) -> Vec<(&str, Syntax)> {
    (rust_syntax(code).into_iter())
        .map(|span| (&code[span.range], span.syntax))
        .collect()
}

#[test]
fn rust_is_coloured_by_what_its_words_are() {
    let lamp = found(RUST);
    let first = "//! How bright a lamp is, and when it goes out.";
    assert_eq!(lamp[0], (first, Syntax::Comment));
    let has = |word: &str, syntax| assert!(lamp.contains(&(word, syntax)), "{word}");
    for word in ["use", "super", "pub", "fn", "mut", "let", "if", "false"] {
        has(word, Syntax::Keyword);
    }
    for word in ["dimmed", "named"] {
        has(word, Syntax::Declaration);
    }
    for word in ["lit", "number"] {
        has(word, Syntax::Field);
    }
    for word in ["saturating_sub", "format"] {
        has(word, Syntax::Function);
    }
    for word in ["lamp", "by"] {
        let mut of = lamp.iter().filter(|(here, _)| *here == word);
        assert!(of.all(|(_, syntax)| *syntax == Syntax::Parameter), "{word}");
        has(word, Syntax::Parameter);
    }
    has("level", Syntax::Local);
    has("0", Syntax::Number);
    for word in ["Lamp", "u8", "String"] {
        assert!(lamp.iter().all(|(here, _)| *here != word), "{word}");
    }
    assert_eq!(
        found(r#"let y = g("å\"", y.z, '\n')"#),
        [
            ("let", Syntax::Keyword),
            ("y", Syntax::Local),
            ("g", Syntax::Function),
            (r#""å\"""#, Syntax::String),
            ("y", Syntax::Local),
            ("z", Syntax::Field),
            (r"'\n'", Syntax::String),
        ]
    );
}

#[test]
fn code_left_unfinished_is_coloured_to_its_end() {
    for code in [
        "\"open",
        "/* open",
        "/*/",
        "'\\",
        "\"\\",
        "#[a",
        "#",
        "'a",
        "/* a\nb */ fn f",
        "1",
        "",
        "é'é'",
        "\"\\é",
    ] {
        let spans = rust_syntax(code);
        let fits = |range: &std::ops::Range<usize>| !range.is_empty() && range.end <= code.len();
        assert!(
            spans.iter().all(|span| fits(&span.range)),
            "{code}: {spans:?}"
        );
        assert!(
            spans
                .windows(2)
                .all(|two| two[0].range.end <= two[1].range.start),
            "{code}: {spans:?}"
        );
    }
}
