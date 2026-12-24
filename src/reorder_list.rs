//! Rows put in another order by dragging.

use std::{cell::RefCell, collections::HashMap, hash::Hash, rc::Rc, time::Duration};

use compost_components::md3::{lazy_list::lazy_column, scrollable::ScrollBarBehavior};
use compost_ui::{
    FloatRect, LayoutCoordinates, modifier::FocusModifierExt as _, popup::popup, with_frame_time,
};

use crate::{
    LazyScroll, Scroll, count_badge,
    drags::{Carried, Lifts, on_carry},
    drawing::Elevation,
    kit::*,
    motion::{STANDARD, cubic, play},
    scroll_hints::scroll_around,
    tabs::Lifted,
    tooltip::tooltip_body,
};

/// How long something rests over a folded row before that opens.
const REST: Duration = Duration::from_millis(600);
/// How much faster a list scrolls for each pixel nearer its edge.
const FASTER: f32 = 24.0;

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

/// What is carried.
#[derive(Clone, PartialEq)]
struct Up<K> {
    rows: Vec<K>,
    /// The one taken hold of.
    by: K,
    /// Where that stood, from the corner of the list, in pixels.
    stood: FloatRect,
    /// Where it is drawn.
    at: [f32; 2],
    pointer: [f32; 2],
    to: Option<DropAt<K>>,
    refused: Option<String>,
    /// Let go, and on its way to where it goes.
    settles: Option<[f32; 2]>,
}

type Places<K> = Rc<RefCell<HashMap<K, FloatRect>>>;

/// Takes a row out of the places as it goes.
struct Standing<K: Eq + Hash>(Places<K>, K);

