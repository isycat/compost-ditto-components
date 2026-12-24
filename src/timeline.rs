//! Things in time.

use std::{cell::Cell, collections::HashSet, rc::Rc};

use compost_components::canvas::{CanvasPaint, DrawScope, TextMeasurer, canvas};
use compost_ui::{
    CursorEventContent, FloatRect, PointerEvent, PointerEventPass, PointerId, PointerInputScope,
    PressKeyEventType, PxPosition, modifier::FocusModifierExt as _,
};

use crate::{
    DittoColors, Escapes, Key,
    handle_drag::holds,
    handles::length,
    kit::*,
    rulers::{height, number_step, parts_of},
    scroll_column, written_number,
};

/// Something on a track: a moment, or a clip where it goes on to another.
#[derive(Clone, Debug, PartialEq)]
pub struct Moment {
    /// What tells it from the others.
    pub key: Key,
    /// When it is, or begins.
    pub at: f64,
    /// When a clip ends.
    pub to: Option<f64>,
    /// What a clip says.
    pub name: String,
    /// Its colour, where it has one of its own.
    pub color: Option<Color>,
}

impl Moment {
    /// A moment.
    pub fn new(key: impl Into<Key>, at: f64) -> Self {
        Self {
            key: key.into(),
            at,
            to: None,
            name: String::new(),
            color: None,
        }
    }

    /// A clip from here on until `to`.
    pub fn until(self, to: f64) -> Self {
        Self {
            to: Some(to),
            ..self
        }
    }

    /// Says `name` on it.
    pub fn named(self, name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..self
        }
    }

    /// Gives it a colour of its own.
    pub fn colored(self, color: Color) -> Self {
        Self {
            color: Some(color),
            ..self
        }
    }

    fn end(&self) -> f64 {
        self.to.unwrap_or(self.at)
    }
}

/// A row of a [`timeline`].
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    /// What tells it from the others.
    pub key: Key,
    /// What it is called.
    pub name: String,
    /// What is on it.
    pub moments: Vec<Moment>,
}

impl Track {
    /// A track with `moments` on it.
    pub fn new(key: impl Into<Key>, name: impl Into<String>, moments: Vec<Moment>) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
            moments,
        }
    }
}

/// What becomes of a timeline's moments; each but a scrub is one undo step.
pub trait TimelineActions {
    /// The current moment goes `to` here, again and again while the ruler is dragged.
    fn on_scrub(&self, to: f64);

    /// Space: plays from the current moment, and stops there when it is playing.
    fn on_play(&self);

    /// Shift Space: back to the start.
    fn on_start(&self);

    /// These are chosen now.
    fn on_choose(&self, moments: HashSet<Key>);

    /// `moments` go `by` so much later.
    fn on_move(&self, moments: HashSet<Key>, by: f64);

    /// `moments` are spread `by` so many times as far from `from`, where they stay.
    fn on_stretch(&self, moments: HashSet<Key>, from: f64, by: f64);
}

impl PartialEq for dyn TimelineActions {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::addr_eq(self, other)
    }
}

/// Which stretch of time a [`timeline`] shows.
#[derive(Clone, Copy, PartialEq)]
pub struct TimelineLook {
    start: State<f64>,
    per_unit: State<f64>,
    width: State<f32>,
}

impl TimelineLook {
    /// Keeps a look for as long as what calls this stands, at first from `start` and with `per_unit` pixels to a unit,
    /// which is nought until it first shows, when everything is fitted in.
    pub fn remember(start: f64, per_unit: f64) -> Self {
        Self {
            start: remember(|| start),
            per_unit: remember(|| per_unit),
            width: remember(|| 0.0),
        }
    }

    /// When it begins.
    pub fn start(self) -> f64 {
        self.start.get()
    }

    /// Begins at another moment.
    pub fn set_start(self, start: f64) {
        self.start.set_if_changed(start);
    }

    /// How many pixels a unit is long.
    pub fn per_unit(self) -> f64 {
        self.per_unit.get()
    }

    /// Makes a unit this many pixels long.
    pub fn set_per_unit(self, per_unit: f64) {
        self.per_unit.set_if_changed(per_unit);
    }

