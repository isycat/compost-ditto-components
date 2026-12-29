//! Where a file picker is, and what it has chosen, apart from how it looks.

use std::{cmp::Ordering, collections::HashSet, future::Future, pin::Pin, rc::Rc};

use crate::{DittoWords, kit::*};

/// A file or a directory.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FileEntry {
    /// Its whole path.
    pub path: String,
    /// Its name.
    pub name: String,
    /// Whether it is a directory.
    pub directory: bool,
    /// How many bytes it has, where that is known.
    pub size: Option<u64>,
    /// When it changed, in milliseconds since 1970, where that is known.
    pub modified: Option<i64>,
    /// Whether it is hidden.
    pub hidden: bool,
    /// Its picture, in place of what its kind has.
    pub icon: Option<Symbol>,
}

/// The directories that a system's own dialog has keys for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Usual {
    Home,
    Desktop,
    Documents,
    Downloads,
}

/// A directory to go straight to.
#[derive(Clone, Debug, PartialEq)]
pub struct FilePlace {
    /// Its name.
    pub name: String,
    /// Its path.
    pub path: String,
    /// Its picture.
    pub icon: Symbol,
    /// The heading it stands under: “Places”, “Project”, “Drives”.
    pub group: String,
    /// Which of the usual ones it is, for those have keys too.
    pub usual: Option<Usual>,
}

impl FilePlace {
    /// The directory at `path`, under the heading `group`.
    pub fn new(
        name: impl Into<String>,
        path: impl Into<String>,
        icon: Symbol,
        group: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            path: path.into(),
            icon,
            group: group.into(),
            usual: None,
        }
    }

    /// Which of the usual directories it is.
    pub fn usual(mut self, usual: Usual) -> Self {
        self.usual = Some(usual);
        self
    }
}

/// What looking at a disk comes to, once it has: what was found, or why it could not be.
pub type Looked<T> = Pin<Box<dyn Future<Output = Result<T, String>>>>;

/// The files a [`file_picker`](crate::file_picker()) shows, as the program's system has them.
///
/// Paths are whole and normal, so that one place has one path. Everything that looks at the disk does so off the
/// interface's thread, and what goes wrong says why.
pub trait Disk {
    /// What is in `directory`, in any order, or the drives for none.
    fn list(&self, directory: Option<&str>) -> Looked<Vec<FileEntry>>;

    /// What is at `path`, or none where nothing is.
    fn entry(&self, path: &str) -> Looked<Option<FileEntry>>;

    /// The directories to go straight to.
    fn places(&self) -> Looked<Vec<FilePlace>>;

    /// Makes a directory called `name`, and gives its path.
    fn make(&self, directory: &str, name: &str) -> Looked<String>;

    /// Gives `path` another `name`, and gives what its path is then.
    fn rename(&self, path: &str, name: &str) -> Looked<String>;

    /// The directory `path` is in, or none for a drive.
    fn parent(&self, path: &str) -> Option<String>;

    /// The name of what is at `path`.
    fn name(&self, path: &str) -> String;

    /// What `typed` means in `directory`, where it is no whole path itself; none where it can be no path.
    fn resolve(&self, directory: Option<&str>, typed: &str) -> Option<String>;

    /// Why nothing may be called `name`, or none where it may.
    fn refuses(&self, name: &str) -> Option<String>;

    /// The path that was copied, as a file from the file manager is; none where no path was.
    fn copied(&self) -> Looked<Option<String>> {
        Box::pin(async { Ok(None) })
    }

    /// How a moment is written, in the person's own time.
    fn written(&self, modified: i64) -> String;
}

/// A kind of file.
///
/// One with no endings is a project's directory, “Project directory (for git)”, for a document that can be saved as one file
/// or as a project: the picker then gives the path of the new directory, which the program makes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileKind {
    /// Its name: “STEP files”.
    pub name: String,
    /// What its files end in, `.step` first.
    pub endings: Vec<String>,
    /// Said as the pointer rests on it in the list.
    pub about: String,
}

impl FileKind {
    /// Files called `name`, that end in one of `endings`.
    pub fn new<E: Into<String>>(
        name: impl Into<String>,
        endings: impl IntoIterator<Item = E>,
    ) -> Self {
        Self {
            name: name.into(),
            endings: endings.into_iter().map(Into::into).collect(),
            about: String::new(),
        }
    }

    /// A project's directory, called `name`.
    pub fn project(name: impl Into<String>) -> Self {
        Self::new(name, [] as [String; 0])
    }

