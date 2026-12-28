//! What says there is more to scroll to.

use std::time::Duration;

use compost_components::md3::{
    lazy_grid::LazyGridState,
    lazy_list::LazyListState,
    modifier::ModifierExt as _,
    scrollable::{ScrollState, remember_scroll_state},
};
use compost_ui::{PointerEventPass, provide_context, use_context, with_frame_time};

use crate::{Scrolled, kit::*, middle_scroll, scrollbar, scrollbar::rows};

/// How far the content fades out at an edge with more past it, which a lit row is kept clear of.
pub(crate) const FADE: Dp = Dp(40.0);

/// How far what scrolls away under something that stands still fades out there, once that much of it has gone.
const SOFT: Dp = Dp(16.0);

/// Has what `under` holds fade out at its top into whatever lies behind it, the more the further it has scrolled `gone`,
/// in pixels.
pub(crate) fn fades_up(under: Modifier, gone: impl Fn() -> f32 + 'static) -> Modifier {
    under.vertical_alpha_gradient(move |height| {
        let soft = SOFT.to_pixels_f32().round();
        let share = (gone() / soft).clamp(0.0, 1.0);
        let whole = [1.0, 1.0];
        [
            [0.0, 1.0 - share],
            [(soft / height).min(1.0), 1.0],
            whole,
            whole,
            whole,
            whole,
        ]
    })
}

/// How an area shows that there is more.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScrollKind {
    /// A fade with an arrow at its edges.
    Fade,
    /// A [`scrollbar`] over its right edge.
    Bar,
}

/// What scrolls the content of a [`scroll_hints`].
#[derive(Clone, Copy, PartialEq)]
pub enum Hinted {
    /// A column.
    Column(ScrollState),
    /// A list.
    List(LazyListState),
    /// A grid.
    Grid(LazyGridState),
    /// Rows that are drawn by hand, and how many there are.
    Rows(ScrollState, usize),
}

impl From<ScrollState> for Hinted {
    fn from(state: ScrollState) -> Self {
        Self::Column(state)
    }
}

impl From<LazyListState> for Hinted {
    fn from(state: LazyListState) -> Self {
        Self::List(state)
    }
}

impl From<LazyGridState> for Hinted {
    fn from(state: LazyGridState) -> Self {
        Self::Grid(state)
    }
}

impl Hinted {
    fn state(self) -> ScrollState {
        match self {
            Self::Column(state) | Self::Rows(state, _) => state,
            Self::List(state) => state.into(),
            Self::Grid(state) => state.into(),
        }
    }

    /// Of how many rows it is, 0 where it has none.
    fn rows(self) -> usize {
        match self {
            Self::Column(_) => 0,
            Self::List(state) => state.total_items_count(),
            Self::Grid(state) => rows(state),
            Self::Rows(_, count) => count,
        }
    }
}

impl Scrolled for Hinted {
    fn offset(&self) -> f32 {
        match self {
            Self::Column(state) | Self::Rows(state, _) => state.offset(),
            Self::List(state) => state.offset(),
            Self::Grid(state) => state.offset(),
        }
    }

    fn viewport(&self) -> f32 {
        match self {
            Self::Column(state) | Self::Rows(state, _) => state.viewport(),
            Self::List(state) => state.viewport(),
            Self::Grid(state) => state.viewport(),
        }
    }

    fn content(&self) -> f32 {
        match self {
            Self::Column(state) | Self::Rows(state, _) => state.content(),
            Self::List(state) => state.content(),
            Self::Grid(state) => state.content(),
        }
    }

    fn to(&self, offset: f32) {
        match self {
            Self::Column(state) | Self::Rows(state, _) => state.to(offset),
            Self::List(state) => state.to(offset),
            Self::Grid(state) => state.to(offset),
        }
    }
}

/// Above how many heights of the area what it scrolls has a bar, under how many the fade again, and above how many rows.
const BAR_HEIGHTS: f32 = 3.0;
const FADE_HEIGHTS: f32 = 2.0;
const BAR_ROWS: usize = 200;

/// How long nothing scrolls before the person has done scrolling.
const REST: Duration = Duration::from_millis(200);

