//! The components of the ditto design standard, for Compost.
//!
//! Every part here is the same part `compose-lib-ditto` has for Compose, with the same names, sizes, colours and
//! behaviour. A window's content goes inside one [`ditto_theme`].

mod action_bar;
mod anchor_picker;
mod axis_field;
mod badge;
mod breadcrumbs;
mod button;
mod card;
mod chip;
mod choices;
mod colors;
mod colour_field;
mod dial;
mod dialog;
mod drags;
mod drawing;
mod empty_state;
mod escapes;
mod field;
mod fonts;
mod frame;
mod icon_button;
mod icons;
mod inline_edit;
mod jobs;
mod key_field;
mod keycap;
mod kit;
mod lit_word;
mod loading_mark;
mod menu;
mod mode_selector;
mod motion;
mod nav_rail;
mod notice_bar;
mod number_field;
mod on_model_field;
mod panel;
mod parameters;
mod path_field;
mod pick_field;
mod place;
mod press;
mod property_row;
mod quick_search;
mod scroll_hints;
mod section;
mod select_field;
mod slider;
mod splitter;
mod status_bubble;
mod status_line;
mod suggestions;
mod sums;
mod switch;
mod tabs;
mod tag_field;
mod theme;
mod title_bar;
mod tooltip;
mod typed;
mod words;

pub use action_bar::{BarEdge, BarPlace, Tool, action_bar, tool_button};
pub use anchor_picker::{Anchor, anchor_picker};
pub use axis_field::{
    Axis, Part, axis_choice, axis_field, axis_toggles, pair_field, plane_choice, range_field,
};
pub use badge::{Tone, badge, count_badge, state_dot};
pub use breadcrumbs::{Crumb, breadcrumbs};
pub use button::{Action, ButtonKind, action_row, answer_row, button, page_button, split_button};
pub use card::{CardKind, card};
pub use chip::chip;
pub use choices::{Choice, button_group, segmented_choice, segmented_toggles, view_switch};
pub use colors::{CONTRAST_COLORS, DARK_COLORS, DittoColors, LIGHT_COLORS};
pub use colour_field::{Paint, colour_field, colour_picker};
pub use dial::{Zero, dial};
pub use dialog::{DialogWidth, dialog, dialog_frame, dialog_layer};
pub use drawing::{DittoModifier, Elevation, Floating, card_content, floating_content, icon, text};
pub use empty_state::empty_state;
pub use escapes::Escapes;
pub use field::{
    EnterIn, Shared, field, match_score, matched, read_value, search_field, text_area,
};
pub use fonts::DittoFonts;
pub use icon_button::{IconSize, icon_button};
pub use icons::{DittoIcons, Symbol};
pub use inline_edit::inline_edit;
pub use jobs::{Job, JobState, jobs_list, jobs_sign};
pub use key_field::{Shortcut, chord_of, key_field, key_name};
pub use keycap::{key_sequence, keycap, keycaps};
pub use kit::{Handler, Stroke};
pub use loading_mark::{loading_mark, remember_loading};
pub use menu::{MenuEntries, MenuEntry, MenuItem, context_menu, menu};
pub use mode_selector::{Mode, mode_selector};
pub use nav_rail::{NavPlace, nav_bar, nav_pages, nav_rail};
pub use notice_bar::{NoticeAction, Progress, notice_bar, progress_bar};
pub use number_field::{Limits, number_field};
pub use on_model_field::{OnModelKeys, on_model_field};
pub use panel::{Edge, one_off_panel, panel, popover};
pub use parameters::{Parameters, with_parameters};
pub use path_field::{Reference, path_field, reference_field};
pub use pick_field::{Pick, pick_field, picker_grid};
pub use place::{Along, Side};
pub use press::{Pressable, pressable};
pub use property_row::{LabelColumn, property_row, property_rows, switch_row};
pub use quick_search::{SearchItem, SearchUse, quick_search};
pub use scroll_hints::{Scroll, scroll_column, scroll_hints};
pub use section::{Folds, section, sub_section, with_folds};
pub use select_field::{Pickable, select_field};
pub use slider::slider;
pub use splitter::{Pull, SplitPlace, split, splitter};
pub use status_bubble::{Status, status_bubble};
pub use status_line::{Fact, status_line};
pub use suggestions::{Suggestion, Suggestions, suggestion_popup};
pub use sums::{
    AnyMaths, Kind, Maths, Measure, Refusal, SumWords, Sums, Worked, with_maths, written_number,
};
pub use switch::{Marked, check_row, checkbox, switch};
pub use tabs::{DocumentTab, TabLook, TabSet, TabTurns, Torn, tab_keys, tabs};
pub use tag_field::tag_field;
pub use theme::{Ditto, DittoMotion, DittoSizes, DittoType, Ground, Scheme, ditto_theme, with_ink};
pub use title_bar::{History, PressedPart, TitleWindow, title_bar};
pub use tooltip::{rich_tooltip, tooltip};
pub use typed::OnKey;
pub use words::{DittoWords, English};

#[cfg(test)]
mod gallery;
#[cfg(any(test, feature = "samples"))]
mod samples;
