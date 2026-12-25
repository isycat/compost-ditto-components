//! The names a value may hold.

use std::{collections::BTreeSet, ops::Range};

use compost_ui::{provide_context, use_context};

use crate::kit::*;

/// The names a value may hold (dittoCAD's parameters, moonshine's variables), which every field under them draws as
/// links: underlined in the accent, lit while Ctrl is held over them, and gone to by Ctrl with a press or the pill above
/// one chosen.
#[derive(Clone, PartialEq)]
pub struct Parameters {
    /// The names.
    pub names: BTreeSet<String>,
    find: Option<Handler<String, Vec<NamedIn>>>,
    /// Goes to where the one named is set.
    pub go_to: Handler<String>,
}

/// A name standing at a range of a text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedIn {
    /// Where it stands, with whatever it is written in, as UTF-8 byte offsets.
    pub range: Range<usize>,
    /// The name.
    pub name: String,
}

/// The one of `found` that `at` lies in, or at an end of.
pub(crate) fn around(found: Vec<NamedIn>, at: usize) -> Option<NamedIn> {
    found
        .into_iter()
        .find(|named| (named.range.start..=named.range.end).contains(&at))
}

impl Parameters {
    /// `names`, gone to by `go_to`.
    pub fn new(
        names: impl IntoIterator<Item = impl Into<String>>,
        go_to: impl Fn(String) + 'static,
    ) -> Self {
        Self {
            names: names.into_iter().map(Into::into).collect(),
            find: None,
            go_to: Handler::new(go_to),
        }
    }

    /// Finds the names in a text, where a program writes them its own way, as in quotes.
    pub fn found_by(mut self, find: impl Fn(String) -> Vec<NamedIn> + 'static) -> Self {
        self.find = Some(Handler::new(find));
        self
    }

    pub(crate) fn find(&self, text: &str) -> Vec<NamedIn> {
        match &self.find {
            Some(find) => find.call(text.to_owned()),
            None => names_in(text, &self.names),
        }
    }

    pub(crate) fn current() -> Option<Self> {
        use_context::<Self>().map(|parameters| parameters.get())
    }
}

/// Has the fields in `content` draw `parameters` as links.
pub fn with_parameters(parameters: Parameters, content: impl FnOnce()) {
    provide_context(parameters, content);
}

/// Where each of `names` stands in `text`.
fn names_in(text: &str, names: &BTreeSet<String>) -> Vec<NamedIn> {
    let mut found = Vec::new();
    let mut from = None;
    for (at, here) in text.char_indices().chain([(text.len(), ' ')]) {
        let starts = here.is_alphabetic() || here == '_';
        if let Some(start) = from {
            if starts || here.is_numeric() || here == '.' {
                continue;
            }
            if names.contains(&text[start..at]) {
                found.push(NamedIn {
                    range: start..at,
                    name: text[start..at].to_owned(),
                });
            }
            from = None;
        } else if starts {
            from = Some(at);
        }
    }
    found
}