    /// Said as the pointer rests on it in the list.
    pub fn about(mut self, about: impl Into<String>) -> Self {
        self.about = about.into();
        self
    }

    /// Its name in the list. Beside a project's directory a kind is `one` file, not all that end so.
    pub(crate) fn whole(&self, one: bool) -> String {
        if self.is_project() {
            return self.name.clone();
        }
        let star = if one { "" } else { "*" };
        let endings = self.endings.iter().map(|ending| format!("{star}{ending}"));
        format!("{} ({})", self.name, endings.collect::<Vec<_>>().join(", "))
    }

    pub(crate) fn is_project(&self) -> bool {
        self.endings.is_empty()
    }

    pub(crate) fn has(&self, file: &str) -> bool {
        self.endings.iter().any(|ending| ends_with(file, ending))
    }
}

/// Whether `text` ends in `ending`, whatever their case.
pub(crate) fn ends_with(text: &str, ending: &str) -> bool {
    text.to_lowercase().ends_with(&ending.to_lowercase())
}

/// The same disk, not one that is alike.
impl PartialEq for dyn Disk {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::addr_eq(self, other)
    }
}

/// What the rows of a [`file_picker`](crate::file_picker()) are sorted by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum FileOrder {
    #[default]
    Name,
    Modified,
    Size,
}

/// What may be chosen with a [`FileBrowser`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FileChoice {
    kinds: Vec<FileKind>,
    many: bool,
    within: Option<String>,
}

impl FileChoice {
    /// One file of any kind, from anywhere.
    pub fn new() -> Self {
        Self::default()
    }

    /// The kinds of file there are to choose from, of which the first shows.
    pub fn kinds(mut self, kinds: Vec<FileKind>) -> Self {
        self.kinds = kinds;
        self
    }

    /// Whether several may be chosen.
    pub fn many(mut self, many: bool) -> Self {
        self.many = many;
        self
    }

    /// Keeps it within a directory: nothing outside that opens.
    pub fn within(mut self, directory: impl Into<String>) -> Self {
        self.within = Some(directory.into());
        self
    }
}

pub(crate) struct Browsing {
    pub directory: Option<String>,
    pub entries: Vec<FileEntry>,
    pub reading: bool,
    pub problem: Option<String>,
    pub query: String,
    pub kind: Option<FileKind>,
    pub show_hidden: bool,
    pub order: FileOrder,
    pub descending: bool,
    /// Directories first, whatever they are sorted by, and by name where they have nothing else to be sorted by.
    pub shown: Rc<[FileEntry]>,
    pub chosen: HashSet<String>,
    // By their paths: sorting or searching moves rows, but not which row the keys are on.
    at: Option<String>,
    from: Option<String>,
    before: Vec<Option<String>>,
    after: Vec<Option<String>>,
    /// What is chosen once the directory now opening has been read.
    awaited: Option<String>,
}

impl Browsing {
    fn sorted(&mut self) {
        let order = self.order;
        let turned = |by: Ordering| if self.descending { by.reverse() } else { by };
        let by_name = |a: &FileEntry, b: &FileEntry| compare_names(&a.name, &b.name);
        let by = |a: &FileEntry, b: &FileEntry| {
            turned(match order {
                FileOrder::Name => by_name(a, b),
                FileOrder::Modified => {
                    let when = |entry: &FileEntry| entry.modified.unwrap_or(0);
                    when(a).cmp(&when(b)).then_with(|| by_name(a, b))
                }
                FileOrder::Size => {
                    let size = |entry: &FileEntry| entry.size.unwrap_or(0);
                    size(a).cmp(&size(b)).then_with(|| by_name(a, b))
                }
            })
        };
        let looked_for = self.query.trim().to_lowercase();
        let shows = |entry: &&FileEntry| {
            (self.show_hidden || !entry.hidden)
                && (entry.directory || self.kind.as_ref().is_none_or(|kind| kind.has(&entry.name)))
                && entry.name.to_lowercase().contains(&looked_for)
        };
        let (mut rows, mut files): (Vec<FileEntry>, Vec<FileEntry>) = (self.entries.iter())
            .filter(shows)
            .cloned()
            .partition(|entry| entry.directory);
        if order == FileOrder::Size {
            rows.sort_by(by_name);
        } else {
            rows.sort_by(by);
        }
        files.sort_by(by);
        rows.append(&mut files);
        self.shown = rows.into();
    }