impl<K: Eq + Hash> Drop for Standing<K> {
    fn drop(&mut self) {
        self.0.borrow_mut().remove(&self.1);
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

impl<K: Clone + PartialEq> Asked<K> {
    fn deep(&self, row: &K) -> f64 {
        self.indent.map_or(0.0, |indent| indent.call(row.clone()).0)
    }

    /// Where rows let go at `y` would land, with where each row is.
    fn drop_at(
        &self,
        y: f32,
        moved: &[K],
        place: impl Fn(&K) -> Option<FloatRect>,
    ) -> Option<DropAt<K>> {
        let away = |rect: &FloatRect| (rect.y - y).max(y - rect.y - rect.height).max(0.0);
        let (index, rect) = (self.rows.iter().enumerate())
            .filter_map(|(index, row)| Some((index, place(row)?)))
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
    lazy: Option<LazyScroll>,
) {
    let gap = gap.unwrap_or(Dp(1.0));
    // Where the rows and the list are, in the window.
    let places: Places<K> = remember(Places::default).get();
    let list = remember(|| Rc::new(RefCell::new(FloatRect::default()))).get();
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
    let up = remember(|| None::<Up<K>>);
    let place = {
        let (places, list) = (places.clone(), list.clone());
        Handler::new(move |row: K| {
            let here = *places.borrow().get(&row)?;
            let list = list.borrow();
            Some(FloatRect {
                x: here.x - list.x,
                y: here.y - list.y,
                ..here
            })
        })
    };
    let place = remember(|| place).get();
    let millis = Ditto::motion().standard();
    let hears = carried(asked, up, place.clone(), millis > 0);

    let settling = up.with(|up| up.as_ref().and_then(|up| up.settles));
    launch(settling, async move {
        let (Some(to), Some(end)) = (settling, up.get()) else {
            return;
        };
        // Settles where it goes, and only then is there.
        play(millis, |time| {
            let share = cubic(STANDARD, time / millis.max(1) as f64) as f32;
            let between = |way: usize| end.at[way] + (to[way] - end.at[way]) * share;
            up.set(Some(Up {
                at: [between(0), between(1)],
                ..end.clone()
            }));
        })
        .await;
        up.set(None);
        if let (Some(on_move), Some(to)) = (asked.with(|asked| asked.on_move), end.to) {
            on_move.call(Moved { rows: end.rows, to });
        }
    });
    let resting = up.with(|up| {
        let up = up.as_ref().filter(|up| up.refused.is_none())?;
        let to = up.to.as_ref()?;
        (to.side == DropSide::Into).then(|| to.at.clone())
    });
    launch(resting.clone(), async move {
        if let (Some(row), Some(on_rest)) = (resting, on_rest) {
            delay(REST).await;
            on_rest.call(row);
        }
    });
    let scroll = lazy.map(|lazy| lazy.scroll).or_else(scroll_around);
    let carrying = up.with(|up| up.as_ref().is_some_and(|up| up.settles.is_none()));
    let seen = list.clone();
    launch(carrying, async move {
        if let Some(scroll) = scroll.filter(|_| carrying) {
            scroll_near_edges(scroll, up, seen, lazy.is_some()).await;
        }
    });

    let mut stands = modifier.unwrap_or_default();
    let here = list.clone();
    stands = stands.on_layout_coordinates(move |at: LayoutCoordinates| {
        *here.borrow_mut() = at.window_bounds();
    });
    if on_move.is_some() {
        let lifts = Lifts {
            within: true,
            by_touch: Ditto::touch(),
        };
        stands = on_carry(stands, lifts, hears);
    }
    let face = CallbackWith::new(move |one: K| {
        row_place(places.clone(), one.clone(), up, move || {
            row.call(one.clone())
        });
    });
    boxed().modifier(stands).children(move || {
        let rows = rows.clone();
        if let Some(lazy) = lazy {
            lazy_column()
                .modifier(Modifier::new().fill_max_width())
                .controller(lazy.list)
                .viewport_controller(lazy.scroll.0)
                .scrollbar_behavior(ScrollBarBehavior::Hidden)
                .item_spacing(gap)
                .estimated_item_size(Ditto::sizes().row)
                .items(rows.len(), move |at| {
                    let row = rows[at].clone();
                    key(row.clone(), || face.call(row));
                });
        } else {
            column()
                .modifier(Modifier::new().fill_max_width())
                .item_spacing(gap)
                .children(move || {
                    for row in &rows {
                        key(row.clone(), || face.call(row.clone()));
                    }
                });
        }
        landing(asked, up, place.clone(), gap);
        carried_face(up, row);
    });
}

/// One row, whose place is known for as long as it stands.
#[compost]
fn row_place<K: Clone + Eq + Hash + 'static>(
    #[prop(into)] places: Standings<K>,
    row: K,
    up: State<Option<Up<K>>>,
    content: RenderSlot,
) {
    let places = places.0;
    remember(|| Standing(places.clone(), row.clone()));
    let lifted = up.with(|up| up.as_ref().is_some_and(|up| up.rows.contains(&row)));
    boxed()
        .modifier(
            Modifier::new()
                .fill_max_width()
                .on_layout_coordinates(move |at: LayoutCoordinates| {
                    places.borrow_mut().insert(row.clone(), at.window_bounds());
                })
                .alpha(if lifted { 0.38 } else { 1.0 }),
        )
        .children_shared(content);
}

/// [`Places`], the same only where they are the very same.
#[derive(Clone)]
struct Standings<K>(Places<K>);

impl<K> PartialEq for Standings<K> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl<K> From<Places<K>> for Standings<K> {
    fn from(places: Places<K>) -> Self {
        Self(places)
    }
}

/// What carrying a row does.
fn carried<K: Clone + Eq + Hash + 'static>(
    asked: State<Asked<K>>,
    up: State<Option<Up<K>>>,
    place: Handler<K, Option<FloatRect>>,
    moves: bool,
) -> CallbackWith<Carried> {
    CallbackWith::new(move |now: Carried| match now {
        Carried::Gone { by, press } => {
            let asked = asked.get();
            let before = up.get().filter(|up| up.settles.is_none());
            let taken = before.map(|up| (up.by, up.stood)).or_else(|| {
                (asked.rows.iter()).find_map(|row| {
                    let rect = place.call(row.clone())?;
                    rect.contains(press).then(|| (row.clone(), rect))
                })
            });
            let Some((row, stood)) = taken else { return };
            let rows: Vec<K> = if asked.chosen.contains(&row) {
                let each = asked.rows.iter();
                each.filter(|row| asked.chosen.contains(row))
                    .cloned()
                    .collect()
            } else {
                vec![row.clone()]
            };
            let pointer = [press.x + by[0], press.y + by[1]];
            let to = asked.drop_at(pointer[1], &rows, |row| place.call(row.clone()));
            let refused = to.clone().zip(asked.refuses).and_then(|(to, refuses)| {
                refuses.call(Moved {
                    rows: rows.clone(),
                    to,
                })
            });
            up.set(Some(Up {
                rows,
                by: row,
                stood,
                at: [stood.x + by[0], stood.y + by[1]],
                pointer,
                to,
                refused,
                settles: None,
            }));
        }
        Carried::Ends { kept } => {
            let end = up.get().filter(|up| kept && up.refused.is_none());
            let Some((end, to)) = end.and_then(|end| end.to.clone().map(|to| (end, to))) else {
                up.set_if_changed(None);
                return;
            };
            let target = place.call(to.at.clone()).map(|rect| {
                let under = if to.side == DropSide::After {
                    rect.height
                } else {
                    0.0
                };
                [end.stood.x, rect.y + under]
            });
            match target.filter(|_| moves) {
                Some(target) => up.set(Some(Up {
                    settles: Some(target),
                    ..end
                })),
                None => {
                    up.set(None);
                    if let Some(on_move) = asked.with(|asked| asked.on_move) {
                        on_move.call(Moved { rows: end.rows, to });
                    }
                }
            }
        }
    })
}

/// Scrolls while what is carried is near an end of what shows.
async fn scroll_near_edges<K: Clone + PartialEq + 'static>(
    scroll: Scroll,
    up: State<Option<Up<K>>>,
    list: Rc<RefCell<FloatRect>>,
    itself: bool,
) {
    let near = px(28.0);
    let mut last = with_frame_time(|time| time).await;
    loop {
        let time = with_frame_time(|time| time).await;
        let seconds = time.saturating_duration_since(last).as_secs_f32().min(0.05);
        last = time;
        let Some(at) = up.with(|up| up.as_ref().map(|up| up.pointer[1])) else {
            continue;
        };
        let list = *list.borrow();
        // The part of the list that can be seen.
        let seen = if itself { list } else { scroll.1.get() };
        let y = list.y + at;
        let (top, end) = (seen.y + near, seen.y + seen.height - near);
        let past = if y < top {
            y - top
        } else if y > end {
            y - end
        } else {
            continue;
        };
        scroll.by(past * FASTER * seconds);
    }
}

