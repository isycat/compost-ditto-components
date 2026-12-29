//! Choosing files, as a person does.

use std::{cell::RefCell, rc::Rc};

use compost_ui::{PressKeyEventType, winit::keyboard::ModifiersState};

use crate::{
    Disk, FileBrowser, FileChoice, FileKind, FileWork, file_picker,
    kit::*,
    room::{Heard, Room, notes},
    samples::memory_disk::MemoryDisk,
};

const CTRL: ModifiersState = ModifiersState::CONTROL;
const ALT: ModifiersState = ModifiersState::ALT;
const SHIFT: ModifiersState = ModifiersState::SHIFT;

struct Shown {
    room: Room,
    browser: FileBrowser,
    heard: Heard,
    disk: Rc<MemoryDisk>,
}

fn step() -> FileChoice {
    FileChoice::new().kinds(vec![FileKind::new("STEP files", [".step", ".stp"])])
}

fn shown(work: FileWork, name: &'static str, choice: FileChoice) -> Shown {
    shown_in(1000, work, name, choice)
}

fn shown_in(width: u32, work: FileWork, name: &'static str, choice: FileChoice) -> Shown {
    let disk = Rc::new(MemoryDisk::new(&[
        "/home/",
        "/home/parts/",
        "/home/parts/old/",
        "/home/parts/old/lid.step",
        "/home/parts/a10.step",
        "/home/parts/a2.step",
        "/home/parts/notes.txt",
        "/home/parts/.git/",
        "/d/",
    ]));
    shown_on(disk, "/home/parts", width, work, name, choice)
}

fn shown_on(
    disk: Rc<MemoryDisk>,
    start: &'static str,
    width: u32,
    work: FileWork,
    name: &'static str,
    choice: FileChoice,
) -> Shown {
    let (heard, says) = notes();
    let kept = Rc::new(RefCell::new(None));
    let (keeps, looked) = (kept.clone(), disk.clone());
    let mut room = Room::sized(width, 640, move || {
        let disk: Rc<dyn Disk> = looked.clone();
        let browser = FileBrowser::remember(disk.clone(), Some(start), choice.clone());
        *keeps.borrow_mut() = Some(browser);
        let (picks, cancels) = (says.clone(), says.clone());
        file_picker(
            "Files",
            work,
            disk,
            browser,
            move |picked: Vec<String>| picks(picked.join(" ")),
            move || cancels("cancelled".into()),
        )
        .name(name);
    });
    room.ui.frames(6);
    let browser = kept.borrow().expect("a browser");
    Shown {
        room,
        browser,
        heard,
        disk,
    }
}

impl Shown {
    fn key(&mut self, key: NamedKey) {
        self.room.key(key);
        self.room.ui.frames(4);
    }

    fn held(&mut self, held: ModifiersState, does: impl FnOnce(&mut Room)) {
        self.room.holding(held, does);
        self.room.ui.frames(4);
    }

    fn typed(&mut self, words: &str) {
        self.room.typed(words);
        self.room.ui.frames(2);
    }

    /// Types on the files, which gives the search the keyboard and the letters.
    fn searched(&mut self, words: &str) {
        let (first, rest) = words.split_at(1);
        self.room.letter(first);
        self.room.ui.frames(4);
        self.typed(rest);
    }

    /// Writes over all that stands in the field with the keys.
    fn written_over(&mut self, words: &str) {
        self.room.written_over(words);
        self.room.ui.frames(4);
    }

    fn names(&self) -> Vec<String> {
        let rows = self.browser.shown();
        rows.iter().map(|entry| entry.name.clone()).collect()
    }

    fn chosen(&self) -> Vec<String> {
        self.browser.chosen().into_iter().collect()
    }

    fn here(&self) -> String {
        self.browser.directory().unwrap_or_default()
    }

    fn heard(&self) -> Vec<String> {
        self.heard.borrow().clone()
    }

    fn says(&self, words: &str) -> bool {
        self.room.says(words)
    }

    fn click_on(&mut self, label: &str) {
        self.room.click_on(label);
        self.room.ui.frames(4);
    }
}

