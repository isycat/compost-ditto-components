//! What is dragged by the pointer.

use compost_ui::{
    CursorEventContent, PointerEventPass, PressKeyEventType, PxPosition, PxSize, time::Instant,
    winit::keyboard::ModifiersState,
};

use crate::{Escapes, kit::*};

/// What a drag does now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    /// The button goes down here; answered with whether it is taken.
    Down,
    /// The pointer moves with it.
    Move,
    /// The button comes up.
    Up,
    /// Something else took the pointer, or the window lost it.
    Lost,
}

/// One step of a drag, in pixels from the corner of what is dragged.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Dragging {
    pub step: Step,
    pub at: PxPosition,
    /// How far it went since the step before.
    pub by: [f32; 2],
    pub size: PxSize,
    pub held: ModifiersState,
}

impl Dragging {
    /// Where it is over what is dragged, 0 to 1 each way.
    pub(crate) fn share(&self) -> [f32; 2] {
        [
            (self.at.x / self.size.width.to_f32()).clamp(0.0, 1.0),
            (self.at.y / self.size.height.to_f32()).clamp(0.0, 1.0),
        ]
    }
}

/// Calls something on Escape for as long as it stands.
struct Taken(Escapes, Callback);

impl Drop for Taken {
    fn drop(&mut self) {
        self.0.remove(&self.1);
    }
}

/// Drags from a press of the first button that nothing within took. `hears` answers whether it takes a
/// [`Step::Down`]; what it answers to the rest does nothing. `on_escape` is what Escape does meanwhile.
pub(crate) fn on_drag(
    under: Modifier,
    hears: CallbackWith<Dragging, bool>,
    on_escape: Option<Callback>,
) -> Modifier {
    let escapes = Escapes::current();
    under.pointer_input((), move |mut scope| {
        let escapes = escapes.clone();
        async move {
            loop {
                let mut event = scope.await_pointer_event(PointerEventPass::Main).await;
                if event.is_cancelled() {
                    return;
                }
                let Some(start) = event.cursor_position.filter(|_| event.is_pointer_inside())
                else {
                    continue;
                };
                let (size, held) = (event.size, event.key_modifiers);
                let Some(down) = event.changes.iter_mut().find(|change| {
                    !change.is_consumed()
                        && matches!(
                            change.content,
                            CursorEventContent::Pressed(PressKeyEventType::Left)
                        )
                }) else {
                    continue;
                };
                let step = |step, at: PxPosition, from: PxPosition, held| Dragging {
                    step,
                    at,
                    by: [at.x - from.x, at.y - from.y],
                    size,
                    held,
                };
                let taken = on_escape.map(|on_escape| {
                    escapes.add(on_escape);
                    Taken(escapes.clone(), on_escape)
                });
                if !hears.call(step(Step::Down, start, start, held)) {
                    continue;
                }
                down.consume();
                let pointer = down.pointer_id;
                let mut last = start;
                loop {
                    let mut event = scope.await_pointer_event(PointerEventPass::Main).await;
                    if event.is_cancelled() {
                        return;
                    }
                    let mut ends = None;
                    for change in &mut event.changes {
                        if change.pointer_id != pointer {
                            continue;
                        }
                        change.consume();
                        match change.content {
                            CursorEventContent::Released(PressKeyEventType::Left) => {
                                ends = Some(Step::Up);
                            }
                            CursorEventContent::Cancelled(_) => ends = Some(Step::Lost),
                            _ => {}
                        }
                    }
                    let here = event.cursor_position.unwrap_or(last);
                    if here != last {
                        hears.call(step(Step::Move, here, last, event.key_modifiers));
                    }
                    last = here;
                    if let Some(ends) = ends {
                        hears.call(step(ends, here, here, event.key_modifiers));
                        break;
                    }
                }
                drop(taken);
            }
        }
    })
}

/// How soon a second press makes a double one.
const DOUBLE: std::time::Duration = std::time::Duration::from_millis(300);

/// Tells a second press soon after the first from any other.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Presses(State<Option<Instant>>);

impl Presses {
    pub(crate) fn remember() -> Self {
        Self(remember(|| None))
    }

    /// A press now: whether it is the second of two.
    pub(crate) fn twice(self) -> bool {
        let now = Instant::now();
        let twice = self
            .0
            .get()
            .is_some_and(|last| now.duration_since(last) < DOUBLE);
        self.0.set((!twice).then_some(now));
        twice
    }
}
