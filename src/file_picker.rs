//! The one dialog that opens files, saves one or chooses a directory.

use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
    time::Duration,
};

use compost_components::{
    boxed::box_with_constraints,
    md3::{
        lazy_list::{lazy_column, remember_lazy_list_state},
        modifier::ModifierExt as _,
        scrollable::{ScrollBarBehavior, ScrollState, remember_scroll_state},
        text::TextAlign,
    },
};
use compost_platform::clipboard;
use compost_ui::{
    Constraint, CursorEventContent, FocusState, PointerEventPass, PressKeyEventType, Task,
    modifier::FocusModifierExt as _, spawn_local,
};

use crate::{
    ButtonKind, Disk, Dropped, DroppedFile, FileBrowser, FileEntry, FileKind, FileOrder, FilePlace,
    MenuEntry, MenuItem, NoticeAction, Pickable, Refusal, Shared, Suggestion, Tone, TreeItem,
    Usual, answer_row, context_menu,
    dialog::{keeps_keyboard, list_dialog},
    drop_target,
    field::typed_search,
    file_browser::{Step, compare_names, ends_with},
    frame::{Ring, field_frame},
    icon_button,
    inline_edit::{NameEnd, inline_editor},
    kit::*,
    middle_scroll, notice_bar,
    platform::on_mac,
    press::choosable,
    scroll_column, scrollbar, select_field, suggestion_popup,
    tabular_list::{keep_seen, picks_by_drag, tabular_head, tabular_name, tabular_row},
    theme::SEMI_BOLD,
    tree,
    typed::{Chosen, Typing, remember_suggestions, typed_text},
    written_number,
};

/// What a [`file_picker`] is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileWork {
    /// Files to open.
    Open,
    /// Where to save one.
    Save,
    /// A directory.
    Directory,
}

const DATE: Dp = Dp(112.0);
const FIND: Dp = Dp(200.0);
const LEAST_PATH: f64 = 160.0;
const SIZE: Dp = Dp(72.0);

/// How many rows Page Up and Page Down go.
const PAGE: isize = 12;

/// How long a directory is read before that is said.
const SLOW: Duration = Duration::from_millis(150);

/// # file_picker
///
/// Opens files, saves one or chooses a directory: one dialog in every program.
///
/// Down its side are the disk's places, or, kept within a directory, that one's tree. The files have the keyboard, and
/// get it back from whatever else is pressed: the arrows go about them, and letters go to the search, which narrows
/// them. Saving starts in the name, everything but its ending chosen.
///
/// Escape goes one step back at each press: a search with letters is emptied, a field gives the keyboard back to the
/// files, and from there it cancels.
///
/// It takes the keys of every system's own dialog, since none of them means something else in another. A path can be
/// typed, pasted or dropped. Saving over a file asks first, in the dialog itself.
///
/// ## Parameters
///
/// - `title` — its title.
/// - `work` — what it is asked for.
/// - `disk` — the files there are.
/// - `browser` — where it is and what may be chosen.
/// - `on_pick` — takes the paths chosen: one, unless the browser takes many.
/// - `on_cancel` — closes it with nothing chosen.
/// - `modifier` — layout around it.
/// - `name` — the name to save as, at first.
/// - `main` — what its main button says.
/// - `options` — what an export asks besides: rows under the name.
#[compost]
pub fn file_picker(
    #[prop(into)] title: String,
    work: FileWork,
    disk: Rc<dyn Disk>,
    browser: FileBrowser,
    on_pick: CallbackWith<Vec<String>>,
    on_cancel: Callback,
    modifier: Option<Modifier>,
    #[prop(into)] name: Option<String>,
    #[prop(into)] main: Option<String>,
    options: Option<RenderSlot>,
) {
    let words = Ditto::words();
    let main = main.unwrap_or_else(|| match work {
        FileWork::Open => words.open(),
        FileWork::Save => words.save(),
        FileWork::Directory => words.choose_directory(),
    });
    let name = name.unwrap_or_default();
    let picking = Picking {
        browser,
        disk: remember(|| disk.clone()),
        work,
        pick: on_pick,
        name: remember(|| bare_name(&name, browser)),
        replacing: remember_with_key("replacing", || None),
        renaming: remember_with_key("renaming", || None),
        part: remember(|| {
            Some(if work == FileWork::Save {
                Part::Name
            } else {
                Part::Files
            })
        }),
        on: remember(|| Part::Files),
        files: remember(FocusRequester::new).get(),
        letters: remember(String::new),
        place: remember(|| None),
        tasks: remember(Vec::new),
        begun: remember(HashSet::new),
    };
    picking.disk.set_if_changed(disk);
    let places = remember(Vec::<FilePlace>::new);
    launch(browser.directory(), async move {
        picking.replacing.set_if_changed(None);
        // Its row is gone, and a name that nothing types would hold back every key.
        picking.renaming.set_if_changed(None);
        browser.read().await;
    });
    launch((), async move {
        if browser.within().is_none() {
            places.set(picking.disk().places().await.unwrap_or_default());
        }
    });
    let keyed = modifier
        .unwrap_or_default()
        .size_in(None, Some(Dp(1000.0)), None, None)
        .fill_max_width()
        .size_in(None, None, None, Some(Dp(640.0)))
        .fill_max_height()
        .then(way_buttons(browser));
    // What has the keyboard is always a part of the picker, never the dialog itself.
    let keyed = keeps_keyboard(keyed, false, move || {
        if picking.part.get().is_none() {
            picking.part.set(Some(Part::Files));
        }
    });
    let keyed = keyed.on_preview_key_event(move |event| {
        event.is_key_down() && places.with(|places| picking.keyed(event, places, on_cancel))
    });
    let above = RenderSlot::new(move || foot_of(picking, options));
    let asks = work == FileWork::Save || !browser.kinds().is_empty() || options.is_some();
    let replacing = picking.replacing.with(Option::is_some);
    list_dialog(
        title,
        move || on_cancel.call(),
        move || {
            answer_row(main.clone(), move || picking.confirm())
                .modifier(picking.gives_files(Modifier::new()))
                .on_cancel(move || on_cancel.call())
                .enabled(picking.ready() && picking.replacing.with(Option::is_none))
                .aside(move || {
                    said(picking);
                });
        },
        move || {
            let fills = Modifier::new().fill_max_size();
            if browser.within().is_some() {
                within_tree(picking, picking.gives_files(fills));
            } else {
                places_of(places.get(), picking, fills);
            }
        },
        move || {
            boxed()
                .modifier(Modifier::new().fill_max_size())
                .propagate_min_constraints(true)
                .children(move || {
                    rows_of(picking);
                });
        },
    )
    .modifier(keyed)
    .list_width(Dp(204.0))
    .on_enter(move || picking.confirm())
    .tools(move || {
        tools(picking);
    })
    .above_optional(asks.then_some(above))
    .apart(Dp(if replacing { 12.0 } else { 16.0 }))
    .around(move |inner: RenderSlot| {
        drop_target(
            |_: Vec<DroppedFile>| Some(Dropped::Taken(Ditto::words().open())),
            move |files: Vec<DroppedFile>| {
                if let Some(path) = files.iter().find_map(|file| file.path.as_ref()) {
                    picking.reveal(path.to_string_lossy().into_owned());
                }
            },
            move || inner.render(),
        )
        .whole(true);
    });
}

