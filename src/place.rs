//! Where popups open.

use compost_ui::{
    LayoutCoordinates, Px, PxPosition, PxRect, modifier::FocusModifierExt as _,
    popup::PopupPositionProvider, provide_context, use_context,
};

use crate::kit::*;

/// The side of its owner a popup opens on; where the window has no room there it takes the other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Side {
    /// Under it.
    #[default]
    Below,
    /// Over it.
    Above,
    /// To its right.
    Right,
    /// To its left.
    Left,
}

/// How a popup stands along that side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Along {
    /// At its owner's start.
    #[default]
    Start,
    /// At its owner's middle.
    Middle,
    /// At its owner's end.
    End,
}

/// Where a popup of `size` opens: `gap` from `owner` on `side`, turned to the other side where the window ends, and moved
/// along only as far as the window's end asks for, `margin` clear of it. All in pixels.
pub(crate) fn place_beside(
    owner: PxRect,
    size: PxSize,
    window: PxSize,
    side: Side,
    along: Along,
    gap: Px,
    margin: Px,
) -> PxPosition {
    let fits = |side| match side {
        Side::Below => owner.bottom() + gap + size.height <= window.height - margin,
        Side::Above => owner.y - gap - size.height >= margin,
        Side::Right => owner.right() + gap + size.width <= window.width - margin,
        Side::Left => owner.x - gap - size.width >= margin,
    };
    let other = match side {
        Side::Below => Side::Above,
        Side::Above => Side::Below,
        Side::Right => Side::Left,
        Side::Left => Side::Right,
    };
    let on = if !fits(side) && fits(other) {
        other
    } else {
        side
    };
    let along = |from: Px, to: Px, length: Px| match along {
        Along::Start => from,
        Along::Middle => (from + to - length) / 2,
        Along::End => to - length,
    };
    let x = match on {
        Side::Right => owner.right() + gap,
        Side::Left => owner.x - gap - size.width,
        _ => along(owner.x, owner.right(), size.width),
    };
    let y = match on {
        Side::Below => owner.bottom() + gap,
        Side::Above => owner.y - gap - size.height,
        _ => along(owner.y, owner.bottom(), size.height),
    };
    PxPosition::new(
        within(x, size.width, window.width, margin),
        within(y, size.height, window.height, margin),
    )
}

/// `at` moved so that `length` from it lies within `room`, its start kept in where both ends cannot be.
pub(crate) fn within(at: Px, length: Px, room: Px, margin: Px) -> Px {
    at.min(room - margin - length).max(margin)
}

/// Where the panel stands that a part is in.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct PanelAround(State<Option<PxRect>>);

impl PanelAround {
    pub(crate) fn remember() -> Self {
        Self(remember(|| None))
    }

    /// That of the panel this is in.
    pub(crate) fn here() -> Option<Self> {
        use_context::<Within>().and_then(|within| within.get().0)
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Within(Option<PanelAround>);

/// Gives `around` to what `content` calls: where the panel stands that it is in, or none.
pub(crate) fn with_panel_around(around: Option<PanelAround>, content: impl FnOnce()) {
    provide_context(Within(around), content);
}

/// Tells what is in a panel where that panel is, for what opens [`clear`](Beside::clear) of it.
pub(crate) fn tells_where(modifier: Modifier, around: PanelAround) -> Modifier {
    modifier.on_layout_coordinates(move |now: LayoutCoordinates| {
        let at = now.window_bounds();
        around.0.set_if_changed(Some(PxRect {
            x: Px::from_f32(at.x.round()),
            y: Px::from_f32(at.y.round()),
            width: now.local_size.width,
            height: now.local_size.height,
        }));
    })
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Beside {
    side: Side,
    along: Along,
    gap: Px,
    margin: Px,
    clear: Option<PanelAround>,
}

impl Beside {
    pub(crate) fn new(side: Side, along: Along, gap: Px) -> Self {
        Self {
            side,
            along,
            gap,
            margin: Px::ZERO,
            clear: None,
        }
    }

    pub(crate) fn margin(self, margin: Px) -> Self {
        Self { margin, ..self }
    }

    /// Beside the whole panel that its owner is in, so that the panel's other values stay in sight.
    pub(crate) fn clear(self, clear: Option<PanelAround>) -> Self {
        Self { clear, ..self }
    }
}

impl PopupPositionProvider for Beside {
    fn calculate_position(
        &self,
        anchor_bounds: PxRect,
        window_size: PxSize,
        popup_content_size: PxSize,
    ) -> PxPosition {
        let clear = self.clear.and_then(|around| around.0.get());
        place_beside(
            clear.map_or(anchor_bounds, |panel| PxRect {
                x: panel.x,
                width: panel.width,
                ..anchor_bounds
            }),
            popup_content_size,
            window_size,
            self.side,
            self.along,
            self.gap,
            self.margin,
        )
    }
}