#[test]
fn rows_are_the_kind_asked_for_with_directories_first() {
    let mut all = shown(FileWork::Open, "", step());
    assert_eq!(all.names(), ["old", "a2.step", "a10.step"]);
    all.held(CTRL, |room| room.letter("h"));
    assert_eq!(all.names(), [".git", "old", "a2.step", "a10.step"]);
    all.click_on("Name");
    assert_eq!(all.names(), ["old", ".git", "a10.step", "a2.step"]);
}

#[test]
fn chosen_row_spans_all_three_columns_and_survives_sorting() {
    let mut all = shown(FileWork::Open, "", step());
    let [_, first] = all.room.middle("a2.step");
    let [_, second] = all.room.middle("a10.step");
    assert!(
        (second - first - 34.0).abs() <= 1.0,
        "row pitch {}",
        second - first
    );
    let [size, _] = all.room.middle("Size");
    all.room.click(size, first);
    all.room.ui.frames(4);
    assert_eq!(all.chosen(), ["/home/parts/a2.step"]);
    all.click_on("Modified");
    all.click_on("Modified");
    assert_eq!(all.chosen(), ["/home/parts/a2.step"]);
    let [date, _] = all.room.middle("Modified");
    let [_, next] = all.room.middle("a10.step");
    all.room.click(date, next);
    all.room.ui.frames(4);
    assert_eq!(all.chosen(), ["/home/parts/a10.step"]);
}

#[test]
fn home_end_and_arrows_start_on_the_expected_rows() {
    for (key, name) in [
        (NamedKey::Home, "old"),
        (NamedKey::End, "a10.step"),
        (NamedKey::ArrowDown, "old"),
        (NamedKey::ArrowUp, "a10.step"),
    ] {
        let mut all = shown(FileWork::Open, "", step());
        assert!(all.chosen().is_empty());
        all.key(key);
        assert_eq!(all.chosen(), [format!("/home/parts/{name}")], "{key:?}");
    }
}

#[test]
fn shift_home_and_end_extend_from_the_same_row() {
    let mut all = shown(FileWork::Open, "", step().many(true));
    all.key(NamedKey::Home);
    all.key(NamedKey::ArrowDown);
    assert_eq!(all.chosen(), ["/home/parts/a2.step"]);
    all.held(SHIFT, |room| room.key(NamedKey::End));
    let mut lower = all.chosen();
    lower.sort();
    assert_eq!(lower, ["/home/parts/a10.step", "/home/parts/a2.step"]);
    all.held(SHIFT, |room| room.key(NamedKey::Home));
    let mut upper = all.chosen();
    upper.sort();
    assert_eq!(upper, ["/home/parts/a2.step", "/home/parts/old"]);
}

#[test]
fn disabled_files_stay_out_of_directory_search_and_keyboard_selection() {
    let mut all = shown(FileWork::Directory, "", FileChoice::new());
    all.held(CTRL, |room| room.letter("h"));
    assert!(all.chosen().is_empty());
    all.key(NamedKey::End);
    assert_eq!(all.chosen(), ["/home/parts/old"]);
    all.key(NamedKey::ArrowDown);
    assert_eq!(all.chosen(), ["/home/parts/old"]);
    all.searched("a2");
    assert_eq!(all.names(), ["a2.step"]);
    assert!(all.chosen().is_empty());
    all.key(NamedKey::ArrowDown);
    assert!(all.chosen().is_empty());
}

#[test]
fn letters_narrow_the_rows_and_enter_takes_the_first() {
    let mut all = shown(FileWork::Open, "", step());
    all.searched("a1");
    all.key(NamedKey::Enter);
    assert_eq!(all.heard(), ["/home/parts/a10.step"]);
}

#[test]
fn arrows_go_about_the_rows_and_into_directories() {
    let mut all = shown(FileWork::Open, "", step());
    all.key(NamedKey::ArrowDown);
    all.key(NamedKey::Enter);
    assert_eq!(all.here(), "/home/parts/old");
    all.key(NamedKey::Backspace);
    assert_eq!(all.here(), "/home/parts");
    // The one come out of is chosen.
    assert_eq!(all.chosen(), ["/home/parts/old"]);
    all.held(ALT, |room| room.key(NamedKey::ArrowLeft));
    assert_eq!(all.here(), "/home/parts/old");
}

