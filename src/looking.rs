//! What is picked only to see its details.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use compost_ui::{
    FocusProperties, FocusState, LayoutCoordinates, PointerEventPass, PxPosition,
    modifier::FocusModifierExt as _, provide_context, use_context,
};

use crate::{Handler, kit::*};

/// Tells what stands open of each press in the window, before what is pressed hears it: also of one on a thing that takes no
/// keyboard.
#[derive(Clone, Default)]
pub(crate) struct Presses(Rc<RefCell<Vec<Handler<PxPosition>>>>);

impl PartialEq for Presses {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Presses {
    /// Those of the theme round what calls this; none where no theme stands round it.
    pub(crate) fn around() -> Option<Self> {
        use_context::<Self>().map(|presses| presses.get())
    }

    /// Has `on_press` told where in the window each press is, for as long as what is returned stands.
    pub(crate) fn hear(&self, on_press: impl Fn(PxPosition) + 'static) -> Hearing {
        let on_press = Handler::new(on_press);
        self.0.borrow_mut().push(on_press.clone());
        Hearing(self.clone(), on_press)
    }

    pub(crate) fn tells(self, under: Modifier) -> Modifier {
        under.pointer_input_once(move |mut scope| {
            let presses = self.clone();
            async move {
                loop {
                    let event = scope.await_pointer_event(PointerEventPass::Initial).await;
                    if event.is_cancelled() {
                        return;
                    }
                    if event.is_press()
                        && let Some(at) = event.window_cursor_position
                    {
                        let hearing = presses.0.borrow().clone();
                        for on_press in hearing {
                            on_press.call(at);
                        }
                    }
                }
            }
        })
    }
}

/// Something that hears of presses, until this goes.
pub(crate) struct Hearing(Presses, Handler<PxPosition>);

impl Drop for Hearing {
    fn drop(&mut self) {
        self.0.0.borrow_mut().retain(|one| *one != self.1);
    }
}

type Part = Rc<Cell<Option<LayoutCoordinates>>>;

/// Where what is looked at stands, and in it what is not.
#[derive(Clone, Default)]
struct Look {
    parts: Rc<RefCell<Vec<Part>>>,
    others: Rc<RefCell<Vec<Part>>>,
}

impl PartialEq for Look {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.parts, &other.parts)
    }
}

fn hold(parts: &RefCell<Vec<Part>>, in_window: PxPosition) -> bool {
    parts.borrow().iter().any(|part| {
        let part = part.get();
        part.is_some_and(|part| part.bounds_in_window().contains(in_window))
    })
}

impl Look {
    fn holds(&self, in_window: PxPosition) -> bool {
        hold(&self.parts, in_window) && !hold(&self.others, in_window)
    }
}

/// # looking
///
/// Content in which something is picked only to see its details, as a rule on a page of settings is. While they are open, a
/// press anywhere else in the window or Escape ends that, and the press still does what it does there.
///
/// The picked piece of an [`item_list`](crate::item_list) belongs to it, as do the others there, which are picked in its
/// place; and so does what is marked [`looked_at`], as the panel of the details; and what opens from them, as a menu.
///
/// Not for a pick that is a setting, which ends only by choosing another, nor for a [`one_off_panel`](crate::one_off_panel),
/// which waits for its answer.
///
/// ## Parameters
///
/// - `open` — whether something is picked.
/// - `on_end` — ends it.
/// - `content` — what it is picked in.
/// - `modifier` — layout around it.
#[compost]
pub fn looking(open: bool, on_end: Callback, content: RenderSlot, modifier: Option<Modifier>) {
    let ends = latest(on_end);
    let look = remember(Look::default).get();
    let presses = Presses::around();
    let keys = remember(FocusRequester::new).get();
    let within = remember(|| Rc::new(Cell::new(false))).get();
    if open {
        let look = look.clone();
        key("open", || {
            remember(|| {
                presses.map(|presses| {
                    Rc::new(presses.hear(move |at| {
                        if !look.holds(at) {
                            ends.get().call();
                        }
                    }))
                })
            });
            // Escape comes here from what has the keyboard in it, which a press on a piece gives to nothing.
            let within = within.clone();
            launch((), async move {
                if !within.get() {
                    keys.request_focus();
                }
            });
        });
    }
    let stands = modifier
        .unwrap_or_default()
        .on_focus_changed(move |now: FocusState| within.set(now.has_focus()))
        .on_key_event(move |event| {
            let mine = open && event.is_key_down() && event.is(NamedKey::Escape);
            if mine {
                ends.get().call();
            }
            mine
        })
        .focus_requester(keys)
        .focus_properties(FocusProperties::new().can_focus(open))
        .focus_target();
    provide_context(look, move || {
        boxed()
            .modifier(stands)
            .propagate_min_constraints(true)
            .children_shared(content);
    });
}

/// Takes a part out of what is looked at as it goes.
struct Parted(Rc<RefCell<Vec<Part>>>, Part);

impl Drop for Parted {
    fn drop(&mut self) {
        self.0.borrow_mut().retain(|one| !Rc::ptr_eq(one, &self.1));
    }
}

fn part(under: Modifier, of: impl Fn(&Look) -> &Rc<RefCell<Vec<Part>>>) -> Modifier {
    let Some(look) = use_context::<Look>() else {
        return under;
    };
    let parts = look.with(|look| of(look).clone());
    let part = remember(Part::default).get();
    let own = part.clone();
    remember(move || {
        parts.borrow_mut().push(own.clone());
        Rc::new(Parted(parts, own))
    });
    under.on_layout_coordinates(move |now: LayoutCoordinates| part.set(Some(now)))
}

/// Belongs to what is picked in the [`looking`] round it: a press on it ends nothing.
pub fn looked_at(under: Modifier) -> Modifier {
    part(under, |look| &look.parts)
}

/// Something with a use of its own on what is [`looked_at`]: a press on it is a press elsewhere.
pub(crate) fn looked_past(under: Modifier) -> Modifier {
    part(under, |look| &look.others)
}
