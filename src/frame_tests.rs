//! What a window is framed with: its tabs, title bar, splits, places, preferences and start page.

use std::{cell::RefCell, rc::Rc};

use compost_ui::{
    MOUSE_POINTER_ID, PressKeyEventType, PxPosition, winit::keyboard::ModifiersState,
};

use crate::{
    BarPlace, Crumb, DittoIcons, DocumentTab, History, NavPlace, RecentDocument, Setting,
    SettingsPage, SettingsSection, SplitPlace, TabSet, TitleWindow, Tool, action_bar, breadcrumbs,
    first_run,
    kit::*,
    nav_pages, preferences,
    room::{Heard, Room, notes},
    scroll_column, split, start_page, tabs, title_bar,
};

fn shown(content: impl Fn(Says) + 'static) -> (Room, Heard) {
    let (heard, says) = notes();
    let says: Says = Rc::new(says);
    let room = Room::sized(1000, 700, move || content(says.clone()));
    (room, heard)
}

type Says = Rc<dyn Fn(String)>;

/// Three names this short make tabs of the least width, 96.
fn three(says: &Says, passing: bool) -> TabSet {
    let tabs = (["Alpha", "Beta", "Gamma"].iter())
        .map(|&name| {
            let says = says.clone();
            DocumentTab::new(name, name, DittoIcons::VIEW_IN_AR)
                .path(format!("/work/{name}"))
                .passing(passing && name == "Beta")
                .on_close(move || says(format!("close {name}")))
        })
        .collect();
    let [fronts, moves, tears, keeps] = [0; 4].map(|_| says.clone());
    TabSet::new(tabs, Some("Alpha"), move |key| {
        fronts(format!("front {key}"))
    })
    .on_move(move |key, to| moves(format!("{key} to {to}")))
    .on_tear(move |torn| tears(format!("{} off", torn.key)))
    .on_keep(move |key| keeps(format!("keep {key}")))
}

#[test]
fn a_tab_is_dragged_along_the_bar_or_off_it() {
    let (mut room, heard) = shown(|says| {
        tabs(three(&says, false));
    });
    room.drag([30.0, 20.0], [230.0, 20.0]);
    room.drag([30.0, 20.0], [60.0, 20.0]);
    room.drag([130.0, 20.0], [130.0, 60.0]);
    room.drag([130.0, 20.0], [130.0, 90.0]);
    assert_eq!(*heard.borrow(), ["Alpha to 1", "Beta off"]);
}

#[test]
fn a_tab_closes_by_its_cross_the_middle_button_and_its_menu() {
    let (mut room, heard) = shown(|says| {
        tabs(three(&says, false));
    });
    room.click_on("Close Alpha");
    room.click_with(PressKeyEventType::Middle, 120.0, 20.0);
    room.click_with(PressKeyEventType::Right, 130.0, 20.0);
    room.click_on("Close to the right");
    assert_eq!(
        *heard.borrow(),
        ["close Alpha", "close Beta", "close Gamma"]
    );
}

#[test]
fn a_double_press_keeps_a_passing_tab() {
    let (mut room, heard) = shown(|says| {
        tabs(three(&says, true));
    });
    room.double_click(130.0, 20.0);
    let heard = heard.borrow();
    for expected in ["keep Beta", "front Beta"] {
        assert!(heard.iter().any(|said| said == expected), "{heard:?}");
    }
}

/// A window that says what it is told.
struct SaidWindow(Rc<dyn Fn(String)>);

impl TitleWindow for SaidWindow {
    fn maximised(&self) -> bool {
        false
    }
    fn minimise(&self) {}
    fn toggle_maximised(&self) {
        (self.0)("large".into());
    }
    fn close(&self) {
        (self.0)("close".into());
    }
    fn start_move(&self) {
        (self.0)("move".into());
    }
}

