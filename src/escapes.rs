//! What Escape takes back during a drag.

use std::{cell::RefCell, rc::Rc};

use compost_ui::use_context;

use crate::Handler;

/// What Escape takes back while the pointer drags it. The keys stay with whatever has them during a drag, so what is
/// dragged hears Escape from the window's root, where [`ditto_theme`](crate::ditto_theme) listens, instead of itself.
#[derive(Clone, Default)]
pub struct Escapes {
    dragged: Rc<RefCell<Vec<Handler>>>,
}

impl PartialEq for Escapes {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.dragged, &other.dragged)
    }
}

impl Escapes {
    /// The window's own, read where a part is drawn.
    pub fn current() -> Self {
        use_context::<Self>()
            .map(|escapes| escapes.get())
            .unwrap_or_default()
    }

    /// Escape pressed: takes back what is dragged, or says there was nothing.
    pub fn escape(&self) -> bool {
        let last = self.dragged.borrow().last().cloned();
        if let Some(on_escape) = &last {
            on_escape.call(());
        }
        last.is_some()
    }

    /// Has `on_escape` called on Escape, until [`remove`](Self::remove)d as the drag ends.
    pub fn add(&self, on_escape: Handler) {
        self.dragged.borrow_mut().push(on_escape);
    }

    /// No longer calls `on_escape`.
    pub fn remove(&self, on_escape: &Handler) {
        let mut dragged = self.dragged.borrow_mut();
        if let Some(at) = dragged.iter().position(|one| one == on_escape) {
            dragged.remove(at);
        }
    }
}