/// The mouse's own back and forward buttons, anywhere over the dialog.
fn way_buttons(browser: FileBrowser) -> Modifier {
    Modifier::new().pointer_input(browser, move |mut scope| async move {
        loop {
            let mut event = scope.await_pointer_event(PointerEventPass::Initial).await;
            if event.is_cancelled() {
                return;
            }
            let pressed = |button| {
                let mut changes = event.changes.iter();
                changes.any(|change| change.content == CursorEventContent::Pressed(button))
            };
            if pressed(PressKeyEventType::Back) {
                browser.back();
            } else if pressed(PressKeyEventType::Forward) {
                browser.forward();
            } else {
                continue;
            }
            event.consume();
        }
    })
}

/// The name, the kinds and what else is asked, under the rows.
fn foot_of(picking: Picking, options: Option<RenderSlot>) {
    if picking.work == FileWork::Save {
        row()
            .item_spacing(Dp(6.0))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .children(move || {
                text(Ditto::words().file_name())
                    .modifier(Modifier::new().size_in(Some(Dp(76.0)), None, None, None))
                    .color(Ditto::colors().on_surface_variant);
                name_field(picking, Modifier::new().weight(1.0));
                kinds(picking);
            });
    } else if !picking.browser.kinds().is_empty() {
        row()
            .modifier(Modifier::new().fill_max_width())
            .main_axis_alignment(MainAxisAlignment::End)
            .children(move || {
                kinds(picking);
            });
    }
    if let Some(options) = options {
        options.render();
    }
    if let Some(file) = picking.replacing.get() {
        let words = Ditto::words();
        let name = picking.disk().name(&file);
        let edges = Padding::new(Dp::ZERO, Dp::ZERO, Dp(4.0), Dp::ZERO);
        notice_bar(words.already_there(&name))
            .modifier(Modifier::new().fill_max_width().padding(edges))
            .tone(Tone::Warning)
            .in_panel(true)
            .actions(vec![
                NoticeAction::new(words.keep_it(), move || picking.keep()).kind(ButtonKind::Plain),
                NoticeAction::new(words.replace(), move || {
                    picking.pick.call(vec![file.clone()]);
                })
                .kind(ButtonKind::Main),
            ]);
    }
}

/// Where the keyboard is, or is asked to go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Path,
    Places,
    Search,
    Files,
    Name,
    Button,
}

/// What a picker is doing: its keys, its name and what it asks.
#[derive(Clone, Copy, PartialEq)]
struct Picking {
    browser: FileBrowser,
    disk: State<Rc<dyn Disk>>,
    work: FileWork,
    pick: CallbackWith<Vec<String>>,
    name: State<String>,
    /// The file that saving would replace, while that is asked.
    replacing: State<Option<String>>,
    renaming: State<Option<String>>,
    /// The part asked to take the keyboard, until it has.
    part: State<Option<Part>>,
    on: State<Part>,
    /// Gives the files the keyboard.
    files: FocusRequester,
    /// Letters typed on the files, until the search has the keyboard to take them.
    letters: State<String>,
    /// The place the keys are on.
    place: State<Option<usize>>,
    /// What looks at the disk, until it has or the picker is gone.
    tasks: State<Vec<Task>>,
    /// What was picked before a drag that adds to it.
    begun: State<HashSet<String>>,
}

impl Picking {
    fn disk(self) -> Rc<dyn Disk> {
        self.disk.get()
    }

    /// `path` and all that it lies in, from the inside.
    fn way(self, path: Option<String>) -> impl Iterator<Item = String> {
        let disk = self.disk();
        std::iter::successors(path, move |path| disk.parent(path))
    }

    /// What choosing a directory takes: the one chosen, or the one open.
    fn directory(self) -> Option<String> {
        let chosen = self.browser.now.with(|now| {
            (now.shown.iter())
                .find(|entry| entry.directory && now.chosen.contains(&entry.path))
                .map(|entry| entry.path.clone())
        });
        chosen.or_else(|| self.browser.directory())
    }

    /// The directory that the keys are on.
    fn pointed(self) -> Option<String> {
        (self.browser.under())
            .filter(|entry| entry.directory)
            .map(|entry| entry.path)
    }

    fn ready(self) -> bool {
        match self.work {
            FileWork::Open => !self.browser.files().is_empty() || self.pointed().is_some(),
            FileWork::Save => self.name.with(|name| !name.trim().is_empty()),
            FileWork::Directory => self.directory().is_some(),
        }
    }

    fn later(self, what: impl Future<Output = ()> + 'static) {
        let task = spawn_local(what);
        self.tasks.with_mut(|tasks| {
            tasks.retain(|task| !task.is_finished());
            tasks.push(task);
        });
    }

    fn confirm(self) {
        if self.replacing.with(Option::is_some) {
            return;
        }
        let browser = self.browser;
        match self.work {
            FileWork::Open => {
                let files = browser.files();
                if !files.is_empty() {
                    self.pick.call(files);
                } else if let Some(directory) = self.pointed() {
                    browser.go(Some(&directory));
                }
            }
            FileWork::Save => self.later(async move {
                let Some(to) = browser.target(&self.name.get()).await else {
                    return;
                };
                if browser.exists(&to).await {
                    self.replacing.set(Some(to));
                } else {
                    self.pick.call(vec![to]);
                }
            }),
            FileWork::Directory => {
                if let Some(directory) = self.directory() {
                    self.pick.call(vec![directory]);
                }
            }
        }
    }

    fn keep(self) {
        self.replacing.set(None);
        self.part.set(Some(Part::Name));
    }

    fn named(self, text: String) {
        // Leaving the field for the question's buttons gives the same name again.
        if self.name.set_if_changed(text) {
            self.replacing.set_if_changed(None);
        }
    }

    fn press(self, row: usize, adds: bool, runs: bool) {
        let Some(entry) = self.browser.shown().get(row).cloned() else {
            return;
        };
        if self.work == FileWork::Directory && !entry.directory {
            return;
        }
        self.browser.press(row, adds, runs);
        if self.work == FileWork::Save && !entry.directory {
            self.named(entry.name);
        }
    }

    /// Has files be of `kind`. A name to save as then takes its ending in place of the one of the kind before.
    fn of_kind(self, kind: Option<FileKind>) {
        let before = self.browser.kind();
        self.browser.show_kind(kind.clone());
        let name = self.name.get();
        let saves = self.work == FileWork::Save;
        if !saves || kind.is_none_or(|kind| kind.has(&name)) {
            return;
        }
        let endings = before.iter().flat_map(|before| &before.endings);
        let ending = endings
            .filter(|ending| ends_with(&name, ending))
            .map(String::len)
            .max();
        if let Some(bare) = ending.and_then(|ending| name.get(..name.len() - ending)) {
            self.named(bare.to_owned());
        }
    }