    /// Shows all of `length`.
    pub fn fit(self, length: f64) {
        let width = self.width.get();
        if width <= 0.0 || length <= 0.0 {
            return;
        }
        self.set_start(0.0);
        self.set_per_unit(f64::from(width) * 0.96 / length);
    }

    /// Nearer or farther by `factor`, the moment under `x` staying there.
    pub fn zoom_at(self, x: f32, factor: f64) {
        let under = self.time_at(x);
        self.set_per_unit(self.per_unit() * factor);
        self.set_start((under - f64::from(x) / self.per_unit()).max(0.0));
    }

    /// The moment under `x`.
    pub fn time_at(self, x: f32) -> f64 {
        self.start() + f64::from(x) / self.per_unit()
    }

    /// Where a moment is.
    pub fn x_of(self, time: f64) -> f32 {
        ((time - self.start()) * self.per_unit()) as f32
    }
}

#[derive(Clone, PartialEq)]
enum Hand {
    Moving {
        moments: HashSet<Key>,
        by: f64,
    },
    Stretching {
        moments: HashSet<Key>,
        from: f64,
        by: f64,
    },
    Boxing(FloatRect),
}

/// # timeline
///
/// Things in time: keys, clips, notes, on tracks under a ruler.
///
/// Dragging the ruler scrubs. A box dragged over the tracks chooses, and the edges of what is chosen stretch it in time.
/// Things hold to the ruler's ticks, to now and to each other within 6; Alt lets go. The wheel with Ctrl zooms at the
/// pointer, with Shift goes along; Home shows everything, Space plays and stops, Shift Space goes back to the start.
///
/// ## Parameters
///
/// - `tracks` — the rows, with what is on them.
/// - `now` — the current moment, read as it is drawn, so that playing builds nothing.
/// - `length` — how long it all is.
/// - `chosen` — the moments that are chosen.
/// - `actions` — what becomes of the moments.
/// - `modifier` — layout around it.
/// - `look` — which stretch of time it shows, its own unless given one.
/// - `label` — how the ruler writes a moment: a frame, seconds, bars.
#[compost]
pub fn timeline(
    tracks: Vec<Track>,
    now: CallbackWith<(), f64>,
    length: f64,
    chosen: HashSet<Key>,
    actions: Rc<dyn TimelineActions>,
    modifier: Option<Modifier>,
    look: Option<TimelineLook>,
    label: Option<CallbackWith<f64, String>>,
) {
    let own = TimelineLook::remember(0.0, 0.0);
    let look = look.unwrap_or(own);
    let colors = *Ditto::colors();
    let measurer = remember(|| Rc::new(TextMeasurer::keeping(64))).get();
    let (small, caption) = (Ditto::types().small, Ditto::types().caption);
    let tracks = Rc::new(tracks);
    let desk = Desk {
        look,
        does: latest(actions),
        shown: latest(tracks.clone()),
        lit: latest(chosen.clone()),
        long: latest(length),
        time: now,
        hand: remember(|| None),
        names: NAMES.to_pixels_f32(),
        row: TRACK.to_pixels_f32(),
    };
    let escapes = Escapes::current();
    let focus = remember(FocusRequester::new).get();
    let names = desk.names;

    let ruled = |under: Modifier| {
        under
            // Behind everything, a line down from each number.
            .draw_behind(move |scope: DrawScope| {
                if look.per_unit() <= 0.0 {
                    return;
                }
                let [wide, tall] = [scope.width, scope.height];
                scope.clipped_rect([names, 0.0], [wide - names, tall], |scope| {
                    ticks(scope, look, names, |x, value| {
                        if value.is_some() {
                            let line = CanvasPaint::stroke(colors.outline_variant, 1.0);
                            scope.draw_line([x, 0.0], [x, tall], line);
                        }
                    });
                });
            })
            .draw_over(move |scope: DrawScope| {
                if look.per_unit() <= 0.0 {
                    return;
                }
                let [wide, tall] = [scope.width, scope.height];
                let half = HEAD.to_pixels_f32() / 2.0;
                let left = names - half;
                scope.clipped_rect([left, 0.0], [wide - left, tall], |scope| {
                    let x = names + look.x_of(now.call(()));
                    if x >= names - 1.0 {
                        let line = CanvasPaint::stroke(colors.primary, Dp(2.0).to_pixels_f32());
                        scope.draw_line([x, 0.0], [x, tall], line);
                        let head = [
                            [x - half, 0.0],
                            [x + half, 0.0],
                            [x + half, half],
                            [x, half * 2.0],
                            [x - half, half],
                        ];
                        scope.draw_polygon(&head, colors.primary);
                    }
                });
            })
    };
    let stands = modifier
        .unwrap_or_default()
        .clip_to_bounds()
        .focus_requester(focus)
        .on_key_event(move |event| desk.keyed(event))
        .focusable()
        .pointer_input(look, move |mut scope| async move {
            scope
                .await_each_gesture(|scope| desk.wheel(scope, focus))
                .await;
        })
        .on_layout_size_changed(move |size: PxSize| {
            look.width.set_if_changed(size.width.to_f32() - names);
            if look.per_unit() <= 0.0 {
                look.fit(length);
            }
        });
    column().modifier(ruled(stands)).children(move || {
        let (measures, tracks) = (measurer.clone(), tracks.clone());
        canvas(move |scope: DrawScope| {
            if look.per_unit() <= 0.0 {
                return;
            }
            let [wide, tall] = [scope.width, scope.height];
            scope.clipped_rect([names, 0.0], [wide - names, tall], |scope| {
                ticks(scope, look, names, |x, value| match value {
                    None => {
                        let line = CanvasPaint::stroke(colors.outline_variant, 1.0);
                        let from = [x, tall - Dp(4.0).to_pixels_f32()];
                        scope.draw_line(from, [x, tall], line);
                    }
                    Some(value) => {
                        let words = match label {
                            Some(label) => label.call(value),
                            None => written_number(value, 2),
                        };
                        let text = measures.measure_style(&words, caption);
                        let at = [x + Dp(4.0).to_pixels_f32(), Dp(3.0).to_pixels_f32()];
                        scope.draw_text(&text, at, colors.on_surface_variant);
                    }
                });
            });
        })
        .modifier(
            Modifier::new()
                .fill_max_width()
                .height(RULER)
                .pointer_input(look, move |mut scope| async move {
                    scope.await_each_gesture(|scope| desk.scrub(scope)).await;
                }),
        );
        let (measurer, chosen, escapes) = (measurer.clone(), chosen.clone(), escapes.clone());
        scroll_column(move || {
            let (escapes, tall) = (escapes.clone(), Dp(TRACK.0 * tracks.len() as f64));
            let paper = Paper {
                desk,
                colors,
                small,
                caption,
                measurer: measurer.clone(),
                tracks: tracks.clone(),
                chosen: chosen.clone(),
            };
            canvas(move |scope: DrawScope| paper.draw(&scope)).modifier(
                Modifier::new().fill_max_width().height(tall).pointer_input(
                    look,
                    move |mut scope| {
                        let escapes = escapes.clone();
                        async move {
                            scope
                                .await_each_gesture(|scope| desk.arrange(scope, escapes.clone()))
                                .await;
                        }
                    },
                ),
            );
        });
    });
}

