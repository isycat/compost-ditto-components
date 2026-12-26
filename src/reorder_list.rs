//! Rows put in another order by dragging.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    hash::Hash,
    rc::Rc,
    time::Duration,
};

use compost_components::{
    animation::Animatable,
    canvas::DrawScope,
    md3::{
        lazy_list::{LazyListState, lazy_column},
        scrollable::{ScrollBarBehavior, ScrollState},
    },
    popup_alignment::AlignedPopup,
};
use compost_ui::{
    FloatRect, LayoutCoordinates, PointerInputScope, PxPosition, Task,
    modifier::FocusModifierExt as _, popup::popup, spawn_local, with_frame_time,
};

use crate::{
    Escapes, carry::carries, count_badge, drawing::Elevation, kit::*, scroll_hints::local_scroll,
    tooltip::tooltip_body,
};

/// How long something rests over a folded row before that opens.
const REST: Duration = Duration::from_millis(600);
/// How much faster a list scrolls for each pixel nearer its edge.
const FASTER: f32 = 24.0;
/// How wide a row is at most while it is carried, so that it does not cover the list.
const CARRIED: Dp = Dp(480.0);

/// On which side of a row something is let go, or in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DropSide {
    /// Above it.
    Before,
    /// In it.
    Into,
    /// Under it.
    After,
}

/// Where what is dragged in a list is let go: beside the row `at`, or into it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DropAt<K> {
    /// The row.
    pub at: K,
    /// Where by it.
    pub side: DropSide,
}

/// Rows on their way, and where they would go.
#[derive(Clone, Debug, PartialEq)]
pub struct Moved<K> {
    /// The rows, in their order.
    pub rows: Vec<K>,
    /// Where they go.
    pub to: DropAt<K>,
}

/// What is carried: `rows` taken hold of by `by`, drawn as its face from where it `stood`.
#[derive(Clone, PartialEq)]
struct Lifted<K> {
    rows: Vec<K>,
    by: K,
    stood: FloatRect,
    at: PxPosition,
    pointer: PxPosition,
    to: Option<DropAt<K>>,
    refused: Option<String>,
}

/// Where the list and its rows are.
struct Stands<K> {
    placed: Rc<RefCell<HashMap<K, LayoutCoordinates>>>,
    list: Rc<Cell<Option<LayoutCoordinates>>>,
}

impl<K> Clone for Stands<K> {
    fn clone(&self) -> Self {
        Self {
            placed: self.placed.clone(),
            list: self.list.clone(),
        }
    }
}

impl<K> PartialEq for Stands<K> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.placed, &other.placed)
    }
}

impl<K> Default for Stands<K> {
    fn default() -> Self {
        Self {
            placed: Rc::default(),
            list: Rc::default(),
        }
    }
}

impl<K: Eq + Hash> Stands<K> {
    fn rect_of(&self, key: &K) -> Option<FloatRect> {
        let from = self.list.get()?;
        let placed = self.placed.borrow();
        Some(from.local_bounding_box_of(*placed.get(key)?))
    }
}

/// Takes a row out as what draws it goes.
struct Gone<K: Eq + Hash>(Stands<K>, K);

impl<K: Eq + Hash> Drop for Gone<K> {
    fn drop(&mut self) {
        self.0.placed.borrow_mut().remove(&self.1);
    }
}

/// Everything the drag asks as it goes.
#[derive(Clone, PartialEq)]
struct Asked<K: 'static> {
    rows: Vec<K>,
    chosen: Vec<K>,
    into_rows: bool,
    indent: Option<CallbackWith<K, Dp>>,
    refuses: Option<CallbackWith<Moved<K>, Option<String>>>,
    on_move: Option<CallbackWith<Moved<K>>>,
}

impl<K: Clone + Eq + Hash> Asked<K> {
    fn deep(&self, row: &K) -> f64 {
        self.indent.map_or(0.0, |indent| indent.call(row.clone()).0)
    }