    /// A press beside the files, or a drag begun there: takes the pick away, where it doesn't add to it.
    fn clear(self, adds: bool) {
        let now = self.browser.now;
        self.begun.set(if adds && self.browser.many() {
            now.with(|now| now.chosen.clone())
        } else {
            HashSet::new()
        });
        now.with_mut(|now| now.choose(self.begun.get(), None));
    }

    /// The drag is over the rows at `rows`; where one thing alone can be picked, over the last of them.
    fn touched(self, rows: &[usize]) {
        let shown = self.browser.shown();
        let mut taken = (rows.iter().filter_map(|&at| shown.get(at)))
            .filter(|entry| self.work != FileWork::Directory || entry.directory)
            .map(|entry| entry.path.clone());
        let chosen: HashSet<String> = if self.browser.many() {
            self.begun.get().into_iter().chain(taken).collect()
        } else {
            taken.next_back().into_iter().collect()
        };
        let mut picked = shown.iter().filter(|entry| chosen.contains(&entry.path));
        let file = picked.find(|entry| !entry.directory);
        let file = file.map(|entry| entry.name.clone());
        (self.browser.now).with_mut(|now| now.choose(chosen, None));
        if let Some(file) = file.filter(|_| self.work == FileWork::Save) {
            self.named(file);
        }
    }

    /// Enter on a row, or a second press.
    fn enter(self, row: Option<usize>) {
        let at = row.and_then(|row| Some((row, self.browser.shown().get(row).cloned()?)));
        let Some((row, entry)) = at else {
            return self.confirm();
        };
        if entry.directory {
            self.browser.go(Some(&entry.path));
            self.part.set(Some(Part::Files));
            return;
        }
        match self.work {
            FileWork::Open => {
                if let Some(files) = self.browser.enter(row) {
                    self.pick.call(files);
                }
            }
            FileWork::Save => {
                self.named(entry.name);
                self.confirm();
            }
            FileWork::Directory => {}
        }
    }

    fn reveal(self, path: String) {
        self.later(async move {
            let file = self.browser.reveal(&path).await;
            if let Some(file) = file.filter(|_| self.work == FileWork::Save) {
                self.named(file.name);
            }
        });
    }

    /// What a right press on `row` offers, or beside the rows, where there is none.
    fn offered(self, row: Option<usize>) -> Vec<MenuEntry> {
        let (browser, words) = (self.browser, Ditto::words());
        let mut offers = Vec::new();
        let on = row.and_then(|row| Some((row, browser.shown().get(row).cloned()?)));
        if let Some((row, entry)) = on {
            // It speaks of what is chosen, so what it falls on is chosen first.
            if !browser.now.with(|now| now.chosen.contains(&entry.path)) {
                self.press(row, false, false);
            }
            if entry.directory || self.work == FileWork::Open {
                let enters = move || self.enter(Some(row));
                offers.push(MenuItem::new(words.open(), enters).keys("Enter").into());
            }
            if browser.within().is_none() {
                let path = entry.path.clone();
                let renames = move || self.renaming.set(Some(path.clone()));
                offers.push(MenuItem::new(words.rename(), renames).keys("F2").into());
            }
            let copies = move || clipboard::set_text(&entry.path);
            offers.push(MenuItem::new(words.copy_path(), copies).into());
            offers.push(MenuEntry::Line);
        }
        let keys = |mac: &'static str, others: &'static str| if on_mac() { mac } else { others };
        let hidden = browser.shows_hidden();
        offers.extend([
            MenuItem::new(words.new_directory(), move || self.make())
                .keys(keys("⇧⌘N", "Ctrl+Shift+N"))
                .enabled(browser.directory().is_some())
                .into(),
            MenuItem::new(words.show_hidden_files(), move || {
                browser.show_hidden(!hidden);
            })
            .keys(keys("⇧⌘.", "Ctrl+H"))
            .checked(hidden)
            .into(),
            MenuItem::new(words.read_again(), move || self.read_again())
                .keys("F5")
                .into(),
        ]);
        offers
    }

    fn make(self) {
        self.later(async move {
            // Its row has to show for its name to be typed.
            self.browser.search("", self.work == FileWork::Directory);
            if let Some(made) = self.browser.make().await {
                self.renaming.set(Some(made));
            }
        });
    }

    fn read_again(self) {
        self.later(async move { self.browser.read().await });
    }

    fn go_to(self, to: Usual) {
        self.later(async move {
            let places = self.disk().places().await.unwrap_or_default();
            if let Some(place) = places.iter().find(|place| place.usual == Some(to)) {
                self.browser.go(Some(&place.path));
            }
        });
    }

