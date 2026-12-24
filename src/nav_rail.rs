//! The places of a program of pages.

use compost_components::boxed::box_with_constraints;
use compost_foundation::modifier::SelectableArgs;
use compost_ui::{
    Constraint, LayoutPolicy, LayoutResult, MeasurementError, PxPosition, RenderSlotWith,
    layout::{MeasureScope, layout},
    modifier::CursorModifierExt as _,
    winit::{
        keyboard::{KeyCode, PhysicalKey},
        window::CursorIcon,
    },
};

use crate::{badge::count_badge, kit::*, press::state_layer, press::focus_ring, theme::MEDIUM};

/// One of the places a program of pages has.
#[derive(Clone, PartialEq)]
pub struct NavPlace<T> {
    /// What tells it from the others.
    pub key: T,
    /// Its name.
    pub name: String,
    /// Its picture.
    pub icon: Symbol,
    /// What waits there unread.
    pub unread: usize,
}

impl<T> NavPlace<T> {
    /// The place `key` stands for.
    pub fn new(key: T, name: impl Into<String>, icon: Symbol) -> Self {
        Self {
            key,
            name: name.into(),
            icon,
            unread: 0,
        }
    }

    /// What waits there unread.
    pub fn unread(mut self, unread: usize) -> Self {
        self.unread = unread;
        self
    }
}

/// # nav_rail
///
/// The places of a program of pages, down its left side: three to nine.
///
/// ## Parameters
///
/// - `places` — where one can go.
/// - `at` — where one is.
/// - `on_go` — goes somewhere.
/// - `modifier` — layout around it.
/// - `last` — Preferences, alone at the foot.
/// - `top` — the program's mark or a “new” button, over them.
#[compost]
pub fn nav_rail<T: Clone + PartialEq + 'static>(
    places: Vec<NavPlace<T>>,
    at: T,
    on_go: CallbackWith<T>,
    modifier: Option<Modifier>,
    last: Option<NavPlace<T>>,
    top: Option<RenderSlot>,
) {
    let stands = modifier
        .unwrap_or_default()
        .width(Dp(88.0))
        .fill_max_height()
        .padding_symmetric(Dp::ZERO, Dp(12.0));
    column()
        .modifier(choice_group(stands, Role::TabList))
        .item_spacing(Dp(12.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            if let Some(top) = top {
                top.render();
            }
            for (index, place) in places.iter().enumerate() {
                key(index, || {
                    destination(place.clone(), place.key == at, on_go);
                });
            }
            if let Some(last) = &last {
                spacer().modifier(Modifier::new().weight(1.0));
                destination(last.clone(), last.key == at, on_go);
            }
        });
}

/// # nav_bar
///
/// A [`nav_rail`] on a phone: the first four places, along the foot.
///
/// ## Parameters
///
/// - `places` — where one can go.
/// - `at` — where one is.
/// - `on_go` — goes somewhere.
/// - `modifier` — layout around it.
#[compost]
pub fn nav_bar<T: Clone + PartialEq + 'static>(
    places: Vec<NavPlace<T>>,
    at: T,
    on_go: CallbackWith<T>,
    modifier: Option<Modifier>,
) {
    let stands = modifier
        .unwrap_or_default()
        .fill_max_width()
        .height(Dp(80.0))
        .background(Ditto::colors().surface_container);
    row()
        .modifier(choice_group(stands, Role::TabList))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            for (index, place) in places.iter().take(4).enumerate() {
                key(index, || {
                    let (place, on) = (place.clone(), place.key == at);
                    boxed()
                        .modifier(Modifier::new().weight(1.0))
                        .alignment(Alignment::Center)
                        .children(move || {
                            destination(place.clone(), on, on_go);
                        });
                });
            }
        });
}

