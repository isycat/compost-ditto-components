//! A word that lights.

use compost_components::{
    alignment::Alignment, boxed::boxed, md3::theme::TextStyle, modifier::ModifierExt as _,
};
use compost_foundation::modifier::ModifierExt as _;
use compost_ui::{Color, Dp, Modifier, compost};

use crate::{Ditto, drawing::corners, text, theme::BOLD};

/// A word that lights where it is chosen, always as wide as it is lit, so choosing another moves nothing.
#[compost]
pub(crate) fn lit_word(#[prop(into)] word: String, lit: bool, modifier: Option<Modifier>) {
    let bold = TextStyle {
        font_weight: BOLD,
        ..Ditto::types().label
    };
    let colors = Ditto::colors();
    boxed()
        .modifier(modifier.unwrap_or_default())
        .alignment(Alignment::Center)
        .children(move || {
            text(word.clone())
                .modifier(Modifier::new().alpha(if lit { 1.0 } else { 0.0 }))
                .style(bold)
                .color(if lit {
                    colors.accent_text
                } else {
                    Color::TRANSPARENT
                });
            if !lit {
                text(word.clone())
                    .style(Ditto::types().label)
                    .color(colors.on_surface_variant);
            }
        });
}

/// The line under what is chosen: 3 high, round on top alone, `inset` in from each side, on the bar's own foot.
pub(crate) fn line_under(under: Modifier, color: Color, inset: Dp) -> Modifier {
    let round = Dp(3.0);
    under
        .fill_max_width()
        .padding_symmetric(inset, Dp::ZERO)
        .height(Dp(3.0))
        .background_with_shape(color, corners([round, round, Dp::ZERO, Dp::ZERO]))
}