    pub(crate) fn place(&self, path: Option<&str>) -> Option<usize> {
        self.shown
            .iter()
            .position(|entry| Some(entry.path.as_str()) == path)
    }

    pub(crate) fn choose(&mut self, what: HashSet<String>, on: Option<String>) {
        self.chosen = what;
        self.at.clone_from(&on);
        self.from = on;
    }

    fn choose_one(&mut self, path: String) {
        self.choose(HashSet::from([path.clone()]), Some(path));
    }

    fn show(&mut self, to: Option<String>) {
        self.directory = to;
        self.entries.clear();
        self.choose(HashSet::new(), None);
        self.query.clear();
        self.problem = None;
        self.awaited = None;
        self.sorted();
    }
}

struct Set {
    disk: Rc<dyn Disk>,
    choice: FileChoice,
    words: Rc<dyn DittoWords>,
}

/// Home and End have a destination even before any row has been chosen.
pub(crate) enum Step {
    First,
    Last,
    By(isize),
}

/// Where a [`file_picker`](crate::file_picker()) is and what it has chosen: the directory open, none being the drives,
/// what of it the search, the kind and the hidden files let through, and the way back and forward.
#[derive(Clone, Copy, PartialEq)]
pub struct FileBrowser {
    set: State<Set>,
    pub(crate) now: State<Browsing>,
}

impl FileBrowser {
    /// Browses `disk` from the directory `start`, or from the drives, for as long as its picker is up.
    pub fn remember(disk: Rc<dyn Disk>, start: Option<&str>, choice: FileChoice) -> Self {
        let words = Ditto::words();
        let kind = choice.kinds.first().cloned();
        Self {
            set: remember(|| Set {
                disk,
                choice,
                words,
            }),
            now: remember(|| Browsing {
                directory: start.map(str::to_owned),
                entries: Vec::new(),
                reading: false,
                problem: None,
                query: String::new(),
                kind,
                show_hidden: false,
                order: FileOrder::Name,
                descending: false,
                shown: Rc::new([]),
                chosen: HashSet::new(),
                at: None,
                from: None,
                before: Vec::new(),
                after: Vec::new(),
                awaited: None,
            }),
        }
    }

    pub(crate) fn disk(self) -> Rc<dyn Disk> {
        self.set.with(|set| set.disk.clone())
    }

    fn words(self) -> Rc<dyn DittoWords> {
        self.set.with(|set| set.words.clone())
    }

    /// The kinds of file there are to choose from.
    pub fn kinds(self) -> Vec<FileKind> {
        self.set.with(|set| set.choice.kinds.clone())
    }

    /// Whether several may be chosen.
    pub fn many(self) -> bool {
        self.set.with(|set| set.choice.many)
    }

    /// The directory that nothing outside opens of.
    pub fn within(self) -> Option<String> {
        self.set.with(|set| set.choice.within.clone())
    }

    /// The directory open, or none for the drives.
    pub fn directory(self) -> Option<String> {
        self.now.with(|now| now.directory.clone())
    }

    /// Whether the directory is being read.
    pub fn reading(self) -> bool {
        self.now.with(|now| now.reading)
    }

    /// Why something could not be read, made, named or found.
    pub fn problem(self) -> Option<String> {
        self.now.with(|now| now.problem.clone())
    }

    pub(crate) fn say(self, problem: Option<String>) {
        self.now.with_mut(|now| now.problem = problem);
    }

    /// What is searched for.
    pub fn query(self) -> String {
        self.now.with(|now| now.query.clone())
    }

    /// Which files show, or none for all of them.
    pub fn kind(self) -> Option<FileKind> {
        self.now.with(|now| now.kind.clone())
    }

    /// Shows the files of one kind, or all of them.
    pub fn show_kind(self, kind: Option<FileKind>) {
        self.now.with_mut(|now| {
            now.kind = kind;
            now.sorted();
        });
    }

    /// Whether hidden files show.
    pub fn shows_hidden(self) -> bool {
        self.now.with(|now| now.show_hidden)
    }

    /// Shows the hidden files, or not.
    pub fn show_hidden(self, show: bool) {
        self.now.with_mut(|now| {
            now.show_hidden = show;
            now.sorted();
        });
    }

    /// The rows: directories first.
    pub fn shown(self) -> Rc<[FileEntry]> {
        self.now.with(|now| now.shown.clone())
    }

