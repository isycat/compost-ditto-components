//! Whether the mouse itself moves over a list.

use compost_ui::{PointerEventPass, PxPosition};

use crate::kit::*;

/// Whether the mouse itself moves over a list whose rows it chooses by pointing. A list that opens, is typed in or
/// scrolls under a mouse at rest has its rows told of the mouse too, as entering them and even as moving, and a row that
/// took the choice then would take it from the keys.
#[derive(Clone, Copy, PartialEq)]
pub struct PointerMoves {
    at: State<Option<PxPosition>>,
    moves: State<bool>,
}

impl PointerMoves {
    /// Keeps it for as long as what calls this stands.
    pub fn remember() -> Self {
        Self {
            at: remember(|| None),
            moves: remember(|| false),
        }
    }

    /// On what holds the list and stays where it is as the list scrolls.
    pub fn over(self) -> Modifier {
        Modifier::new().pointer_input_once(move |mut scope| async move {
            loop {
                // Before the rows hear it. Where the mouse is found first says nothing of whether it moves.
                let event = scope.await_pointer_event(PointerEventPass::Initial).await;
                if event.is_cancelled() {
                    return;
                }
                let Some(now) = event.cursor_position else {
                    continue;
                };
                let before = self.at.get();
                self.moves
                    .set_if_changed(before.is_some_and(|before| before != now));
                self.at.set_if_changed(Some(now));
            }
        })
    }

    /// On a row: calls `on_point` as the mouse moves on it.
    pub fn row(self, on_point: Callback) -> Modifier {
        Modifier::new().pointer_input(on_point, move |mut scope| async move {
            loop {
                let event = scope.await_pointer_event(PointerEventPass::Main).await;
                if event.is_cancelled() {
                    return;
                }
                let on_it = event.is_enter() || event.is_move() && event.is_pointer_inside();
                if self.moves.get() && on_it {
                    on_point.call();
                }
            }
        })
    }
}
