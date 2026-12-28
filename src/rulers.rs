//! What a page is measured by.

use std::rc::Rc;

use compost_components::{
    boxed::box_with_constraints,
    canvas::{CanvasPaint, DrawScope, MeasuredText, TextMeasurer, canvas},
};
use compost_foundation::pointer_gestures::{TapHandlers, detect_double_tap_gestures};
use compost_ui::{
    AxisConstraint, Constraint, FloatRect, PxPosition, modifier::CursorModifierExt as _,
    winit::window::CursorIcon,
};

use crate::{
    DittoColors, Escapes, Key, Measure, MenuItem, carry::carries, context_menu, kit::*,
    on_model_field, theme::SEMI_BOLD, written_number,
};

/// A line across the page at a place of a ruler.
#[derive(Clone, Debug, PartialEq)]
pub struct Guide {
    /// What tells it from the others.
    pub key: Key,
    /// Whether it stands upright, and is measured along the top.
    pub upright: bool,
    /// Where it is, in the rulers' unit.
    pub at: f64,
}

impl Guide {
    /// A line at `at`.
    pub fn new(key: impl Into<Key>, upright: bool, at: f64) -> Self {
        Self {
            key: key.into(),
            upright,
            at,
        }
    }
}

/// What becomes of guides, each one undo step.
pub trait GuideActions {
    /// Dragged out of a ruler.
    fn on_add(&self, upright: bool, at: f64);

    /// Moved to another place.
    fn on_move(&self, guide: &Guide, to: f64);

    /// Dragged back into its ruler.
    fn on_remove(&self, guide: &Guide);
}

impl PartialEq for dyn GuideActions {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::addr_eq(self, other)
    }
}

