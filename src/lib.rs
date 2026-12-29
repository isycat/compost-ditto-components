//! The components of the ditto design standard, for Compost.
//!
//! Every part here is the same part `compose-lib-ditto` has for Compose, with the same names, sizes, colours and
//! behaviour. A window's content goes inside one [`ditto_theme`].

mod about;
mod action_bar;
mod action_row;
mod anchor_picker;
mod axis_field;
mod badge;
mod bottom_bar;
mod breadcrumbs;
mod bug_report;
mod button;
mod card;
mod carries;
mod carry;
mod chip;
mod choices;
mod code_editor;
mod colors;
mod colour_field;
mod date_picker;
mod day;
mod diagrams;
mod dial;
mod dialog;
mod dialog_kinds;
mod dimension_text;
mod drawing;
mod drop_target;
mod empty_state;
mod escapes;
mod field;
mod file_browser;
mod file_picker;
mod file_types_bar;
mod first_run;
mod fonts;
mod frame;
mod graph;
mod handle_drag;
mod handles;
mod icon_button;
mod icons;
mod inline_edit;
mod item_list;
mod jobs;
mod key_field;
mod keycap;
mod kit;
mod layers;
mod lines;
mod lit_word;
mod loading_mark;
mod looking;
mod menu;
mod middle;
mod middle_scroll;
mod mode_selector;
mod nav_rail;
mod nested_list;
mod node_card;
mod node_graph;
mod notice_bar;
mod number_field;
mod on_model_field;
mod over_view;
mod panel;
mod panel_area;
mod panel_tabs;
mod parameters;
mod path_field;
mod pick_field;
mod place;
mod platform;
mod pointer_moves;
mod preferences;
mod press;
mod press_pad;
mod property_row;
mod quick_search;
mod reorder_list;
mod rulers;
mod rust_syntax;
mod scroll_hints;
mod scrollbar;
mod search_menu;
mod section;
mod select_field;
mod sight;
mod slider;
mod splitter;
mod start_page;
mod status_bubble;
mod status_line;
mod suggestions;
mod sums;
mod switch;
mod table;
mod tabs;
mod tabular_list;
mod tag_field;
mod theme;
mod thing_field;
mod time_ruler;
mod timeline;
mod title_bar;
mod tooltip;
mod tree;
mod typed;
mod view_bar;
mod view_cube;
mod view_label;
mod view_tools;
mod words;