/// Whether what is `content` long, seen `viewport` at a time, of `rows` rows (0 where it has none) has a bar, where it
/// `had` one or not.
pub(crate) fn barred(had: bool, content: f32, viewport: f32, rows: usize) -> bool {
    if viewport <= 0.0 {
        had
    } else if rows > BAR_ROWS || content > viewport * BAR_HEIGHTS {
        true
    } else {
        had && content >= viewport * FADE_HEIGHTS
    }
}

/// # scroll_hints
///
/// Says there is more above or below what `state` scrolls.
///
/// What ends soon fades out there itself into whatever lies behind it, under an arrow that scrolls on when pressed; the
/// hint paints no ground of its own. What is longer than 3 heights, or 200 rows, has a [`scrollbar`] over its right edge
/// instead. Which of the two is decided as the area opens; it changes past those marks, back to the fade only under 2
/// heights, and never while the person scrolls. By touch it is the fade, however long: a finger scrolls anywhere, and a
/// bar would stand in its way.
///
/// ## Parameters
///
/// - `state` — what scrolls the content.
/// - `content` — what scrolls.
/// - `modifier` — layout around it.
/// - `kind` — has it be a fade or a bar, however long it is.
#[compost]
pub fn scroll_hints(
    #[prop(into)] state: Hinted,
    content: RenderSlot,
    modifier: Option<Modifier>,
    kind: Option<ScrollKind>,
) {
    // Nothing is measured before the first frame, and a state then says there is more to come: no hint flashes up for it.
    let measured = remember(|| false);
    let source = remember(InteractionState::new);
    // A button or finger down, as on the bar's thumb: between two moves nothing scrolls, and yet the person does.
    let pressed = remember(|| false);
    let long = remember(|| false);
    watch_length(state, measured, pressed, long);
    let decided = if long.get() && !Ditto::touch() {
        ScrollKind::Bar
    } else {
        ScrollKind::Fade
    };
    let bar = kind.unwrap_or(decided) == ScrollKind::Bar;
    let step = Dp(240.0).to_pixels_f32();
    let heard = modifier
        .unwrap_or_default()
        .hoverable(source, true)
        .pointer_input_once(move |mut scope| async move {
            loop {
                let event = scope.await_pointer_event(PointerEventPass::Initial).await;
                if event.is_cancelled() {
                    return;
                }
                if event.is_press() && event.is_pointer_inside() {
                    pressed.set_if_changed(true);
                } else if event.is_release() {
                    pressed.set_if_changed(false);
                }
            }
        });
    boxed().modifier(heard).children(move || {
        hinted(state, content, measured, bar, step);
        if bar {
            boxed()
                .modifier(Modifier::new().match_parent_size())
                .alignment(Alignment::TopEnd)
                .children(move || {
                    scrollbar(state).pointed(source.with(InteractionState::is_hovered));
                });
        }
    });
}

/// Keeps `long`, whether what `state` scrolls is to have a bar.
#[compost]
fn watch_length(state: Hinted, measured: State<bool>, pressed: State<bool>, long: State<bool>) {
    let viewport = state.viewport();
    let bar = if pressed.get() || state.state().is_scroll_in_progress() {
        long.get()
    } else {
        barred(long.get(), state.content(), viewport, state.rows())
    };
    // Where it is scrolled to tells only whether it rests, which matters only while one is to become the other.
    let offset = if bar == long.get() {
        0.0
    } else {
        state.offset()
    };
    launch((bar, offset.to_bits(), viewport > 0.0), async move {
        if viewport <= 0.0 {
            return;
        }
        // At once as it opens; later once what scrolls has rested, as between two turns of the wheel it is not in
        // progress.
        if measured.get() && bar != long.get() {
            delay(REST).await;
        }
        long.set_if_changed(bar);
        measured.set_if_changed(true);
    });
}