    /// The keys before what has the keyboard hears them: those of Windows (Alt with D, the arrows and N, F2, F4, F5,
    /// F6), of Linux (Ctrl with L and H, Alt Home) and of a Mac (Cmd with the arrows and brackets, and with Shift and G,
    /// H, D, O, L, N or a full stop).
    fn keyed(self, event: &KeyEvent, places: &[FilePlace], cancel: Callback) -> bool {
        let browser = self.browser;
        let (named, held) = (event.named(), event.modifiers());
        let letter = event.character().map(|letter| letter.to_ascii_lowercase());
        let is = |key: char| letter == Some(key);
        let (shift, ctrl, command) = (held.shift_key(), held.control_key(), held.super_key());
        // Alt with Ctrl types letters on many keyboards, as Option does on a Mac.
        let alt = held.alt_key() && !ctrl && !on_mac();
        let enter = named == Some(NamedKey::Enter);
        let replacing = self.replacing.get();
        let on = self.on.get();
        if named == Some(NamedKey::F6) && replacing.is_none() {
            self.part.set(Some(self.after(shift)));
            return true;
        }
        // The suggestions of a path hear Escape first, and it itself the rest.
        if on == Part::Path || self.renaming.with(Option::is_some) {
            return false;
        }
        if let Some(file) = replacing {
            if alt && (is('y') || is('r')) {
                self.pick.call(vec![file]);
            } else if named == Some(NamedKey::Escape)
                || enter && on != Part::Button
                || alt && is('n')
            {
                self.keep();
            } else {
                return false;
            }
            return true;
        }
        let directories_only = self.work == FileWork::Directory;
        let searches = on == Part::Search && !browser.query().is_empty();
        let typing = on == Part::Name || searches;
        let arrows = alt || command && !typing;
        let free = browser.within().is_none();
        let with_shift = command && shift;
        let works = match self.work {
            FileWork::Open => 'o',
            FileWork::Save => 's',
            FileWork::Directory => 'c',
        };
        match named {
            Some(NamedKey::Escape) if searches => browser.search("", directories_only),
            Some(NamedKey::Escape) if matches!(on, Part::Search | Part::Name) => {
                self.part.set(Some(Part::Files));
            }
            Some(NamedKey::Escape) => cancel.call(),
            Some(NamedKey::F4) => self.part.set(Some(Part::Path)),
            _ if alt && is('d') || ctrl && is('l') || with_shift && is('g') => {
                self.part.set(Some(Part::Path));
            }
            _ if alt && is('n') && self.work == FileWork::Save => {
                self.part.set(Some(Part::Name));
            }
            _ if alt && is(works) => self.confirm(),
            Some(NamedKey::ArrowLeft) if arrows => browser.back(),
            Some(NamedKey::ArrowRight) if arrows => browser.forward(),
            Some(NamedKey::ArrowUp) if arrows => browser.up(),
            Some(NamedKey::ArrowDown) if arrows => {
                if let Some(directory) = self.pointed() {
                    browser.go(Some(&directory));
                }
            }
            _ if command && is('[') => browser.back(),
            _ if command && is(']') => browser.forward(),
            Some(NamedKey::Home) if free && alt => self.go_to(Usual::Home),
            _ if free && with_shift && is('h') => self.go_to(Usual::Home),
            _ if free && with_shift && is('d') => self.go_to(Usual::Desktop),
            _ if free && with_shift && is('o') => self.go_to(Usual::Documents),
            _ if free && with_shift && is('l') => self.go_to(Usual::Downloads),
            _ if (ctrl || command) && shift && is('n') => self.make(),
            _ if ctrl && is('h') || with_shift && (is('.') || is('>')) => {
                browser.show_hidden(!browser.shows_hidden());
            }
            Some(NamedKey::F5) => self.read_again(),
            Some(NamedKey::F2) if free => {
                self.renaming.set(browser.under().map(|entry| entry.path));
            }
            _ if on == Part::Button => return false,
            _ if on == Part::Places => return self.placed(event, places),
            _ if on == Part::Name => {
                if !enter {
                    return false;
                }
                self.confirm();
            }
            // Something copied to be found by its letters is left to the field.
            _ if (ctrl || command) && is('v') => {
                self.later(async move {
                    if let Ok(Some(path)) = self.disk().copied().await {
                        browser.search("", directories_only);
                        self.reveal(path);
                    }
                });
                return false;
            }
            _ if ctrl && is('a') && !typing && browser.many() && !directories_only => {
                browser.choose_all()
            }
            Some(NamedKey::ArrowDown) => browser.step(Step::By(1), shift, directories_only),
            Some(NamedKey::ArrowUp) => browser.step(Step::By(-1), shift, directories_only),
            Some(NamedKey::PageDown) => browser.step(Step::By(PAGE), shift, directories_only),
            Some(NamedKey::PageUp) => browser.step(Step::By(-PAGE), shift, directories_only),
            Some(NamedKey::Home) if !typing => browser.step(Step::First, shift, directories_only),
            Some(NamedKey::End) if !typing => browser.step(Step::Last, shift, directories_only),
            Some(NamedKey::Backspace) if !typing && !ctrl => browser.up(),
            Some(NamedKey::Enter) => self.enter(browser.cursor()),
            _ if on == Part::Files => return self.typed(event),
            _ => return false,
        }
        true
    }

    /// A letter on the files goes to the search, and the keyboard with it.
    fn typed(self, event: &KeyEvent) -> bool {
        let held = event.modifiers();
        let (ctrl, alt) = (held.control_key(), held.alt_key());
        // Ctrl and Alt together type letters on many keyboards, and Option on a Mac.
        if held.super_key() || ctrl != alt && !(on_mac() && alt) {
            return false;
        }
        let Some(letter) = event.character().filter(|letter| *letter > ' ') else {
            return false;
        };
        self.letters.with_mut(|letters| letters.push(letter));
        self.part.set(Some(Part::Search));
        true
    }

    /// A press of the pointer on what this holds does its work and leaves the keyboard to the files. Tab still stops at
    /// it.
    fn gives_files(self, under: Modifier) -> Modifier {
        under.pointer_input(self, move |mut scope| async move {
            loop {
                let event = scope.await_pointer_event(PointerEventPass::Initial).await;
                if event.is_cancelled() {
                    return;
                }
                // The mouse's own back and forward are used by now.
                if event.is_press() && !event.is_consumed() {
                    // Once what is pressed has had it, and before a menu that the press opens.
                    scope.await_pointer_event(PointerEventPass::Final).await;
                    self.files.request_focus();
                }
            }
        })
    }

    fn placed(self, event: &KeyEvent, places: &[FilePlace]) -> bool {
        let Some(last) = places.len().checked_sub(1) else {
            return false;
        };
        let at = self.place.get();
        let space = event.is(NamedKey::Space) || event.character() == Some(' ');
        let to = match event.named() {
            Some(NamedKey::ArrowDown) => at.map_or(0, |at| (at + 1).min(last)),
            Some(NamedKey::ArrowUp) => at.map_or(0, |at| at.saturating_sub(1)),
            Some(NamedKey::Home) => 0,
            Some(NamedKey::End) => last,
            named if named == Some(NamedKey::Enter) || space => {
                if let Some(place) = at.and_then(|at| places.get(at)) {
                    self.browser.go(Some(&place.path));
                }
                return true;
            }
            _ => return false,
        };
        self.place.set_if_changed(Some(to));
        true
    }

    /// The part that F6 goes to from here, or `back` to.
    fn after(self, back: bool) -> Part {
        let mut all = vec![Part::Path];
        all.push(Part::Search);
        if self.browser.within().is_none() {
            all.push(Part::Places);
        }
        all.push(Part::Files);
        if self.work == FileWork::Save {
            all.push(Part::Name);
        }
        let on = match self.on.get() {
            Part::Button => Part::Files,
            on => on,
        };
        let at = all.iter().position(|part| *part == on).unwrap_or(0);
        all[(at + if back { all.len() - 1 } else { 1 }) % all.len()]
    }

    /// Keeps where the keyboard is while it is in `part`, and gives it to `requester` when it is asked for there.
    fn part_of(
        self,
        under: Modifier,
        part: Part,
        requester: FocusRequester,
        taken: impl FnOnce() + 'static,
    ) -> Modifier {
        launch(self.part.get(), async move {
            if self.part.get() == Some(part) {
                requester.request_focus();
                taken();
                self.part.set(None);
            }
        });
        under.on_focus_changed(move |now: FocusState| {
            if now.has_focus() {
                self.on.set_if_changed(part);
            } else if self.on.get() == part {
                self.on.set(Part::Button);
            }
        })
    }
}

