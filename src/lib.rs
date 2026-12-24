//! The components of the ditto design standard, for Compost.
//!
//! Every part here is the same part `compose-lib-ditto` has for Compose, with the same names, sizes, colours and
//! behaviour. A window's content goes inside one [`ditto_theme`].

mod colors;
mod drawing;
mod escapes;
mod fonts;
mod icons;
mod lit_word;
mod loading_mark;
mod motion;
mod place;
mod press;
mod theme;
mod words;

pub use colors::{CONTRAST_COLORS, DARK_COLORS, DittoColors, LIGHT_COLORS};
pub use drawing::{
    DittoModifier, Elevation, Floating, card_content, floating_content, icon, text,
};
pub use escapes::Escapes;
pub use fonts::DittoFonts;
pub use icons::{DittoIcons, Symbol};
pub use loading_mark::{loading_mark, remember_loading};
pub use place::{Along, Side};
pub use press::{Pressable, pressable};
pub use theme::{Ditto, DittoMotion, DittoSizes, DittoType, Ground, Scheme, ditto_theme, with_ink};
pub use words::{DittoWords, English};
