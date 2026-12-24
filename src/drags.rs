//! What is dragged by the pointer.

use compost_ui::{
    CursorEventContent, DownRequirement, LongPressResult, PointerEventPass, PressKeyEventType,
    PxPosition, PxSize, time::Instant, winit::keyboard::ModifiersState,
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
    /// How far it went since the step before, over the window: what is dragged may move with it.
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
                let mut seen = event.window_cursor_position.unwrap_or(start);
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
                let step = |step, at: PxPosition, by, held| Dragging {
                    step,
                    at,
                    by,
                    size,
                    held,
                };
                let taken = on_escape.map(|on_escape| {
                    escapes.add(on_escape);
                    Taken(escapes.clone(), on_escape)
                });
                if !hears.call(step(Step::Down, start, [0.0; 2], held)) {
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
                    let over = event.window_cursor_position.unwrap_or(seen);
                    if over != seen {
                        let by = [over.x - seen.x, over.y - seen.y];
                        hears.call(step(Step::Move, here, by, event.key_modifiers));
                    }
                    (last, seen) = (here, over);
                    if let Some(ends) = ends {
                        hears.call(step(ends, here, [0.0; 2], event.key_modifiers));
                        break;
                    }
                }
                drop(taken);
            }
        }
    })
}

/// What is told of something the pointer carries.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Carried {
    /// It has gone this far from where it was taken hold of, which was `press` on what hears it.
    Gone { by: [f32; 2], press: PxPosition },
    /// It was let go, or taken back.
    Ends { kept: bool },
}

/// How a thing is lifted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct Lifts {
    /// Also from what is pressed itself, as a row is.
    pub within: bool,
    /// Once the pointer has rested on it, as moving sooner scrolls what it lies in.
    pub by_touch: bool,
}

/// Lifts what the pointer took hold of once it has gone 8, or by touch once it has rested, and hears how far it has
/// gone from there, until it is let go or Escape takes it back.
pub(crate) fn on_carry(under: Modifier, lifts: Lifts, hears: CallbackWith<Carried>) -> Modifier {
    let escapes = Escapes::current();
    let over = remember(|| false);
    let back = Callback::new(move || {
        over.set(true);
        hears.call(Carried::Ends { kept: false });
    });
    under.pointer_input(lifts, move |mut scope| {
        let escapes = escapes.clone();
        async move {
            loop {
                let wanted = if lifts.within {
                    DownRequirement::Any
                } else {
                    DownRequirement::Unconsumed
                };
                let left = Some(PressKeyEventType::Left);
                let pass = PointerEventPass::Main;
                let Some(down) = scope.await_first_down(pass, left, wanted).await else {
                    return;
                };
                let (Some(press), Some(from)) = (down.local_position, down.position) else {
                    continue;
                };
                over.set_if_changed(false);
                let mut carry = Carry {
                    escapes: escapes.clone(),
                    back,
                    over,
                    hears,
                    lifted: false,
                };
                if lifts.by_touch {
                    let slop = px(18.0);
                    let rested = scope
                        .await_long_press_or_cancellation(pass, &down, HOLD, slop)
                        .await;
                    if !matches!(rested, LongPressResult::Triggered { .. }) {
                        continue;
                    }
                    carry.lift();
                    let by = [0.0; 2];
                    hears.call(Carried::Gone { by, press });
                }
                let pointer = down.change.pointer_id;
                loop {
                    let mut event = scope.await_pointer_event(pass).await;
                    if event.is_cancelled() {
                        return;
                    }
                    let mut ends = None;
                    let mut taken = false;
                    for change in event.changes.iter_mut() {
                        if change.pointer_id != pointer {
                            continue;
                        }
                        match change.content {
                            CursorEventContent::Released(PressKeyEventType::Left) => {
                                ends = Some(true);
                            }
                            CursorEventContent::Cancelled(_) => ends = Some(false),
                            _ => {
                                taken |= change.is_consumed();
                                if carry.lifted {
                                    change.consume();
                                }
                            }
                        }
                    }
                    if let Some(kept) = ends {
                        if carry.lifted {
                            event.changes.iter_mut().for_each(|change| change.consume());
                            carry.end(kept);
                        }
                        break;
                    }
                    if taken && !carry.lifted {
                        break;
                    }
                    let Some(at) = event.window_cursor_position else {
                        continue;
                    };
                    let by = [at.x - from.x, at.y - from.y];
                    if !carry.lifted && by[0].hypot(by[1]) > px(8.0) {
                        carry.lift();
                        event.changes.iter_mut().for_each(|change| change.consume());
                    }
                    if carry.lifted && !over.get() {
                        hears.call(Carried::Gone { by, press });
                    }
                }
            }
        }
    })
}