    /// The paths of what is chosen.
    pub fn chosen(self) -> HashSet<String> {
        self.now.with(|now| now.chosen.clone())
    }

    /// The row the keys are on, as its place in what shows.
    pub(crate) fn cursor(self) -> Option<usize> {
        self.now.with(|now| now.place(now.at.as_deref()))
    }

    /// The row the keys are on.
    pub(crate) fn under(self) -> Option<FileEntry> {
        let at = self.cursor()?;
        self.shown().get(at).cloned()
    }

    pub(crate) fn files(self) -> Vec<String> {
        self.now.with(|now| {
            (now.shown.iter())
                .filter(|entry| !entry.directory && now.chosen.contains(&entry.path))
                .map(|entry| entry.path.clone())
                .collect()
        })
    }

    pub(crate) fn can_go_back(self) -> bool {
        self.now.with(|now| !now.before.is_empty())
    }

    pub(crate) fn can_go_forward(self) -> bool {
        self.now.with(|now| !now.after.is_empty())
    }

    pub(crate) fn can_go_up(self) -> bool {
        let here = self.directory();
        here.is_some() && here != self.within()
    }

    /// `path` and every directory it is in, outwards.
    pub(crate) fn way(self, path: Option<String>) -> impl Iterator<Item = String> {
        let disk = self.disk();
        std::iter::successors(path, move |path| disk.parent(path))
    }

    pub(crate) fn holds(self, path: Option<&str>) -> bool {
        self.within()
            .is_none_or(|within| self.way(path.map(str::to_owned)).any(|path| path == within))
    }

    /// Opens a directory, or the drives.
    pub fn go(self, to: Option<&str>) {
        if to == self.directory().as_deref() || !self.holds(to) {
            return;
        }
        self.now.with_mut(|now| {
            now.before.push(now.directory.clone());
            now.after.clear();
            now.show(to.map(str::to_owned));
        });
    }

    /// To the directory open before this one, with this one chosen where it is there.
    pub(crate) fn back(self) {
        if self.can_go_back() {
            self.now.with_mut(|now| {
                let left = now.directory.clone();
                now.after.push(left.clone());
                let to = now.before.pop().flatten();
                now.show(to);
                now.awaited = left;
            });
        }
    }

    pub(crate) fn forward(self) {
        if self.can_go_forward() {
            self.now.with_mut(|now| {
                let left = now.directory.clone();
                now.before.push(left.clone());
                let to = now.after.pop().flatten();
                now.show(to);
                now.awaited = left;
            });
        }
    }

    /// To the directory that this one is in, with this one chosen there.
    pub(crate) fn up(self) {
        if !self.can_go_up() {
            return;
        }
        let left = self.directory();
        let to = left.as_deref().and_then(|left| self.disk().parent(left));
        self.go(to.as_deref());
        self.now.with_mut(|now| now.awaited = left);
    }

    /// Reads the directory; what is chosen stays so where it is still there.
    pub(crate) async fn read(self) {
        let here = self.directory();
        self.now.with_mut(|now| now.reading = true);
        let found = self.disk().list(here.as_deref()).await;
        if here != self.directory() {
            return;
        }
        let unread = |why: String| {
            let name = here.as_deref().map(|here| self.disk().name(here));
            self.words().cannot_read(name.as_deref(), &why)
        };
        let found = found.map_err(unread);
        self.now.with_mut(|now| {
            now.reading = false;
            match found {
                Ok(rows) => {
                    now.entries = rows;
                    now.problem = None;
                    let there: HashSet<&str> = now
                        .entries
                        .iter()
                        .map(|entry| entry.path.as_str())
                        .collect();
                    now.chosen.retain(|path| there.contains(path.as_str()));
                    if (now.at.as_deref()).is_some_and(|at| !there.contains(at)) {
                        now.at = None;
                    }
                    let awaited =
                        (now.awaited.take()).filter(|awaited| there.contains(awaited.as_str()));
                    if let Some(awaited) = awaited {
                        now.choose_one(awaited);
                    }
                }
                Err(why) => {
                    now.entries.clear();
                    now.problem = Some(why);
                }
            }
            now.sorted();
        });
    }

    /// Narrows the rows, with the first chosen, so that Enter takes it.
    pub(crate) fn search(self, text: &str, directories_only: bool) {
        if text == self.query() {
            return;
        }
        self.now.with_mut(|now| {
            text.clone_into(&mut now.query);
            now.sorted();
            let first = now
                .shown
                .first()
                .filter(|entry| !directories_only || entry.directory)
                .map(|entry| entry.path.clone());
            match first.filter(|_| !text.trim().is_empty()) {
                Some(first) => now.choose_one(first),
                None => now.choose(HashSet::new(), None),
            }
        });
    }