/// What the gestures of a timeline read and tell.
#[derive(Clone, Copy)]
struct Desk {
    look: TimelineLook,
    does: Latest<Rc<dyn TimelineActions>>,
    shown: Latest<Rc<Vec<Track>>>,
    lit: Latest<HashSet<Key>>,
    long: Latest<f64>,
    time: CallbackWith<(), f64>,
    hand: State<Option<Hand>>,
    names: f32,
    row: f32,
}

impl Desk {
    fn all(self) -> Vec<Moment> {
        let shown = self.shown.get();
        shown
            .iter()
            .flat_map(|track| track.moments.clone())
            .collect()
    }

    /// `time` on what is within reach of it: a tick, now, or what is not in `leave`.
    fn held(self, time: f64, free: bool, leave: &HashSet<Key>) -> f64 {
        if free {
            return time;
        }
        let (reach, tick) = (Dp(6.0).to_pixels_f64(), NUMBERS.to_pixels_f32());
        let step = number_step(self.look.per_unit() as f32, tick);
        let step = step / parts_of(step) as f64;
        let mut others: Vec<f64> = (self.all().into_iter())
            .filter(|moment| !leave.contains(&moment.key))
            .flat_map(|moment| [Some(moment.at), moment.to])
            .flatten()
            .collect();
        others.push(self.time.call(()));
        others.push((time / step + 0.5).floor() * step);
        (others.into_iter())
            .min_by(|one, other| (one - time).abs().total_cmp(&(other - time).abs()))
            .filter(|near| (near - time).abs() * self.look.per_unit() <= reach)
            .unwrap_or(time)
    }

