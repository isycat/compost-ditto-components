//! What says there is more to scroll to.

use compost_components::md3::{modifier::ModifierExt as _, scrollable::ScrollableController};
use compost_ui::{PxPosition, provide_context, use_context};

use crate::kit::*;

/// What scrolls: how far it has gone, how much of it shows, and moving it.
#[derive(Clone, Copy, PartialEq)]
pub struct Scroll(pub(crate) State<ScrollableController>);

impl Scroll {
    /// Keeps where something is scrolled to for as long as what calls this stands.
    pub fn remember() -> Self {
        Self(remember(ScrollableController::new))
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
        under.vertical_scroll(self.0)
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
