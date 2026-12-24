//! Where popups open.

use compost_ui::{Px, PxPosition, PxRect, PxSize, popup::PopupPositionProvider};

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

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Beside {
    side: Side,
    along: Along,
    gap: Px,
    margin: Px,
}

impl Beside {
    pub(crate) fn new(side: Side, along: Along, gap: Px) -> Self {
        Self {
            side,
            along,
            gap,
            margin: Px::ZERO,
        }
    }

    pub(crate) fn margin(self, margin: Px) -> Self {
        Self { margin, ..self }
    }
}

impl PopupPositionProvider for Beside {
    fn calculate_position(
        &self,
        anchor_bounds: PxRect,
        window_size: PxSize,
        popup_content_size: PxSize,
    ) -> PxPosition {
        place_beside(
            anchor_bounds,
            popup_content_size,
            window_size,
            self.side,
            self.along,
            self.gap,
            self.margin,
        )
    }
}
