//! Docked places beside each other.

use std::time::Duration;

use compost_components::boxed::box_with_constraints;
use compost_ui::{
    AxisConstraint, ComputedData, Constraint, LayoutPolicy, LayoutResult, MeasurementError, Px,
    PxPosition,
    layout::{MeasureScope, layout},
    modifier::{CursorModifierExt as _, FocusModifierExt as _},
    winit::window::CursorIcon,
};

use crate::{
    drags::{Dragging, Presses, Step, on_drag},
    kit::*,
};

/// How long the pointer rests on an edge before it lights, so that crossing it lights nothing.
const RESTS: Duration = Duration::from_millis(150);

/// What a [`splitter`] tells of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pull {
    /// It was taken hold of.
    Begins,
    /// It went this far from where it was.
    By(Dp),
}

/// # splitter
///
/// The edge between two docked places: 2 of ground, 8 that take the pointer, lit once the pointer rests on it and while
/// it is dragged. The arrows move it 8. A [`split`] keeps the sizes too, and is what most places want.
///
/// Lay it out after both sides, so that its 8 take the pointer over either.
///
/// ## Parameters
///
/// - `vertical` — whether the line runs down, between things beside each other.
/// - `on_pull` — hears how far it went, from where it was taken hold of.
/// - `on_reset` — a double press.
/// - `modifier` — layout around it.
#[compost]
pub fn splitter(
    vertical: bool,
    on_pull: CallbackWith<Pull>,
    on_reset: Callback,
    modifier: Option<Modifier>,
) {
    let source = remember(InteractionState::new);
    let focus = remember(FocusRequester::new).get();
    let held = remember(|| None::<f32>);
    let rested = remember(|| false);
    let hovered = source.with(InteractionState::is_hovered);
    launch(hovered, async move {
        if hovered {
            delay(RESTS).await;
        }
        rested.set_if_changed(hovered);
    });
    let presses = Presses::remember();
    let hears = CallbackWith::new(move |now: Dragging| {
        let went = if vertical { now.by[0] } else { now.by[1] };
        match now.step {
            Step::Down if presses.twice() => on_reset.call(),
            Step::Down => {
                held.set(Some(0.0));
                on_pull.call(Pull::Begins);
            }
            Step::Move => {
                if let Some(by) = held.get() {
                    presses.forget();
                    held.set(Some(by + went));
                    on_pull.call(Pull::By(Dp::from_pixels_f32(by + went)));
                }
            }
            Step::Up | Step::Lost => held.set(None),
        }
        true
    });
    let colors = Ditto::colors();
    let lit = held.get().is_some() || rested.get() || focus.is_focused();
    let under = modifier.unwrap_or_default();
    let (thin, thick) = (Dp(2.0), Dp(8.0));
    let (line, takes, cursor) = if vertical {
        (
            under.width(thin).fill_max_height(),
            Modifier::new().required_width(thick).fill_max_height(),
            CursorIcon::EwResize,
        )
    } else {
        (
            under.height(thin).fill_max_width(),
            Modifier::new().required_height(thick).fill_max_width(),
            CursorIcon::NsResize,
        )
    };
    boxed()
        .modifier(line.background(if lit { colors.primary } else { colors.surface }))
        .alignment(Alignment::Center)
        .children(move || {
            let hovers = takes
                .clone()
                .hover_cursor_icon(cursor)
                .hoverable(source, true);
            let keyed = on_keys(hovers.focus_requester(focus), move |stroke| {
                let by = match (stroke.named(), vertical) {
                    (Some(NamedKey::ArrowLeft), true) | (Some(NamedKey::ArrowUp), false) => -8.0,
                    (Some(NamedKey::ArrowRight), true) | (Some(NamedKey::ArrowDown), false) => 8.0,
                    _ => return false,
                };
                if stroke.down() {
                    on_pull.call(Pull::Begins);
                    on_pull.call(Pull::By(Dp(by)));
                }
                true
            });
            spacer().modifier(on_drag(keyed.focusable(), hears, None));
        });
}

/// How large the sized side of a [`split`] is.
#[derive(Clone, Copy, PartialEq)]
pub struct SplitPlace {
    start: f64,
    share: bool,
    size: State<f64>,
    folded: State<bool>,
}

impl SplitPlace {
    /// `start` in dp, as a panel beside the work, or what the program `saved`.
    pub fn remember(start: Dp, saved: Option<&str>) -> Self {
        Self::kept(start.0, false, saved)
    }

    /// `start` as a share of the whole, 0 to 1, as split editors are, or what the program `saved`.
    pub fn remember_share(start: f64, saved: Option<&str>) -> Self {
        Self::kept(start, true, saved)
    }

    fn kept(start: f64, share: bool, saved: Option<&str>) -> Self {
        let size = saved.and_then(|saved| saved.split('|').next()?.parse().ok());
        Self {
            start,
            share,
            size: remember(|| size.unwrap_or(start)),
            folded: remember(|| saved.is_some_and(|saved| saved.ends_with("|folded"))),
        }
    }