#[test]
fn several_are_chosen_where_several_may_be() {
    let mut all = shown(FileWork::Open, "", step().many(true));
    all.click_on("Open");
    assert!(all.heard().is_empty());
    all.click_on("a2.step");
    all.held(SHIFT, |room| room.key(NamedKey::ArrowDown));
    assert!(all.says("2 files"));
    all.click_on("Open");
    assert_eq!(all.heard(), ["/home/parts/a2.step /home/parts/a10.step"]);
}

#[test]
fn a_second_press_opens() {
    let mut all = shown(FileWork::Open, "", step());
    let [x, y] = all.room.middle("a2.step");
    all.room.click(x, y);
    all.room.press(x, y);
    all.room.let_go(x, y);
    assert_eq!(all.heard(), ["/home/parts/a2.step"]);
}

#[test]
fn save_dialog_uses_full_size_buttons_and_compact_notices() {
    // Measure the whole press target around the label, not just its text or icon.
    let button = |room: &Room, name: &str| {
        let [x, y] = room.middle(name).map(f64::from);
        let tree = room.ui.accessibility_snapshot().expect("a tree");
        tree.nodes
            .iter()
            .filter(|(_, node)| node.role() == Role::Button)
            .filter_map(|(_, node)| node.bounds())
            .find(|at| (at.x0..at.x1).contains(&x) && (at.y0..at.y1).contains(&y))
            .unwrap_or_else(|| panic!("no button around {name}"))
    };
    let mut all = shown(FileWork::Save, "", step());
    let new = button(&all.room, "New directory");
    let kind = all.room.bounds("All files");
    let cancel = button(&all.room, "Cancel");
    let save = button(&all.room, "Save");
    assert_eq!(new.x1 - new.x0, 40.0);
    for at in [new, kind, cancel, save] {
        assert_eq!(at.y1 - at.y0, 40.0);
    }
    assert_eq!(save.x0 - cancel.x1, 8.0);
    all.typed("a2");
    all.key(NamedKey::Enter);
    let replace = button(&all.room, "Replace");
    assert_eq!(replace.y1 - replace.y0, 32.0);
}

#[test]
fn saving_starts_in_the_name_and_adds_the_ending() {
    let mut all = shown(FileWork::Save, "bracket.step", step());
    // What is typed takes the place of the name but not of its ending.
    all.typed("lid");
    all.key(NamedKey::Enter);
    assert_eq!(all.heard(), ["/home/parts/lid.step"]);
}

#[test]
fn saving_over_a_file_asks() {
    let asks = "a2.step is already there. Replace it?";
    let mut all = shown(FileWork::Save, "", step());
    all.typed("a2");
    all.key(NamedKey::Enter);
    assert!(all.heard().is_empty() && all.says(asks));
    all.key(NamedKey::Enter);
    assert!(all.heard().is_empty() && !all.says(asks));
    all.key(NamedKey::Enter);
    all.click_on("Replace");
    assert_eq!(all.heard(), ["/home/parts/a2.step"]);
}

#[test]
fn a_directory_is_the_one_chosen_or_the_one_open() {
    let mut all = shown(FileWork::Directory, "", FileChoice::new());
    assert!(all.says("Choose parts"));
    all.click_on("a2.step");
    assert!(all.says("Choose parts"));
    all.click_on("old");
    assert!(all.says("Choose old"));
    all.click_on("Choose directory");
    assert_eq!(all.heard(), ["/home/parts/old"]);
}

#[test]
fn a_path_is_typed() {
    let mut all = shown(FileWork::Open, "", step());
    all.held(CTRL, |room| room.letter("l"));
    all.written_over("/home/parts/old");
    all.key(NamedKey::Enter);
    assert_eq!(all.here(), "/home/parts/old");
    all.held(CTRL, |room| room.letter("l"));
    all.written_over("/nowhere");
    all.key(NamedKey::Enter);
    let says = "There is no directory or file at /nowhere";
    assert_eq!(all.browser.problem().as_deref(), Some(says));
}

#[test]
fn a_directory_is_made_and_named() {
    let mut all = shown(FileWork::Save, "", step());
    all.held(CTRL | SHIFT, |room| room.letter("N"));
    assert_eq!(all.chosen(), ["/home/parts/New directory"]);
    all.written_over("jigs");
    all.key(NamedKey::Enter);
    assert_eq!(all.chosen(), ["/home/parts/jigs"]);
    assert!((all.disk.paths.borrow()).contains(&"/home/parts/jigs/".to_owned()));
}

