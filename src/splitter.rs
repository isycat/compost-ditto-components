//! Docked places beside each other.

use std::{cell::Cell, time::Duration};

use compost_components::boxed::box_with_constraints;
use compost_ui::{
    Constraint, DownRequirement, PointerEventPass, PressKeyEventType,
    modifier::{CursorModifierExt as _, FocusModifierExt as _},
    time::frame_time,
    winit::window::CursorIcon,
};

use crate::{kit::*, press::DOUBLE_TAP};

/// How long the pointer rests on an edge before it lights, so that crossing it lights nothing.
const RESTS: Duration = Duration::from_millis(150);

/// Lets the edge go, however its drag ends.
struct Ends(State<bool>, Callback);

impl Drop for Ends {
    fn drop(&mut self) {
        self.0.set(false);
        self.1.call();
    }
}

/// # splitter
///
/// The edge between two docked places: the one line they have between them, 8 that take the pointer, lit once the pointer
/// rests on it and while it is dragged. The arrows move it 8. A [`split`] keeps the sizes too, and is what most places want.
///
/// ## Parameters
///
/// - `vertical` — whether the line runs down, between things beside each other.
/// - `on_drag` — hears whether it was just taken hold of, and how far it went from there.
/// - `on_reset` — a double press.
/// - `modifier` — layout around it.
/// - `on_end` — hears that it was let go.
/// - `line` — whether the line is there, as it is unless said otherwise; else 2 of ground.
#[compost]
pub fn splitter(
    vertical: bool,
    on_drag: CallbackWith<(bool, Dp)>,
    on_reset: Callback,
    modifier: Option<Modifier>,
    on_end: Option<Callback>,
    line: Option<bool>,
) {
    let line = line.unwrap_or(true);
    let on_end = on_end.unwrap_or_else(|| Callback::new(|| {}));
    let source = remember(InteractionState::new);
    let focus = remember(FocusRequester::new).get();
    let held = remember(|| false);
    let rested = remember(|| false);
    let hovered = source.with(InteractionState::is_hovered);
    launch(hovered, async move {
        if hovered {
            delay(RESTS).await;
        }
        rested.set_if_changed(hovered);
    });
    let colors = Ditto::colors();
    let lit = held.get() || rested.get() || focus.is_focused();
    let ground = if lit {
        colors.primary
    } else if line {
        colors.outline_variant.with_alpha(0.8)
    } else {
        Color::TRANSPARENT
    };
    // Above both sides, so that its 8 take the pointer over either.
    let above = modifier.unwrap_or_default().z_index(1.0);
    let stands = if vertical {
        above.width(edge_size(line)).fill_max_height()
    } else {
        above.height(edge_size(line)).fill_max_width()
    };
    boxed()
        .modifier(stands.background(colors.surface).background(ground))
        .alignment(Alignment::Center)
        .children(move || {
            let takes = if vertical {
                Modifier::new()
                    .required_width(Dp(8.0))
                    .fill_max_height()
                    .hover_cursor_icon(CursorIcon::EwResize)
            } else {
                Modifier::new()
                    .required_height(Dp(8.0))
                    .fill_max_width()
                    .hover_cursor_icon(CursorIcon::NsResize)
            };
            let hears = takes
                .hoverable(source, true)
                .focus_requester(focus)
                .on_key_event(move |event| {
                    let by =
                        match (event.named(), vertical) {
                            (Some(NamedKey::ArrowLeft), true)
                            | (Some(NamedKey::ArrowUp), false) => Dp(-8.0),
                            (Some(NamedKey::ArrowRight), true)
                            | (Some(NamedKey::ArrowDown), false) => Dp(8.0),
                            _ => return false,
                        };
                    if event.is_key_down() {
                        on_drag.call((true, Dp::ZERO));
                        on_drag.call((false, by));
                        on_end.call();
                    }
                    true
                })
                .focusable()
                .pointer_input(vertical, move |mut scope| async move {
                    let last = Cell::new(None);
                    scope
                        .await_each_gesture(|mut scope| {
                            let last = &last;
                            async move {
                                let (pass, left) =
                                    (PointerEventPass::Main, PressKeyEventType::Left);
                                let wanted = DownRequirement::Unconsumed;
                                let Some(mut down) =
                                    scope.await_first_down(pass, Some(left), wanted).await
                                else {
                                    return;
                                };
                                down.consume();
                                let time = frame_time();
                                if last.get().is_some_and(|last| time - last < DOUBLE_TAP) {
                                    last.set(None);
                                    on_reset.call();
                                    return;
                                }
                                last.set(Some(time));
                                held.set(true);
                                let ends = Ends(held, on_end);
                                on_drag.call((true, Dp::ZERO));
                                let mut by = 0.0;
                                scope
                                    .drag(&down, |change| {
                                        let went = change.position_change;
                                        by += if vertical { went.x } else { went.y };
                                        change.consume();
                                        last.set(None);
                                        on_drag.call((false, Dp::from_pixels_f32(by)));
                                    })
                                    .await;
                                drop(ends);
                            }
                        })
                        .await;
                });
            boxed().modifier(hears);
        });
}

