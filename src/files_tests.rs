//! Choosing files, as a person does.

use std::{cell::RefCell, rc::Rc};

use compost_ui::winit::keyboard::ModifiersState;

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
    let (heard, says) = notes();
    let kept = Rc::new(RefCell::new(None));
    let (keeps, looked) = (kept.clone(), disk.clone());
    let mut room = Room::sized(1000, 640, move || {
        let disk: Rc<dyn Disk> = looked.clone();
        let browser = FileBrowser::remember(disk.clone(), Some("/home/parts"), choice.clone());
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
fn letters_narrow_the_rows_and_enter_takes_the_first() {
    let mut all = shown(FileWork::Open, "", step());
    all.typed("a1");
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
    all.typed("a");
    assert_eq!(all.browser.query(), "a");
    all.key(NamedKey::Escape);
    assert_eq!(all.browser.query(), "");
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

#[test]
fn a_place_is_reached_by_keys() {
    let mut all = shown(FileWork::Open, "", step());
    all.held(SHIFT, |room| room.key(NamedKey::F6));
    all.key(NamedKey::Home);
    all.key(NamedKey::Enter);
    assert_eq!(all.here(), "/home");
}
