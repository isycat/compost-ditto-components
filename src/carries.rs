//! What is carried from one part of a window into another.

use std::{
    any::Any,
    cell::{Cell, RefCell},
    rc::Rc,
};

use compost_components::popup_alignment::AlignedPopup;
use compost_ui::{
    LayoutCoordinates, PxPosition, PxRect,
    modifier::FocusModifierExt as _,
    popup::{PopupPositionProvider, popup},
    use_context,
};

use crate::{
    DropAt, Escapes, Handler, carry::carries, drawing::Elevation, floating_content, kit::*,
    tooltip::tooltip_body,
};

/// What is carried from one part of a window to another: whatever its program says.
#[derive(Clone)]
pub struct Thing(Rc<dyn Any>);

impl Thing {
    /// Carries `thing`.
    pub fn new(thing: impl Any) -> Self {
        Self(Rc::new(thing))
    }

    /// It, where it is a `T`.
    pub fn get<T: Any>(&self) -> Option<&T> {
        self.0.downcast_ref()
    }

    /// Whether it is a `T`.
    pub fn is<T: Any>(&self) -> bool {
        self.0.is::<T>()
    }
}

impl PartialEq for Thing {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// A place that things carried inside the program can be let go in.
pub(crate) trait CarryPlace {
    fn holds(&self, in_window: PxPosition) -> bool;

    /// Whether `thing` is any of its business; it is then shown where that would go, and [`refused`](Self::refused) says
    /// why it cannot.
    fn over(&self, thing: &Thing, in_window: PxPosition) -> bool;

    fn refused(&self) -> Option<String> {
        None
    }

    fn leave(&self);

    /// Let go where it was last [`over`](Self::over): whether it was taken.
    fn drop(&self, thing: &Thing) -> bool;
}

pub(crate) type SharedPlace = Rc<dyn CarryPlace>;

fn same(one: &SharedPlace, other: &SharedPlace) -> bool {
    std::ptr::addr_eq(Rc::as_ptr(one), Rc::as_ptr(other))
}

/// What is carried from one part of a window into another: between lists, or from a grid of elements into a list or a view.
#[derive(Clone, Default)]
pub(crate) struct Carries(Rc<Carrying>);

#[derive(Default)]
struct Carrying {
    places: RefCell<Vec<SharedPlace>>,
    under: RefCell<Option<SharedPlace>>,
}

impl PartialEq for Carries {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Carries {
    /// The window's own, read where a part is drawn.
    pub(crate) fn current() -> Self {
        use_context::<Self>()
            .map(|carries| carries.get())
            .unwrap_or_default()
    }

    /// Has `place` take part for as long as what is returned stands.
    pub(crate) fn join(&self, place: SharedPlace) -> Joined {
        self.0.places.borrow_mut().push(place.clone());
        Joined(self.clone(), place)
    }

    /// Whether a place other than `from` has `thing` over it now. The last placed goes first, as it lies on the others.
    pub(crate) fn over(
        &self,
        thing: &Thing,
        in_window: PxPosition,
        from: Option<&SharedPlace>,
    ) -> bool {
        let places = self.0.places.borrow().clone();
        let next = places.into_iter().rev().find(|place| {
            from.is_none_or(|from| !same(from, place))
                && place.holds(in_window)
                && place.over(thing, in_window)
        });
        let before = self.0.under.replace(next.clone());
        if let Some(before) = before.filter(|b| next.as_ref().is_none_or(|next| !same(b, next))) {
            before.leave();
        }
        next.is_some()
    }

    pub(crate) fn refused(&self) -> Option<String> {
        self.0.under.borrow().as_ref()?.refused()
    }

    pub(crate) fn drop(&self, thing: &Thing) -> bool {
        let Some(at) = self.0.under.take() else {
            return false;
        };
        let taken = CarryPlace::drop(&*at, thing);
        at.leave();
        taken
    }