/// # nav_pages
///
/// A program of pages whole: its [`nav_rail`], or its [`nav_bar`] where the window is under 600 wide, and the page of
/// the place it is at. Ctrl 1 to 9 go to them.
///
/// ## Parameters
///
/// - `places` — where one can go.
/// - `at` — where one is.
/// - `on_go` — goes somewhere.
/// - `page` — draws a place, which keeps its scroll and what was chosen there while another shows.
/// - `modifier` — layout around it.
/// - `last` — Preferences, alone at the foot.
/// - `top` — the program's mark or a “new” button, over the places.
#[compost]
pub fn nav_pages<T: Clone + PartialEq + std::hash::Hash + 'static>(
    places: Vec<NavPlace<T>>,
    at: T,
    on_go: CallbackWith<T>,
    page: RenderSlotWith<T>,
    modifier: Option<Modifier>,
    last: Option<NavPlace<T>>,
    top: Option<RenderSlot>,
) {
    let goes: Vec<T> = places.iter().map(|place| place.key.clone()).collect();
    let keyed = on_keys_first(
        modifier.unwrap_or_default().fill_max_size(),
        move |stroke| {
            if !stroke.down() || !stroke.command() || stroke.shift() || stroke.alt() {
                return false;
            }
            let place = place_key(stroke).and_then(|at| goes.get(at));
            if let Some(place) = place {
                on_go.call(place.clone());
            }
            place.is_some()
        },
    );
    let visited = remember(Vec::new);
    box_with_constraints(move |given: Constraint| {
        let narrow = given.width.max.is_some_and(|most| Dp::from(most).0 < 600.0);
        let (places, at, last) = (places.clone(), at.clone(), last.clone());
        if narrow {
            column().children(move || {
                kept_page(at.clone(), page, visited)
                    .modifier(Modifier::new().weight(1.0).fill_max_width());
                nav_bar(places.clone(), at.clone(), on_go);
            });
        } else {
            row().children(move || {
                nav_rail(places.clone(), at.clone(), on_go)
                    .last_optional(last.clone())
                    .top_shared(top.unwrap_or_else(RenderSlot::empty));
                kept_page(at.clone(), page, visited)
                    .modifier(Modifier::new().weight(1.0).fill_max_height());
            });
        }
    })
    .modifier(keyed);
}

/// The page of the place it is `at`, those `visited` before standing by unseen.
#[compost]
fn kept_page<T: Clone + PartialEq + std::hash::Hash + 'static>(
    at: T,
    page: RenderSlotWith<T>,
    visited: State<Vec<T>>,
    modifier: Option<Modifier>,
) {
    if !visited.with(|visited| visited.contains(&at)) {
        visited.with_mut(|visited| visited.push(at.clone()));
    }
    let pages = visited.get();
    let shown = pages.iter().position(|one| *one == at).unwrap_or(0);
    layout(Shown(shown))
        .modifier(modifier.unwrap_or_default())
        .child(move || {
            for one in &pages {
                key(one.clone(), || {
                    let one = one.clone();
                    boxed().children(move || page.render(one.clone()));
                });
            }
        });
}

/// One of its children, in all the room there is.
#[derive(Clone, Copy, PartialEq)]
struct Shown(usize);

impl LayoutPolicy for Shown {
    fn measure(&self, scope: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
        let given = *scope.parent_constraint().as_ref();
        let child = scope.children()[self.0];
        let size = child.measure(scope, &given)?.size();
        let mut result = LayoutResult::new(size);
        result.place_child(child, PxPosition::ZERO);
        Ok(result)
    }
}

/// Which place a key goes to with Ctrl: 1 the first, and 9 the ninth.
pub(crate) fn place_key(stroke: &Stroke<'_>) -> Option<usize> {
    let PhysicalKey::Code(code) = stroke.event().physical_key else {
        return None;
    };
    [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
    ]
    .iter()
    .position(|&one| one == code)
}

#[compost]
fn destination<T: Clone + PartialEq + 'static>(
    place: NavPlace<T>,
    on: bool,
    on_go: CallbackWith<T>,
) {
    let source = remember(InteractionState::new);
    let focus = remember(FocusRequester::new).get();
    let goes = place.key.clone();
    // Pressed anywhere, but only its mark answers.
    let stands = Modifier::new()
        .width(Dp(84.0))
        .hover_cursor_icon(CursorIcon::Pointer)
        .selectable(SelectableArgs {
            selected: on,
            on_click: Callback::new(move || on_go.call(goes.clone())),
            role: Some(Role::Tab),
            interaction_state: Some(source),
            focus_requester: Some(focus),
            ..SelectableArgs::default()
        });
    column()
        .modifier(stands)
        .item_spacing(Dp(4.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            let colors = Ditto::colors();
            let shape = rounded(Dp(12.0));
            let (ink, ground) = if on {
                (colors.on_primary_container, colors.primary_container)
            } else {
                (colors.on_surface_variant, Color::TRANSPARENT)
            };
            let place = place.clone();
            let name = place.name.clone();
            boxed()
                .modifier(Modifier::new().size(Dp(56.0), Dp(32.0)))
                .alignment(Alignment::Center)
                .children(move || {
                    let mark = focus_ring(Modifier::new().match_parent_size(), shape, focus)
                        .clip_shape(shape)
                        .background(ground);
                    spacer().modifier(state_layer(mark, source));
                    icon(place.icon).size(Dp(20.0)).tint(ink);
                    if place.unread > 0 {
                        count_badge(place.unread).modifier(
                            Modifier::new()
                                .align(Alignment::TopCenter)
                                .offset(Dp(12.0), Dp(-3.0)),
                        );
                    }
                });
            let mut style = Ditto::types().small;
            style.font_weight = MEDIUM;
            text(name).style(style).color(colors.on_surface_variant);
        });
}
