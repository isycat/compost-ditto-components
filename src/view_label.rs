//! A few words on a thing in a view.

use crate::{kit::*, theme::SEMI_BOLD};

/// What a [`view_label`] says of its thing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ViewLabelKind {
    /// Which thing it is, or one short fact about it.
    #[default]
    Name,
    /// It is what the tool acts on.
    Target,
    /// What is wrong with it.
    Fault,
}

/// # view_label
///
/// A few words on a thing in a view while a tool or a check is on: its name, a fact, or both with a comma between them.
///
/// Solid, so that it reads on anything, of one size at every zoom, and no presses are for it. It stands 8 above its thing,
/// or below where there is no room; where two would touch, the one that isn't chosen gives way. A size that belongs to the
/// drawing is a [`dimension_text`](crate::dimension_text()) instead, and one being typed an
/// [`on_model_field`](crate::on_model_field()).
///
/// ## Parameters
///
/// - `words` — what it says.
/// - `modifier` — layout around it.
/// - `kind` — what that says of its thing.
#[compost]
pub fn view_label(
    #[prop(into)] words: String,
    modifier: Option<Modifier>,
    kind: Option<ViewLabelKind>,
) {
    let kind = kind.unwrap_or_default();
    let colors = Ditto::colors();
    let (ground, ink) = match kind {
        ViewLabelKind::Name => (colors.surface_high, colors.on_surface),
        ViewLabelKind::Target => (colors.secondary_container, colors.on_secondary_container),
        ViewLabelKind::Fault => (colors.error_container, colors.on_error_container),
    };
    let line = if kind == ViewLabelKind::Name {
        colors.line
    } else {
        Color::TRANSPARENT
    };
    let shape = rounded(Dp(6.0));
    boxed()
        .modifier(
            modifier
                .unwrap_or_default()
                .height(Dp(20.0))
                .background_with_shape(ground, shape)
                .inside_line(Dp(1.0), line, shape)
                .padding_symmetric(Dp(6.0), Dp::ZERO),
        )
        .alignment(Alignment::Center)
        .children(move || {
            text(words.clone())
                .style(TextStyle {
                    font_weight: SEMI_BOLD,
                    ..Ditto::types().caption
                })
                .color(ink);
        });
}