    pub(crate) fn leave(&self) {
        if let Some(under) = self.0.under.take() {
            under.leave();
        }
    }
}

/// A place that takes part, until this goes.
pub(crate) struct Joined(Carries, pub(crate) SharedPlace);

impl Drop for Joined {
    fn drop(&mut self) {
        let Self(Carries(carrying), place) = self;
        carrying.places.borrow_mut().retain(|one| !same(one, place));
        let mut under = carrying.under.borrow_mut();
        if under.as_ref().is_some_and(|under| same(under, place)) {
            *under = None;
        }
    }
}

/// What is carried over a list, where it would go, and where in the window the pointer is, for a row that has places of its
/// own in it.
pub type Carried<K> = (Thing, DropAt<K>, PxPosition);

/// What a list does with things carried to it from elsewhere in the window: rows of another list, which come as the `Vec` of
/// their keys, or what a [`carriable`] holds.
#[derive(Clone, PartialEq)]
pub struct Takes<K: 'static> {
    pub(crate) takes: Option<Handler<Thing, bool>>,
    pub(crate) refuses: Option<Handler<Carried<K>, Option<String>>>,
    pub(crate) on_drop: Handler<Carried<K>>,
}

impl<K: 'static> Takes<K> {
    /// `on_drop` hears one let go.
    pub fn new(on_drop: impl Fn(Carried<K>) + 'static) -> Self {
        Self {
            takes: None,
            refuses: None,
            on_drop: Handler::new(on_drop),
        }
    }

    /// Says which are its business, all of them unless this says otherwise.
    pub fn takes(mut self, takes: impl Fn(Thing) -> bool + 'static) -> Self {
        self.takes = Some(Handler::new(takes));
        self
    }

    /// Says why one cannot go somewhere, or none where it can.
    pub fn refuses(mut self, refuses: impl Fn(Carried<K>) -> Option<String> + 'static) -> Self {
        self.refuses = Some(Handler::new(refuses));
        self
    }
}

/// What a [`carriable`] shows at the pointer while it is carried.
#[derive(Clone, Default, PartialEq)]
struct InAir {
    at: Option<PxPosition>,
    refused: Option<String>,
}

/// # carriable
///
/// Content that can be dragged out, as an element from a grid onto a canvas or into a tree: lifted once it has gone 8, by
/// touch once held 280 ms. What takes it is a list with [`Takes`], or [`takes_carried`].
///
/// ## Parameters
///
/// - `thing` — what it holds.
/// - `face` — what is drawn at the pointer.
/// - `content` — what stands in its place.
/// - `modifier` — layout around it.
#[compost]
pub fn carriable(thing: Thing, face: RenderSlot, content: RenderSlot, modifier: Option<Modifier>) {
    carriable_as(thing, false, face, content).modifier_optional(modifier);
}

/// [`carriable`]; one that is `bare`, its `face` brings its own ground.
#[compost]
pub(crate) fn carriable_as(
    thing: Thing,
    bare: bool,
    face: RenderSlot,
    content: RenderSlot,
    modifier: Option<Modifier>,
) {
    let window = Carries::current();
    let escapes = Escapes::current();
    let held = latest(thing);
    let place = remember(|| Rc::new(Cell::new(None::<LayoutCoordinates>))).get();
    let air = remember(InAir::default);
    let stands = place.clone();
    let taking = modifier
        .unwrap_or_default()
        .on_layout_coordinates(move |now: LayoutCoordinates| place.set(Some(now)))
        .pointer_input(window.clone(), move |scope| {
            let (over, ends, stands) = (window.clone(), window.clone(), stands.clone());
            let on_move = move |by: PxPosition, press: PxPosition| {
                let at = press + by;
                if let Some(place) = stands.get() {
                    over.over(&held.get(), place.local_to_window.map_point(at), None);
                }
                air.set(InAir {
                    at: Some(at),
                    refused: over.refused(),
                });
            };
            let on_end = move |kept: bool| {
                air.set(InAir::default());
                if kept {
                    ends.drop(&held.get());
                } else {
                    ends.leave();
                }
            };
            carries(scope, escapes.clone(), true, true, on_move, on_end)
        });
    let up = air.with(|air| air.at.is_some());
    boxed()
        .modifier(if up { taking.alpha(0.38) } else { taking })
        .propagate_min_constraints(true)
        .children(move || {
            content.render();
            let InAir { at, refused } = air.get();
            if let Some(at) = at {
                let offset = PxPosition::from_f32_xy(at.x.round() + 8.0, at.y.round() + 8.0);
                popup(AlignedPopup::new(Alignment::TopStart, offset)).child(move || {
                    in_the_air(bare, face).refused_optional(refused.clone());
                });
            }
        });
}

