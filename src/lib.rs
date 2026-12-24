//! The components of the ditto design standard, for Compost.
//!
//! Every part here is the same part `compose-lib-ditto` has for Compose, with the same names, sizes, colours and
//! behaviour. A window's content goes inside one [`ditto_theme`].

mod badge;
mod button;
mod chip;
mod choices;
mod colors;
mod drawing;
mod escapes;
mod fonts;
mod frame;
mod icon_button;
mod icons;
mod keycap;
mod kit;
mod lit_word;
mod loading_mark;
mod menu;
mod mode_selector;
mod motion;
mod place;
mod press;
mod scroll_hints;
mod switch;
mod theme;
mod tooltip;
mod words;

pub use badge::{Tone, badge, count_badge, state_dot};
pub use button::{Action, ButtonKind, action_row, answer_row, button, page_button, split_button};
pub use chip::chip;
pub use choices::{Choice, button_group, segmented_choice, segmented_toggles, view_switch};
pub use colors::{CONTRAST_COLORS, DARK_COLORS, DittoColors, LIGHT_COLORS};
pub use drawing::{DittoModifier, Elevation, Floating, card_content, floating_content, icon, text};
pub use escapes::Escapes;
pub use fonts::DittoFonts;
pub use icon_button::{IconSize, icon_button};
pub use icons::{DittoIcons, Symbol};
pub use keycap::{key_sequence, keycap, keycaps};
pub use kit::Handler;
pub use loading_mark::{loading_mark, remember_loading};
pub use menu::{MenuEntries, MenuEntry, MenuItem, context_menu, menu};
pub use mode_selector::{Mode, mode_selector};
pub use place::{Along, Side};
pub use press::{Pressable, pressable};
pub use scroll_hints::{Scroll, scroll_column, scroll_hints};
pub use switch::{Marked, check_row, checkbox, switch};
pub use theme::{Ditto, DittoMotion, DittoSizes, DittoType, Ground, Scheme, ditto_theme, with_ink};
pub use tooltip::{rich_tooltip, tooltip};
pub use words::{DittoWords, English};

#[cfg(test)]
mod gallery;
#[cfg(any(test, feature = "samples"))]
pub mod samples;