/// The line where what is carried will land, or the row that takes it in.
#[compost]
fn landing<K: Clone + Eq + Hash + 'static>(
    asked: State<Asked<K>>,
    up: State<Option<Up<K>>>,
    place: Handler<K, Option<FloatRect>>,
    gap: Dp,
) {
    let to = up.with(|up| {
        let up = up.as_ref().filter(|up| up.refused.is_none())?;
        up.to.clone()
    });
    let Some((to, rect)) = to.and_then(|to| Some((to.clone(), place.call(to.at)?))) else {
        return;
    };
    let line = Ditto::colors().primary;
    let at = |x: f32, y: f32, wide: f32, high: f32| {
        Modifier::new()
            .offset(Dp::from_pixels_f32(x), Dp::from_pixels_f32(y))
            .size(Dp::from_pixels_f32(wide), Dp::from_pixels_f32(high))
    };
    let drawn = if to.side == DropSide::Into {
        at(rect.x, rect.y, rect.width, rect.height)
            .background_with_shape(line.with_alpha(0.16), rounded(Dp(8.0)))
    } else {
        let deep = px(asked.with(|asked| asked.deep(&to.at)));
        let half = gap.to_pixels_f32() / 2.0;
        let y = if to.side == DropSide::Before {
            rect.y - half
        } else {
            rect.y + rect.height + half
        };
        at(rect.x + deep, y - px(1.0), rect.width - deep, px(2.0))
            .background_with_shape(line, rounded(Dp(1.0)))
    };
    // Laid over the rows without making the list any longer.
    boxed()
        .modifier(Modifier::new().size(Dp::ZERO, Dp::ZERO))
        .children(move || {
            spacer().modifier(drawn.clone());
        });
}

/// What is carried, above everything, so that no panel cuts it.
#[compost]
fn carried_face<K: Clone + Eq + Hash + 'static>(up: State<Option<Up<K>>>, row: CallbackWith<K>) {
    let Some(now) = up.get() else { return };
    popup(Lifted(now.at)).child(move || {
        let (rows, by, stood) = (now.rows.len(), now.by.clone(), now.stood);
        let refused = now.refused.clone().unwrap_or_default();
        column().item_spacing(Dp(4.0)).children(move || {
            let by = by.clone();
            boxed().children(move || {
                let shape = rounded(Dp(8.0));
                let by = by.clone();
                boxed()
                    .modifier(
                        Modifier::new()
                            .width(Dp::from_pixels_f32(stood.width))
                            .outer_shadow(Elevation::Popup, shape)
                            .clip_shape(shape)
                            .background(Ditto::colors().surface_bright),
                    )
                    .children(move || {
                        row.call(by.clone());
                    });
                if rows > 1 {
                    count_badge(rows).modifier(
                        Modifier::new()
                            .align(Alignment::TopEnd)
                            .offset(Dp(6.0), Dp(-6.0)),
                    );
                }
            });
            if !refused.is_empty() {
                let refused = refused.clone();
                boxed()
                    .modifier(Modifier::new().padding(room(12.0, 0.0, 0.0, 0.0)))
                    .children(move || {
                        tooltip_body(refused.clone(), Vec::new());
                    });
            }
        });
    });
}