    fn keyed(self, event: &KeyEvent) -> bool {
        if !event.is_key_down() {
            return false;
        }
        match event.named() {
            Some(NamedKey::Space) if event.is_shift_pressed() => self.does.get().on_start(),
            Some(NamedKey::Space) => self.does.get().on_play(),
            Some(NamedKey::Home) => self.look.fit(self.long.get()),
            _ => return false,
        }
        true
    }

    async fn wheel(self, mut scope: PointerInputScope, focus: FocusRequester) {
        let mut event = scope.await_pointer_event(PointerEventPass::Initial).await;
        let inside = event.is_pointer_inside();
        if event.is_press() && inside {
            focus.request_focus();
        }
        let turned = event.changes.iter().find_map(|one| match &one.content {
            CursorEventContent::Scroll(scroll) => Some(scroll.steps()),
            _ => None,
        });
        let held = event.key_modifiers;
        let (Some((across, down)), Some(at)) = (turned, event.cursor_position) else {
            return;
        };
        if !inside || !(held.control_key() || held.super_key() || held.shift_key()) {
            return;
        }
        // Up is before down.
        let by = -f64::from(if down != 0.0 { down } else { across });
        let look = self.look;
        if held.shift_key() {
            look.set_start((look.start() + by * 40.0 / look.per_unit()).max(0.0));
        } else {
            look.zoom_at(at.x - self.names, 1.15_f64.powf(-by));
        }
        event.consume();
    }

    async fn scrub(self, mut scope: PointerInputScope) {
        let mut event = scope.await_pointer_event(PointerEventPass::Main).await;
        let Some((down, at)) = pressed(&event).filter(|(_, at)| at.x >= self.names) else {
            return;
        };
        event.consume();
        let scrub = |at: PxPosition| {
            let to = self.look.time_at(at.x - self.names);
            self.does.get().on_scrub(to.clamp(0.0, self.long.get()));
        };
        scrub(at);
        loop {
            let mut event = scope.await_pointer_event(PointerEventPass::Main).await;
            if event.is_cancelled() {
                return;
            }
            if event.changes.iter().all(|one| one.pointer_id != down) {
                continue;
            }
            event.consume();
            if !holds(&event) {
                return;
            }
            if let Some(at) = event.cursor_position {
                scrub(at);
            }
        }
    }