#[test]
fn escape_empties_the_search_and_then_cancels() {
    let mut all = shown(FileWork::Open, "", step());
    all.searched("a");
    assert_eq!(all.browser.query(), "a");
    all.key(NamedKey::Escape);
    assert_eq!(all.browser.query(), "");
    // From the search to the files, and from there out.
    all.key(NamedKey::Escape);
    assert!(all.heard().is_empty());
    all.key(NamedKey::Escape);
    assert_eq!(all.heard(), ["cancelled"]);
}

#[test]
fn nothing_outside_opens_where_it_is_kept_within() {
    let mut all = shown(FileWork::Open, "", step().within("/home/parts"));
    all.held(ALT, |room| room.key(NamedKey::ArrowUp));
    assert_eq!(all.here(), "/home/parts");
    all.browser.go(Some("/home"));
    assert_eq!(all.here(), "/home/parts");
    all.held(CTRL, |room| room.letter("l"));
    all.written_over("/home");
    all.key(NamedKey::Enter);
    let says = "/home is outside parts";
    assert_eq!(all.browser.problem().as_deref(), Some(says));
    // Its side is the tree of that directory alone.
    assert!(!all.says("Places"));
}

#[cfg(not(target_family = "wasm"))]
#[test]
fn rendered_file_dialog_has_distinct_work_and_tool_surfaces() {
    let disk = Rc::new(MemoryDisk::new(&[
        "/home/",
        "/home/parts/",
        "/home/parts/old/",
        "/home/parts/a10.step",
        "/home/parts/a2.step",
        "/home/parts/notes.txt",
        "/d/",
    ]));
    let mut ui = compost_ui::testing::UiTest::new()
        .viewport(1100, 740)
        .scale_factor(1.0)
        .rendered(compost_components::CompostComponents)
        .content(move || {
            let disk = disk.clone();
            crate::ditto_theme(move || {
                let disk = disk.clone();
                boxed()
                    .modifier(
                        Modifier::new()
                            .fill_max_size()
                            .background(Ditto::colors().surface),
                    )
                    .children(move || {
                        let disk: Rc<dyn Disk> = disk.clone();
                        let browser =
                            FileBrowser::remember(disk.clone(), Some("/home/parts"), step());
                        file_picker(
                            "Save as",
                            FileWork::Save,
                            disk,
                            browser,
                            |_: Vec<String>| {},
                            || {},
                        )
                        .name("a2.step");
                    });
            })
            .reduce_motion(true);
        });
    ui.frames(10);
    let pixels = ui.read_pixels();
    // Sample open space on each side of the list and at either end of the dialog.
    let red = |x: usize, y: usize| pixels[4 * (1100 * y + x)];
    let (head, foot) = (red(400, 76), red(400, 657));
    let (places, files) = (red(164, 430), red(400, 430));
    assert!(head.abs_diff(foot) <= 1, "header {head}, footer {foot}");
    assert!(
        head > places && places > files,
        "header {head}, places {places}, files {files}"
    );
}

#[test]
fn a_place_is_reached_by_keys() {
    let mut all = shown(FileWork::Open, "", step());
    all.held(SHIFT, |room| room.key(NamedKey::F6));
    all.key(NamedKey::Home);
    all.key(NamedKey::Enter);
    assert_eq!(all.here(), "/home");
}

#[test]
fn escape_and_opening_a_directory_empty_the_search_with_its_field() {
    let mut shown = shown(FileWork::Open, "", step());
    shown.searched("a1");
    shown.key(NamedKey::Escape);
    assert_eq!(shown.room.typed_in().as_deref(), Some(""));
    assert_eq!(shown.names().len(), 3);
    assert!(shown.heard().is_empty());
    shown.typed("old");
    shown.key(NamedKey::Enter);
    assert_eq!(shown.here(), "/home/parts/old");
    assert_eq!(shown.browser.query(), "");
    shown.room.click_field("Search this directory");
    assert_eq!(shown.room.typed_in().as_deref(), Some(""));
}