    pub(crate) fn sort(self, by: FileOrder) {
        self.now.with_mut(|now| {
            now.descending = if now.order == by {
                !now.descending
            } else {
                by != FileOrder::Name
            };
            now.order = by;
            now.sorted();
        });
    }

    pub(crate) fn press(self, row: usize, adds: bool, runs: bool) {
        let many = self.many();
        self.now.with_mut(|now| {
            let Some(path) = now.shown.get(row).map(|entry| entry.path.clone()) else {
                return;
            };
            let first = now.place(now.from.as_deref());
            match first.filter(|_| many && runs) {
                Some(first) => {
                    let run = first.min(row)..=first.max(row);
                    now.chosen = now.shown[run].iter().map(|one| one.path.clone()).collect();
                    now.at = Some(path);
                }
                None if many && adds => {
                    let mut chosen = std::mem::take(&mut now.chosen);
                    if !chosen.remove(&path) {
                        chosen.insert(path.clone());
                    }
                    now.choose(chosen, Some(path));
                }
                None => now.choose_one(path),
            }
        });
    }

    pub(crate) fn step(self, step: Step, runs: bool, directories_only: bool) {
        let shown = self.shown();
        // All orders leave directories before files. Greyed files remain visible but unreachable.
        let rows = if directories_only {
            shown.partition_point(|entry| entry.directory)
        } else {
            shown.len()
        };
        if rows == 0 {
            return;
        }
        let to = match step {
            Step::First => 0,
            Step::Last => rows - 1,
            Step::By(by) => match self.cursor() {
                Some(at) => at.saturating_add_signed(by).min(rows - 1),
                None if by > 0 => 0,
                None => rows - 1,
            },
        };
        self.press(to, false, runs);
    }

    pub(crate) fn choose_all(self) {
        if self.many() {
            self.now.with_mut(|now| {
                now.chosen = (now.shown.iter())
                    .filter(|entry| !entry.directory)
                    .map(|entry| entry.path.clone())
                    .collect();
            });
        }
    }

    /// Opens the directory in `row`, or gives the files chosen with the one there.
    pub(crate) fn enter(self, row: usize) -> Option<Vec<String>> {
        let entry = self.shown().get(row).cloned()?;
        if entry.directory {
            self.go(Some(&entry.path));
            return None;
        }
        if !self.now.with(|now| now.chosen.contains(&entry.path)) {
            self.press(row, false, false);
        }
        Some(self.files())
    }

    async fn found(self, path: &str) -> Option<FileEntry> {
        self.disk().entry(path).await.ok().flatten()
    }

    /// Whether `path` is within what is kept to, saying so where it is not.
    fn allows(self, path: &str) -> bool {
        let holds = self.holds(Some(path));
        if !holds {
            let within = self.within().map(|within| self.disk().name(&within));
            let says = self.words().is_outside(path, &within.unwrap_or_default());
            self.say(Some(says));
        }
        holds
    }

    /// Goes to `path`: a directory opens, and a file is chosen in its own. Gives the file.
    pub(crate) async fn reveal(self, path: &str) -> Option<FileEntry> {
        if !self.allows(path) {
            return None;
        }
        let Some(entry) = self.found(path).await else {
            self.say(Some(self.words().nothing_at(path)));
            return None;
        };
        if entry.directory {
            self.go(Some(path));
            return None;
        }
        let parent = self.disk().parent(path);
        let here = parent == self.directory();
        // Elsewhere, the picker reads the directory as it opens.
        if !here {
            self.go(parent.as_deref());
        }
        self.now.with_mut(|now| now.awaited = Some(path.to_owned()));
        if here {
            self.read().await;
        }
        Some(entry)
    }

    /// What was typed as a path: a directory opens, and a file is given.
    pub(crate) async fn typed(self, text: &str) -> Option<String> {
        let here = self.directory();
        let Some(path) = self.disk().resolve(here.as_deref(), bare(text)) else {
            self.say(Some(self.words().no_path(text)));
            return None;
        };
        if !self.allows(&path) {
            return None;
        }
        match self.found(&path).await {
            None => self.say(Some(self.words().nothing_at(&path))),
            Some(entry) if entry.directory => self.go(Some(&path)),
            Some(_) => return Some(path),
        }
        None
    }