    /// Where rows let go at `y` would land.
    fn drop_at(&self, y: f32, moved: &[K], stands: &Stands<K>) -> Option<DropAt<K>> {
        let away = |rect: &FloatRect| (rect.y - y).max(y - rect.y - rect.height).max(0.0);
        let (index, rect) = (self.rows.iter().enumerate())
            .filter_map(|(index, row)| Some((index, stands.rect_of(row)?)))
            .min_by(|(_, one), (_, other)| away(one).total_cmp(&away(other)))?;
        let row = &self.rows[index];
        let share = (y - rect.y) / rect.height;
        let beside = |at: &K, side| DropAt {
            at: at.clone(),
            side,
        };
        let to = if self.into_rows && (1.0 / 3.0..=2.0 / 3.0).contains(&share) {
            beside(row, DropSide::Into)
        } else if share < 0.5 {
            beside(row, DropSide::Before)
        } else {
            // After a row with others in it is before the first of those, one level in.
            match self.rows.get(index + 1) {
                Some(next) if self.deep(next) > self.deep(row) => beside(next, DropSide::Before),
                _ => beside(row, DropSide::After),
            }
        };
        // Where it already stands nothing would change.
        let stays = matches!(moved, [only] if {
            let index = self.rows.iter().position(|row| *row == to.at);
            to.at == *only
                || to.side == DropSide::After
                    && index.and_then(|index| self.rows.get(index + 1)) == Some(only)
                    && self.deep(&to.at) == self.deep(only)
        });
        (!stays).then_some(to)
    }
}

/// # reorder_list
///
/// Rows put in another order by dragging, and only so: there is no handle, and no moving up or down.
///
/// The whole row carries once it has gone 8, by touch once it was held 280 ms, all the chosen ones with it; Escape puts
/// it back. A line shows where it will land.
///
/// ## Parameters
///
/// - `rows` — the rows, by what tells them apart.
/// - `row` — draws one.
/// - `on_move` — hears it once, as it is let go: one step to undo. The order is fixed without it.
/// - `modifier` — layout around it.
/// - `chosen` — the rows that go together.
/// - `gap` — the room between rows, 1 dp unless said otherwise.
/// - `indent` — how deep a row lies, which the line is moved in by.
/// - `into_rows` — lets the middle third of a row take it in.
/// - `refuses` — says why it cannot go somewhere, or none where it can, and empty where there is nothing to say.
/// - `on_rest` — is told of a row it rests over, for a folded one to open.
/// - `lazy` — the list scrolls itself by this, for long ones; otherwise it lies in what scrolls, as a panel does.
#[compost]
pub fn reorder_list<K: Clone + Eq + Hash + 'static>(
    rows: Vec<K>,
    row: CallbackWith<K>,
    on_move: Option<CallbackWith<Moved<K>>>,
    modifier: Option<Modifier>,
    chosen: Option<Vec<K>>,
    gap: Option<Dp>,
    indent: Option<CallbackWith<K, Dp>>,
    into_rows: Option<bool>,
    refuses: Option<CallbackWith<Moved<K>, Option<String>>>,
    on_rest: Option<CallbackWith<K>>,
    lazy: Option<LazyListState>,
) {
    ordered_rows(rows, move |(_, key): (usize, K)| row.call(key))
        .on_move_optional(on_move)
        .modifier_optional(modifier)
        .chosen_optional(chosen)
        .gap_optional(gap)
        .indent_optional(indent)
        .into_rows_optional(into_rows)
        .refuses_optional(refuses)
        .on_rest_optional(on_rest)
        .lazy_optional(lazy);
}