/// The back, forward and up of the tools.
fn ways(picking: Picking) {
    let browser = picking.browser;
    let leaves = || picking.gives_files(Modifier::new());
    let words = Ditto::words();
    let keys = |mac: &str, others: &str| -> Vec<String> {
        if on_mac() {
            vec!["⌘".into(), mac.into()]
        } else {
            vec!["Alt".into(), others.into()]
        }
    };
    icon_button(DittoIcons::ARROW_BACK, words.back(), move || browser.back())
        .modifier(leaves())
        .keys(keys("[", "←"))
        .enabled(browser.can_go_back());
    icon_button(DittoIcons::ARROW_FORWARD, words.forward(), move || {
        browser.forward()
    })
    .modifier(leaves())
    .keys(keys("]", "→"))
    .enabled(browser.can_go_forward());
    icon_button(DittoIcons::ARROW_UPWARD, words.up_directory(), move || {
        browser.up()
    })
    .modifier(leaves())
    .keys(keys("↑", "↑"))
    .enabled(browser.can_go_up());
}

#[compost]
fn finds(picking: Picking, typing: Typing, modifier: Modifier) {
    let browser = picking.browser;
    let search = remember(FocusRequester::new).get();
    let looks = modifier.focus_requester(search).focus_group(None);
    boxed()
        .modifier(picking.part_of(looks, Part::Search, search, move || {
            let letters = picking.letters.with_mut(std::mem::take);
            if !letters.is_empty() {
                typing.replace(&(browser.query() + &letters));
            }
        }))
        .children(move || {
            typed_search(
                typing,
                browser.query(),
                move |text: String| browser.search(&text, picking.work == FileWork::Directory),
                Ditto::words().search_directory(),
            )
            .modifier(Modifier::new().fill_max_width());
        });
}

/// The new directory, the hidden files and reading again of the tools.
fn acts(picking: Picking) {
    let (browser, words) = (picking.browser, Ditto::words());
    let make = if on_mac() {
        ["⇧", "⌘", "N"]
    } else {
        ["Ctrl", "Shift", "N"]
    };
    icon_button(
        DittoIcons::CREATE_NEW_FOLDER,
        words.new_directory(),
        move || picking.make(),
    )
    .modifier(picking.gives_files(Modifier::new()))
    .keys(make.map(str::to_owned).to_vec())
    .enabled(browser.directory().is_some());
    let hidden = browser.shows_hidden();
    let (symbol, says) = if hidden {
        (DittoIcons::VISIBILITY, words.hide_hidden_files())
    } else {
        (DittoIcons::VISIBILITY_OFF, words.show_hidden_files())
    };
    let keys: &[&str] = if on_mac() {
        &["⇧", "⌘", "."]
    } else {
        &["Ctrl", "H"]
    };
    icon_button(symbol, says, move || browser.show_hidden(!hidden))
        .modifier(picking.gives_files(Modifier::new()))
        .keys(keys.iter().map(|&key| key.to_owned()).collect())
        .on(hidden);
    icon_button(DittoIcons::REFRESH, words.read_again(), move || {
        picking.read_again()
    })
    .modifier(picking.gives_files(Modifier::new()))
    .keys(vec!["F5".into()]);
}

#[compost]
fn tools(picking: Picking) {
    let browser = picking.browser;
    let typing = Typing::remember();
    // What is typed goes too where the search is emptied, as by Escape or on opening a directory.
    let empty = browser.query().is_empty();
    launch(empty, async move {
        if empty {
            typing.clear();
        }
    });
    let edges = Padding::new(Dp(14.0), Dp::ZERO, Dp(14.0), Dp(10.0));
    box_with_constraints(move |given: Constraint| {
        let line = move || {
            row()
                .modifier(Modifier::new().fill_max_width().size_in(
                    None,
                    None,
                    Some(Dp(40.0)),
                    None,
                ))
                .item_spacing(Dp(6.0))
                .cross_axis_alignment(CrossAxisAlignment::Center)
        };
        let rest = || Modifier::new().weight(1.0);
        let wide = given.width.max.map_or(f64::MAX, |most| Dp::from(most).0);
        let least = Ditto::sizes().control.0 * 6.0 + FIND.0 + LEAST_PATH + 6.0 * 7.0;
        // In a narrow window the search and what stands after it go under the path, which would have no room beside them.
        if wide < least {
            column().item_spacing(Dp(6.0)).children(move || {
                line().children(move || {
                    ways(picking);
                    path_line(picking, rest());
                });
                line().children(move || {
                    finds(picking, typing, rest());
                    acts(picking);
                });
            });
        } else {
            line().children(move || {
                ways(picking);
                path_line(picking, rest());
                finds(picking, typing, Modifier::new().width(FIND));
                acts(picking);
            });
        }
    })
    .modifier(Modifier::new().fill_max_width().padding(edges));
}

fn heavy(mut style: TextStyle) -> TextStyle {
    style.font_weight = SEMI_BOLD;
    style
}

/// The way to the directory: a press on a name goes there, and beside them it is typed as text.
#[compost]
fn path_line(picking: Picking, modifier: Modifier) {
    let browser = picking.browser;
    let typing = Typing::remember();
    let source = remember(InteractionState::new);
    let here = browser.directory();
    let steps: Rc<[(String, String)]> = {
        let (disk, within) = (picking.disk(), browser.within());
        let mut steps = Vec::new();
        for step in picking.way(here.clone()) {
            let last = Some(&step) == within.as_ref();
            steps.push((disk.name(&step), step));
            if last {
                break;
            }
        }
        steps.reverse();
        steps.into()
    };
    let suggests = CallbackWith::new(move |text: String| offers(browser, &*picking.disk(), &text));
    let offered = remember_suggestions(typing, Some(suggests), false, move |taken| {
        typing.replace(&taken.text);
    });
    // A long way shows its end.
    let scroll = remember_scroll_state();
    let far = scroll.max_value();
    launch((steps.clone(), far.to_bits()), async move {
        scroll.scroll_to(far);
    });
    let ring = Ring::of(
        false,
        typing.focused(),
        source.with(InteractionState::is_hovered),
    );
    let typed = Modifier::new()
        .fill_max_width()
        .alpha(if typing.focused() { 1.0 } else { 0.0 });
    let typed = picking.part_of(typed, Part::Path, typing.requester, move || {
        typing.select(Chosen::All);
    });
    boxed().modifier(modifier).children(move || {
        let (typed, here, steps) = (typed.clone(), here.clone(), steps.clone());
        field_frame(ring, move || {
            let (typed, here, steps) = (typed.clone(), here.clone(), steps.clone());
            boxed()
                .modifier(Modifier::new().weight(1.0))
                .children(move || {
                    let says = Ditto::words().directory_or_file();
                    let keeps = move |text: String| {
                        picking.later(async move {
                            match browser.typed(&text).await {
                                Some(file) if picking.work == FileWork::Open => {
                                    picking.pick.call(vec![file]);
                                }
                                Some(file) => picking.reveal(file),
                                None => {}
                            }
                        });
                        picking.part.set(Some(Part::Files));
                    };
                    typed_text(
                        typing,
                        here.clone().unwrap_or_default(),
                        says.clone(),
                        keeps,
                    )
                    .modifier(typed.clone())
                    .placeholder(says)
                    .chosen_by_press(true)
                    .on_key(move |event: KeyEvent| {
                        if offered.keyed(&event) {
                            return true;
                        }
                        let ends = event.is_key_down() && event.is(NamedKey::Escape);
                        if ends {
                            typing.revert();
                            picking.part.set(Some(Part::Files));
                        }
                        ends
                    });
                    if !typing.focused() {
                        way(picking, steps.clone(), scroll);
                    }
                });
        })
        .modifier(Modifier::new().fill_max_width().hoverable(source, true))
        .lead(|| {
            icon(DittoIcons::FOLDER)
                .size(Ditto::field_icon())
                .tint(Ditto::colors().on_surface_variant);
        });
        suggestion_popup(offered);
    });
}