    /// Where a file called `name` is saved, with the ending of its kind where it has none of them. None says why, as
    /// the problem.
    pub(crate) async fn target(self, name: &str) -> Option<String> {
        let typed = bare(name);
        if typed.is_empty() {
            return None;
        }
        let (disk, words) = (self.disk(), self.words());
        let Some(path) = disk.resolve(self.directory().as_deref(), typed) else {
            self.say(disk.refuses(typed).or_else(|| Some(words.no_path(typed))));
            return None;
        };
        if !self.allows(&path) {
            return None;
        }
        // A directory typed is opened, as every system's own dialog does.
        if self.found(&path).await.is_some_and(|entry| entry.directory) {
            self.go(Some(&path));
            return None;
        }
        if let Some(why) = disk.refuses(&disk.name(&path)) {
            self.say(Some(why));
            return None;
        }
        let parent = disk.parent(&path);
        let there = match &parent {
            Some(parent) => (self.found(parent).await).is_some_and(|entry| entry.directory),
            None => false,
        };
        if !there {
            self.say(Some(words.nothing_at(parent.as_ref().unwrap_or(&path))));
            return None;
        }
        let kind = self.kind().filter(|kind| !kind.has(&path));
        match kind.and_then(|kind| kind.endings.into_iter().next()) {
            Some(ending) => {
                disk.resolve(parent.as_deref(), &format!("{}{ending}", disk.name(&path)))
            }
            None => Some(path),
        }
    }

    pub(crate) async fn exists(self, path: &str) -> bool {
        self.found(path).await.is_some()
    }

    /// Makes a directory with a name that is free, chooses it and gives its path.
    pub(crate) async fn make(self) -> Option<String> {
        let here = self.directory()?;
        let taken: HashSet<String> = (self.now).with(|now| {
            now.entries
                .iter()
                .map(|one| one.name.to_lowercase())
                .collect()
        });
        let new = self.words().new_directory();
        let name = std::iter::once(new.clone())
            .chain((2..).map(|at| format!("{new} {at}")))
            .find(|name| !taken.contains(&name.to_lowercase()))?;
        self.changes(self.disk().make(&here, &name)).await
    }

    /// Gives what is at `path` another name.
    pub(crate) async fn rename(self, path: &str, name: &str) {
        let (disk, typed) = (self.disk(), name.trim());
        if typed == disk.name(path) {
            return;
        }
        match disk.refuses(typed) {
            Some(why) => self.say(Some(why)),
            None => {
                self.changes(disk.rename(path, typed)).await;
            }
        }
    }

    async fn changes(self, what: Looked<String>) -> Option<String> {
        match what.await {
            Ok(path) => {
                self.now.with_mut(|now| now.awaited = Some(path.clone()));
                self.read().await;
                Some(path)
            }
            Err(why) => {
                self.say(Some(why));
                None
            }
        }
    }
}

fn bare(text: &str) -> &str {
    let text = text.trim();
    (text.strip_prefix('"'))
        .and_then(|text| text.strip_suffix('"'))
        .unwrap_or(text)
}

/// Puts names in the order a person would: whatever their case, and 2 before 10.
pub(crate) fn compare_names(a: &str, b: &str) -> Ordering {
    let digits =
        |text: &str| text.len() - text.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let (mut left, mut right) = (a, b);
    loop {
        let (Some(x), Some(y)) = (left.chars().next(), right.chars().next()) else {
            break;
        };
        let (long, wide) = (digits(left), digits(right));
        let by = if long > 0 && wide > 0 {
            let (m, n) = (&left[..long], &right[..wide]);
            let (m, n) = (m.trim_start_matches('0'), n.trim_start_matches('0'));
            (left, right) = (&left[long..], &right[wide..]);
            m.len().cmp(&n.len()).then_with(|| m.cmp(n))
        } else {
            (left, right) = (&left[x.len_utf8()..], &right[y.len_utf8()..]);
            x.to_lowercase().cmp(y.to_lowercase())
        };
        if by != Ordering::Equal {
            return by;
        }
    }
    (left.chars().count().cmp(&right.chars().count())).then_with(|| a.cmp(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_go_in_the_order_a_person_would_put_them() {
        let mut names = ["b1", "a10", "A3", "a2"];
        names.sort_by(|a, b| compare_names(a, b));
        assert_eq!(names, ["a2", "A3", "a10", "b1"]);
    }
}