/// # rulers
///
/// Rulers along the top of a page's view and beside the page's left edge, straight on it with no ground of their own. They
/// measure in units of `per_unit` pixels from 0,0 at `origin`, a place of the view and the page's own corner, so that they
/// move with the page. Where the page's left edge is out of sight that ruler stays at the view's.
///
/// They lie over the whole view, and take presses only on themselves and on their `guides`.
///
/// ## Parameters
///
/// - `origin` — where the page's 0,0 is in the view, in pixels.
/// - `per_unit` — how many pixels a unit is long.
/// - `unit` — what they measure in.
/// - `modifier` — layout around them.
/// - `chosen` — what is chosen, in units: it has its ends on them.
/// - `pointer` — where the pointer is in the view, read as they are drawn.
/// - `guides` — the lines across the page.
/// - `on_guides` — what becomes of the guides; without it none are dragged out.
/// - `units` — what a right press offers to measure in.
/// - `on_unit` — takes the unit pressed there.
/// - `clear` — what panels take of the view: they stop there.
/// - `depth` — how deep the top one is: from 18, where the numbers stand beside the ticks, to 36, which it is unless said
///   otherwise.
#[compost]
pub fn rulers(
    origin: PxPosition,
    per_unit: f32,
    unit: Measure,
    modifier: Option<Modifier>,
    chosen: Option<FloatRect>,
    pointer: Option<CallbackWith<(), Option<PxPosition>>>,
    guides: Option<Vec<Guide>>,
    on_guides: Option<Rc<dyn GuideActions>>,
    units: Option<Vec<Measure>>,
    on_unit: Option<CallbackWith<Measure>>,
    clear: Option<Padding>,
    depth: Option<Dp>,
) {
    let (guides, units) = (guides.unwrap_or_default(), units.unwrap_or_default());
    let clear = clear.unwrap_or(Padding::all(Dp::ZERO));
    let depth = depth.unwrap_or(Dp(36.0));
    let carried = remember(|| None::<CarriedGuide>);
    let typed = remember(|| None::<Key>);
    let stands = modifier
        .unwrap_or_default()
        .fill_max_size()
        .padding(clear)
        .clip_to_bounds();
    box_with_constraints(move |constraints: Constraint| {
        let inset = PxPosition::from_f32_xy(clear.left.to_pixels_f32(), clear.top.to_pixels_f32());
        let most = |axis: AxisConstraint| axis.max.unwrap_or(axis.min).to_f32();
        let room = [most(constraints.width), most(constraints.height)];
        let wide = BESIDE.to_px().to_f32();
        let edge = origin.x - inset.x;
        // Its ticks end so far from the page, or it stays at the edge of the view.
        let left = if edge < 0.0 || edge > room[0] {
            0.0
        } else {
            (edge - Dp(16.0).to_pixels_f32() - wide).round().max(0.0)
        };
        let scale = Scale {
            origin: origin - inset,
            per_unit,
            depth: depth.to_pixels_f32(),
            left,
            wide,
        };
        lines(guides.clone(), scale).carried_optional(carried.get());
        if let Some(on_guides) = &on_guides {
            for guide in &guides {
                let (own, guide, on_guides) = (guide.key.clone(), guide.clone(), on_guides.clone());
                key(own.clone(), || {
                    let held = guide.clone();
                    let on_drop = move |end: PxPosition| {
                        if scale.on_ruler(held.upright, end) {
                            on_guides.on_remove(&held);
                        } else {
                            on_guides.on_move(&held, scale.value(held.upright, end));
                        }
                    };
                    let on_open = move || typed.set(Some(own.clone()));
                    guide_grip(guide, scale, move |to| carried.set(to), on_drop, on_open);
                });
            }
        }
        for across in [true, false] {
            let stands = if across {
                Modifier::new().fill_max_width().height(depth)
            } else {
                Modifier::new()
                    .offset(Dp::from_pixels_f32(left), Dp::ZERO)
                    .padding(Padding::new(Dp::ZERO, depth, Dp::ZERO, Dp::ZERO))
                    .fill_max_height()
                    .width(BESIDE)
            };
            let (units, on_guides) = (units.clone(), on_guides.clone());
            // A guide dragged down out of the top one lies level; one out of the left one is upright.
            key(across, || {
                ruler(
                    across,
                    scale,
                    unit.clone(),
                    move || pointer.and_then(|at| at.call(())).map(|at| at - inset),
                    units,
                    move |to| {
                        if let Some(on_unit) = on_unit {
                            on_unit.call(to);
                        }
                    },
                    stands,
                    room,
                    move |to| carried.set(to),
                )
                .chosen_optional(chosen)
                .on_guides_optional(on_guides);
            });
        }
        let open = (guides.iter()).find(|guide| typed.with(|key| key.as_ref() == Some(&guide.key)));
        if let (Some(open), Some(on_guides)) = (open.cloned(), on_guides.clone()) {
            let at = scale.pixel(open.upright, open.at).round();
            let (x, y) = if open.upright {
                (at, scale.depth.round())
            } else {
                (left + wide, at)
            };
            let [x, y] = [x, y].map(|edge| Dp::from_pixels_f32(edge) + Dp(24.0));
            let unit = unit.clone();
            boxed()
                .modifier(Modifier::new().offset(x, y))
                .children(move || {
                    let (held, on_guides) = (open.clone(), on_guides.clone());
                    on_model_field(
                        open.at,
                        move |to| on_guides.on_move(&held, to),
                        Ditto::words().guide(),
                    )
                    .unit(unit.clone())
                    .on_apply(move || typed.set(None))
                    .focused(true);
                });
        }
    })
    .modifier(stands);
}

/// A guide in the pointer's hand: a new one where it has no `guide`.
#[derive(Clone, PartialEq)]
struct CarriedGuide {
    upright: bool,
    /// A place of the view.
    at: PxPosition,
    guide: Option<Guide>,
}

/// How wide the ruler beside the page is: its longest ticks, and before them its numbers.
const BESIDE: Dp = Dp(56.0);

/// Where the page is under the rulers: the top one `depth` deep, the other `wide` from `left` on.
#[derive(Clone, Copy, PartialEq)]
struct Scale {
    origin: PxPosition,
    per_unit: f32,
    depth: f32,
    left: f32,
    wide: f32,
}

impl Scale {
    fn zero(self, across: bool) -> f32 {
        if across { self.origin.x } else { self.origin.y }
    }

    fn pixel(self, across: bool, value: f64) -> f32 {
        self.zero(across) + (value * f64::from(self.per_unit)) as f32
    }

    /// The value under `at`, to the finest round step that a pixel can tell.
    fn value(self, across: bool, at: PxPosition) -> f64 {
        let step = number_step(self.per_unit, 1.0);
        let along = if across { at.x } else { at.y } - self.zero(across);
        let steps = (f64::from(along / self.per_unit) / step + 0.5).floor();
        // Divided rather than multiplied by a fraction, so that 0.3 is no 0.30000000000000004.
        if step >= 1.0 {
            steps * step
        } else {
            steps / (1.0 / step).round()
        }
    }

