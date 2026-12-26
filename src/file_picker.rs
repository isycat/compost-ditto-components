//! The one dialog that opens files, saves one or chooses a directory.

use std::{
    cell::Cell,
    collections::{HashMap, HashSet},
    rc::Rc,
    time::Duration,
};

use compost_components::md3::{
    lazy_list::{lazy_column, remember_lazy_list_state},
    modifier::ModifierExt as _,
    scrollable::{ScrollBarBehavior, ScrollState, remember_scroll_state},
    text::TextAlign,
};
use compost_ui::{
    DownRequirement, FocusState, PointerEventPass, PressKeyEventType, Task,
    modifier::FocusModifierExt as _, spawn_local, time::Instant,
};

use crate::{
    ButtonKind, Disk, Dropped, DroppedFile, FileBrowser, FileEntry, FileKind, FileOrder, FilePlace,
    NoticeAction, Pickable, Refusal, Shared, Suggestion, Tone, TreeItem, Usual, answer_row,
    dialog_frame, drop_target,
    file_browser::{compare_names, ends_with},
    frame::{Ring, field_frame},
    icon_button, inline_edit,
    kit::*,
    middle_scroll, notice_bar,
    platform::on_mac,
    press::{DOUBLE_TAP, choosable},
    scroll_column, scrollbar, search_field, select_field, suggestion_popup,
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

const DATE: Dp = Dp(132.0);
const SIZE: Dp = Dp(72.0);

/// How many rows Page Up and Page Down go.
const PAGE: isize = 12;

/// How long a directory is read before that is said.
const SLOW: Duration = Duration::from_millis(150);

/// # file_picker
///
/// Opens files, saves one or chooses a directory: one dialog in every program.
///
/// Down its side are the disk's places, or, kept within a directory, that one's tree. The search has the keyboard, so
/// that letters narrow the rows while the arrows go about them; saving starts in the name, everything but its ending
/// chosen.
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
                Part::Search
            })
        }),
        on: remember(|| Part::Search),
        place: remember(|| None),
        tasks: remember(Vec::new),
    };
    picking.disk.set_if_changed(disk);
    let places = remember(Vec::<FilePlace>::new);
    launch(browser.directory(), async move {
        picking.replacing.set_if_changed(None);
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
        .on_preview_key_event(move |event| {
            event.is_key_down() && places.with(|places| picking.keyed(event, places, on_cancel))
        });
    dialog_frame(
        title,
        move || on_cancel.call(),
        move || {
            files_of(picking, places);
            foot_of(picking).options_optional(options);
        },
    )
    .modifier(keyed)
    .closes(true)
    .on_enter(move || picking.confirm())
    .foot(move || {
        answer_row(main.clone(), move || picking.confirm())
            .on_cancel(move || on_cancel.call())
            .enabled(picking.ready() && picking.replacing.with(Option::is_none))
            .gap(Dp(8.0))
            .aside(move || {
                said(picking);
            });
    });
}

/// The rows, what stands beside them and the tools over them, all of which takes a dropped file.
#[compost]
fn files_of(picking: Picking, places: State<Vec<FilePlace>>) {
    let opens = Ditto::words().open();
    drop_target(
        move |_: Vec<DroppedFile>| Some(Dropped::Taken(opens.clone())),
        move |files: Vec<DroppedFile>| {
            if let Some(path) = files.iter().find_map(|file| file.path.as_ref()) {
                picking.reveal(path.to_string_lossy().into_owned());
            }
        },
        move || {
            column().children(move || {
                tools(picking);
                row()
                    .modifier(Modifier::new().weight(1.0))
                    .children(move || {
                        let side = Modifier::new().width(Dp(196.0)).fill_max_height();
                        if picking.browser.within().is_some() {
                            within_tree(picking, side);
                        } else {
                            places_of(places.get(), picking, side);
                        }
                        boxed()
                            .modifier(Modifier::new().weight(1.0).fill_max_height())
                            .propagate_min_constraints(true)
                            .children(move || {
                                rows_of(picking);
                            });
                    });
            });
        },
    )
    .modifier(Modifier::new().weight(1.0))
    .whole(true);
}

/// The name, the kinds and what else is asked, under the rows.
#[compost]
fn foot_of(picking: Picking, options: Option<RenderSlot>) {
    let work = picking.work;
    let has_kinds = !picking.browser.kinds().is_empty();
    column()
        .modifier(Modifier::new().fill_max_width().padding(Padding::new(
            Dp(24.0),
            Dp(14.0),
            Dp(24.0),
            Dp(4.0),
        )))
        .item_spacing(Dp(10.0))
        .children(move || {
            if work == FileWork::Save {
                row()
                    .item_spacing(Dp(8.0))
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .children(move || {
                        text(Ditto::words().file_name()).color(Ditto::colors().on_surface_variant);
                        name_field(picking, Modifier::new().weight(1.0));
                        kinds(picking.browser);
                    });
            } else if has_kinds {
                row()
                    .modifier(Modifier::new().fill_max_width())
                    .main_axis_alignment(MainAxisAlignment::End)
                    .children(move || {
                        kinds(picking.browser);
                    });
            }
            if let Some(options) = options {
                options.render();
            }
            if let Some(file) = picking.replacing.get() {
                let words = Ditto::words();
                let name = picking.disk().name(&file);
                notice_bar(words.already_there(&name))
                    .modifier(Modifier::new().fill_max_width())
                    .tone(Tone::Warning)
                    .in_panel(true)
                    .actions(vec![
                        NoticeAction::new(words.keep_it(), move || picking.keep())
                            .kind(ButtonKind::Plain),
                        NoticeAction::new(words.replace(), move || {
                            picking.pick.call(vec![file.clone()]);
                        })
                        .kind(ButtonKind::Main),
                    ]);
            }
        });
}

/// Where the keyboard is, or is asked to go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Path,
    Places,
    Search,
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
    /// The place the keys are on.
    place: State<Option<usize>>,
    /// What looks at the disk, until it has or the picker is gone.
    tasks: State<Vec<Task>>,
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

    /// Enter on a row, or a second press.
    fn enter(self, row: Option<usize>, pressed: bool) {
        let at = row.and_then(|row| Some((row, self.browser.shown().get(row).cloned()?)));
        let Some((row, entry)) = at else {
            return self.confirm();
        };
        if entry.directory {
            return self.browser.go(Some(&entry.path));
        }
        match self.work {
            FileWork::Open => {
                if let Some(files) = self.browser.enter(row) {
                    self.pick.call(files);
                }
            }
            FileWork::Save => {
                self.named(entry.name);
                if pressed {
                    self.confirm();
                } else {
                    self.part.set(Some(Part::Name));
                }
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

    fn make(self) {
        self.later(async move {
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
            Some(NamedKey::Escape) if searches => browser.search(""),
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
                        browser.search("");
                        self.reveal(path);
                    }
                });
                return false;
            }
            _ if ctrl && is('a') && !searches && browser.many() => browser.choose_all(),
            Some(NamedKey::ArrowDown) => browser.step(1, shift),
            Some(NamedKey::ArrowUp) => browser.step(-1, shift),
            Some(NamedKey::PageDown) => browser.step(PAGE, shift),
            Some(NamedKey::PageUp) => browser.step(-PAGE, shift),
            Some(NamedKey::Home) if !typing => browser.step(-isize::MAX, shift),
            Some(NamedKey::End) if !typing => browser.step(isize::MAX, shift),
            Some(NamedKey::Backspace) if !typing && !ctrl => browser.up(),
            Some(NamedKey::Enter) => self.enter(browser.cursor(), false),
            _ => return false,
        }
        true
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
        if self.browser.within().is_none() {
            all.push(Part::Places);
        }
        all.push(Part::Search);
        if self.work == FileWork::Save {
            all.push(Part::Name);
        }
        let on = match self.on.get() {
            Part::Button => Part::Search,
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

#[compost]
fn tools(picking: Picking) {
    let browser = picking.browser;
    let words = Ditto::words();
    let search = remember(FocusRequester::new).get();
    let keys = |mac: &str, others: &str| -> Vec<String> {
        if on_mac() {
            vec!["⌘".into(), mac.into()]
        } else {
            vec!["Alt".into(), others.into()]
        }
    };
    let (back, forward, up) = (keys("[", "←"), keys("]", "→"), keys("↑", "↑"));
    row()
        .modifier(
            Modifier::new()
                .fill_max_width()
                .size_in(None, None, Some(Dp(40.0)), None)
                .padding(Padding::new(Dp(14.0), Dp::ZERO, Dp(14.0), Dp(8.0))),
        )
        .item_spacing(Dp(6.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            icon_button(DittoIcons::ARROW_BACK, words.back(), move || browser.back())
                .keys(back.clone())
                .enabled(browser.can_go_back());
            icon_button(DittoIcons::ARROW_FORWARD, words.forward(), move || {
                browser.forward()
            })
            .keys(forward.clone())
            .enabled(browser.can_go_forward());
            icon_button(DittoIcons::ARROW_UPWARD, words.up_directory(), move || {
                browser.up()
            })
            .keys(up.clone())
            .enabled(browser.can_go_up());
            path_line(picking, Modifier::new().weight(1.0));
            let looks = Modifier::new()
                .width(Dp(200.0))
                .focus_requester(search)
                .focus_group(None);
            boxed()
                .modifier(picking.part_of(looks, Part::Search, search, || ()))
                .children(move || {
                    let says = Ditto::words().search_directory();
                    search_field(
                        browser.query(),
                        move |text: String| browser.search(&text),
                        says,
                    )
                    .modifier(Modifier::new().fill_max_width());
                });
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
                .keys(keys.iter().map(|&key| key.to_owned()).collect())
                .on(hidden);
            icon_button(DittoIcons::REFRESH, words.read_again(), move || {
                picking.read_again()
            })
            .keys(vec!["F5".into()]);
        });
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
                        picking.part.set(Some(Part::Search));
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
                    .on_key(move |event: KeyEvent| offered.keyed(&event));
                    if !typing.focused() {
                        way(browser, steps.clone(), scroll);
                    }
                });
        })
        .modifier(Modifier::new().fill_max_width().hoverable(source, true))
        .lead(|| {
            icon(DittoIcons::FOLDER)
                .size(Dp(if Ditto::touch() { 20.0 } else { 14.0 }))
                .tint(Ditto::colors().on_surface_variant);
        });
        suggestion_popup(offered);
    });
}