    async fn arrange(self, mut scope: PointerInputScope, escapes: Escapes) {
        let mut event = scope.await_pointer_event(PointerEventPass::Main).await;
        let Some((id, press)) = pressed(&event).filter(|(_, at)| at.x >= self.names) else {
            return;
        };
        if event.is_consumed() || event.is_pressed(PressKeyEventType::Right) {
            return;
        }
        event.consume();
        let look = self.look;
        let mut down = Down {
            scope,
            escapes,
            id,
            press,
            stepwise: false,
        };
        if event.is_pressed(PressKeyEventType::Middle) {
            down.stepwise = true;
            let along = move |by: PxPosition, _: bool| {
                look.set_start((look.start() - f64::from(by.x) / look.per_unit()).max(0.0));
            };
            down.go(|| {}, along, || {}).await;
            return;
        }
        let (does, hand) = (self.does, self.hand);
        let clear = move || {
            hand.set_if_changed(None);
        };
        let at = press - PxPosition::from_f32_xy(self.names, 0.0);
        let keys = event.key_modifiers;
        let more = keys.shift_key() || keys.control_key() || keys.super_key();
        let lit = self.lit.get();
        let edges = span_of(&self.all(), &lit);
        let edge = edges.and_then(|(from, to)| {
            let reach = Dp(5.0).to_pixels_f32();
            [from, to]
                .into_iter()
                .find(|edge| (look.x_of(*edge) - at.x).abs() <= reach)
        });
        if let Some(under) = self.moment_at(at) {
            let took = !lit.contains(&under.key);
            let alone = HashSet::from([under.key.clone()]);
            let moved = if took && !more {
                alone.clone()
            } else {
                with(&lit, &under.key)
            };
            if took {
                does.get().on_choose(moved.clone());
            }
            let start = under.at;
            let each = move |by: PxPosition, free: bool| {
                let to = self.held(start + f64::from(by.x) / look.per_unit(), free, &moved);
                let first = (self.all().iter())
                    .filter(|moment| moved.contains(&moment.key))
                    .map(|moment| moment.at)
                    .fold(f64::INFINITY, f64::min);
                hand.set(Some(Hand::Moving {
                    moments: moved.clone(),
                    by: (to - start).max(-first),
                }));
            };
            let end = move || {
                if let Some(Hand::Moving { moments, by }) = hand.get()
                    && by != 0.0
                {
                    does.get().on_move(moments, by);
                }
            };
            if !down.go(clear, each, end).await && !took {
                does.get().on_choose(if more {
                    (lit.into_iter()).filter(|key| *key != under.key).collect()
                } else {
                    alone
                });
            }
        } else if let (Some((first, last)), Some(edge)) = (edges, edge) {
            let from = if edge == first { last } else { first };
            let each = move |by: PxPosition, free: bool| {
                let to = self.held(edge + f64::from(by.x) / look.per_unit(), free, &lit);
                hand.set(Some(Hand::Stretching {
                    moments: lit.clone(),
                    from,
                    by: ((to - from) / (edge - from)).max(0.01),
                }));
            };
            let end = move || {
                if let Some(Hand::Stretching { moments, from, by }) = hand.get() {
                    does.get().on_stretch(moments, from, by);
                }
            };
            down.go(clear, each, end).await;
        } else {
            let before = if more { lit.clone() } else { HashSet::new() };
            let each =
                move |by: PxPosition, _: bool| hand.set(Some(Hand::Boxing(rect_of(at, at + by))));
            let end = move || {
                let Some(Hand::Boxing(over)) = hand.get() else {
                    return;
                };
                let mut now = before.clone();
                for (index, track) in self.shown.get().iter().enumerate() {
                    let touched = (track.moments.iter())
                        .filter(|moment| overlap(self.box_of(moment, index), over));
                    now.extend(touched.map(|moment| moment.key.clone()));
                }
                does.get().on_choose(now);
            };
            if !down.go(clear, each, end).await && !more && !lit.is_empty() {
                does.get().on_choose(HashSet::new());
            }
        }
    }

    fn box_of(self, moment: &Moment, track: usize) -> FloatRect {
        let half = if moment.to.is_none() {
            Dp(8.0).to_pixels_f32()
        } else {
            0.0
        };
        let (row, edge) = (self.row, Dp(2.0).to_pixels_f32());
        let (left, right) = (self.look.x_of(moment.at), self.look.x_of(moment.end()));
        FloatRect {
            x: left - half,
            y: row * track as f32 + edge,
            width: right - left + 2.0 * half,
            height: row - 2.0 * edge,
        }
    }

    fn moment_at(self, at: PxPosition) -> Option<Moment> {
        (self.shown.get().iter().enumerate())
            .flat_map(|(index, track)| track.moments.iter().map(move |moment| (moment, index)))
            .filter(|(moment, index)| self.box_of(moment, *index).contains(at))
            .last()
            .map(|(moment, _)| moment.clone())
    }
}

/// `set` with `key` too.
pub(crate) fn with(set: &HashSet<Key>, key: &Key) -> HashSet<Key> {
    let mut all = set.clone();
    all.insert(key.clone());
    all
}

/// The pointer that `event` presses here, and where.
fn pressed(event: &PointerEvent) -> Option<(PointerId, PxPosition)> {
    let here = event.is_press() && event.is_pointer_inside() && !event.is_cancelled();
    let at = event.cursor_position.filter(|_| here)?;
    Some((event.changes[0].pointer_id, at))
}

