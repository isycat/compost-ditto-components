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
    /// Goes to where the one named is set.
    pub go_to: Handler<String>,
}

impl Parameters {
    /// `names`, gone to by `go_to`.
    pub fn new(
        names: impl IntoIterator<Item = impl Into<String>>,
        go_to: impl Fn(String) + 'static,
    ) -> Self {
        Self {
            names: names.into_iter().map(Into::into).collect(),
            go_to: Handler::new(go_to),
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
pub(crate) fn names_in(text: &str, names: &BTreeSet<String>) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut from = None;
    for (at, here) in text.char_indices().chain([(text.len(), ' ')]) {
        let starts = here.is_alphabetic() || here == '_';
        if let Some(start) = from {
            if starts || here.is_numeric() || here == '.' {
                continue;
            }
            if names.contains(&text[start..at]) {
                found.push(start..at);
            }
            from = None;
        } else if starts {
            from = Some(at);
        }
    }
    found
}