fn edge_size(line: bool) -> Dp {
    Dp(if line { 1.0 } else { 2.0 })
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
/// - `line` — the [`splitter`]'s.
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
    line: Option<bool>,
) {
    let line = line.unwrap_or(true);
    let vertical = vertical.unwrap_or(true);
    let sizes_second = sizes_second.unwrap_or(false);
    let folds = folds.unwrap_or(true);
    let least = least.unwrap_or(Dp(220.0)).0;
    let least_other = least_other.unwrap_or(Dp(220.0)).0;
    box_with_constraints(move |given: Constraint| {
        let along = if vertical { given.width } else { given.height };
        let room = along.max.map_or(f64::INFINITY, |most| Dp::from(most).0) - edge_size(line).0;
        let most = (room - least_other).max(0.0);
        let low = least.min(most);
        let size = if place.share {
            room * place.size.get()
        } else {
            place.size.get()
        };
        let size = size.clamp(low, most);
        let from = remember(|| 0.0_f64);
        let edge = move || {
            splitter(
                vertical,
                move |(begins, by): (bool, Dp)| {
                    if begins {
                        from.set(if place.folded() { 0.0 } else { size });
                        return;
                    }
                    let wanted = from.get() + if sizes_second { -by.0 } else { by.0 };
                    place.fold(folds && wanted < least / 2.0);
                    let kept = wanted.clamp(low, most);
                    if !place.folded() {
                        let size = if place.share { kept / room } else { kept };
                        place.size.set_if_changed(size);
                    }
                },
                move || place.reset(),
            )
            .line(line);
        };
        let sized = move || {
            if vertical {
                Modifier::new().width(Dp(size)).fill_max_height()
            } else {
                Modifier::new().height(Dp(size)).fill_max_width()
            }
        };
        let rest = move || {
            if vertical {
                Modifier::new().weight(1.0).fill_max_height()
            } else {
                Modifier::new().weight(1.0).fill_max_width()
            }
        };
        let shows = !place.folded();
        let sides = move || {
            if sizes_second || shows {
                boxed()
                    .modifier(if sizes_second { rest() } else { sized() })
                    .children_shared(first);
            }
            edge();
            if !sizes_second || shows {
                boxed()
                    .modifier(if sizes_second { sized() } else { rest() })
                    .children_shared(second);
            }
        };
        if vertical {
            row()
                .modifier(Modifier::new().fill_max_size())
                .children(sides);
        } else {
            column()
                .modifier(Modifier::new().fill_max_size())
                .children(sides);
        }
    })
    .modifier(modifier.unwrap_or_default().fill_max_size());
}