    /// Whether a guide dropped `at` is back in its ruler, or past it.
    fn on_ruler(self, across: bool, at: PxPosition) -> bool {
        if across {
            at.x < self.left + self.wide
        } else {
            at.y < self.depth
        }
    }

    /// Where the guides begin that run along the other way.
    fn start(self, upright: bool) -> f32 {
        if upright {
            self.depth
        } else {
            self.left + self.wide
        }
    }
}

#[compost]
fn lines(guides: Vec<Guide>, carried: Option<CarriedGuide>, scale: Scale) {
    let color = Ditto::colors().constructing;
    let draws = move |scope: DrawScope| {
        let line = |upright: bool, at: f32| {
            let on = at.floor() + 0.5;
            let [wide, tall] = [scope.width, scope.height];
            let (from, to) = if upright {
                ([on, scale.start(true)], [on, tall])
            } else {
                ([scale.start(false), on], [wide, on])
            };
            scope.draw_line(from, to, CanvasPaint::stroke(color, 1.0));
        };
        let held = carried.as_ref().and_then(|carried| carried.guide.as_ref());
        for guide in &guides {
            if held.is_none_or(|held| held.key != guide.key) {
                line(guide.upright, scale.pixel(guide.upright, guide.at));
            }
        }
        if let Some(carried) = &carried
            && !scale.on_ruler(carried.upright, carried.at)
        {
            let value = scale.value(carried.upright, carried.at);
            line(carried.upright, scale.pixel(carried.upright, value));
        }
    };
    canvas(draws).modifier(Modifier::new().fill_max_size());
}

/// What a guide is held by: 7 wide, all along it.
#[compost]
fn guide_grip(
    guide: Guide,
    scale: Scale,
    on_carry: CallbackWith<Option<CarriedGuide>>,
    on_drop: CallbackWith<PxPosition>,
    on_open: Callback,
) {
    let escapes = Escapes::current();
    let now = latest((guide.clone(), scale));
    let half = Dp(3.5).to_pixels_f32();
    let at = Dp::from_pixels_f32((scale.pixel(guide.upright, guide.at) - half).round());
    let start = Dp::from_pixels_f32(scale.start(guide.upright).round());
    let stands = if guide.upright {
        Modifier::new()
            .offset(at, start)
            .width(Dp(7.0))
            .fill_max_height()
            .hover_cursor_icon(CursorIcon::EwResize)
    } else {
        Modifier::new()
            .offset(start, at)
            .height(Dp(7.0))
            .fill_max_width()
            .hover_cursor_icon(CursorIcon::NsResize)
    };
    let on_double_tap = CallbackWith::new(move |_: PxPosition| on_open.call());
    let hears = stands
        .pointer_input_once(move |mut scope| async move {
            let taps = TapHandlers {
                on_double_tap: Some(on_double_tap),
                ..TapHandlers::default()
            };
            detect_double_tap_gestures(&mut scope, taps).await;
        })
        .pointer_input_once(move |scope| {
            let end = Rc::new(std::cell::Cell::new(PxPosition::ZERO));
            let to = end.clone();
            let on_move = move |by: PxPosition, _: PxPosition| {
                let (held, seen) = now.get();
                let from = seen.pixel(held.upright, held.at);
                to.set(if held.upright {
                    PxPosition::from_f32_xy(from + by.x, 0.0)
                } else {
                    PxPosition::from_f32_xy(0.0, from + by.y)
                });
                on_carry.call(Some(CarriedGuide {
                    upright: held.upright,
                    at: to.get(),
                    guide: Some(held),
                }));
            };
            let on_end = move |kept: bool| {
                if kept {
                    on_drop.call(end.get());
                }
                on_carry.call(None);
            };
            carries(scope, escapes.clone(), true, false, on_move, on_end)
        });
    boxed().modifier(hears);
}