/// [`reorder_list`], whose `row` is told its place besides, so that a long list's need not be looked for.
#[compost]
pub(crate) fn ordered_rows<K: Clone + Eq + Hash + 'static>(
    rows: Vec<K>,
    row: CallbackWith<(usize, K)>,
    on_move: Option<CallbackWith<Moved<K>>>,
    modifier: Option<Modifier>,
    chosen: Option<Vec<K>>,
    gap: Option<Dp>,
    indent: Option<CallbackWith<K, Dp>>,
    into_rows: Option<bool>,
    refuses: Option<CallbackWith<Moved<K>, Option<String>>>,
    on_rest: Option<CallbackWith<K>>,
    lazy: Option<LazyListState>,
) {
    let gap = gap.unwrap_or(Dp(1.0));
    let stands = remember(Stands::<K>::default).get();
    let now = Asked {
        rows: rows.clone(),
        chosen: chosen.unwrap_or_default(),
        into_rows: into_rows.unwrap_or(false),
        indent,
        refuses,
        on_move,
    };
    let asked = remember(|| now.clone());
    asked.set_if_changed(now);
    let lifted = remember(|| None::<Lifted<K>>);
    // Read by the drag, which may be let go before its last move was drawn.
    let held = remember(|| None::<Lifted<K>>);
    let escapes = Escapes::current();
    let around = local_scroll();
    let scroll = lazy.map(ScrollState::from).or(around);
    let settles = Settles {
        at: remember_animatable([0.0; 2]),
        task: remember(|| None),
        millis: Ditto::motion().standard(),
    };
    let touch = Ditto::touch();
    let mut takes = Modifier::new();
    if on_move.is_some() {
        let stands = stands.clone();
        takes = takes.pointer_input(touch, move |scope| {
            let (escapes, stands) = (escapes.clone(), stands.clone());
            carried(scope, escapes, touch, asked, stands, lifted, held, settles)
        });
    }
    let resting = lifted.with(|lifted| {
        let up = lifted.as_ref().filter(|up| up.refused.is_none())?;
        let to = up.to.as_ref()?;
        (to.side == DropSide::Into).then(|| to.at.clone())
    });
    launch(resting.clone(), async move {
        let Some(resting) = resting else { return };
        delay(REST).await;
        if let Some(on_rest) = on_rest {
            on_rest.call(resting);
        }
    });
    let near = Dp(28.0).to_pixels_f32();
    let scrolls = scroll.filter(|_| lifted.with(Option::is_some));
    let seen = stands.clone();
    launch(scrolls.is_some(), async move {
        let Some(scroll) = scrolls else { return };
        let mut last = with_frame_time(|now| now).await;
        loop {
            let time = with_frame_time(|now| now).await;
            let seconds = (time - last).as_secs_f32().min(0.05);
            last = time;
            let (Some(at), Some(from)) = (held.get(), seen.list.get()) else {
                continue;
            };
            // The part of the list that can be seen, in the window, where the pointer is.
            let seen = from
                .parent_layout_coordinates()
                .unwrap_or(from)
                .bounds_in_window();
            let y = from.local_to_window.map_point(at.pointer).y;
            let (top, bottom) = (seen.y + near, seen.y + seen.height - near);
            let past = if y < top {
                y - top
            } else if y > bottom {
                y - bottom
            } else {
                0.0
            };
            if past != 0.0 {
                scroll.scroll_by(past * FASTER * seconds);
            }
        }
    });
    let line = Ditto::colors().primary;
    let (faces, over, here) = (stands.clone(), stands.clone(), stands.clone());
    let face = CallbackWith::new(move |(at, key): (usize, K)| {
        row_face(faces.clone(), key.clone(), lifted, move || {
            row.call((at, key.clone()));
        });
    });
    let modifier = modifier
        .unwrap_or_default()
        .on_layout_coordinates(move |it: LayoutCoordinates| here.list.set(Some(it)))
        .then(takes)
        .draw_over(move |scope: DrawScope| {
            draw_landing(&scope, asked, &over, lifted, gap, line);
        });
    boxed().modifier(modifier).children(move || {
        let rows = rows.clone();
        if let Some(lazy) = lazy {
            let keys = rows.clone();
            lazy_column()
                .modifier(Modifier::new().fill_max_width())
                .state(lazy)
                .scrollbar_behavior(ScrollBarBehavior::Hidden)
                .item_spacing(gap)
                .items_with_key(
                    rows.len(),
                    move |at| keys[at].clone(),
                    move |at| face.call((at, rows[at].clone())),
                );
        } else {
            column()
                .modifier(Modifier::new().fill_max_width())
                .item_spacing(gap)
                .children(move || {
                    for (at, row) in rows.iter().enumerate() {
                        key(row.clone(), || face.call((at, row.clone())));
                    }
                });
        }
        // Above everything, so no panel cuts it.
        if let Some(up) = lifted.get() {
            let offset = PxPosition::from_f32_xy(up.at.x.round(), up.at.y.round());
            let place = asked.with(|asked| asked.rows.iter().position(|row| *row == up.by));
            popup(AlignedPopup::new(Alignment::TopStart, offset)).child(move || {
                let (by, stood, count) = (up.by.clone(), up.stood, up.rows.len());
                let refused = up.refused.clone().unwrap_or_default();
                column()
                    .modifier(Modifier::new().clear_and_set_semantics(SemanticsArgs::default()))
                    .item_spacing(Dp(4.0))
                    .children(move || {
                        let by = by.clone();
                        boxed().children(move || {
                            let shape = rounded(Dp(8.0));
                            let by = by.clone();
                            boxed()
                                .modifier(
                                    Modifier::new()
                                        .width(Dp(Dp::from_pixels_f32(stood.width)
                                            .0
                                            .min(CARRIED.0)))
                                        .outer_shadow(Elevation::Popup, shape)
                                        .clip_shape(shape)
                                        .background(Ditto::colors().surface_highest),
                                )
                                .children(move || {
                                    if let Some(place) = place {
                                        row.call((place, by.clone()));
                                    }
                                });
                            if count > 1 {
                                count_badge(count).modifier(
                                    Modifier::new()
                                        .align(Alignment::TopEnd)
                                        .offset(Dp(6.0), Dp(-6.0)),
                                );
                            }
                        });
                        if !refused.is_empty() {
                            let refused = refused.clone();
                            let start = Padding::new(Dp(12.0), Dp::ZERO, Dp::ZERO, Dp::ZERO);
                            boxed()
                                .modifier(Modifier::new().padding(start))
                                .children(move || {
                                    tooltip_body(refused.clone(), Vec::new());
                                });
                        }
                    });
            });
        }
    });
}