/// The names on the way to the directory, each of which goes there.
#[compost]
fn way(browser: FileBrowser, steps: Rc<[(String, String)]>, scroll: ScrollState) {
    let colors = Ditto::colors();
    let body = Ditto::types().body;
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
                        .color(colors.on_surface_variant);
                }
                if at + 1 == steps.len() {
                    text(name.clone()).modifier(sides).style(heavy(body));
                } else {
                    let path = path.clone();
                    let look = Pressable::new(rounded(Dp(4.0)));
                    let goes = pressable(Modifier::new(), look, move || browser.go(Some(&path)));
                    text(name.clone())
                        .modifier(goes.then(sides))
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
        column()
            .modifier(Modifier::new().fill_max_width().padding(Padding::new(
                Dp(14.0),
                Dp::ZERO,
                Dp(8.0),
                Dp(4.0),
            )))
            .item_spacing(Dp(1.0))
            .children(move || {
                for (at, place) in places.iter().enumerate() {
                    if at == 0 || places[at - 1].group != place.group {
                        let top = if at == 0 { 6.0 } else { 14.0 };
                        text(place.group.clone())
                            .modifier(Modifier::new().padding(Padding::new(
                                Dp(8.0),
                                Dp(top),
                                Dp::ZERO,
                                Dp(6.0),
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
    .modifier(modifier.padding(Padding::new(Dp(14.0), Dp::ZERO, Dp(8.0), Dp::ZERO)))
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
    let cursor = browser.cursor();
    launch((cursor, rows.clone()), async move {
        let (Some(at), seen) = (cursor, list.visible_items()) else {
            return;
        };
        let whole = seen.iter().any(|it| {
            it.index == at && it.offset >= 0.0 && it.offset + it.size <= list.viewport_end_offset()
        });
        let Some(first) = seen.first().filter(|_| !whole) else {
            return;
        };
        list.scroll_to_item(if at <= first.index {
            at
        } else {
            (at + 2).saturating_sub(seen.len())
        });
    });
    column().children(move || {
        row()
            .modifier(
                Modifier::new()
                    .fill_max_width()
                    .height(Dp(28.0))
                    .padding(Padding::new(Dp(18.0), Dp::ZERO, Dp(26.0), Dp::ZERO)),
            )
            .item_spacing(Dp(10.0))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .children(move || {
                let words = Ditto::words();
                let rest = Modifier::new().weight(1.0);
                head(browser, FileOrder::Name, words.name(), rest);
                let date = Modifier::new().width(DATE);
                head(browser, FileOrder::Modified, words.modified(), date);
                let size = Modifier::new().width(SIZE);
                head(browser, FileOrder::Size, words.size(), size).end(true);
            });
        let rows = rows.clone();
        boxed()
            .modifier(
                Modifier::new()
                    .weight(1.0)
                    .fill_max_width()
                    .hoverable(source, true),
            )
            .children(move || {
                let (listed, paths) = (rows.clone(), rows.clone());
                let stands = Modifier::new().fill_max_width().padding(Padding::new(
                    Dp(8.0),
                    Dp::ZERO,
                    Dp(14.0),
                    Dp::ZERO,
                ));
                lazy_column()
                    .modifier(middle_scroll(stands, list))
                    .state(list)
                    .scrollbar_behavior(ScrollBarBehavior::Hidden)
                    .item_spacing(Dp(1.0))
                    .items_with_key(
                        rows.len(),
                        move |at| paths[at].path.clone(),
                        move |at| {
                            file_row(picking, listed[at].clone(), at);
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
    });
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
            (now.kind.as_ref()).map(|kind| words.none_of_that_kind(&kind.endings.join(", ")))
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
fn head(browser: FileBrowser, by: FileOrder, name: String, modifier: Modifier, end: Option<bool>) {
    let (sorted, descending) = browser.now.with(|now| (now.order == by, now.descending));
    let look = Pressable::new(rounded(Dp(4.0)));
    let gap = if end.unwrap_or(false) {
        MainAxisAlignment::End
    } else {
        MainAxisAlignment::Start
    };
    row()
        .modifier(pressable(modifier, look, move || browser.sort(by)))
        .item_spacing(Dp(6.0))
        .main_axis_alignment(gap)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            let style = Ditto::types().caption;
            text(name.clone())
                .style(if sorted { heavy(style) } else { style })
                .color(Ditto::colors().on_surface_variant);
            if sorted {
                icon(DittoIcons::ARROW_UPWARD)
                    .modifier(Modifier::new().rotate(if descending { 180.0 } else { 0.0 }))
                    .size(Dp(12.0))
                    .tint(Ditto::colors().primary);
            }
        });
}

#[compost]
fn file_row(picking: Picking, entry: FileEntry, at: usize) {
    let browser = picking.browser;
    let disk = picking.disk();
    let colors = Ditto::colors();
    let chosen = browser.now.with(|now| now.chosen.contains(&entry.path));
    let source = remember(InteractionState::new);
    let own = remember(|| at);
    own.set_if_changed(at);
    let dim = entry.hidden || picking.work == FileWork::Directory && !entry.directory;
    let ink = if chosen {
        colors.on_secondary_container
    } else if dim {
        colors.on_surface_variant
    } else {
        colors.on_surface
    };
    let beside = if chosen {
        ink
    } else {
        colors.on_surface_variant
    };
    let ground = if chosen {
        colors.secondary_container
    } else if source.with(InteractionState::is_hovered) {
        colors.state_hover
    } else {
        Color::TRANSPARENT
    };
    let shape = rounded(Ditto::sizes().field_radius);
    let mut stands = Modifier::new()
        .fill_max_width()
        .height(Ditto::sizes().row)
        .semantics(SemanticsArgs {
            selected: Some(chosen),
            ..SemanticsArgs::default()
        })
        .hoverable(source, true)
        .clip_shape(shape)
        .background(ground);
    if browser.cursor() == Some(at) && !chosen {
        stands = stands.inside_line(Dp(1.0), colors.outline, shape);
    }
    let taking = stands.pointer_input(entry.path.clone(), move |mut scope| async move {
        let last = Cell::new(None::<Instant>);
        scope
            .await_each_gesture(|mut scope| {
                let last = &last;
                async move {
                    let (pass, left) = (PointerEventPass::Main, Some(PressKeyEventType::Left));
                    let unconsumed = DownRequirement::Unconsumed;
                    let Some(down) = scope.await_first_down(pass, left, unconsumed).await else {
                        return;
                    };
                    let (held, time) = (down.key_modifiers, down.change.timestamp);
                    let adds = held.control_key() || held.super_key();
                    let again = !adds
                        && !held.shift_key()
                        && last.get().is_some_and(|last| time - last < DOUBLE_TAP);
                    last.set((!again).then_some(time));
                    if again {
                        picking.enter(Some(own.get()), true);
                    } else {
                        picking.press(own.get(), adds, held.shift_key());
                    }
                }
            })
            .await;
    });
    let symbol = entry.icon.unwrap_or(match entry.directory {
        true if browser.directory().is_none() => DittoIcons::HARD_DRIVE,
        true => DittoIcons::FOLDER,
        false => DittoIcons::DESCRIPTION,
    });
    let written = entry.modified.map(|modified| disk.written(modified));
    let sized = entry.size.filter(|_| !entry.directory).map(file_size);
    row()
        .modifier(taking.padding(Padding::new(Dp(10.0), Dp::ZERO, Dp(12.0), Dp::ZERO)))
        .item_spacing(Dp(10.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            icon(symbol)
                .size(Dp(if Ditto::touch() { 24.0 } else { 18.0 }))
                .tint(if entry.directory {
                    colors.primary
                } else {
                    colors.on_surface_variant
                });
            let rest = Modifier::new().weight(1.0);
            if picking
                .renaming
                .with(|path| path.as_ref() == Some(&entry.path))
            {
                renaming(picking, entry.clone(), rest);
            } else {
                text(entry.name.clone()).modifier(rest).color(ink);
            }
            let quiet = TextStyle {
                font_features: Some("tnum"),
                ..Ditto::types().caption
            };
            text(written.clone().unwrap_or_default())
                .modifier(Modifier::new().width(DATE))
                .style(quiet)
                .color(beside);
            text(sized.clone().unwrap_or_default())
                .modifier(Modifier::new().width(SIZE))
                .style(quiet)
                .color(beside)
                .align(TextAlign::End);
        });
}

#[compost]
fn renaming(picking: Picking, entry: FileEntry, modifier: Modifier) {
    let typed = remember(|| None::<String>);
    let path = entry.path.clone();
    let disk = picking.disk();
    inline_edit(
        entry.name.clone(),
        move |name: String| typed.set(Some(name)),
        move |_: bool| {
            picking.renaming.set(None);
            if let Some(name) = typed.get() {
                let path = path.clone();
                picking.later(async move { picking.browser.rename(&path, &name).await });
            }
            picking.part.set(Some(Part::Search));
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
    let ending = (picking.browser.kind())
        .filter(|kind| !kind.has(&typing.text()))
        .and_then(|kind| kind.endings.into_iter().next());
    let all = ending.is_some();
    let stands = Modifier::new().weight(1.0);
    let stands = picking.part_of(stands, Part::Name, typing.requester, move || {
        typing.select(if all {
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
fn kinds(browser: FileBrowser) {
    let all = Ditto::words().all_files();
    let options: Vec<Pickable<Option<FileKind>>> = (browser.kinds().into_iter())
        .map(|kind| {
            let whole = kind.whole();
            Pickable::new(Some(kind), whole)
        })
        .chain([Pickable::new(None, all.clone())])
        .collect();
    let chosen = Shared::Same(browser.kind());
    select_field(options, chosen, move |kind| browser.show_kind(kind), all)
        .modifier(Modifier::new().width(Dp(220.0)));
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

/// `name` without the ending its kind puts back.
fn bare_name(name: &str, browser: FileBrowser) -> String {
    let kind = browser.kind();
    let ending =
        (kind.iter().flat_map(|kind| &kind.endings)).find(|ending| ends_with(name, ending));
    let kept = name.len() - ending.map_or(0, String::len);
    name.get(..kept).unwrap_or(name).to_owned()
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