/// What is drawn at the pointer of a thing that is carried: its `face`, and under it why it cannot go where it is.
#[compost]
fn in_the_air(bare: bool, face: RenderSlot, refused: Option<String>) {
    column()
        .modifier(Modifier::new().clear_and_set_semantics(SemanticsArgs::default()))
        .item_spacing(Dp(4.0))
        .children(move || {
            let shape = rounded(Dp(8.0));
            let ground = if bare {
                Modifier::new()
            } else {
                Modifier::new()
                    .outer_shadow(Elevation::Popup, shape)
                    .clip_shape(shape)
                    .background(Ditto::colors().surface_highest)
            };
            boxed().modifier(ground).children_shared(face);
            if let Some(refused) = refused.clone().filter(|refused| !refused.is_empty()) {
                let start = Padding::new(Dp(12.0), Dp::ZERO, Dp::ZERO, Dp::ZERO);
                boxed()
                    .modifier(Modifier::new().padding(start))
                    .children(move || {
                        tooltip_body(refused.clone(), Vec::new());
                    });
            }
        });
}

/// # carried_label
///
/// What a thing that is carried says of itself, on a ground of its own.
///
/// ## Parameters
///
/// - `words` — where it would go, “Before Counter”.
/// - `modifier` — layout around it.
/// - `icon` — its picture.
#[compost]
pub fn carried_label(
    #[prop(into)] words: String,
    modifier: Option<Modifier>,
    icon: Option<Symbol>,
) {
    row()
        .modifier(
            modifier
                .unwrap_or_default()
                .floating(Floating::Tooltip)
                .padding_symmetric(Dp(8.0), Dp(5.0)),
        )
        .item_spacing(Dp(8.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            let words = words.clone();
            floating_content(move || {
                if let Some(symbol) = icon {
                    crate::icon(symbol)
                        .size(Dp(14.0))
                        .tint(Ditto::colors().on_surface);
                }
                text(words.clone()).style(Ditto::types().small);
            });
        });
}

/// Something carried by the program itself, for a drag that no [`carriable`] can begin, as of an element on a picture that an
/// engine draws and hears the mouse of. The program says where it is with [`over`](Self::over), and at the end calls
/// [`drop`](Self::drop) or, where the drag is taken back, as by Escape, [`leave`](Self::leave). Lists with [`Takes`] and
/// places that [`takes_carried`] then show and take it as they do what a [`carriable`] holds. Places are in the window's own
/// pixels.
#[derive(Clone, Copy, PartialEq)]
pub struct Carry(State<Held>);

#[derive(Clone, PartialEq)]
struct Held {
    carries: Carries,
    thing: Option<Thing>,
    at: PxPosition,
    refused: Option<String>,
}

impl Carry {
    /// One for as long as what calls this stands; what it still carries then is taken back.
    pub fn remember() -> Self {
        let carries = Carries::current();
        let held = Held {
            carries: carries.clone(),
            thing: None,
            at: PxPosition::ZERO,
            refused: None,
        };
        let carry = Self(remember_with_key(Rc::as_ptr(&carries.0) as usize, || held));
        remember(|| TakenBack(carry));
        carry
    }

    /// What is carried now, or none.
    pub fn thing(self) -> Option<Thing> {
        self.0.with(|held| held.thing.clone())
    }

    /// Why it cannot go where it is, or none where it can or nothing is under it; empty where there is nothing to say.
    pub fn refused(self) -> Option<String> {
        self.0.with(|held| held.refused.clone())
    }

    /// `thing` is at `in_window` now: whether a part of the window there has to do with it, be it only to refuse it.
    pub fn over(self, thing: Thing, in_window: PxPosition) -> bool {
        let carries = self.0.with(|held| held.carries.clone());
        let taken = carries.over(&thing, in_window, None);
        let refused = carries.refused();
        self.0.with_mut(|held| {
            held.thing = Some(thing);
            held.at = in_window;
            held.refused = refused;
        });
        taken
    }