/// One row, whose place is known for as long as it stands.
#[compost]
fn row_face<K: Clone + Eq + Hash + 'static>(
    stands: Stands<K>,
    key: K,
    lifted: State<Option<Lifted<K>>>,
    row: RenderSlot,
) {
    remember(|| Gone(stands.clone(), key.clone()));
    let up = lifted.with(|up| up.as_ref().is_some_and(|up| up.rows.contains(&key)));
    boxed()
        .modifier(
            Modifier::new()
                .fill_max_width()
                .on_layout_coordinates(move |it: LayoutCoordinates| {
                    stands.placed.borrow_mut().insert(key.clone(), it);
                })
                .alpha(if up { 0.38 } else { 1.0 }),
        )
        .children_shared(row);
}

/// How what is let go settles where it goes.
#[derive(Clone, Copy)]
struct Settles {
    at: Animatable<[f32; 2]>,
    task: State<Option<Task>>,
    millis: u64,
}

/// Carries a row, and the chosen ones with it.
fn carried<K: Clone + Eq + Hash + 'static>(
    scope: PointerInputScope,
    escapes: Escapes,
    touch: bool,
    asked: State<Asked<K>>,
    stands: Stands<K>,
    lifted: State<Option<Lifted<K>>>,
    held: State<Option<Lifted<K>>>,
    settles: Settles,
) -> impl Future<Output = ()> {
    let from = Rc::new(RefCell::new(None::<K>));
    let (goes, stood) = (from.clone(), stands.clone());
    let on_move = move |by: PxPosition, press: PxPosition| {
        let now = asked.get();
        if goes.borrow().is_none() {
            let hit = now.rows.iter().find(|key| {
                let rect = stood.rect_of(key);
                rect.is_some_and(|rect| rect.contains(press))
            });
            *goes.borrow_mut() = hit.cloned();
        }
        let Some(key) = goes.borrow().clone() else {
            return;
        };
        let before = held.with(|held| held.as_ref().map(|held| held.stood));
        let Some(rect) = before.or_else(|| stood.rect_of(&key)) else {
            return;
        };
        let rows: Vec<K> = if now.chosen.contains(&key) {
            let each = now.rows.iter();
            each.filter(|row| now.chosen.contains(row))
                .cloned()
                .collect()
        } else {
            vec![key.clone()]
        };
        let to = now.drop_at(press.y + by.y, &rows, &stood);
        let refused = to.clone().zip(now.refuses).and_then(|(to, refuses)| {
            let rows = rows.clone();
            refuses.call(Moved { rows, to })
        });
        // Cut short, a row held beyond its new end comes to the pointer.
        let end = rect.x + CARRIED.to_pixels_f32();
        let over = if rect.width <= CARRIED.to_pixels_f32() {
            0.0
        } else {
            (press.x - end + Dp(24.0).to_pixels_f32()).max(0.0)
        };
        held.set(Some(Lifted {
            rows,
            by: key,
            stood: rect,
            at: PxPosition::from_f32_xy(rect.x + over, rect.y) + by,
            pointer: press + by,
            to,
            refused,
        }));
        lifted.set(held.get());
    };
    let on_end = move |kept: bool| {
        let end = held.get();
        *from.borrow_mut() = None;
        held.set(None);
        let end = end.filter(|end| kept && end.refused.is_none());
        let Some((end, to)) = end.and_then(|end| end.to.clone().map(|to| (end, to))) else {
            lifted.set_if_changed(None);
            return;
        };
        // Settles where it goes, and only then is there.
        let target = stands.rect_of(&to.at).map(|rect| {
            let under = if to.side == DropSide::After {
                rect.height
            } else {
                0.0
            };
            [end.stood.x, rect.y + under]
        });
        settles.task.set(Some(spawn_local(async move {
            if let Some(target) = target.filter(|_| settles.millis > 0) {
                settles.at.snap_to([end.at.x, end.at.y]);
                let spec = AnimationSpec::tween(settles.millis);
                let each = |[x, y]: [f32; 2]| {
                    lifted.set(Some(Lifted {
                        at: PxPosition::from_f32_xy(x, y),
                        ..end.clone()
                    }));
                };
                settles.at.animate_to_with(target, spec, each).await;
            }
            lifted.set(None);
            if let Some(on_move) = asked.with(|asked| asked.on_move) {
                on_move.call(Moved { rows: end.rows, to });
            }
        })));
    };
    carries(scope, escapes, true, touch, on_move, on_end)
}

/// The line where what is carried will land, or the row that takes it in.
fn draw_landing<K: Clone + Eq + Hash + 'static>(
    scope: &DrawScope,
    asked: State<Asked<K>>,
    stands: &Stands<K>,
    lifted: State<Option<Lifted<K>>>,
    gap: Dp,
    line: Color,
) {
    let at = lifted.get().filter(|up| up.refused.is_none());
    let Some(to) = at.and_then(|at| at.to) else {
        return;
    };
    let Some(rect) = stands.rect_of(&to.at) else {
        return;
    };
    let px = |dp: f64| Dp(dp).to_pixels_f32();
    if to.side == DropSide::Into {
        let (at, size) = ([rect.x, rect.y], [rect.width, rect.height]);
        scope.draw_round_rect(at, size, px(8.0), line.with_alpha(0.16));
        return;
    }
    let left = rect.x + px(asked.with(|asked| asked.deep(&to.at)));
    let y = if to.side == DropSide::Before {
        rect.y - gap.to_pixels_f32() / 2.0
    } else {
        rect.y + rect.height + gap.to_pixels_f32() / 2.0
    };
    let size = [rect.x + rect.width - left, px(2.0)];
    scope.draw_round_rect([left, y - px(1.0)], size, px(1.0), line);
}