#[test]
fn the_title_bar_moves_the_window_and_gives_up_its_name_then_its_search() {
    let width = Rc::new(RefCell::new(None));
    let keeps = width.clone();
    let (mut room, heard) = shown(move |says| {
        let wide = remember(|| 1000.0);
        *keeps.borrow_mut() = Some(wide);
        let says = says.clone();
        boxed()
            .modifier(Modifier::new().width(Dp(wide.get())))
            .children(move || {
                let searches = says.clone();
                let window = remember(|| Rc::new(SaidWindow(says.clone())) as Rc<dyn TitleWindow>);
                title_bar("ditto")
                    .mark(|| {
                        icon(DittoIcons::HOME);
                    })
                    .window(window.get())
                    .tabs(three(&says, false))
                    .on_search(move || searches("search".into()));
            });
    });
    let width = width.borrow().expect("a width");
    // Its picture is still called that once the name itself is gone.
    let named = |room: &Room| {
        let node = room.labelled("ditto").expect("a name");
        node.value() == Some("ditto")
    };
    assert!(named(&room));
    room.drag([450.0, 20.0], [480.0, 30.0]);
    room.double_click(450.0, 20.0);
    room.click_on("Close");
    assert_eq!(*heard.borrow(), ["move", "large", "close"]);
    // Beside its picture the search has its word while there is room for that.
    let search = |room: &Room| {
        let node = room.labelled("Search").expect("a search");
        let bounds = node.bounds().expect("a place");
        bounds.x1 - bounds.x0
    };
    width.set(830.0);
    room.ui.frames(3);
    assert!(!named(&room));
    assert!(search(&room) > 60.0);
    width.set(600.0);
    room.ui.frames(3);
    assert!(search(&room) <= 40.0);
}

#[test]
fn a_history_runs_every_step_down_to_the_one_pressed() {
    let (mut room, heard) = shown(|says| {
        let steps = ["Fillet", "Extrude", "Sketch"].map(str::to_owned);
        title_bar("ditto").history(History::new(
            steps.to_vec(),
            Vec::new(),
            move |count| says(format!("undo {count}")),
            |_| {},
        ));
    });
    room.click_on("Undo history");
    room.click_on("Extrude");
    assert_eq!(*heard.borrow(), ["undo 2"]);
}

#[test]
fn a_split_is_dragged_folds_and_goes_back() {
    let kept = Rc::new(RefCell::new(None));
    let keeps = kept.clone();
    let (mut room, _) = shown(move |_| {
        let place = SplitPlace::remember(Dp(300.0), None);
        *keeps.borrow_mut() = Some(place);
        split(
            place,
            || {
                text("one");
            },
            || {
                text("two");
            },
        );
    });
    let place = kept.borrow().expect("a place");
    let near = |expected: f64| {
        let size: f64 = place.saved().parse().expect("a size");
        assert!((size - expected).abs() <= 0.5, "{size}, not {expected}");
    };
    room.drag([303.0, 100.0], [403.0, 100.0]);
    near(400.0);
    room.drag([401.0, 100.0], [180.0, 100.0]);
    near(220.0);
    room.drag([221.0, 100.0], [50.0, 100.0]);
    assert!(place.folded());
    assert!(!room.says("one"));
    room.drag([1.0, 100.0], [251.0, 100.0]);
    near(250.0);
    room.double_click(251.0, 100.0);
    near(300.0);
}

#[test]
fn places_are_reached_by_their_numbers() {
    let (mut room, _) = shown(|_| {
        let at = remember(|| "a");
        let places = vec![
            NavPlace::new("a", "Keymap", DittoIcons::KEYBOARD),
            NavPlace::new("b", "Lighting", DittoIcons::TUNE),
        ];
        nav_pages(
            places,
            at.get(),
            move |to| at.set(to),
            |key: &str| {
                text(format!("page {key}"));
            },
        );
    });
    room.focus_on("Keymap");
    room.holding(ModifiersState::CONTROL, |room| room.letter("2"));
    room.ui.frames(3);
    assert!(room.says("page b"));
}

