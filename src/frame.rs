//! The frame every value sits in.

use crate::{
    kit::*,
    press::{OFF, SMALL},
    tooltip, with_ink,
};

/// How a field stands: what its ring says of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ring {
    Rest,
    Pointed,
    Focused,
    Warned,
    Wrong,
}

impl Ring {
    /// The one that says most: wrong first, then focused, then pointed at.
    pub(crate) const fn of(wrong: bool, focused: bool, pointed: bool) -> Self {
        if wrong {
            Self::Wrong
        } else if focused {
            Self::Focused
        } else if pointed {
            Self::Pointed
        } else {
            Self::Rest
        }
    }

    fn line(self) -> (Color, Dp) {
        let colors = Ditto::colors();
        match self {
            Self::Rest => (colors.edge, Dp(1.0)),
            Self::Pointed => (colors.outline, Dp(1.0)),
            Self::Focused => (colors.primary, Dp(2.0)),
            Self::Warned => (colors.warning, Dp(1.0)),
            Self::Wrong => (colors.error, Dp(2.0)),
        }
    }
}

pub(crate) const FIELD_FILL: f32 = 0.52;

/// The frame every value sits in: its ground, its ring drawn inside so that nothing moves, and its slots from left to
/// right: the axis's edge, `lead`, `content`, `trail`. `fill` is where the value stands in its range, 0 to 1, always
/// from the left edge, on a track within the ring.
#[compost]
pub(crate) fn field_frame(
    ring: Ring,
    content: RenderSlot,
    modifier: Option<Modifier>,
    enabled: Option<bool>,
    axis: Option<Color>,
    fill: Option<f32>,
    height: Option<Dp>,
    lines: Option<bool>,
    gap: Option<Dp>,
    ground: Option<Color>,
    side: Option<Dp>,
    end: Option<Dp>,
    lead: Option<RenderSlot>,
    trail: Option<RenderSlot>,
) {
    let colors = Ditto::colors();
    let sizes = Ditto::sizes();
    let radius = sizes.field_radius;
    let shape = rounded(radius);
    let (line, width) = ring.line();
    let height = height.unwrap_or(sizes.control);
    let lines = lines.unwrap_or(false);
    let side = side.unwrap_or(sizes.field_padding);
    let end = end.unwrap_or(side);
    let strength = if enabled.unwrap_or(true) { 1.0 } else { OFF };
    let dimmed = modifier.unwrap_or_default().alpha(strength);
    let sized = if lines {
        dimmed.size_in(None, None, Some(height), None)
    } else {
        dimmed.height(height)
    };
    boxed()
        .modifier(
            sized
                .background_with_shape(ground.unwrap_or(colors.well), shape)
                .clip_shape(shape),
        )
        .propagate_min_constraints(true)
        .children(move || {
            if fill.is_some() || axis.is_some() {
                track(ring, fill.unwrap_or(0.0), rounded(Dp(radius.0 - 2.0))).axis_optional(axis);
            }
            let start = side.0 + if axis.is_some() { 3.0 } else { 0.0 };
            row()
                .modifier(Modifier::new().fill_max_width().padding(Padding::new(
                    Dp(start),
                    Dp::ZERO,
                    Dp(end.0),
                    Dp::ZERO,
                )))
                .item_spacing(gap.unwrap_or(Dp(6.0)))
                .cross_axis_alignment(if lines {
                    CrossAxisAlignment::Start
                } else {
                    CrossAxisAlignment::Center
                })
                .children(move || {
                    // On a ground of its own, it is not coloured by the row it stands in.
                    with_ink(None, || {
                        if let Some(lead) = lead {
                            lead.render();
                        }
                        content.render();
                        if let Some(trail) = trail {
                            trail.render();
                        }
                    });
                });
            spacer().modifier(
                Modifier::new()
                    .match_parent_size()
                    .inside_line(width, line, shape),
            );
        });
}

#[compost]
fn track(ring: Ring, fill: f32, shape: Shape, axis: Option<Color>) {
    let colors = Ditto::colors();
    boxed()
        .modifier(
            Modifier::new()
                .match_parent_size()
                .padding_all(Dp(2.0))
                .clip_shape(shape),
        )
        .children(move || {
            if fill > 0.0 {
                boxed()
                    .modifier(
                        Modifier::new()
                            .fill_max_height()
                            .fill_max_width_fraction(fill.clamp(0.0, 1.0))
                            .background(colors.track.with_alpha(FIELD_FILL)),
                    )
                    .children(move || {
                        if ring != Ring::Focused && ring != Ring::Wrong {
                            spacer().modifier(
                                Modifier::new()
                                    .align(Alignment::BottomStart)
                                    .padding(Padding::new(Dp(4.0), Dp::ZERO, Dp::ZERO, Dp::ZERO))
                                    .fill_max_width()
                                    .height(Dp(2.0))
                                    .background(colors.primary),
                            );
                        }
                    });
            }
            if let Some(axis) = axis {
                spacer().modifier(
                    Modifier::new()
                        .fill_max_height()
                        .width(Dp(3.0))
                        .background(axis),
                );
            }
        });
}

/// # field_button
///
/// A control within a field, at its end: 20 square, or 40 by touch.
///
/// ## Parameters
///
/// - `symbol` — its picture.
/// - `name` — what it does, in a tooltip.
/// - `on_click` — does it.
/// - `modifier` — layout and drawing around it.
/// - `tint` — the picture's colour.
/// - `size` — how large the picture is, 14 dp unless said otherwise.
#[compost]
pub fn field_button(
    symbol: Symbol,
    #[prop(into)] name: String,
    on_click: Callback,
    modifier: Option<Modifier>,
    tint: Option<Color>,
    size: Option<Dp>,
) {
    let touch = Ditto::touch();
    let across = Dp(if touch { 40.0 } else { 20.0 });
    let size = if touch {
        Dp(20.0)
    } else {
        size.unwrap_or(Dp(14.0))
    };
    let tint = tint.unwrap_or(Ditto::colors().on_surface_variant);
    let modifier = modifier.unwrap_or_default();
    tooltip(name.clone(), move || {
        let name = name.clone();
        boxed()
            .modifier(pressable(
                modifier.clone().size(across, across),
                Pressable::new(SMALL),
                on_click,
            ))
            .alignment(Alignment::Center)
            .children(move || {
                icon(symbol).label(name.clone()).size(size).tint(tint);
            });
    });
}

/// Set by hand here rather than inherited: the dot before a row's name.
#[compost]
pub(crate) fn changed_dot(modifier: Option<Modifier>) {
    spacer().modifier(
        modifier
            .unwrap_or_default()
            .size(Dp(6.0), Dp(6.0))
            .background_with_shape(Ditto::colors().warning, Shape::CAPSULE),
    );
}
