//! Words, counts and dots about something's state.

use crate::{
    kit::*,
    theme::{BOLD, SEMI_BOLD},
};

/// What kind of state a badge, a dot or a notice tells of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Tone {
    /// Nothing out of the ordinary.
    #[default]
    Quiet,
    /// What is on, or in hand.
    Chosen,
    /// As it should be.
    Good,
    /// Worth knowing; nothing has failed.
    Warning,
    /// Something has failed.
    Failed,
    /// Comes from outside: a board, a remote, a linked document.
    Outside,
}

impl Tone {
    pub(crate) fn ink(self) -> Color {
        let colors = Ditto::colors();
        match self {
            Self::Quiet => colors.outline,
            Self::Chosen => colors.primary,
            Self::Good => colors.success,
            Self::Warning => colors.warning,
            Self::Failed => colors.error,
            Self::Outside => colors.tertiary,
        }
    }

    /// The ground of what is filled in this tone, and the colour of what stands on it.
    pub(crate) fn fill(self) -> (Color, Color) {
        let colors = Ditto::colors();
        match self {
            Self::Quiet => (Ditto::tile(), colors.on_surface_variant),
            Self::Chosen => (colors.primary_container, colors.on_primary_container),
            Self::Good => (colors.success_container, colors.success),
            Self::Warning => (colors.warning_container, colors.on_warning_container),
            Self::Failed => (colors.error_container, colors.on_error_container),
            Self::Outside => (colors.tertiary_container, colors.on_tertiary_container),
        }
    }
}

/// # badge
///
/// A small word about something's state. It cannot be pressed: what can is a [`chip`](crate::chip).
///
/// ## Parameters
///
/// - `word` — the word.
/// - `modifier` — layout around it.
/// - `tone` — what kind of state it tells of.
/// - `icon` — a picture before it.
#[compost]
pub fn badge(
    #[prop(into)] word: String,
    modifier: Option<Modifier>,
    tone: Option<Tone>,
    icon: Option<Symbol>,
) {
    let (ground, ink) = tone.unwrap_or_default().fill();
    let style = TextStyle {
        font_weight: SEMI_BOLD,
        ..Ditto::types().caption
    };
    row()
        .modifier(
            modifier
                .unwrap_or_default()
                .height(Dp(20.0))
                .background_with_shape(ground, Shape::CAPSULE)
                .padding_symmetric(Dp(8.0), Dp::ZERO),
        )
        .item_spacing(Dp(4.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            if let Some(icon) = icon {
                crate::icon(icon).size(Dp(12.0)).tint(ink);
            }
            text(word.clone()).style(style).color(ink);
        });
}

/// # count_badge
///
/// How many are waiting; past ninety-nine it says 99+.
///
/// ## Parameters
///
/// - `count` — how many.
/// - `modifier` — layout around it.
#[compost]
pub fn count_badge(count: usize, modifier: Option<Modifier>) {
    let colors = Ditto::colors();
    let style = TextStyle {
        font_weight: BOLD,
        ..Ditto::types().caption
    };
    boxed()
        .modifier(
            modifier
                .unwrap_or_default()
                .size_in(Some(Dp(18.0)), None, None, None)
                .height(Dp(18.0))
                .background_with_shape(colors.error, Shape::CAPSULE)
                .padding_symmetric(Dp(5.0), Dp::ZERO),
        )
        .alignment(Alignment::Center)
        .children(move || {
            let says = if count > 99 {
                "99+".to_owned()
            } else {
                count.to_string()
            };
            text(says).style(style).color(colors.on_primary);
        });
}

/// # state_dot
///
/// A dot with the word that says what its colour means.
///
/// ## Parameters
///
/// - `word` — the word.
/// - `tone` — what kind of state it tells of.
/// - `modifier` — layout around it.
/// - `color` — the word's colour, [`Ditto::ink`] unless said otherwise.
#[compost]
pub fn state_dot(
    #[prop(into)] word: String,
    tone: Tone,
    modifier: Option<Modifier>,
    color: Option<Color>,
) {
    let color = color.unwrap_or_else(Ditto::ink);
    row()
        .modifier(modifier.unwrap_or_default())
        .item_spacing(Dp(8.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            dot(tone);
            text(word.clone()).color(color);
        });
}

#[compost]
pub(crate) fn dot(tone: Tone, modifier: Option<Modifier>) {
    spacer().modifier(
        modifier
            .unwrap_or_default()
            .size(Dp(8.0), Dp(8.0))
            .background_with_shape(tone.ink(), Shape::CAPSULE),
    );
}