/// Between two corners.
pub(crate) fn rect_of(one: PxPosition, other: PxPosition) -> FloatRect {
    FloatRect {
        x: one.x.min(other.x),
        y: one.y.min(other.y),
        width: (one.x - other.x).abs(),
        height: (one.y - other.y).abs(),
    }
}

pub(crate) fn overlap(one: FloatRect, other: FloatRect) -> bool {
    one.x + one.width > other.x
        && other.x + other.width > one.x
        && one.y + one.height > other.y
        && other.y + other.height > one.y
}

/// What a timeline's tracks are drawn with.
#[derive(Clone)]
struct Paper {
    desk: Desk,
    colors: DittoColors,
    small: TextStyle,
    caption: TextStyle,
    measurer: Rc<TextMeasurer>,
    tracks: Rc<Vec<Track>>,
    chosen: HashSet<Key>,
}

impl Paper {
    fn draw(&self, scope: &DrawScope) {
        let px = |dp: f64| Dp(dp).to_pixels_f32();
        let (colors, look, names) = (&self.colors, self.desk.look, self.desk.names);
        let row = self.desk.row;
        for (index, track) in self.tracks.iter().enumerate() {
            let room = (names - px(16.0)).max(0.0).floor();
            let name = self.measurer.measure_line(&track.name, self.small, room);
            let down = row * index as f32 + (row - height(&name)) / 2.0;
            scope.draw_text(&name, [px(4.0), down], colors.on_surface);
        }
        if look.per_unit() <= 0.0 {
            return;
        }
        let ([wide, tall], left) = ([scope.width, scope.height], names - px(8.0));
        scope.clipped_rect([left, 0.0], [wide - left, tall], |scope| {
            let hand = self.desk.hand.get();
            let moved = |time: f64, key: &Key| match &hand {
                Some(Hand::Moving { moments, by }) if moments.contains(key) => time + by,
                Some(Hand::Stretching { moments, from, by }) if moments.contains(key) => {
                    from + (time - from) * by
                }
                _ => time,
            };
            let all: Vec<Moment> = (self.tracks.iter())
                .flat_map(|track| track.moments.clone())
                .collect();
            if let Some((from, to)) = span_of(&all, &self.chosen)
                && let Some(any) = self.chosen.iter().next()
            {
                let [a, b] = [from, to].map(|time| names + look.x_of(moved(time, any)));
                scope.draw_rect([a, 0.0], [b - a, tall], colors.primary.with_alpha(0.08));
                for x in [a, b] {
                    let line = CanvasPaint::stroke(colors.primary, px(1.0));
                    scope.draw_line([x, 0.0], [x, tall], line);
                }
            }
            for (index, track) in self.tracks.iter().enumerate() {
                for moment in &track.moments {
                    let x = |time: f64| names + look.x_of(moved(time, &moment.key));
                    let middle = row * (index as f32 + 0.5);
                    self.moment(scope, x(moment.at), moment.to.map(x), middle, moment);
                }
            }
            if let Some(Hand::Boxing(over)) = &hand {
                draw_box(
                    scope,
                    [over.x + names, over.y],
                    [over.width, over.height],
                    colors.primary,
                );
            }
        });
    }

    fn moment(&self, scope: &DrawScope, x: f32, to: Option<f32>, middle: f32, moment: &Moment) {
        let px = |dp: f64| Dp(dp).to_pixels_f32();
        let (colors, lit) = (&self.colors, self.chosen.contains(&moment.key));
        let Some(to) = to else {
            let half = px(8.0);
            let corners = [
                [x, middle - half],
                [x + half, middle],
                [x, middle + half],
                [x - half, middle],
            ];
            let own = moment.color.unwrap_or(colors.on_surface_variant);
            scope.draw_polygon(&corners, if lit { colors.primary } else { own });
            return;
        };
        let tall = px(24.0);
        let (at, wide) = ([x, middle - tall / 2.0], to - x);
        let ground = (moment.color).map_or(colors.secondary_container, |own| own.with_alpha(0.6));
        scope.draw_round_rect(at, [wide, tall], px(6.0), ground);
        if lit {
            scope.draw_round_rect(
                [at[0] + px(1.0), at[1] + px(1.0)],
                [wide - px(2.0), tall - px(2.0)],
                px(5.0),
                CanvasPaint::stroke(colors.primary, px(2.0)),
            );
        }
        let room = (wide - px(16.0)).trunc();
        if moment.name.is_empty() || room < px(12.0) {
            return;
        }
        let name = self.measurer.measure_line(&moment.name, self.caption, room);
        let at = [x + px(8.0), middle - height(&name) / 2.0];
        scope.draw_text(&name, at, colors.on_surface);
    }
}

