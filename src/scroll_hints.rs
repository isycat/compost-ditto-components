//! What says there is more to scroll to.

use compost_components::md3::{
    lazy_list::LazyListController, modifier::ModifierExt as _, scrollable::ScrollableController,
};
use compost_ui::{
    FloatRect, LayoutCoordinates, PxPosition, modifier::FocusModifierExt as _, provide_context,
    use_context,
};

use crate::kit::*;

/// What scrolls: how far it has gone, how much of it shows, and moving it.
#[derive(Clone, Copy, PartialEq)]
pub struct Scroll(
    pub(crate) State<ScrollableController>,
    /// Where it shows in the window, in pixels.
    pub(crate) State<FloatRect>,
);

impl Scroll {
    /// Keeps where something is scrolled to for as long as what calls this stands.
    pub fn remember() -> Self {
        Self(
            remember(ScrollableController::new),
            remember(FloatRect::default),
        )
    }

    /// How far down it is, in pixels.
    pub fn offset(self) -> f32 {
        self.0.with(|now| -now.child_position().y)
    }

    /// How far it goes, in pixels.
    pub fn most(self) -> f32 {
        self.0.with(|now| now.scroll_extent().height.to_f32())
    }

    /// How much of it shows, in pixels.
    pub fn viewport(self) -> f32 {
        self.0.with(|now| now.visible_size().height.to_f32())
    }

    /// Goes to `offset` pixels down at once.
    pub fn to(self, offset: f32) {
        let offset = offset.clamp(0.0, self.most().max(0.0));
        if offset != self.offset() {
            self.0
                .with_mut(|now| now.set_scroll_position(PxPosition::from_f32_xy(0.0, -offset)));
        }
    }

    /// Glides `by` pixels on.
    pub fn glide(self, by: f32) {
        let to = -(self.offset() + by);
        self.0
            .with_mut(|now| now.animate_scroll_to(PxPosition::from_f32_xy(0.0, to)));
    }

    /// Scrolls `under`'s content.
    pub fn scrolls(self, under: Modifier) -> Modifier {
        under
            .on_layout_coordinates(move |here: LayoutCoordinates| {
                self.1.set_if_changed(here.window_bounds());
            })
            .vertical_scroll(self.0)
    }

    /// Moves it at once by `by` pixels.
    pub(crate) fn by(self, by: f32) {
        self.to(self.offset() + by);
    }
}

/// What a list in a panel lies in and may scroll, as while something is dragged to its edge.
#[derive(Clone, Copy, PartialEq)]
struct Around(Option<Scroll>);

pub(crate) fn scroll_around() -> Option<Scroll> {
    use_context::<Around>().and_then(|around| around.get().0)
}

/// # scroll_hints
///
/// Says there is more above or below what scrolls: the content itself fades out there into whatever lies behind it,
/// under an arrow that scrolls on when pressed. The hint paints no ground of its own.
///
/// ## Parameters
///
/// - `scroll` — what the content scrolls by.
/// - `content` — what scrolls.
/// - `modifier` — layout around it.
#[compost]
pub fn scroll_hints(scroll: Scroll, content: RenderSlot, modifier: Option<Modifier>) {
    let fast = tween(Ditto::motion().fast());
    let shown = |shows: bool| if shows { 1.0 } else { 0.0 };
    let above = animate_number(shown(scroll.offset() > 0.5), fast) as f32;
    let below = animate_number(shown(scroll.offset() < scroll.most() - 0.5), fast) as f32;
    boxed()
        .modifier(modifier.unwrap_or_default())
        .children(move || {
            boxed()
                .modifier(Modifier::new().edge_fade(Dp(40.0), above, below))
                .children_shared(content);
            if above > 0.0 {
                hint_arrow(scroll, true, above);
            }
            if below > 0.0 {
                hint_arrow(scroll, false, below);
            }
        });
}