/// The content with its fades and arrows, which go at once as a bar comes: never both.
#[compost]
fn hinted(state: Hinted, content: RenderSlot, measured: State<bool>, bar: bool, step: f32) {
    let scroll = state.state();
    // What there is to scroll as it opens stands there at once; a hint fades in and out only as the person scrolls.
    let opened = remember(|| false);
    launch(measured.get(), async move {
        if measured.get() {
            with_frame_time(|_| ()).await;
            opened.set_if_changed(true);
        }
    });
    let fast = if opened.get() {
        AnimationSpec::tween(Ditto::motion().fast())
    } else {
        AnimationSpec::Snap
    };
    let hints = measured.get() && !bar;
    let shown = |more: bool| if hints && more { 1.0 } else { 0.0 };
    let above = animate_float_as_state(shown(scroll.can_scroll_backward()), fast);
    let below = animate_float_as_state(shown(scroll.can_scroll_forward()), fast);
    let fades = Modifier::new().vertical_alpha_gradient(move |height| {
        let fade = FADE.to_pixels_f32().min(height / 2.0).round() / height;
        let (above, below) = if bar {
            (0.0, 0.0)
        } else {
            (above.value(), below.value())
        };
        [
            [0.0, 1.0 - above],
            [fade / 2.0, 1.0 - 0.85 * above],
            [fade, 1.0],
            [1.0 - fade, 1.0],
            [1.0 - fade / 2.0, 1.0 - 0.85 * below],
            [1.0, 1.0 - below],
        ]
    });
    boxed().modifier(fades).children_shared(content);
    if bar {
        return;
    }
    let arrow = |symbol, share: f32, place, by: f32| {
        if share > 0.0 {
            boxed()
                .modifier(pressable(
                    Modifier::new()
                        .align(place)
                        .alpha(share)
                        .padding_all(Dp(2.0))
                        .size(Dp(24.0), Dp(24.0)),
                    Pressable::new(Shape::CAPSULE),
                    move || scroll.animate_scroll_by(by),
                ))
                .alignment(Alignment::Center)
                .children(move || {
                    icon(symbol)
                        .size(Dp(24.0))
                        .tint(Ditto::colors().on_surface_variant);
                });
        }
    };
    arrow(
        DittoIcons::KEYBOARD_ARROW_UP,
        above.value(),
        Alignment::TopCenter,
        -step,
    );
    arrow(
        DittoIcons::KEYBOARD_ARROW_DOWN,
        below.value(),
        Alignment::BottomCenter,
        step,
    );
}

/// Scrolls `list` until the row at `index` shows whole: one near an edge by what is missing of it, one further away to
/// the middle. With `clear` it also comes out from under the fade there, as a row the keys go to does.
pub fn reveal(list: LazyListState, index: usize, clear: bool) {
    let seen = list.visible_items();
    let (Some(first), Some(last)) = (seen.first(), seen.last()) else {
        return;
    };
    let spacing = list.item_spacing();
    let (top, size) = if let Some(row) = seen.iter().find(|row| row.index == index) {
        (row.offset, row.size)
    } else if index + 1 == first.index {
        // The next one past an edge, as the arrows step to it.
        (first.offset - spacing - last.size, last.size)
    } else if index == last.index + 1 {
        (last.offset + last.size + spacing, last.size)
    } else {
        list.animate_scroll_to_item(index.saturating_sub(seen.len() / 2));
        return;
    };
    let end = list.viewport_end_offset();
    let fade = if clear {
        FADE.to_pixels_f32()
            .round()
            .min(((end - size).max(0.0) / 2.0).floor())
    } else {
        0.0
    };
    let by = if top < fade {
        top - fade
    } else {
        (top + size - end + fade).max(0.0)
    };
    if by != 0.0 {
        ScrollState::from(list).scroll_by(by);
    }
}

/// # scroll_column
///
/// A column that scrolls with its [`scroll_hints`].
///
/// ## Parameters
///
/// - `content` — what scrolls.
/// - `modifier` — layout around it.
/// - `state` — what scrolls it, its own unless given one.
/// - `kind` — has its hints be a fade or a bar, however long it is.
#[compost]
pub fn scroll_column(
    content: RenderSlot,
    modifier: Option<Modifier>,
    state: Option<ScrollState>,
    kind: Option<ScrollKind>,
) {
    let own = remember_scroll_state();
    let state = state.unwrap_or(own);
    provide_context(LocalScroll(state), move || {
        scroll_hints(state, move || {
            column()
                .modifier(Modifier::new().vertical_scroll(state.controller()))
                .children_shared(content);
        })
        .modifier(middle_scroll(modifier.unwrap_or_default(), state))
        .kind_optional(kind);
    });
}

/// What a list in a panel lies in and may scroll, as while something is dragged to its edge.
#[derive(Clone, Copy, PartialEq)]
struct LocalScroll(ScrollState);

pub(crate) fn local_scroll() -> Option<ScrollState> {
    use_context::<LocalScroll>().map(|scroll| scroll.get().0)
}