/// The names on the way to the directory, each of which goes there.
#[compost]
fn way(picking: Picking, steps: Rc<[(String, String)]>, scroll: ScrollState) {
    let browser = picking.browser;
    let colors = Ditto::colors();
    let body = Ditto::field_text();
    row()
        .modifier(Modifier::new().horizontal_scroll(scroll.controller()))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            if steps.is_empty() {
                text(Ditto::words().this_computer()).style(heavy(body));
            }
            for (at, (name, path)) in steps.iter().enumerate() {
                let sides =
                    Modifier::new().padding(Padding::new(Dp(2.0), Dp::ZERO, Dp(2.0), Dp::ZERO));
                if at > 0 && !steps[at - 1].0.ends_with('/') {
                    text("/")
                        .modifier(sides.clone())
                        .style(body)
                        .color(colors.on_surface_variant);
                }
                if at + 1 == steps.len() {
                    text(name.clone()).modifier(sides).style(heavy(body));
                } else {
                    let path = path.clone();
                    let look = Pressable::new(rounded(Dp(4.0)));
                    let goes = pressable(picking.gives_files(Modifier::new()), look, move || {
                        browser.go(Some(&path));
                    });
                    text(name.clone())
                        .modifier(goes.then(sides))
                        .style(body)
                        .color(colors.on_surface_variant);
                }
            }
        });
}

/// The directories of the one open that go on as `text` does.
fn offers(browser: FileBrowser, disk: &dyn Disk, text: &str) -> Vec<Suggestion> {
    let here = browser.directory();
    let Some(path) = disk.resolve(here.as_deref(), text) else {
        return Vec::new();
    };
    let path = path.to_lowercase();
    (browser.shown().iter())
        .filter(|entry| entry.directory && entry.path.to_lowercase().starts_with(&path))
        .take(8)
        .map(|entry| Suggestion::new(entry.path.clone()).icon(DittoIcons::FOLDER))
        .collect()
}

#[compost]
fn places_of(places: Vec<FilePlace>, picking: Picking, modifier: Modifier) {
    let browser = picking.browser;
    // The nearest one that the directory open is in.
    let inside =
        (picking.way(browser.directory())).find(|at| places.iter().any(|place| place.path == *at));
    let keys = remember(FocusRequester::new).get();
    let near = places
        .iter()
        .position(|place| Some(&place.path) == inside.as_ref())
        .unwrap_or(0);
    let stands = picking.part_of(modifier, Part::Places, keys, move || {
        if picking.place.with(Option::is_none) {
            picking.place.set(Some(near));
        }
    });
    scroll_column(move || {
        let (places, inside) = (places.clone(), inside.clone());
        let gives = picking.gives_files(Modifier::new());
        column()
            .modifier(gives.fill_max_width().padding(Padding::new(
                Dp(14.0),
                Dp::ZERO,
                Dp(8.0),
                Dp(4.0),
            )))
            .item_spacing(Dp(1.0))
            .children(move || {
                for (at, place) in places.iter().enumerate() {
                    if at == 0 || places[at - 1].group != place.group {
                        let top = if at == 0 { 14.0 } else { 15.0 };
                        text(place.group.clone())
                            .modifier(Modifier::new().padding(Padding::new(
                                Dp(8.0),
                                Dp(top),
                                Dp::ZERO,
                                Dp(7.0),
                            )))
                            .style(heavy(Ditto::types().caption))
                            .color(Ditto::colors().on_surface_variant);
                    }
                    let here = Some(&place.path) == inside.as_ref();
                    key(at, || {
                        place_row(picking, place.clone(), at, here);
                    });
                }
            });
    })
    .modifier(stands.focus_requester(keys).focusable());
}

#[compost]
fn place_row(picking: Picking, place: FilePlace, at: usize, here: bool) {
    let colors = Ditto::colors();
    let shape = rounded(Ditto::sizes().field_radius);
    let mut stands = Modifier::new().fill_max_width();
    if picking.on.get() == Part::Places && picking.place.get() == Some(at) {
        stands = stands.inside_line(Dp(1.0), colors.primary, shape);
    }
    let ground = if here {
        colors.secondary_container
    } else {
        Color::TRANSPARENT
    };
    let path = place.path.clone();
    let goes = choosable(
        stands,
        Pressable::new(shape).ground(ground),
        here,
        move || {
            picking.place.set_if_changed(Some(at));
            picking.browser.go(Some(&path));
        },
    );
    let (quiet, ink) = if here {
        (colors.on_secondary_container, colors.on_secondary_container)
    } else {
        (colors.on_surface_variant, colors.on_surface)
    };
    row()
        .modifier(goes.height(Ditto::sizes().row).padding(Padding::new(
            Dp(26.0),
            Dp::ZERO,
            Dp(4.0),
            Dp::ZERO,
        )))
        .item_spacing(Dp(6.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            icon(place.icon)
                .size(Dp(if Ditto::touch() { 24.0 } else { 16.0 }))
                .tint(quiet);
            text(place.name.clone()).color(ink);
        });
}

/// The directories of the one the picker is kept within, each read as it first opens.
#[compost]
fn within_tree(picking: Picking, modifier: Modifier) {
    let browser = picking.browser;
    let Some(root) = browser.within() else {
        return;
    };
    let inside = remember(HashMap::<String, Vec<FileEntry>>::new);
    let first = root.clone();
    let open = remember(move || HashMap::from([(first, true)]));
    let outermost = root.clone();
    launch(browser.directory(), async move {
        let mut way = Vec::new();
        for path in picking.way(browser.directory()) {
            let last = path == outermost;
            way.push((path, true));
            if last {
                break;
            }
        }
        open.with_mut(|open| open.extend(way));
    });
    let unread: Vec<String> = open.with(|open| {
        let mut unread: Vec<String> = (open.iter())
            .filter(|(path, open)| **open && !inside.with(|inside| inside.contains_key(*path)))
            .map(|(path, _)| path.clone())
            .collect();
        unread.sort();
        unread
    });
    launch(unread.clone(), async move {
        for path in unread {
            let found = picking.disk().list(Some(&path)).await.unwrap_or_default();
            let mut found: Vec<FileEntry> = (found.into_iter())
                .filter(|entry| entry.directory && !entry.hidden)
                .collect();
            found.sort_by(|a, b| compare_names(&a.name, &b.name));
            inside.with_mut(|inside| inside.insert(path, found));
        }
    });
    let mut rows = Vec::new();
    inside.with(|inside| {
        open.with(|open| add_rows(&mut rows, &*picking.disk(), inside, open, &root, 0));
    });
    let chosen: HashSet<String> = browser.directory().into_iter().collect();
    tree(rows, chosen, move |chosen: HashSet<String>| {
        let mut chosen = chosen.into_iter();
        if let (Some(path), None) = (chosen.next(), chosen.next()) {
            browser.go(Some(&path));
            open.with_mut(|open| open.insert(path, true));
        }
    })
    .modifier(modifier.padding(Padding::new(Dp(14.0), Dp(8.0), Dp(8.0), Dp::ZERO)))
    .on_open(move |(path, now): (String, bool)| {
        open.with_mut(|open| open.insert(path, now));
    });
}