#[test]
fn the_path_has_room_in_a_narrow_window_too() {
    let shown = shown_in(560, FileWork::Open, "", step());
    let path = shown.room.around("A directory or file");
    let search = shown.room.around("Search this directory");
    assert!(path.x1 - path.x0 >= 200.0, "{path:?}");
    assert!(search.y0 >= path.y1, "{search:?} under {path:?}");
}

#[test]
fn a_name_keeps_whichever_ending_of_its_kind_it_has() {
    // As it is written, too.
    for name in ["bracket.stp", "BRACKET.STEP"] {
        let mut shown = shown(FileWork::Save, name, step());
        shown.key(NamedKey::Enter);
        assert_eq!(shown.heard(), [format!("/home/parts/{name}")]);
    }
}

#[test]
fn typing_leaves_the_names_own_ending() {
    let mut shown = shown(FileWork::Save, "bracket.stp", step());
    shown.typed("lid");
    shown.key(NamedKey::Enter);
    assert_eq!(shown.heard(), ["/home/parts/lid.stp"]);
}

#[test]
fn another_kind_gives_the_name_its_own_ending() {
    let kinds = vec![
        FileKind::new("STEP files", [".step", ".stp"]),
        FileKind::new("STL files", [".stl"]),
    ];
    let mut shown = shown(
        FileWork::Save,
        "bracket.stp",
        FileChoice::new().kinds(kinds),
    );
    shown.room.click_on("STEP files (*.step, *.stp)");
    shown.room.ui.frames(4);
    shown.room.click_on("STL files (*.stl)");
    shown.room.ui.frames(4);
    shown.room.click_on("Save");
    assert_eq!(shown.heard(), ["/home/parts/bracket.stl"]);
}

#[test]
fn a_document_is_saved_as_one_file_or_as_a_projects_directory() {
    let project =
        FileKind::project("Project directory (for git)").about("Each part in a file of its own");
    let kinds = vec![FileKind::new("One file", [".step"]), project];
    let mut shown = shown(
        FileWork::Save,
        "gearbox.step",
        FileChoice::new().kinds(kinds),
    );
    assert!(shown.says(".step"));
    shown.room.click_on("One file (.step)");
    shown.room.ui.frames(4);
    // The field is behind the popup. Its list must not offer All files.
    assert!(!shown.room.says("All files"));
    shown.room.click_on("Project directory (for git)");
    shown.room.ui.frames(4);
    assert!(!shown.says(".step"));
    shown.room.click_on("Save");
    assert_eq!(shown.heard(), ["/home/parts/gearbox"]);
}

/// Each directory has a list of its own: what hears the pointer goes over to it, whichever way the directory changed.
#[test]
fn presses_in_the_rows_work_after_the_directory_changed() {
    let buttons = [
        PressKeyEventType::Left,
        PressKeyEventType::Middle,
        PressKeyEventType::Right,
    ];
    for button in buttons {
        let mut all = shown(FileWork::Open, "", step());
        let press_on = |all: &mut Shown, name: &str| {
            // A place at the left can have the same name.
            let rows = all.room.all(name);
            let row = rows.last().and_then(|row| row.bounds()).expect("a row");
            let (x, y) = (row.x0 as f32 + 4.0, f64::midpoint(row.y0, row.y1) as f32);
            all.room.click_with(button, x, y);
            all.room.ui.frames(4);
            if button == PressKeyEventType::Right {
                assert!(all.says("Copy path"));
                all.key(NamedKey::Escape);
                assert!(!all.says("Copy path"));
            }
        };
        let [x, y] = all.room.middle("old");
        all.room.double_click(x, y);
        all.room.ui.frames(4);
        assert_eq!(all.here(), "/home/parts/old");
        press_on(&mut all, "lid.step");
        all.click_on("Back");
        assert_eq!(all.here(), "/home/parts");
        press_on(&mut all, "old");
        all.click_on("Up a directory");
        assert_eq!(all.here(), "/home");
        press_on(&mut all, "parts");
        all.click_on("Back");
        assert_eq!(all.here(), "/home/parts", "{button:?}");
        press_on(&mut all, "a2.step");
    }
}