    /// Let go where it was last [`over`](Self::over): whether it was taken.
    pub fn drop(self) -> bool {
        self.rest()
            .is_some_and(|(carries, held)| carries.drop(&held))
    }

    /// Taken back, or gone from the window: nothing takes it.
    pub fn leave(self) {
        if let Some((carries, _)) = self.rest() {
            carries.leave();
        }
    }

    fn rest(self) -> Option<(Carries, Thing)> {
        let (carries, thing) = self
            .0
            .try_with(|held| (held.carries.clone(), held.thing.clone()))?;
        let thing = thing?;
        self.0.with_mut(|held| {
            held.thing = None;
            held.refused = None;
        });
        Some((carries, thing))
    }
}

/// Takes back what a [`Carry`] still holds as it goes.
struct TakenBack(Carry);

impl Drop for TakenBack {
    fn drop(&mut self) {
        self.0.leave();
    }
}

/// Right under the pointer.
#[derive(Clone, Copy, PartialEq)]
struct AtPointer(PxPosition);

impl PopupPositionProvider for AtPointer {
    fn calculate_position(&self, _: PxRect, _: PxSize, _: PxSize) -> PxPosition {
        self.0
    }
}

/// # carry_face
///
/// Draws a face at the pointer while `carry` holds something, above everything, as a [`carried_label`]; under it, why that
/// cannot go where it is.
///
/// ## Parameters
///
/// - `carry` — what the program carries.
/// - `face` — draws what is held.
#[compost]
pub fn carry_face(carry: Carry, face: CallbackWith<Thing>) {
    let Some(thing) = carry.thing() else {
        return;
    };
    let away = Dp(8.0).to_pixels_f32().round();
    let at = carry.0.with(|held| held.at);
    let place = AtPointer(PxPosition::from_f32_xy(
        at.x.round() + away,
        at.y.round() + away,
    ));
    popup(place).child(move || {
        let thing = thing.clone();
        in_the_air(true, move || face.call(thing.clone())).refused_optional(carry.refused());
    });
}

type Room = Rc<Cell<Option<LayoutCoordinates>>>;

struct Canvas {
    room: Room,
    last: Cell<PxPosition>,
    over: Latest<CallbackWith<(Thing, PxPosition), bool>>,
    drops: Latest<CallbackWith<(Thing, PxPosition)>>,
    leaves: Latest<Callback>,
}

impl CarryPlace for Canvas {
    fn holds(&self, in_window: PxPosition) -> bool {
        let room = self.room.get();
        room.is_some_and(|room| room.bounds_in_window().contains(in_window))
    }

    fn over(&self, thing: &Thing, in_window: PxPosition) -> bool {
        let Some(room) = self.room.get() else {
            return false;
        };
        let at = room.local_to_window.inverse_point(in_window);
        self.last.set(at);
        self.over.get().call((thing.clone(), at))
    }

    fn leave(&self) {
        self.leaves.get().call();
    }

    fn drop(&self, thing: &Thing) -> bool {
        self.drops.get().call((thing.clone(), self.last.get()));
        true
    }
}

/// Takes what is carried from another part of the window, as a canvas does an element: `on_over` hears where it is, in this
/// place, and says whether it can be let go there; `on_leave` that it went elsewhere, and `on_drop` that it was let go.
pub fn takes_carried(
    under: Modifier,
    on_over: impl Into<CallbackWith<(Thing, PxPosition), bool>>,
    on_drop: impl Into<CallbackWith<(Thing, PxPosition)>>,
    on_leave: impl Into<Callback>,
) -> Modifier {
    let carries = Carries::current();
    let (over, drops) = (latest(on_over.into()), latest(on_drop.into()));
    let leaves = latest(on_leave.into());
    let room = remember(Room::default).get();
    let stands = room.clone();
    remember(|| {
        Rc::new(carries.join(Rc::new(Canvas {
            room,
            last: Cell::new(PxPosition::ZERO),
            over,
            drops,
            leaves,
        })))
    });
    under.on_layout_coordinates(move |now: LayoutCoordinates| stands.set(Some(now)))
}
