//! What a window is framed with: its tabs, title bar, splits, places, preferences and start page.

use std::{cell::RefCell, rc::Rc};

use compost_ui::{
    MOUSE_POINTER_ID, PressKeyEventType, PxPosition, winit::keyboard::ModifiersState,
};

use crate::{
    BarPlace, Crumb, Diagrams, DittoIcons, DocumentTab, History, Key, MenuItem, NavPlace, PanelTab,
    Preset, PresetGroup, Progress, RecentDocument, Setting, SettingsPage, SettingsSection,
    SplitPlace, TabPlaces, TabSet, TitleWindow, Tool, action_bar, bottom_bar, breadcrumbs, button,
    ditto_theme, field, first_run,
    kit::*,
    nav_pages, notice_bar, panel_tabs, preferences,
    room::{Heard, Kept, Room, notes},
    scroll_column, second_view, settings_page_body, split, start_page, tabs, title_bar,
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
                    .mark(DittoIcons::HOME)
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

/// A program that still opens what the window shows leaves the window its own to move, put away and close.
#[test]
fn while_the_program_waits_only_the_windows_buttons_act_and_any_press_moves_it() {
    let kept = Rc::new(RefCell::new(None));
    let keeps = kept.clone();
    let (mut room, heard) = shown(move |says| {
        let waiting = remember(|| true);
        *keeps.borrow_mut() = Some(waiting);
        let own = says.clone();
        let window = remember(|| Rc::new(SaidWindow(own)) as Rc<dyn TitleWindow>);
        title_bar("ditto")
            .window(window.get())
            .menu(Vec::new)
            .tabs(three(&says, false))
            .waiting(waiting.get());
    });
    room.click_on("Alpha");
    room.click_on("Beta");
    assert!(heard.borrow().is_empty(), "{:?}", heard.borrow());
    let [x, y] = room.middle("Beta");
    room.drag([x, y], [x + 60.0, y]);
    room.click_on("Close");
    assert_eq!(*heard.borrow(), ["move", "close"]);
    kept.borrow().expect("a state").set(false);
    room.ui.frames(3);
    room.click_on("Beta");
    assert_eq!(
        heard.borrow().last().map(String::as_str),
        Some("front Beta")
    );
}

#[test]
fn a_fixed_tab_keeps_its_place_and_none_is_dragged_past_it() {
    let kept = Rc::new(RefCell::new(None));
    let keeps = kept.clone();
    let (mut room, heard) = shown(move |says| {
        let places = remember(TabPlaces::default).get();
        *keeps.borrow_mut() = Some(places.clone());
        let mut all = ["World", "Alpha", "Beta"]
            .map(|name| DocumentTab::new(name, name, DittoIcons::VIEW_IN_AR));
        all[0] = all[0].clone().fixed();
        let set = TabSet::new(all.to_vec(), Some("Alpha"), |_| {});
        let moves = move |key, to| says(format!("{key} to {to}"));
        tabs(set.on_move(moves).places(places));
    });
    room.drag([30.0, 20.0], [230.0, 20.0]);
    room.drag([240.0, 20.0], [10.0, 20.0]);
    assert_eq!(*heard.borrow(), ["Beta to 1"]);
    let places = kept.borrow().clone().expect("places");
    assert_eq!([10.0, 60.0, 400.0].map(|x| places.index_at(x)), [0, 1, 3]);
    let area = places.area().expect("an area");
    assert_eq!([area.x, area.y, area.height], [0.0, 0.0, 40.0]);
}

/// A tab that shows its icon alone is still named to a screen reader and in its tooltip, and as narrow whether saved or
/// not.
#[test]
fn a_tab_of_an_icon_alone() {
    let icon_only = |key, name| DocumentTab::new(key, name, DittoIcons::VIEW_IN_AR).icon_only();
    let kept = Rc::new(RefCell::new(None));
    let keeps = kept.clone();
    let (mut room, heard) = shown(move |says| {
        let unsaved = remember(|| false);
        *keeps.borrow_mut() = Some(unsaved);
        let (closes, fronts) = (says.clone(), says.clone());
        let all = vec![
            icon_only("g", "Game").unsaved(unsaved.get()),
            icon_only("l", "Level").on_close(move || closes("close".into())),
        ];
        tabs(TabSet::new(all, Some("l"), move |key| {
            fronts(format!("front {key}"));
        }));
    });
    room.click_on("Game");
    room.click_on("Close Level");
    assert_eq!(*heard.borrow(), ["front g", "close"]);
    let at = room.middle("Level");
    kept.borrow().expect("a state").set(true);
    room.ui.frames(3);
    assert_eq!(room.middle("Level"), at);
    let game = || icon_only("g", "Game");
    assert_eq!(game().tip(), "Game");
    assert_eq!(game().path("a/Game.scene").tip(), "a/Game.scene");
    assert_eq!(game().about("Ctrl+1").tip(), "Game\nCtrl+1");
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
fn the_list_of_preferences_marks_the_section_with_the_keys_and_holds_pages_under_pages() {
    let kept = Rc::new(RefCell::new(None));
    let keeps = kept.clone();
    let (mut room, _) = shown(move |_| {
        let section = |name: &'static str| {
            let setting = Setting::new(format!("{name} path"), move || {
                field("", |_| {}, name);
            });
            SettingsSection::new(name, vec![setting])
        };
        let under = SettingsPage::new("Kotlin", "Kotlin", DittoIcons::TUNE, Vec::new())
            .about("What Kotlin does")
            .content(|place| {
                text("All of Kotlin").modifier(place);
            });
        let sections = vec![section("Files"), section("Lines")];
        let code = SettingsPage::new("Code", "Code", DittoIcons::TUNE, sections);
        let open = remember(|| "Code".to_owned());
        *keeps.borrow_mut() = Some(open);
        preferences(vec![code.pages(vec![under])], open.get(), move |to| {
            open.set(to)
        });
    });
    let open = kept.borrow().expect("a page");
    let marked = |room: &Room, name: &str| {
        let words = room.all(name)[0].bounds().expect("a name");
        let tree = room.ui.accessibility_snapshot().expect("a tree");
        let chosen = tree
            .nodes
            .into_iter()
            .filter_map(|(_, node)| node.bounds().filter(|_| node.is_selected() == Some(true)));
        let mut round = chosen.filter(|at| at.y0 <= words.y0 && at.y1 >= words.y1);
        round.any(|at| at.x0 <= words.x0 && at.x1 >= words.x1)
    };
    assert!(marked(&room, "Files"));
    let fields = room.all("Lines").into_iter();
    let mut fields = fields.filter(|node| node.role() == Role::TextInput);
    let at = fields
        .next()
        .and_then(|node| node.bounds())
        .expect("a field");
    room.click(at.x0 as f32 + 20.0, at.y0 as f32 + 8.0);
    assert!(marked(&room, "Lines"));
    room.click_on("Kotlin");
    room.ui.frames(3);
    assert!(room.says("All of Kotlin"));
    // The sections fold as another page opens.
    assert!(!room.says("Files"));
    // A page with a layout of its own is found by its name, and opened.
    open.set("Code".to_owned());
    room.ui.frames(3);
    room.click_on("Search settings");
    room.typed("kotlin");
    let found = room.all("Kotlin")[1].bounds().expect("a button");
    room.click(found.x0 as f32 + 4.0, found.y0 as f32 + 4.0);
    assert_eq!(open.get(), "Kotlin");
}

#[test]
fn a_page_of_commands_keeps_its_own_top_and_names_each_group_once() {
    let (mut room, heard) = shown(|says| {
        let command = |name: &'static str| {
            Setting::new(name, || {}).row(move |_| {
                text(name);
            })
        };
        let bar = |name| command(name).group("The bar");
        let commands = vec![command("Find"), bar("Bold"), bar("Italic")];
        let section = SettingsSection::new("Text", commands).list();
        let page = SettingsPage::new("Keys", "Keys", DittoIcons::TUNE, vec![section])
            .on_reset(move || says("reset".into()))
            .changed(true)
            .top(|_| {
                text("Keys by");
            });
        settings_page_body(page);
    });
    assert_eq!(room.all("The bar").len(), 1);
    room.click_on("Restore defaults");
    assert_eq!(*heard.borrow(), ["reset"]);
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

/// The words sought stand first, whatever page they are on, and a name that only has their letters last.
#[test]
fn the_search_of_preferences_has_the_words_itself_first() {
    let (room, _) = shown(|_| {
        let page = |key: &str, names: &[&str]| {
            let settings = names.iter().map(|&name| Setting::new(name, || {}));
            let section = SettingsSection::new(format!("Section of {key}"), settings.collect());
            SettingsPage::new(key, key, DittoIcons::TUNE, vec![section])
        };
        let colours = Setting::new("Colours", || {}).about("Of the theme");
        let help = SettingsSection::new("", vec![colours]);
        let pages = vec![
            page("Keyboard", &["Select to the document start"]),
            page("Look", &["Panels", "Subthemes", "Themed icons"]),
            page("Code", &["Import a theme", "Font"]),
            SettingsPage::new("Help", "Help", DittoIcons::TUNE, vec![help]),
        ];
        preferences(pages, "Keyboard", |_| {}).query("Theme ");
    });
    let names = [
        "Import a theme",
        "Themed icons",
        "Subthemes",
        "Colours",
        "Select to the document start",
    ];
    let tops = names.map(|name| room.bounds(name).y0);
    assert!(tops.is_sorted(), "{tops:?}");
    assert!(!room.says("Font") && !room.says("Panels"));
}

/// The bar of a long list of pages has a lane beside the rows: the lit one ends before it, as wide as with no bar.
#[test]
fn the_bar_of_the_list_of_preferences_stands_beside_its_rows() {
    let (mut room, _) = shown(|_| {
        let page = |at: usize| {
            let setting = Setting::new(format!("Setting {at}"), || {});
            let section = SettingsSection::new("", vec![setting]);
            SettingsPage::new(
                format!("page {at}"),
                format!("Page {at}"),
                DittoIcons::TUNE,
                vec![section],
            )
        };
        preferences((0..40).map(page).collect(), "page 0", |_| {});
    });
    let top = |room: &Room| room.bounds("Page 39").y0;
    let before = top(&room);
    // Its lane takes the press, at the list's edge, and goes there.
    room.click(214.0, 600.0);
    room.ui.frames(3);
    assert!(top(&room) < before - 100.0, "{} from {before}", top(&room));
}

#[test]
fn typing_on_the_start_page_filters_and_enter_opens() {
    let (mut room, heard) = shown(|says| {
        let recent = (["Flange", "Hinge pin"].iter())
            .map(|&name| {
                let says = says.clone();
                let opens = move || says(name.to_owned());
                RecentDocument::new(name, format!("/work/{name}"), opens).picture(|| {})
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
fn a_narrow_window_lists_its_documents_under_the_name_of_the_one_in_front() {
    let (heard, says) = notes();
    let mut room = Room::sized(390, 600, move || {
        let says: Says = Rc::new(says.clone());
        ditto_theme(move || {
            let says = says.clone();
            narrow(says);
        })
        .touch(true)
        .reduce_motion(true);
    });
    assert!(!room.says("ditto"));
    room.click_on("Open documents");
    room.click_on("Close Hinge");
    assert!(!room.says("Close Hinge"));
    room.click_on("New");
    assert!(!room.says("Close Gearbox"));
    room.click_on("Menu");
    room.click_on("Start");
    room.click_on("Undo Fillet");
    let undo = room.middle("Undo Fillet");
    room.finger_down(undo);
    room.wait(600);
    room.finger_up();
    room.click_on("Extrude");
    assert_eq!(*heard.borrow(), ["new", "home", "undo 1", "undo 2"]);
}

#[compost]
fn narrow(says: Rc<dyn Fn(String)>) {
    let open = remember(|| vec!["Gearbox", "Hinge"]);
    let hears = move |word: &'static str| {
        let says = says.clone();
        move || says(word.to_owned())
    };
    let steps = ["Fillet", "Extrude", "Sketch"].map(str::to_owned).to_vec();
    column()
        .modifier(Modifier::new().fill_max_size())
        .children(move || {
            let tabs = (open.get().into_iter())
                .map(|name| {
                    DocumentTab::new(name, name, DittoIcons::VIEW_IN_AR)
                        .on_close(move || open.with_mut(|open| open.retain(|one| *one != name)))
                })
                .collect();
            let set = TabSet::new(tabs, Some("Gearbox"), |_| {}).on_add(hears("new"));
            title_bar("ditto")
                .menu(|| vec![MenuItem::new("Save", || {}).into()])
                .on_home(hears("home"))
                .on_search(|| {})
                .tabs(set);
            spacer().modifier(Modifier::new().weight(1.0));
            let undone = hears.clone();
            let on_undo = move |steps: usize| match steps {
                1 => undone("undo 1")(),
                2 => undone("undo 2")(),
                _ => undone("undo more")(),
            };
            bottom_bar().history(History::new(steps.clone(), Vec::new(), on_undo, |_| {}));
        });
}

#[test]
fn groups_of_presets_stand_side_by_side_under_one_name() {
    let group = |(name, presets): (&str, &[&str])| PresetGroup {
        name: name.to_owned(),
        presets: (presets.iter())
            .map(|&preset| Preset::new(preset, Diagrams::page(), || {}))
            .collect(),
    };
    let groups = [
        ("Pages", ["Page"].as_slice()),
        ("Labels", &["Address labels", "Stickers"]),
    ];
    let (room, _) = shown(move |_| {
        let groups = groups.map(group).to_vec();
        start_page("ditto", "", DittoIcons::HOME, vec![], vec![], groups)
            .presets_name("New from a preset");
    });
    assert!(room.says("New from a preset"));
    assert_eq!(room.bounds("Pages").y0, room.bounds("Labels").y0);
}

#[test]
fn a_preset_is_found_by_the_line_under_its_name() {
    let (mut room, heard) = shown(|says| {
        let presets = [("Mailer", "FEFCO 0427"), ("Slotted box", "FEFCO 0201")]
            .map(|(name, line)| {
                let says = says.clone();
                Preset::new(name, Diagrams::mailer(), move || says(name.to_owned())).line(line)
            })
            .to_vec();
        let boxes = PresetGroup {
            name: "Boxes".to_owned(),
            presets,
        };
        start_page("ditto", "", DittoIcons::HOME, vec![], vec![], vec![boxes]);
    });
    assert!(room.says("FEFCO 0427"));
    for letter in ["0", "2", "0"] {
        room.letter(letter);
    }
    room.ui.frames(3);
    assert!(!room.says("Mailer"));
    room.key(NamedKey::Enter);
    assert_eq!(*heard.borrow(), ["Slotted box"]);
}

#[test]
fn a_start_page_of_directories_says_where_each_lies_and_searches_once_typed() {
    let (mut room, heard) = shown(|says| {
        let recent = (["compose-lib", "dittocad"].iter())
            .map(|&name| {
                let says = says.clone();
                let opens = move || says(name.to_owned());
                RecentDocument::new(name, format!("~/w/{name}"), opens)
            })
            .collect();
        start_page("ditto", "", DittoIcons::HOME, vec![], recent, vec![])
            .recent_name("Opened lately")
            .search(None)
            .side(|| {
                text("Version 1");
            })
            .below(|| {
                text("New here?");
            });
    });
    for words in ["Opened lately", "~/w/dittocad", "Version 1", "New here?"] {
        assert!(room.says(words), "{words}");
    }
    room.letter("c");
    room.letter("o");
    room.ui.frames(3);
    assert!(room.says("co"));
    assert!(!room.says("~/w/dittocad"));
    room.click_on("compose-lib");
    assert_eq!(*heard.borrow(), ["compose-lib"]);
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

#[test]
fn a_note_stands_below_its_setting() {
    let mut room = Room::sized(1200, 700, || {
        let standard = Setting::new("Preview", || {}).about("Shows the output");
        let required = Setting::new("Pattern", || {}).note("Use $file for the path");
        let sections = vec![SettingsSection::new("Files", vec![standard, required])];
        let page = SettingsPage::new("View", "View page", DittoIcons::TUNE, sections);
        preferences(vec![page], "View", |_| {});
    });
    assert!(room.says("Use $file for the path"));
    assert!(!room.says("Shows the output"));
    let [x, y] = room.middle("Preview");
    room.move_to(x, y);
    room.move_to(x + 1., y);
    room.ui.frames(3);
    room.wait(400);
    room.ui.frames(3);
    assert!(room.says("Shows the output"));
}

#[test]
fn a_page_begins_with_settings_without_a_name_and_a_heading_holds_an_action() {
    let kept = Rc::new(RefCell::new(None));
    let keeps = kept.clone();
    let (mut room, heard) = shown(move |says| {
        let plain = remember(|| true);
        *keeps.borrow_mut() = Some(plain);
        let setting = |name: &str| Setting::new(name, || {});
        let sections = if plain.get() {
            vec![
                SettingsSection::new("", vec![setting("Fog")]),
                SettingsSection::new("Shading", vec![setting("Grid")]),
            ]
        } else {
            let says = says.clone();
            let adds = move || {
                let says = says.clone();
                button("Add one", move || says("add".into()));
            };
            vec![
                SettingsSection::new("Bar", vec![setting("Fog")]).action(adds),
                SettingsSection::new("Menu", Vec::new()),
            ]
        };
        let page = SettingsPage::new("View", "View page", DittoIcons::TUNE, sections)
            .on_reset(move || says("reset".into()))
            .changed(true);
        preferences(vec![page], "View", |_| {});
    });
    // Its name stands in the list alone.
    assert_eq!(room.all("View page").len(), 1);

    kept.borrow().expect("a page").set(false);
    room.ui.frames(3);
    room.click_on("Add one");
    room.click_on("Restore defaults");
    assert_eq!(*heard.borrow(), ["add", "reset"]);
}

#[test]
fn a_panels_tab_is_chosen_and_closed_and_is_as_wide_either_way() {
    let front = Kept::new();
    let keeps = front.clone();
    let (mut room, heard) = shown(move |says| {
        let front = keeps.here(Key::from("a"));
        let beta = PanelTab::new("b", "Beta").on_close(move || says("close".into()));
        let tabs = vec![PanelTab::new("a", "Alpha"), beta];
        panel_tabs(tabs, move |key| front.set(key)).chosen(front.get());
    });
    let before = room.bounds("Beta");
    room.click_on("Beta");
    assert_eq!(front.get(), Key::from("b"));
    assert_eq!(room.bounds("Beta"), before);
    let [x, y] = room.middle("Beta");
    room.click_with(PressKeyEventType::Middle, x, y);
    room.click_on("Close Beta");
    assert_eq!(*heard.borrow(), ["close", "close"]);
}

#[test]
fn a_second_views_tabs_stand_in_place_of_its_name_and_it_is_still_dragged_beside_them() {
    let front = Kept::new();
    let keeps = front.clone();
    let (mut room, heard) = shown(move |says| {
        let front = keeps.here(0);
        let closes = says.clone();
        second_view("The view", move || closes("close".into()), || {})
            .modifier(Modifier::new().size(Dp(264.0), Dp(240.0)))
            .on_drag(move |_| says("drag".into()))
            .tabs(["Schematic", "Board", "3D"].map(str::to_owned).to_vec())
            .shown(front.get())
            .on_tab(move |to| front.set(to));
    });
    assert!(!room.says("The view"));
    room.click_on("3D");
    assert_eq!(front.get(), 2);
    room.drag([205.0, 18.0], [240.0, 60.0]);
    let heard = heard.borrow();
    assert!(
        !heard.is_empty() && heard.iter().all(|said| said == "drag"),
        "{heard:?}"
    );
}

#[test]
fn the_button_after_the_tabs_stands_the_same_with_none_open() {
    for open in [&[][..], &["Gearbox"]] {
        let (room, _) = shown(move |_| {
            let tab = |&name: &&'static str| DocumentTab::new(name, name, DittoIcons::VIEW_IN_AR);
            let set = TabSet::new(open.iter().map(tab).collect(), None, |_| {});
            tabs(set.on_add(|| {})).modifier(Modifier::new().width(Dp(600.0)));
        });
        let add = room.around("New tab");
        assert_eq!([add.y0, add.y1], [4.0, 36.0]);
    }
}

#[test]
fn an_edge_that_is_a_line_is_one_wide_and_takes_the_pointer_beside_it() {
    let place = Kept::new();
    let keeps = place.clone();
    let (mut room, _) = shown(move |_| {
        let place = SplitPlace::remember(Dp(300.0), None);
        keeps.here(place);
        split(
            place,
            || {
                text("one");
            },
            || {
                let named = SemanticsArgs::labelled("second");
                boxed().modifier(Modifier::new().fill_max_size().semantics(named));
            },
        )
        .line(true);
    });
    assert_eq!(room.bounds("second").x0, 301.0);
    room.drag([303.0, 100.0], [403.0, 100.0]);
    let moved = room.bounds("second").x0;
    assert!((moved - 401.0).abs() <= 0.5, "{moved}");
}

#[test]
fn a_notice_of_work_under_way_is_no_wider_than_its_place_on_the_page() {
    let (room, _) = shown(|_| {
        let named = SemanticsArgs::labelled("notice");
        notice_bar("Exporting")
            .modifier(Modifier::new().semantics(named))
            .progress(Progress::Share(0.5));
    });
    let notice = room.bounds("notice");
    assert_eq!(notice.x1 - notice.x0, 460.0);
}