#[test]
fn a_place_keeps_its_scroll_while_another_shows() {
    let (mut room, _) = shown(|_| {
        let at = remember(|| "a");
        let places = vec![
            NavPlace::new("a", "Keymap", DittoIcons::KEYBOARD),
            NavPlace::new("b", "Lighting", DittoIcons::TUNE),
        ];
        nav_pages(
            places,
            at.get(),
            move |to| at.set(to),
            |page: &'static str| {
                scroll_column(move || {
                    text(format!("page {page}"));
                    spacer().modifier(Modifier::new().size(Dp(600.0), Dp(2000.0)));
                });
            },
        );
    });
    let top = room.middle("page a")[1];
    let at = PxPosition::from_f32_xy(400.0, 300.0);
    room.move_to(400.0, 300.0);
    room.ui.pointer_scroll(MOUSE_POINTER_ID, at, 0.0, -100.0);
    (0..10).for_each(|_| room.wait(100));
    let scrolled = room.middle("page a")[1];
    assert!(scrolled < top);
    room.click_on("Lighting");
    room.ui.frames(3);
    assert!(!room.says("page a"));
    room.click_on("Keymap");
    room.ui.frames(3);
    assert_eq!(room.middle("page a")[1], scrolled);
}

#[test]
fn the_middle_of_a_long_path_becomes_a_menu() {
    let (mut room, heard) = shown(|says| {
        let names = ["Assembly", "Bearing block", "Base plate", "Outline"];
        let path = (names.iter())
            .map(|&name| {
                let says = says.clone();
                Crumb::new(name, move || says(name.to_owned()))
            })
            .collect();
        breadcrumbs(path).modifier(Modifier::new().width(Dp(190.0)));
    });
    assert!(!room.says("Base plate"));
    room.click_on("…");
    room.click_on("Base plate");
    assert_eq!(*heard.borrow(), ["Base plate"]);
}

#[test]
fn the_search_of_preferences_finds_rows_of_every_page() {
    let (mut room, heard) = shown(|says| {
        let page = |key: &str, setting: Setting| {
            let section = SettingsSection::new(format!("Section of {key}"), vec![setting]);
            SettingsPage::new(key, key, DittoIcons::TUNE, vec![section])
        };
        let fog = Setting::new("Fog", || {}).others(vec!["mist".into()]);
        let pages = vec![
            page("General", Setting::new("Language", || {})),
            page("View", fog),
        ];
        preferences(pages, "General", move |key| says(key));
    });
    assert!(room.says("Language"));
    room.click_on("Search settings");
    room.typed("mist");
    room.ui.frames(3);
    assert!(room.says("Fog"));
    assert!(!room.says("Language"));
    room.click_on("General");
    assert_eq!(*heard.borrow(), ["General"]);
}

#[test]
fn typing_on_the_start_page_filters_and_enter_opens() {
    let (mut room, heard) = shown(|says| {
        let recent = (["Flange", "Hinge pin"].iter())
            .map(|&name| {
                let says = says.clone();
                let opens = move || says(name.to_owned());
                RecentDocument::new(name, format!("/work/{name}"), opens, || {})
            })
            .collect();
        start_page("ditto", "", DittoIcons::HOME, vec![], recent, vec![]);
    });
    room.letter("h");
    room.letter("i");
    room.ui.frames(3);
    assert!(!room.says("Flange"));
    room.key(NamedKey::Enter);
    assert_eq!(*heard.borrow(), ["Hinge pin"]);
}

#[test]
fn the_first_run_is_answered_by_a_press_on_either_picture() {
    let (mut room, heard) = shown(|says| {
        let hides = says.clone();
        first_run(
            move |fill| says(format!("{fill:?}")),
            || {},
            move || {
                let hides = hides.clone();
                let hide = move || hides("hide".into());
                let tool = Tool::new("Hide", DittoIcons::VISIBILITY_OFF, hide);
                action_bar(vec![vec![tool]], BarPlace::remember(None));
            },
        );
    });
    // On the bar in the picture, which is itself never pressed.
    room.click_in("Clicky", 195.0, 115.0);
    assert_eq!(*heard.borrow(), ["Clicky"]);
}
