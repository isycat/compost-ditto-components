//! Where popups open.

use compost_ui::{
    Dp, PxPosition,
    popup::{PopupPositionInput, PopupPositionPolicy},
};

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

/// The edges of something, in whole pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Edges {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// Where a popup of `size` opens: `gap` from `owner` on `side`, turned to the other side where the `window` ends, and
/// moved along only as far as the window's end asks for, `margin` clear of it. All in pixels.
pub(crate) fn place_beside(
    owner: Edges,
    size: [i32; 2],
    window: [i32; 2],
    side: Side,
    along: Along,
    gap: i32,
    margin: i32,
) -> [i32; 2] {
    let fits = |side| match side {
        Side::Below => owner.bottom + gap + size[1] <= window[1] - margin,
        Side::Above => owner.top - gap - size[1] >= margin,
        Side::Right => owner.right + gap + size[0] <= window[0] - margin,
        Side::Left => owner.left - gap - size[0] >= margin,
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
    let along = |from: i32, to: i32, length: i32| match along {
        Along::Start => from,
        Along::Middle => (from + to - length) / 2,
        Along::End => to - length,
    };
    let x = match on {
        Side::Right => owner.right + gap,
        Side::Left => owner.left - gap - size[0],
        _ => along(owner.left, owner.right, size[0]),
    };
    let y = match on {
        Side::Below => owner.bottom + gap,
        Side::Above => owner.top - gap - size[1],
        _ => along(owner.top, owner.bottom, size[1]),
    };
    [
        within(x, size[0], window[0], margin),
        within(y, size[1], window[1], margin),
    ]
}

/// `at` moved so that `length` from it lies within `room`, its start kept in where both ends cannot be.
pub(crate) fn within(at: i32, length: i32, room: i32, margin: i32) -> i32 {
    at.min(room - margin - length).max(margin)
}

/// The owner of a popup, its size and its window's, in whole pixels from the window's corner.
pub(crate) fn measured(input: &PopupPositionInput) -> (Edges, [i32; 2], [i32; 2]) {
    let owner = input.anchor.window_bounds();
    let bounds = input.bounds;
    let whole = |value: f32| value.round() as i32;
    (
        Edges {
            left: whole(owner.x - bounds.x),
            top: whole(owner.y - bounds.y),
            right: whole(owner.x + owner.width - bounds.x),
            bottom: whole(owner.y + owner.height - bounds.y),
        },
        [input.popup_size.width.0, input.popup_size.height.0],
        [whole(bounds.width), whole(bounds.height)],
    )
}

pub(crate) fn in_window(input: &PopupPositionInput, at: [i32; 2]) -> PxPosition {
    PxPosition::from_f32_xy(input.bounds.x + at[0] as f32, input.bounds.y + at[1] as f32)
}

/// A popup beside the node it is called in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Beside {
    pub side: Side,
    pub along: Along,
    pub gap: Dp,
    pub margin: Dp,
}

impl PopupPositionPolicy for Beside {
    fn position(&self, input: &PopupPositionInput) -> PxPosition {
        let (owner, size, window) = measured(input);
        in_window(
            input,
            place_beside(
                owner,
                size,
                window,
                self.side,
                self.along,
                pixels(self.gap),
                pixels(self.margin),
            ),
        )
    }
}

pub(crate) fn pixels(size: Dp) -> i32 {
    size.to_pixels_f32().round() as i32
}