fn add_rows(
    rows: &mut Vec<TreeItem<String>>,
    disk: &dyn Disk,
    inside: &HashMap<String, Vec<FileEntry>>,
    open: &HashMap<String, bool>,
    path: &str,
    level: usize,
) {
    let shown = open.get(path) == Some(&true);
    let mut item = TreeItem::new(path.to_owned(), disk.name(path))
        .level(level)
        .icon(DittoIcons::FOLDER);
    item.open = (!inside.get(path).is_some_and(Vec::is_empty)).then_some(shown);
    rows.push(item);
    for entry in inside.get(path).filter(|_| shown).into_iter().flatten() {
        add_rows(rows, disk, inside, open, &entry.path, level + 1);
    }
}

#[compost]
fn rows_of(picking: Picking) {
    let browser = picking.browser;
    let rows = browser.shown();
    // Each directory begins at its top.
    let list = key(browser.directory(), remember_lazy_list_state);
    let source = remember(InteractionState::new);
    let under = remember(|| None::<usize>);
    let keys = picking.files;
    let cursor = browser.cursor();
    launch((cursor, rows.clone()), async move {
        if let Some(cursor) = cursor {
            keep_seen(list, cursor);
        }
    });
    column().children(move || {
        let edges = Padding::new(Dp(8.0), Dp(8.0), Dp(14.0), Dp::ZERO);
        tabular_head(move || {
            let words = Ditto::words();
            let rest = Modifier::new().weight(1.0);
            head(browser, FileOrder::Name, words.name(), rest);
            let date = Modifier::new().width(DATE);
            head(browser, FileOrder::Modified, words.modified(), date);
            let size = Modifier::new().width(SIZE);
            head(browser, FileOrder::Size, words.size(), size).end(true);
        })
        .modifier(picking.gives_files(Modifier::new()).padding(edges));
        let rows = rows.clone();
        let lies = move || {
            let rows = rows.clone();
            boxed()
                .modifier(Modifier::new().fill_max_size().hoverable(source, true))
                .children(move || {
                    let (listed, paths) = (rows.clone(), rows.clone());
                    let edges = Padding::new(Dp(8.0), Dp::ZERO, Dp(14.0), Dp::ZERO);
                    let stands = picking.part_of(Modifier::new(), Part::Files, keys, move || {
                        picking.letters.with_mut(String::clear);
                    });
                    let stands = stands.focus_requester(keys).focusable();
                    let stands = stands.fill_max_size().padding(edges);
                    let stands = picks_by_drag(
                        middle_scroll(stands, list),
                        list,
                        |_: usize| true,
                        move |adds: bool| picking.clear(adds),
                        move |rows: Vec<usize>| picking.touched(&rows),
                    );
                    let count = rows.len();
                    lazy_column()
                        .modifier(stands)
                        .state(list)
                        .scrollbar_behavior(ScrollBarBehavior::Hidden)
                        .item_spacing(Dp(2.0))
                        .items_with_key(
                            count,
                            move |at| paths[at].path.clone(),
                            move |at| {
                                file_row(picking, listed[at].clone(), at, at + 1 == count);
                            },
                        );
                    boxed()
                        .modifier(Modifier::new().match_parent_size())
                        .alignment(Alignment::TopEnd)
                        .children(move || {
                            scrollbar(list).pointed(source.with(InteractionState::is_hovered));
                        });
                    state_of(browser, rows.is_empty());
                });
        };
        let pressed = Modifier::new().weight(1.0).fill_max_width().pointer_input(
            list,
            move |mut scope| async move {
                // Which row a press falls on, before the menu asks.
                loop {
                    let event = scope.await_pointer_event(PointerEventPass::Initial).await;
                    if event.is_cancelled() {
                        return;
                    }
                    if let Some(at) = event.cursor_position.filter(|_| event.is_press()) {
                        let seen = list.visible_items();
                        let row = seen
                            .iter()
                            .find(|it| at.y >= it.offset && at.y < it.offset + it.size);
                        let row = row.map(|it| it.index);
                        under.set_if_changed(row);
                        // Not from the name being typed there.
                        let on = row.and_then(|row| Some(browser.shown().get(row)?.path.clone()));
                        let named = on.is_some() && picking.renaming.get() == on;
                        if !named && !event.is_consumed() {
                            scope.await_pointer_event(PointerEventPass::Final).await;
                            picking.files.request_focus();
                        }
                    }
                }
            },
        );
        context_menu(move || picking.offered(under.get()), lies).modifier(pressed);
    });
}

#[compost]
fn head(browser: FileBrowser, by: FileOrder, name: String, modifier: Modifier, end: Option<bool>) {
    let (sorted, descending) = browser.now.with(|now| (now.order == by, now.descending));
    tabular_name(name, sorted, descending, move || browser.sort(by))
        .modifier(modifier)
        .end(end.unwrap_or(false));
}

/// Why there are no rows, or what is wrong.
#[compost]
fn state_of(browser: FileBrowser, empty: bool) {
    // Said only once it has taken a while, so that a quick directory never flickers.
    let slow = remember_with_key(browser.directory(), || false);
    launch(browser.directory(), async move {
        delay(SLOW).await;
        slow.set(true);
    });
    let words = Ditto::words();
    let problem = browser.problem();
    let says = browser.now.with(|now| {
        if !empty || now.problem.is_some() {
            None
        } else if now.reading {
            slow.get().then(|| words.reading_directory())
        } else if !now.query.trim().is_empty() {
            Some(words.nothing_like(now.query.trim()))
        } else if now.entries.is_empty() {
            Some(words.empty_directory())
        } else if now.entries.iter().any(|entry| !entry.hidden) {
            let kind = now.kind.as_ref().filter(|kind| !kind.is_project());
            kind.map(|kind| words.none_of_that_kind(&kind.endings.join(", ")))
        } else {
            Some(words.only_hidden_files())
        }
    });
    if let Some(says) = says {
        text(says)
            .modifier(
                Modifier::new()
                    .align(Alignment::Center)
                    .padding_all(Dp(24.0)),
            )
            .color(Ditto::colors().on_surface_variant)
            .lines(3);
    }
    if let Some(problem) = problem {
        notice_bar(problem)
            .modifier(
                Modifier::new()
                    .align(Alignment::BottomCenter)
                    .fill_max_width()
                    .padding(Padding::new(Dp(8.0), Dp::ZERO, Dp(14.0), Dp::ZERO)),
            )
            .tone(Tone::Warning)
            .in_panel(true)
            .on_close(move || browser.say(None));
    }
}