/// The box a drag chooses with.
pub(crate) fn draw_box(scope: &DrawScope, at: [f32; 2], size: [f32; 2], color: Color) {
    scope.draw_rect(at, size, color.with_alpha(0.12));
    let edge = CanvasPaint::stroke(color, Dp(1.0).to_pixels_f32());
    scope.draw_rect(at, size, edge);
}

/// The ruler's ticks where they are drawn, each with its value where it has a number.
fn ticks(
    scope: &DrawScope,
    look: TimelineLook,
    names: f32,
    mut each: impl FnMut(f32, Option<f64>),
) {
    let step = number_step(look.per_unit() as f32, NUMBERS.to_pixels_f32());
    let parts = parts_of(step);
    let end = look.time_at(scope.width - names);
    let first = (look.start() / step).floor() as i64 * parts;
    let last = (end / step * parts as f64) as i64;
    for tick in first..=last {
        let value = (tick % parts == 0).then(|| (tick / parts) as f64 * step);
        each(names + look.x_of(tick as f64 * step / parts as f64), value);
    }
}

/// From the first to the last of what is `chosen`; none where it is not spread out.
fn span_of(moments: &[Moment], chosen: &HashSet<Key>) -> Option<(f64, f64)> {
    let those = || moments.iter().filter(|moment| chosen.contains(&moment.key));
    if those().count() < 2 {
        return None;
    }
    let from = those()
        .map(|moment| moment.at)
        .fold(f64::INFINITY, f64::min);
    let to = those().map(Moment::end).fold(f64::NEG_INFINITY, f64::max);
    (to > from).then_some((from, to))
}

/// A press that is followed.
struct Down {
    scope: PointerInputScope,
    escapes: Escapes,
    id: PointerId,
    press: PxPosition,
    stepwise: bool,
}

/// Lets go of what is dragged, however it ends.
struct Went<C: Fn()> {
    escapes: Escapes,
    back: Handler,
    clear: C,
}

impl<C: Fn()> Drop for Went<C> {
    fn drop(&mut self) {
        self.escapes.remove(&self.back);
        (self.clear)();
    }
}

impl Down {
    /// Follows it once it has gone 4: `each` hears how far, or `stepwise` how far since last, and whether Alt is held;
    /// `end`, that it was let go.
    async fn go(
        mut self,
        clear: impl Fn() + Clone + 'static,
        each: impl Fn(PxPosition, bool),
        end: impl Fn(),
    ) -> bool {
        let mut far = false;
        let over = Rc::new(Cell::new(false));
        let mut last = self.press;
        let back = Handler::new({
            let (over, clear) = (over.clone(), clear.clone());
            move |()| {
                over.set(true);
                clear();
            }
        });
        let _went = Went {
            escapes: self.escapes.clone(),
            back: back.clone(),
            clear,
        };
        loop {
            let mut event = self.scope.await_pointer_event(PointerEventPass::Main).await;
            if event.is_cancelled() {
                break;
            }
            if event.changes.iter().all(|one| one.pointer_id != self.id) {
                continue;
            }
            event.consume();
            let at = event.cursor_position.unwrap_or(last);
            if !far && length(at - self.press) > Dp(4.0).to_pixels_f32() {
                far = true;
                self.escapes.add(back.clone());
            }
            if far && !over.get() {
                let from = if self.stepwise { last } else { self.press };
                each(at - from, event.key_modifiers.alt_key());
            }
            last = at;
            if !holds(&event) {
                if far && !over.get() {
                    end();
                }
                break;
            }
        }
        far
    }
}

const RULER: Dp = Dp(20.0);
const TRACK: Dp = Dp(28.0);
const NAMES: Dp = Dp(100.0);
const HEAD: Dp = Dp(12.0);
const NUMBERS: Dp = Dp(40.0);