/// How long a press rests before it counts as held.
pub(crate) const HOLD: std::time::Duration = std::time::Duration::from_millis(280);

/// Something on its way, which goes back if it is dropped before its [`end`](Self::end).
struct Carry {
    escapes: Escapes,
    back: Callback,
    over: State<bool>,
    hears: CallbackWith<Carried>,
    lifted: bool,
}

impl Carry {
    fn lift(&mut self) {
        self.lifted = true;
        self.escapes.add(self.back);
    }

    fn end(&mut self, kept: bool) {
        if !self.over.get() {
            self.over.set(true);
            self.hears.call(Carried::Ends { kept });
        }
    }
}

impl Drop for Carry {
    fn drop(&mut self) {
        self.escapes.remove(&self.back);
        if self.lifted && self.over.is_alive() {
            self.end(false);
        }
    }
}

/// How soon a second press makes a double one.
const DOUBLE: std::time::Duration = std::time::Duration::from_millis(300);

/// Tells a second press soon after the first from any other.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Presses(State<Option<Instant>>);

impl Presses {
    /// Makes nothing of the last press.
    pub(crate) fn forget(self) {
        self.0.set_if_changed(None);
    }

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

/// Does `does` as the second of two quick presses is let go, and keeps every press to itself.
pub(crate) fn on_double_press(under: Modifier, does: impl Into<Callback>) -> Modifier {
    let does = does.into();
    let presses = Presses::remember();
    let second = remember(|| false);
    let hears = CallbackWith::new(move |now: Dragging| {
        match now.step {
            Step::Down => second.set_if_changed(presses.twice()),
            Step::Up if second.get() => {
                second.set(false);
                does.call();
                false
            }
            _ => false,
        };
        true
    });
    on_drag(under, hears, None)
}

/// Hears a press let go where it began, that nothing within took and that has not gone off with anything.
pub(crate) fn on_tap(under: Modifier, does: impl Into<Callback>) -> Modifier {
    let does = does.into();
    under.pointer_input_once(move |mut scope| async move {
        let pass = PointerEventPass::Main;
        loop {
            let left = Some(PressKeyEventType::Left);
            let wanted = DownRequirement::Unconsumed;
            let Some(down) = scope.await_first_down(pass, left, wanted).await else {
                continue;
            };
            let mut went = false;
            loop {
                let mut event = scope.await_pointer_event(pass).await;
                if event.is_cancelled() {
                    break;
                }
                let over = event.is_pointer_inside();
                if let (Some(from), Some(at)) = (down.position, event.window_cursor_position) {
                    went |= (at.x - from.x).hypot(at.y - from.y) > px(8.0);
                }
                let mut ends = None;
                for change in &mut event.changes {
                    if change.pointer_id != down.change.pointer_id {
                        continue;
                    }
                    let taken = change.is_consumed();
                    match change.content {
                        CursorEventContent::Released(PressKeyEventType::Left) => {
                            ends = Some(!taken);
                            change.consume();
                        }
                        CursorEventContent::Cancelled(_) => ends = Some(false),
                        _ => went |= taken,
                    }
                }
                if let Some(kept) = ends {
                    if kept && !went && over {
                        does.call();
                    }
                    break;
                }
            }
        }
    })
}