#[compost]
fn hint_arrow(scroll: Scroll, up: bool, share: f32) {
    let (symbol, place, by) = if up {
        (DittoIcons::KEYBOARD_ARROW_UP, Alignment::TopCenter, -240.0)
    } else {
        (
            DittoIcons::KEYBOARD_ARROW_DOWN,
            Alignment::BottomCenter,
            240.0,
        )
    };
    boxed()
        .modifier(pressable(
            Modifier::new()
                .align(place)
                .alpha(share)
                .padding_all(Dp(2.0))
                .size(Dp(24.0), Dp(24.0)),
            Pressable::new(Shape::CAPSULE),
            move || scroll.glide(Dp(by).to_pixels_f32()),
        ))
        .alignment(Alignment::Center)
        .children(move || {
            icon(symbol)
                .size(Dp(24.0))
                .tint(Ditto::colors().on_surface_variant);
        });
}

/// # scroll_column
///
/// A column that scrolls, with its [`scroll_hints`].
///
/// ## Parameters
///
/// - `content` — what scrolls.
/// - `modifier` — layout around it.
/// - `scroll` — what it scrolls by, its own unless given one.
#[compost]
pub fn scroll_column(content: RenderSlot, modifier: Option<Modifier>, scroll: Option<Scroll>) {
    let own = Scroll::remember();
    let scroll = scroll.unwrap_or(own);
    provide_context(Around(Some(scroll)), move || {
        scroll_hints(scroll, move || {
            column()
                .modifier(scroll.scrolls(Modifier::new()))
                .children_shared(content);
        })
        .modifier(modifier.unwrap_or_default());
    });
}

/// How far to scroll for what lies from `start` to `end` of a view `room` long to show, in pixels.
pub(crate) fn into_view(start: f32, end: f32, room: f32) -> f32 {
    let over = end - room;
    if (start >= 0.0 && over <= 0.0) || (start < 0.0 && over > 0.0) {
        0.0
    } else if start.abs() < over.abs() {
        start
    } else {
        over
    }
}

/// What a long list that makes only the rows that show scrolls by.
#[derive(Clone, Copy, PartialEq)]
pub struct LazyScroll {
    pub(crate) list: State<LazyListController>,
    pub(crate) scroll: Scroll,
}

impl LazyScroll {
    /// Keeps where a list is scrolled to for as long as what calls this stands.
    pub fn remember() -> Self {
        Self {
            list: remember(LazyListController::new),
            scroll: Scroll::remember(),
        }
    }

    /// Scrolls so that row `index` is the first that shows.
    pub fn to_row(self, index: usize) {
        self.list
            .with_mut(|list| list.scroll_to_item(index, Dp::ZERO));
    }

    /// The rows that show now, whole or in part.
    pub fn shown(self) -> std::ops::Range<usize> {
        let (top, room) = (self.scroll.offset(), self.scroll.viewport());
        self.list.with(|list| {
            let bounds = |at| {
                list.item_bounds(at)
                    .map(|(start, size)| (start.to_f32(), (start + size).to_f32()))
            };
            let first = halved(list.item_count(), |at| {
                bounds(at).is_some_and(|(_, end)| end <= top)
            });
            let end = halved(list.item_count(), |at| {
                bounds(at).is_some_and(|(start, _)| start < top + room)
            });
            first..end.max(first)
        })
    }

    /// Whether row `index` shows whole.
    pub(crate) fn shows(self, index: usize) -> bool {
        let (top, room) = (self.scroll.offset(), self.scroll.viewport());
        let bounds = self.list.with(|list| list.item_bounds(index));
        bounds.is_some_and(|(start, size)| {
            start.to_f32() >= top - 0.5 && (start + size).to_f32() <= top + room + 0.5
        })
    }
}

impl From<LazyScroll> for Scroll {
    fn from(lazy: LazyScroll) -> Self {
        lazy.scroll
    }
}

/// How many of `count` in order pass, where all that do come first.
fn halved(count: usize, passes: impl Fn(usize) -> bool) -> usize {
    let (mut low, mut high) = (0, count);
    while low < high {
        let middle = usize::midpoint(low, high);
        if passes(middle) {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    low
}