    /// Whether the sized side is folded away.
    pub fn folded(self) -> bool {
        self.folded.get()
    }

    /// Folds it away, or back.
    pub fn fold(self, folded: bool) {
        self.folded.set_if_changed(folded);
    }

    /// What a program keeps, and gives back.
    pub fn saved(self) -> String {
        let folded = if self.folded() { "|folded" } else { "" };
        format!("{}{folded}", self.size.get())
    }

    fn reset(self) {
        self.size.set_if_changed(self.start);
        self.fold(false);
    }
}

/// # split
///
/// Two docked sides with a [`splitter`] between them; neither gets smaller than its least.
///
/// Dragged below half of that, the sized side folds away, and the edge stays to pull it back.
///
/// ## Parameters
///
/// - `place` — sizes the first; the second has the rest.
/// - `first`, `second` — the sides.
/// - `modifier` — layout around them.
/// - `vertical` — whether the line between them runs down, as it does unless said otherwise; else one is over the other.
/// - `least` — the least of the sized side, 220 dp unless said otherwise.
/// - `least_other` — the least of the other, 220 dp unless said otherwise.
/// - `sizes_second` — whether the second is the sized one.
/// - `folds` — whether the sized side can fold away.
#[compost]
pub fn split(
    place: SplitPlace,
    first: RenderSlot,
    second: RenderSlot,
    modifier: Option<Modifier>,
    vertical: Option<bool>,
    least: Option<Dp>,
    least_other: Option<Dp>,
    sizes_second: Option<bool>,
    folds: Option<bool>,
) {
    let vertical = vertical.unwrap_or(true);
    let sizes_second = sizes_second.unwrap_or(false);
    let folds = folds.unwrap_or(true);
    let least = least.unwrap_or(Dp(220.0)).0;
    let least_other = least_other.unwrap_or(Dp(220.0)).0;
    let from = remember(|| 0.0_f64);
    box_with_constraints(move |given: Constraint| {
        let along = if vertical { given.width } else { given.height };
        let room = along.max.map_or(0.0, |most| Dp::from(most).0) - 2.0;
        let most = (room - least_other).max(0.0);
        let low = least.min(most);
        let wished = if place.share {
            room * place.size.get()
        } else {
            place.size.get()
        };
        let size = wished.clamp(low, most);
        let shows = !place.folded();
        layout(Sides {
            vertical,
            second: sizes_second,
            size: Dp(size),
            folded: !shows,
        })
        .modifier(Modifier::new().fill_max_size())
        .child(move || {
            if sizes_second || shows {
                boxed().children_shared(first);
            } else {
                spacer();
            }
            if !sizes_second || shows {
                boxed().children_shared(second);
            } else {
                spacer();
            }
            splitter(
                vertical,
                move |pull| match pull {
                    Pull::Begins => from.set(if place.folded() { 0.0 } else { size }),
                    Pull::By(by) => {
                        let wanted = from.get() + if sizes_second { -by.0 } else { by.0 };
                        place.fold(folds && wanted < least / 2.0);
                        let kept = wanted.clamp(low, most);
                        if !place.folded() {
                            place
                                .size
                                .set_if_changed(if place.share { kept / room } else { kept });
                        }
                    }
                },
                move || place.reset(),
            );
        });
    })
    .modifier(modifier.unwrap_or_default().fill_max_size());
}

/// The first side, the second and the edge between them, which lies over both.
#[derive(Clone, Copy, PartialEq)]
struct Sides {
    vertical: bool,
    second: bool,
    size: Dp,
    folded: bool,
}

impl LayoutPolicy for Sides {
    fn measure(&self, scope: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
        let given = *scope.parent_constraint().as_ref();
        let most = |along: AxisConstraint| along.max.unwrap_or(along.min);
        let (width, height) = (most(given.width), most(given.height));
        let whole = if self.vertical { width } else { height };
        let children = scope.children();
        let edge = Dp(2.0).to_px();
        let sized = if self.folded {
            Px::ZERO
        } else {
            self.size.to_px()
        };
        let rest = (whole - edge - sized).max(Px::ZERO);
        let [first, second] = if self.second {
            [rest, sized]
        } else {
            [sized, rest]
        };
        let mut result = LayoutResult::new(ComputedData { width, height });
        let places = [(Px::ZERO, first), (first + edge, second), (first, edge)];
        for (child, (at, long)) in children.iter().zip(places) {
            let (long, exact) = (AxisConstraint::exact(long), AxisConstraint::exact);
            let (within, at) = if self.vertical {
                (
                    Constraint::new(long, exact(height)),
                    PxPosition::new(at, Px::ZERO),
                )
            } else {
                (
                    Constraint::new(exact(width), long),
                    PxPosition::new(Px::ZERO, at),
                )
            };
            child.measure(scope, &within)?;
            result.place_child(*child, at);
        }
        Ok(result)
    }
}
