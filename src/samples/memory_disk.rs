//! A disk for the samples and the tests.

use std::cell::RefCell;

use crate::{Disk, DittoIcons, FileEntry, FilePlace, Looked, Usual};

/// A disk that is only a list of paths: directories end in a slash.
#[derive(Default)]
pub(crate) struct MemoryDisk {
    pub paths: RefCell<Vec<String>>,
    /// When each file changed, as it is written.
    pub dates: Vec<(&'static str, &'static str)>,
    pub sizes: Vec<(&'static str, u64)>,
}

fn now<T: 'static>(found: Result<T, String>) -> Looked<T> {
    Box::pin(async { found })
}

impl MemoryDisk {
    pub fn new(paths: &[&str]) -> Self {
        Self {
            paths: RefCell::new(paths.iter().map(|&path| path.to_owned()).collect()),
            ..Self::default()
        }
    }

    fn entry_of(&self, path: &str) -> FileEntry {
        let bare = path.trim_end_matches('/');
        let name = self.name(bare);
        let of = |(named, _): &&(&str, u64)| *named == name;
        FileEntry {
            path: bare.to_owned(),
            directory: path.ends_with('/'),
            size: self.sizes.iter().find(of).map(|(_, size)| *size),
            modified: (self.dates.iter())
                .position(|(named, _)| *named == name)
                .map(|at| at as i64),
            hidden: name.starts_with('.'),
            icon: name.ends_with(".step").then_some(DittoIcons::VIEW_IN_AR),
            name,
        }
    }
}

impl Disk for MemoryDisk {
    fn list(&self, directory: Option<&str>) -> Looked<Vec<FileEntry>> {
        let paths = self.paths.borrow();
        let within = paths
            .iter()
            .filter(|path| self.parent(path.trim_end_matches('/')).as_deref() == directory);
        now(Ok(within.map(|path| self.entry_of(path)).collect()))
    }

    fn entry(&self, path: &str) -> Looked<Option<FileEntry>> {
        let paths = self.paths.borrow();
        let mut paths = paths.iter();
        let found = paths.find(|one| one.trim_end_matches('/') == path);
        now(Ok(found.map(|path| self.entry_of(path))))
    }

    fn places(&self) -> Looked<Vec<FilePlace>> {
        let usual = |name: &str, path: &str, icon, usual| {
            FilePlace::new(name, path, icon, "Places").usual(usual)
        };
        let (paper, down) = (DittoIcons::DESCRIPTION, DittoIcons::DOWNLOAD);
        let (desk, folder) = (DittoIcons::DESKTOP_WINDOWS, DittoIcons::FOLDER);
        now(Ok(vec![
            usual("Home", "/home", DittoIcons::HOME, Usual::Home),
            usual("Desktop", "/home/Desktop", desk, Usual::Desktop),
            usual("Documents", "/home/Documents", paper, Usual::Documents),
            usual("Downloads", "/home/Downloads", down, Usual::Downloads),
            FilePlace::new("parts", "/home/parts", folder, "Project"),
            FilePlace::new("print queue", "/home/print queue", folder, "Project"),
            FilePlace::new("Workshop (D:)", "/d", DittoIcons::HARD_DRIVE, "Drives"),
        ]))
    }

    fn make(&self, directory: &str, name: &str) -> Looked<String> {
        let path = format!("{directory}/{name}");
        self.paths.borrow_mut().push(format!("{path}/"));
        now(Ok(path))
    }

    fn rename(&self, path: &str, name: &str) -> Looked<String> {
        let to = format!("{}/{name}", self.parent(path).unwrap_or_default());
        let mut paths = self.paths.borrow_mut();
        if paths.iter().any(|one| one.trim_end_matches('/') == to) {
            return now(Err(format!("{name} is already there")));
        }
        for one in paths.iter_mut() {
            if one.trim_end_matches('/') == path {
                *one = format!("{to}{}", &one[path.len()..]);
            }
        }
        now(Ok(to))
    }

    fn parent(&self, path: &str) -> Option<String> {
        let (parent, _) = path.rsplit_once('/')?;
        (!parent.is_empty()).then(|| parent.to_owned())
    }

    fn name(&self, path: &str) -> String {
        path.rsplit('/').next().unwrap_or_default().to_owned()
    }

    fn resolve(&self, directory: Option<&str>, typed: &str) -> Option<String> {
        let path = if typed.starts_with('/') {
            typed.to_owned()
        } else {
            format!("{}/{typed}", directory.unwrap_or_default())
        };
        Some(path.trim_end_matches('/').to_owned())
    }

    fn refuses(&self, name: &str) -> Option<String> {
        name.contains(':').then(|| "A name can't hold :".to_owned())
    }

    fn written(&self, modified: i64) -> String {
        self.dates[modified as usize].1.to_owned()
    }
}