#[compost]
fn file_row(picking: Picking, entry: FileEntry, at: usize, last: bool) {
    let browser = picking.browser;
    let chosen = browser.now.with(|now| now.chosen.contains(&entry.path));
    let own = latest(at);
    let pickable = picking.work != FileWork::Directory || entry.directory;
    tabular_row(
        chosen,
        browser.cursor() == Some(at),
        [at == 0, last],
        pickable,
        move |(adds, runs)| picking.press(own.get(), adds, runs),
        move || picking.enter(Some(own.get())),
        move |(ink, quiet): (Color, Color)| {
            let disk = picking.disk();
            let facts = TextStyle {
                font_features: Some("tnum"),
                ..Ditto::types().body
            };
            let named = entry.clone();
            row()
                .modifier(Modifier::new().weight(1.0))
                .item_spacing(Dp(10.0))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    let colors = Ditto::colors();
                    let symbol = named.icon.unwrap_or(match named.directory {
                        true if browser.directory().is_none() => DittoIcons::HARD_DRIVE,
                        true => DittoIcons::FOLDER,
                        false => DittoIcons::DESCRIPTION,
                    });
                    icon(symbol)
                        .size(Dp(if Ditto::touch() { 24.0 } else { 18.0 }))
                        .tint(if named.directory {
                            colors.primary
                        } else {
                            colors.on_surface_variant
                        });
                    let rest = Modifier::new().weight(1.0);
                    let edited = (picking.renaming).with(|path| path.as_ref() == Some(&named.path));
                    if edited {
                        renaming(picking, named.clone(), rest);
                    } else {
                        let ink = if named.hidden && !chosen { quiet } else { ink };
                        text(named.name.clone()).modifier(rest).color(ink);
                    }
                });
            let written = entry.modified.map(|modified| disk.written(modified));
            text(written.unwrap_or_default())
                .modifier(Modifier::new().width(DATE))
                .style(facts)
                .color(quiet);
            let sized = entry.size.filter(|_| !entry.directory).map(file_size);
            text(sized.unwrap_or_default())
                .modifier(Modifier::new().width(SIZE))
                .style(facts)
                .color(quiet)
                .align(TextAlign::End);
        },
    );
}

#[compost]
fn renaming(picking: Picking, entry: FileEntry, modifier: Modifier) {
    let typed = remember(|| None::<String>);
    let path = entry.path.clone();
    let disk = picking.disk();
    inline_editor(
        entry.name.clone(),
        move |name: String| typed.set(Some(name)),
        move |end: NameEnd| {
            picking.renaming.set(None);
            if let Some(name) = typed.get() {
                let path = path.clone();
                picking.later(async move { picking.browser.rename(&path, &name).await });
            }
            if end != NameEnd::Away {
                picking.part.set(Some(Part::Files));
            }
        },
    )
    .modifier(modifier)
    .file(!entry.directory)
    .check(move |name: String| disk.refuses(name.trim()).map(Refusal::new));
}

/// The name to save as, and the ending it is given where it has none.
#[compost]
fn name_field(picking: Picking, modifier: Modifier) {
    let typing = Typing::remember();
    let source = remember(InteractionState::new);
    let ring = Ring::of(
        false,
        typing.focused(),
        source.with(InteractionState::is_hovered),
    );
    // Asked again as the field is entered: it has no text yet where it is first drawn.
    let added = move || {
        (picking.browser.kind())
            .filter(|kind| !kind.has(&typing.text()))
            .and_then(|kind| kind.endings.into_iter().next())
    };
    let ending = added();
    let stands = Modifier::new().weight(1.0);
    let stands = picking.part_of(stands, Part::Name, typing.requester, move || {
        typing.select(if added().is_some() {
            Chosen::All
        } else {
            Chosen::NameWithoutEnding
        });
    });
    field_frame(ring, move || {
        let words = Ditto::words();
        let keeps = move |text: String| picking.named(text);
        typed_text(typing, picking.name.get(), words.file_name(), keeps)
            .modifier(stands.clone())
            .on_draft(move |draft: Option<String>| {
                if let Some(draft) = draft {
                    picking.named(draft);
                }
            })
            .placeholder(words.name_the_file())
            .source(source);
    })
    .modifier(modifier)
    .trail(move || {
        if let Some(ending) = ending.clone() {
            text(ending)
                .style(Ditto::types().caption)
                .color(Ditto::colors().on_surface_variant);
        }
    });
}

#[compost]
fn kinds(picking: Picking) {
    let all = Ditto::words().all_files();
    let kinds = picking.browser.kinds();
    let projects = kinds.iter().any(FileKind::is_project);
    let mut options: Vec<Pickable<Option<FileKind>>> = (kinds.into_iter())
        .map(|kind| {
            let (whole, about) = (kind.whole(projects), kind.about.clone());
            let mut option = Pickable::new(Some(kind), whole);
            option.tip = about;
            option
        })
        .collect();
    if !projects {
        options.push(Pickable::new(None, all.clone()));
    }
    let chosen = Shared::Same(picking.browser.kind());
    select_field(options, chosen, move |kind| picking.of_kind(kind), all)
        .modifier(picking.gives_files(Modifier::new()).width(Dp(220.0)));
}

/// What the main button takes, where the rows alone don't show it.
#[compost]
fn said(picking: Picking) {
    let words = Ditto::words();
    let count = picking.browser.files().len();
    let says = match picking.work {
        FileWork::Directory => {
            (picking.directory()).map(|directory| words.choose(&picking.disk().name(&directory)))
        }
        FileWork::Open => (count > 1).then(|| words.files(count)),
        FileWork::Save => None,
    };
    if let Some(says) = says {
        text(says)
            .modifier(Modifier::new().weight(1.0))
            .color(Ditto::colors().on_surface_variant);
    }
}

/// `name` without the ending its kind puts back. Any other it has is its own, and stays.
fn bare_name(name: &str, browser: FileBrowser) -> String {
    let ending = (browser.kind()).and_then(|kind| kind.endings.into_iter().next());
    let bare = ending.and_then(|ending| name.strip_suffix(ending.as_str()));
    bare.unwrap_or(name).to_owned()
}

/// How large a file is, as a person reads it: “14 kB”.
pub fn file_size(bytes: u64) -> String {
    match bytes {
        0..1000 => format!("{bytes} B"),
        1000..1_000_000 => format!("{} kB", bytes.div_ceil(1000)),
        1_000_000..1_000_000_000 => format!("{} MB", written_number(bytes as f64 / 1e6, 1)),
        _ => format!("{} GB", written_number(bytes as f64 / 1e9, 1)),
    }
}