#[compost]
fn ruler(
    across: bool,
    scale: Scale,
    unit: Measure,
    pointer: CallbackWith<(), Option<PxPosition>>,
    units: Vec<Measure>,
    on_unit: CallbackWith<Measure>,
    modifier: Modifier,
    room: [f32; 2],
    on_carry: CallbackWith<Option<CarriedGuide>>,
    chosen: Option<FloatRect>,
    on_guides: Option<Rc<dyn GuideActions>>,
) {
    let colors = Ditto::colors();
    let measurer = remember(|| Rc::new(TextMeasurer::default()));
    let style = Ditto::types().caption;
    let escapes = Escapes::current();
    let seen = latest(scale);
    let guides = latest(on_guides.clone());
    let ends = chosen.map(|chosen| {
        let (from, wide) = if across {
            (chosen.x, chosen.width)
        } else {
            (chosen.y, chosen.height)
        };
        (f64::from(from), f64::from(from + wide))
    });
    let stands = Modifier::new().fill_max_size();
    // The one beside the page starts so far into the view.
    let stands = if on_guides.is_none() {
        stands
    } else {
        stands.pointer_input(across, move |scope| {
            let end = Rc::new(std::cell::Cell::new(PxPosition::ZERO));
            let to = end.clone();
            let on_move = move |by: PxPosition, press: PxPosition| {
                let seen = seen.get();
                let start = if across {
                    PxPosition::ZERO
                } else {
                    PxPosition::from_f32_xy(seen.left, seen.depth)
                };
                to.set(press + by + start);
                on_carry.call(Some(CarriedGuide {
                    upright: !across,
                    at: to.get(),
                    guide: None,
                }));
            };
            let on_end = move |kept: bool| {
                let (scale, end) = (seen.get(), end.get());
                if kept
                    && !scale.on_ruler(!across, end)
                    && let Some(guides) = guides.get()
                {
                    guides.on_add(!across, scale.value(!across, end));
                }
                on_carry.call(None);
            };
            carries(scope, escapes.clone(), false, false, on_move, on_end)
        })
    };
    let length = if across { room[0] } else { room[1] };
    let marks = {
        let start = scale.origin;
        let places = [start.x, start.y, scale.per_unit, scale.depth, length].map(f32::to_bits);
        let ends_as = ends.map(|(from, to)| [from, to].map(f64::to_bits));
        remember_with_key((places, ends_as, style.font_size.0.to_bits()), || {
            let measurer = measurer.get();
            Rc::new(Marks::new(across, scale, ends, length, &measurer, style))
        })
        .get()
    };
    let entries = move || {
        (units.iter())
            .map(|one| {
                let to = one.clone();
                MenuItem::new(one.symbol(), move || on_unit.call(to.clone()))
                    .checked(one.symbol() == unit.symbol())
                    .into()
            })
            .collect::<Vec<_>>()
    };
    context_menu(entries, move || {
        let marks = marks.clone();
        boxed().modifier(
            stands
                .clone()
                .clip_to_bounds()
                .draw_behind(move |scope: DrawScope| {
                    let at = pointer.call(());
                    marks.draw(&scope, &colors, at);
                }),
        );
    })
    .modifier(modifier);
}

/// A ruler's ticks and numbers, which stand upright on both.
struct Marks {
    across: bool,
    scale: Scale,
    /// How far into the view it begins.
    from: f32,
    ends: Option<(f64, f64)>,
    small: bool,
    step: f64,
    parts: i64,
    pill: f32,
    pills: Vec<(f64, Rc<MeasuredText>)>,
    first: i64,
    last: i64,
    numbers: Vec<(f64, Rc<MeasuredText>)>,
}

impl Marks {
    fn new(
        across: bool,
        scale: Scale,
        ends: Option<(f64, f64)>,
        length: f32,
        measurer: &TextMeasurer,
        style: TextStyle,
    ) -> Self {
        let step = number_step(scale.per_unit, Dp(40.0).to_pixels_f32());
        let parts = parts_of(step);
        let strong = TextStyle {
            font_weight: SEMI_BOLD,
            ..style
        };
        let places = match ends {
            None => Vec::new(),
            Some((from, to)) if (to - from).abs() * f64::from(scale.per_unit) < 1.0 => vec![from],
            Some((from, to)) => vec![from, to],
        };
        let pills = (places.into_iter())
            .map(|at| {
                let words = written_number(at, decimals(step) + 1);
                (at, measurer.measure_style(&words, strong))
            })
            .collect();
        let zero = scale.zero(across);
        let from = if across { 0.0 } else { scale.depth };
        let ticks = |at: f32| f64::from((at - zero) / scale.per_unit) / step * parts as f64;
        let mut marks = Self {
            across,
            scale,
            from,
            ends,
            small: scale.depth < Dp(30.0).to_pixels_f32(),
            step,
            parts,
            pill: Dp(36.0).to_pixels_f32(),
            pills,
            first: ticks(from).floor() as i64,
            last: ticks(length).ceil() as i64,
            numbers: Vec::new(),
        };
        marks.numbers = (marks.first..=marks.last)
            .filter(|tick| tick % parts == 0)
            .map(|tick| {
                let value = (tick / parts) as f64 * step;
                let words = written_number(value, decimals(step));
                (value, measurer.measure_style(&words, style))
            })
            // One that would touch a pill is left out.
            .filter(|(value, text)| {
                !marks.pills.iter().any(|(at, _)| {
                    let apart = (marks.along(*at) - marks.along(*value)).abs();
                    let least = if across {
                        (marks.pill + width(text)) / 2.0 + 4.0
                    } else {
                        Dp(18.0).to_pixels_f32() / 2.0 + height(text) / 2.0
                    };
                    !marks.small && apart < least
                })
            })
            .collect();
        marks
    }