#[test]
fn the_mouses_own_buttons_go_back_and_forward() {
    let mut all = shown(FileWork::Open, "", step());
    all.browser.go(Some("/home/parts/old"));
    all.room.ui.frames(4);
    let [x, y] = all.room.middle("Files");
    all.room.click_with(PressKeyEventType::Back, x, y);
    all.room.ui.frames(4);
    assert_eq!(all.here(), "/home/parts");
    all.room.click_with(PressKeyEventType::Forward, x, y);
    all.room.ui.frames(4);
    assert_eq!(all.here(), "/home/parts/old");
}

#[test]
fn a_right_press_offers_what_it_falls_on() {
    let mut all = shown(FileWork::Open, "", step());
    let [x, y] = all.room.middle("a10.step");
    all.room.click_with(PressKeyEventType::Right, x, y);
    all.room.ui.frames(4);
    assert_eq!(all.chosen(), ["/home/parts/a10.step"]);
    assert!(all.says("Copy path"));
    all.click_on("Rename");
    all.written_over("a11.step");
    all.key(NamedKey::Enter);
    assert!(
        all.names().contains(&"a11.step".to_owned()),
        "{:?}",
        all.names()
    );
}

#[test]
fn a_right_press_on_a_directory_opens_it() {
    let mut all = shown(FileWork::Open, "", step());
    let [x, y] = all.room.middle("old");
    all.room.click_with(PressKeyEventType::Right, x, y);
    all.room.ui.frames(4);
    assert_eq!(all.room.all("Open").len(), 1, "only the menu row");
    all.room.key(NamedKey::ArrowDown);
    all.key(NamedKey::Enter);
    assert_eq!(all.here(), "/home/parts/old");
}

#[test]
fn a_right_press_beside_the_files_offers_what_the_directory_can() {
    let mut all = shown(FileWork::Open, "", step());
    let [x, y] = all.room.middle("a10.step");
    all.room.click_with(PressKeyEventType::Right, x, y + 150.0);
    all.room.ui.frames(4);
    assert!(!all.says("Copy path") && all.chosen().is_empty());
    all.click_on("Show hidden files");
    assert!(all.names().contains(&".git".to_owned()));
}

/// In each kind of picker, as none may lose its keys.
fn in_each(choice: &FileChoice, test: impl Fn(&mut Shown)) {
    for work in [FileWork::Open, FileWork::Save, FileWork::Directory] {
        test(&mut shown(work, "new", choice.clone()));
    }
}

#[test]
fn the_keys_work_after_back_and_forward() {
    in_each(&step(), |all| {
        all.browser.go(Some("/home/parts/old"));
        all.room.ui.frames(4);
        all.click_on("Back");
        assert_eq!(all.here(), "/home/parts");
        // The one left is chosen, so Enter goes in again.
        assert_eq!(all.chosen(), ["/home/parts/old"]);
        all.key(NamedKey::Enter);
        assert_eq!(all.here(), "/home/parts/old");
        all.held(ALT, |room| room.key(NamedKey::ArrowLeft));
        assert_eq!(all.here(), "/home/parts");
        all.held(ALT, |room| room.key(NamedKey::ArrowRight));
        assert_eq!(all.here(), "/home/parts/old");
        all.click_on("Back");
        all.click_on("Forward");
        all.held(ALT, |room| room.key(NamedKey::ArrowLeft));
        assert_eq!(all.here(), "/home/parts");
        all.click_on("Forward");
        all.key(NamedKey::Backspace);
        assert_eq!(all.here(), "/home/parts");
        all.held(CTRL, |room| room.letter("l"));
        all.key(NamedKey::F6);
        all.click_on("Back");
        all.key(NamedKey::Escape);
        assert_eq!(all.heard(), ["cancelled"]);
    });
}

#[test]
fn the_keys_work_after_up() {
    in_each(&step(), |all| {
        all.browser.go(Some("/home/parts/old"));
        all.room.ui.frames(4);
        all.click_on("Up a directory");
        all.key(NamedKey::Backspace);
        assert_eq!(all.here(), "/home");
        assert_eq!(all.chosen(), ["/home/parts"]);
        all.key(NamedKey::ArrowDown);
        all.key(NamedKey::Enter);
        assert_eq!(all.here(), "/home/parts");
    });
}