pub use about::about;
pub use action_bar::{BarEdge, BarPlace, Tool, ToolStock, action_bar, tool_button, tool_strip};
pub use action_row::{action_item, axis_actions};
pub use anchor_picker::{Anchor, anchor_picker};
pub use axis_field::{
    Axis, Part, axis_choice, axis_field, axis_field_of, axis_field_xy, axis_toggles, pair_field,
    plane_choice, range_field, triple_field,
};
pub use badge::{Tone, badge, count_badge, state_dot};
pub use bottom_bar::bottom_bar;
pub use breadcrumbs::{Crumb, breadcrumbs};
pub use bug_report::{Attached, Feedback, Said, bug_report};
pub use button::{
    Action, ButtonKind, action_row, answer_row, button, page_button, sample_button, split_button,
};
pub use card::{CardKind, card};
pub use carries::{
    Carried, Carry, Takes, Thing, carriable, carried_label, carry_face, takes_carried,
};
pub use chip::{chip, coloured_chip};
pub use choices::{
    Choice, VIEW_TAB_INSET, button_group, choice_tiles, segmented_choice, segmented_toggles,
    view_switch, view_tabs,
};
pub use code_editor::{CodeSpan, Syntax, code_editor};
pub use colors::{CONTRAST_COLORS, DARK_COLORS, DittoColors, LIGHT_COLORS};
pub use colour_field::{
    LightColour, Paint, colour_field, colour_field_of_light, colour_picker, light_colour_field,
    swatch_button,
};
pub use compost_foundation::modifier::KeyEvent;
pub use date_picker::{Days, DaysShortcut, date_field, date_picker, date_range_picker};
pub use day::Day;
pub use diagrams::Diagrams;
pub use dial::{Zero, dial};
pub use dialog::{
    DialogWidth, behind_popups, dialog, dialog_frame, dialog_layer, dialog_row, list_dialog_frame,
};
pub use dialog_kinds::{DIALOG_KINDS_WIDTH, DialogKind, dialog_kinds};
pub use dimension_text::dimension_text;
pub use drawing::{DittoModifier, Elevation, Floating, card_content, floating_content, icon, text};
pub use drop_target::{Dropped, DroppedFile, drop_target, drop_zone};
pub use empty_state::empty_state;
pub use escapes::Escapes;
pub use field::{
    EnterIn, Shared, area_frame, field, match_score, matched, read_value, search_field, text_area,
};
pub use file_browser::{
    Disk, FileBrowser, FileChoice, FileEntry, FileKind, FileOrder, FilePlace, Looked, Usual,
};
pub use file_picker::{FileWork, file_picker, file_size};
pub use file_types_bar::file_types_bar;
pub use first_run::{BarFill, first_run};
pub use fonts::{DittoFonts, SignFont, with_signs};
pub use frame::field_button;
pub use graph::{
    GraphLook, GraphNode, NodeRow, NodeWork, Socket, SocketKind, SocketLook, SocketShape, Wire,
    WireCurve, draw_wire, graph_ground, node_box, socket_key,
};
pub use handle_drag::{
    HandleActions, HandleDrag, Steps, handle_at, handles, shows_handles, step_for,
};
pub use handles::{FaceArrow, Handle, HandlePart, MoveHandle, RotateRings, ScaleHandle};
pub use icon_button::{IconSize, icon_button};
pub use icons::{DittoIcons, Symbol};
pub use inline_edit::inline_edit;
pub use item_list::{ListItem, NameLook, item_list, item_list_of_many};
pub use jobs::{Job, JobState, jobs_list, jobs_sign};
pub use key_field::{Shortcut, chord_of, key_field, key_name};
pub use keycap::{key_cross, key_sequence, key_tile, keycap, keycaps};
pub use kit::{Handler, Key};
pub use layers::{Layers, with_layers};
pub use loading_mark::{loading_mark, remember_loading};
pub use looking::{looked_at, looking};
pub use menu::{
    MenuEntries, MenuEntry, MenuHeading, MenuItem, MenuPart, MenuSetting, context_menu, menu,
    menu_at, menu_choices, menu_content,
};
pub use middle_scroll::{MiddleScroll, middle_scroll, middle_scroll_by};
pub use mode_selector::{Mode, mode_selector};
pub use nav_rail::{NavPlace, nav_bar, nav_pages, nav_rail};
pub use nested_list::{NestedItem, nested_list};
pub use node_card::{SocketState, node_card};
pub use node_graph::{GraphActions, node_graph};
pub use notice_bar::{NoticeAction, Progress, notice_bar, progress_bar};
pub use number_field::{Limits, number_field};
pub use on_model_field::{OnModelKeys, on_model_field};
pub use over_view::{Answer, heads_up, prompt, second_view, view_eye};
pub use panel::{Edge, one_off_panel, panel, panel_heading, popover};
pub use panel_area::{PanelPlaces, PanelSpec, panel_area};
pub use panel_tabs::{PanelTab, panel_strip, panel_tab_face, panel_tabs};
pub use parameters::{NamedIn, Parameters, with_parameters};
pub use path_field::{Reference, path_field, reference_field};
pub use pick_field::{Pick, PickGroup, pick_field, picker_grid, picker_groups};
pub use place::{Along, Side};
pub use pointer_moves::PointerMoves;
pub use preferences::{
    SETTING_WIDTH, Setting, SettingsAside, SettingsPage, SettingsSection, as_setting_wide,
    preferences, settings_page_body,
};
pub use press::{Pressable, pressable};
pub use press_pad::press_pad;
pub use property_row::{LabelColumn, property_row, property_rows, switch_row};
pub use quick_search::{SearchItem, SearchState, SearchUse, quick_search, quick_search_by};
pub use reorder_list::{DropAt, DropSide, Moved, reorder_list};
pub use rulers::{Guide, GuideActions, rulers};
pub use rust_syntax::rust_syntax;
pub use scroll_hints::{Hinted, ScrollKind, reveal, scroll_column, scroll_hints};
pub use scrollbar::{ScrollMark, Scrolled, scrollbar};
pub use search_menu::{search_menu, search_menu_at};
pub use section::{Folds, section, sub_section, with_folds};
pub use select_field::{Pickable, select_field};
pub use sight::{ParallelSight, Ray, Sight, Turn, Vec3};
pub use slider::slider;
pub use splitter::{SplitPlace, split, splitter};
pub use start_page::{
    Diagram, Mark, Pen, Preset, PresetGroup, RecentDocument, StartAction, diagram, diagram_tile,
    picture_tile, start_form, start_page,
};
pub use status_bubble::{Status, status_bubble};
pub use status_line::{Fact, status_line};
pub use suggestions::{
    Suggestion, Suggestions, suggestion_list, suggestion_popup, suggestion_popup_at,
};
pub use sums::{
    AnyMaths, Kind, Maths, Measure, Refusal, SumWords, Sums, Worked, with_maths, written_number,
};
pub use switch::{Marked, check_row, checkbox, switch};
pub use table::{TableColumn, TableState, table};
pub use tabs::{DocumentTab, TabLook, TabPlaces, TabSet, TabTurns, Torn, tab_keys, tabs};
pub use tabular_list::{TabularGroup, TabularState, grouped_tabular_list, tabular_list};
pub use tag_field::tag_field;
pub use theme::{
    Ditto, DittoMotion, DittoSizes, DittoType, Ground, Scheme, ditto_page, ditto_sized,
    ditto_theme, with_ink,
};
pub use thing_field::{ThingName, single_reference_field};
pub use time_ruler::time_ruler;
pub use timeline::{Moment, TimelineActions, TimelineLook, Track, timeline};
pub use title_bar::{History, TitleMenu, TitleWindow, title_bar, title_bar_height};
pub use tooltip::{rich_tooltip, tooltip, tooltip_of, tooltip_surface, tooltip_words};
pub use tree::{TreeItem, tree};
pub use typed::with_typed_in;
pub use view_bar::{ViewBarGroup, view_bar};
pub use view_cube::{Upright, view_cube};
pub use view_label::{ViewLabelKind, view_label};
pub use view_tools::{
    ViewFigure, back_button, count_button, menu_button, snap_field, view_figures,
};
pub use words::{DittoWords, English};

/// Keeps the example of the README working.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
pub struct Readme;

#[cfg(test)]
mod along_tests;
#[cfg(test)]
mod enter_tests;
#[cfg(test)]
mod fields_tests;
#[cfg(test)]
mod files_tests;
#[cfg(test)]
mod frame_tests;
#[cfg(test)]
mod gallery;
#[cfg(test)]
mod graph_tests;
#[cfg(test)]
mod grids_tests;
#[cfg(test)]
mod lists_tests;
#[cfg(test)]
mod offers_tests;
#[cfg(test)]
mod pads_tests;
#[cfg(test)]
mod popups_tests;
#[cfg(test)]
mod room;
#[cfg(test)]
mod rows_tests;
#[cfg(any(test, feature = "samples"))]
pub mod samples;
#[cfg(test)]
mod settings_tests;
#[cfg(test)]
mod sizes_tests;
#[cfg(test)]
mod start_page_tests;
#[cfg(test)]
mod tables_tests;
#[cfg(test)]
mod view_tests;
#[cfg(test)]
mod window_tests;