    fn along(&self, value: f64) -> f32 {
        self.scale.pixel(self.across, value) - self.from
    }

    fn draw(&self, scope: &DrawScope, colors: &DittoColors, pointer: Option<PxPosition>) {
        let px = |dp: f64| Dp(dp).to_pixels_f32();
        let across = self.across;
        // Where the ticks end, and beside the page where they begin.
        let foot = if across {
            self.scale.depth - px(2.0)
        } else {
            self.scale.wide
        };
        let head = foot - px(12.0);
        let middle = px(11.0);
        // A place along the ruler and one toward the page, as a place of the drawing.
        let place = |along: f32, toward: f32| {
            if across {
                [along, toward]
            } else {
                [toward, along]
            }
        };
        if let Some((from, to)) = self.ends {
            let (a, b) = (self.along(from), self.along(to));
            scope.draw_rect(
                place(a.min(b), foot - px(10.0)),
                place((b - a).abs(), px(10.0)),
                colors.primary.with_alpha(0.28),
            );
        }
        for tick in self.first..=self.last {
            let on = (self.along(tick as f64 * self.step / self.parts as f64)).floor() + 0.5;
            let tall = px(if tick % self.parts == 0 { 12.0 } else { 6.0 });
            let line = CanvasPaint::stroke(colors.outline, 1.0);
            scope.draw_line(place(on, foot - tall), place(on, foot), line);
        }
        for (value, text) in &self.numbers {
            let along = self.along(*value);
            let at = if !across {
                [head - px(6.0) - width(text), along - height(text) / 2.0]
            } else if self.small {
                [along + px(3.0), 0.0]
            } else {
                [along - width(text) / 2.0, middle - height(text) / 2.0]
            };
            scope.draw_text(text, at, colors.on_surface_variant);
        }
        if !self.small {
            for (value, text) in &self.pills {
                let along = self.along(*value);
                let wide = self.pill.max(width(text) + px(12.0));
                let high = px(18.0);
                let [x, y] = if across {
                    [along - self.pill / 2.0 + wide / 2.0, middle]
                } else {
                    [head - px(2.0) - wide / 2.0, along]
                };
                let corner = [x - wide / 2.0, y - high / 2.0];
                scope.draw_round_rect(corner, [wide, high], high / 2.0, colors.primary);
                let at = [x - width(text) / 2.0, y - height(text) / 2.0];
                scope.draw_text(text, at, colors.on_primary);
            }
        }
        if let Some(pointer) = pointer {
            let on = if across {
                pointer.x
            } else {
                pointer.y - self.from
            };
            let line = CanvasPaint::stroke(colors.primary, 1.0);
            scope.draw_line(place(on, 0.0), place(on, foot), line);
        }
    }
}

pub(crate) fn width(text: &MeasuredText) -> f32 {
    text.metrics().size[0] as f32
}

pub(crate) fn height(text: &MeasuredText) -> f32 {
    text.metrics().size[1] as f32
}

/// The finest of 1, 2 and 5 times a power of ten that stands `least` pixels apart.
pub(crate) fn number_step(per_unit: f32, least: f32) -> f64 {
    let apart = f64::from(least) / f64::from(per_unit);
    let ten = 10_f64.powi(apart.log10().floor() as i32);
    let times = [1.0, 2.0, 5.0]
        .into_iter()
        .find(|times| times * ten >= apart * (1.0 - 1e-6));
    times.unwrap_or(10.0) * ten
}

/// How many ticks from one number to the next: whole ones, so 2 goes by halves.
pub(crate) fn parts_of(step: f64) -> i64 {
    let first = (step.to_string().chars()).find(|sign| ('1'..='9').contains(sign));
    if first == Some('2') { 4 } else { 5 }
}

fn decimals(step: f64) -> usize {
    if step >= 1.0 {
        0
    } else {
        (-step.log10() - 1e-9).ceil() as usize
    }
}