#[test]
fn the_keys_work_after_a_place_and_a_step_of_the_path() {
    in_each(&step(), |all| {
        all.click_on("home");
        assert_eq!(all.here(), "/home");
        all.key(NamedKey::ArrowDown);
        all.key(NamedKey::Enter);
        assert_eq!(all.here(), "/home/parts");
        all.key(NamedKey::Backspace);
        assert_eq!(all.here(), "/home");
        all.held(SHIFT, |room| room.key(NamedKey::F6));
        all.key(NamedKey::ArrowDown);
        all.click_on("Home");
        all.key(NamedKey::ArrowDown);
        all.key(NamedKey::Enter);
        assert_eq!(all.here(), "/home/parts");
    });
}

#[test]
fn the_keys_work_after_a_columns_name_is_pressed() {
    let mut all = shown(FileWork::Open, "", step());
    all.click_on("Name");
    all.click_on("a2.step");
    all.key(NamedKey::Enter);
    assert_eq!(all.heard(), ["/home/parts/a2.step"]);
    in_each(&step(), |all| {
        all.click_on("Modified");
        all.key(NamedKey::Backspace);
        assert_eq!(all.here(), "/home");
    });
}

#[test]
fn the_keys_work_after_the_other_buttons_and_the_type() {
    in_each(&step(), |all| {
        all.click_on("Show hidden files");
        all.key(NamedKey::Backspace);
        assert_eq!(all.here(), "/home");
        all.click_on("Read the directory again");
        all.held(ALT, |room| room.key(NamedKey::ArrowLeft));
        assert_eq!(all.here(), "/home/parts");
        all.click_on("STEP files (*.step, *.stp)");
        // The field itself is called that too.
        let choice = all.room.all("All files").pop();
        let at = choice.and_then(|choice| choice.bounds()).expect("a choice");
        (all.room).click(at.x0 as f32 + 4.0, f64::midpoint(at.y0, at.y1) as f32);
        all.room.ui.frames(4);
        assert_eq!(all.browser.kind(), None);
        all.key(NamedKey::Backspace);
        assert_eq!(all.here(), "/home");
    });
}

#[test]
fn the_keys_work_after_the_side_tree_is_pressed() {
    in_each(&step().within("/home"), |all| {
        all.browser.go(Some("/home/parts/old"));
        all.room.ui.frames(6);
        all.click_on("parts");
        assert_eq!(all.here(), "/home/parts");
        all.key(NamedKey::Backspace);
        assert_eq!(all.here(), "/home");
    });
}

#[test]
fn a_directory_pressed_while_saving_is_opened_by_enter() {
    let asks = "a2.step is already there. Replace it?";
    let mut all = shown(FileWork::Save, "new", step());
    all.click_on("old");
    all.key(NamedKey::Enter);
    assert!(all.heard().is_empty());
    assert_eq!(all.here(), "/home/parts/old");
    all.key(NamedKey::Backspace);
    assert_eq!(all.here(), "/home/parts");
    all.click_on("a2.step");
    all.key(NamedKey::Enter);
    assert!(all.says(asks));
    all.key(NamedKey::Escape);
    assert!(all.heard().is_empty() && !all.says(asks));
    // In the name the ways still go, and Backspace is the text's.
    all.held(ALT, |room| room.key(NamedKey::ArrowUp));
    assert_eq!(all.here(), "/home");
    all.key(NamedKey::Backspace);
    assert_eq!(all.here(), "/home");
}

#[test]
fn the_ground_beside_the_rows_gives_them_the_keyboard() {
    let mut all = shown(FileWork::Save, "new", step());
    let [x, y] = all.room.middle("a10.step");
    all.room.click(x, y + 120.0);
    all.room.ui.frames(4);
    all.key(NamedKey::Backspace);
    assert_eq!(all.here(), "/home");
}

#[test]
fn a_button_reached_by_tab_leaves_the_rows_the_keyboard_once_it_is_off() {
    in_each(&step(), |all| {
        all.browser.go(Some("/home/parts/old"));
        all.room.ui.frames(4);
        all.held(CTRL, |room| room.letter("l"));
        all.held(SHIFT, |room| {
            room.key(NamedKey::Tab);
            room.key(NamedKey::Tab);
        });
        all.key(NamedKey::Enter);
        assert_eq!(all.here(), "/home/parts");
        all.key(NamedKey::Backspace);
        assert_eq!(all.here(), "/home");
    });
}

#[test]
fn the_keys_outlive_a_name_whose_row_is_gone() {
    let mut all = shown(FileWork::Open, "", step());
    all.browser.go(Some("/home/parts/old"));
    all.room.ui.frames(4);
    all.key(NamedKey::ArrowDown);
    all.key(NamedKey::F2);
    let [x, y] = all.room.middle("Files");
    all.room.click_with(PressKeyEventType::Back, x, y);
    all.room.ui.frames(4);
    assert_eq!(all.here(), "/home/parts");
    all.key(NamedKey::Backspace);
    assert_eq!(all.here(), "/home");
}

#[test]
fn escape_goes_one_step_back_at_each_press() {
    in_each(&step(), |all| {
        // An open menu, with the files' keyboard under it. It hides the rest from a screen reader.
        assert!(all.says("Name"));
        all.click_on("STEP files (*.step, *.stp)");
        assert!(all.says("All files") && !all.says("Name"));
        all.key(NamedKey::Escape);
        assert!(all.says("Name"));
        assert!(all.heard().is_empty());
        all.room.click_field("Search this directory");
        all.typed("a");
        all.key(NamedKey::Escape);
        assert_eq!(all.browser.query(), "");
        all.key(NamedKey::Escape);
        assert!(all.heard().is_empty());
        // The files have it: Backspace goes up.
        all.key(NamedKey::Backspace);
        assert_eq!(all.here(), "/home");
        all.held(CTRL, |room| room.letter("l"));
        all.written_over("/nowhere");
        all.key(NamedKey::Escape);
        assert!(all.heard().is_empty() && all.browser.problem().is_none());
        all.held(ALT, |room| room.key(NamedKey::ArrowLeft));
        assert_eq!(all.here(), "/home/parts");
        all.key(NamedKey::Escape);
        assert_eq!(all.heard(), ["cancelled"]);
    });
}

#[test]
fn escape_on_the_files_leaves_the_search_alone() {
    in_each(&step(), |all| {
        all.room.click_field("Search this directory");
        all.typed("ol");
        all.click_on("old");
        all.key(NamedKey::Escape);
        assert_eq!(all.browser.query(), "ol");
        assert_eq!(all.heard(), ["cancelled"]);
    });
}

#[test]
fn letters_on_the_files_go_to_the_search() {
    let mut all = shown(FileWork::Open, "", step());
    all.searched("a1");
    assert_eq!(all.browser.query(), "a1");
    assert_eq!(all.names(), ["a10.step"]);
    all.key(NamedKey::ArrowDown);
    all.click_on("a10.step");
    all.searched("0");
    assert_eq!(all.browser.query(), "a10");
    all.key(NamedKey::Enter);
    assert_eq!(all.heard(), ["/home/parts/a10.step"]);
}

#[test]
fn a_dialog_keeps_its_keys_as_the_button_that_had_them_is_turned_off() {
    let (heard, says) = notes();
    let mut room = Room::sized(1000, 640, move || {
        let (on, says) = (remember(|| true), says.clone());
        crate::dialog("Ask", "Do it", || {}, move || says("closed".into())).content(move || {
            crate::button("Once", move || on.set(false)).enabled(on.get());
        });
    });
    room.click_on("Once");
    room.ui.frames(4);
    room.key(NamedKey::Escape);
    assert_eq!(*heard.borrow(), ["closed"]);
}

/// The start of a long path is scrolled away under the buttons beside it.
#[test]
fn a_long_ways_hidden_start_leaves_back_its_presses() {
    let deep = "/home/a-directory-of-a-long-name/another-directory-of-a-long-name/one-more-directory-of-a-long-name/docs";
    let disk = Rc::new(MemoryDisk::new(&[&format!("{deep}/in/")]));
    let mut all = shown_on(disk, deep, 1000, FileWork::Open, "", step());
    let [x, y] = all.room.middle("in");
    all.room.double_click(x, y);
    all.room.ui.frames(4);
    assert_eq!(all.here(), format!("{deep}/in"));
    all.click_on("Back");
    assert_eq!(all.here(), deep);
}
