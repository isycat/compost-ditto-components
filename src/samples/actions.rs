use super::{Sample, heard, line, nothing, rows, words};
use crate::{
    ButtonKind, Choice, IconSize, Marked, MenuEntry, MenuItem, Mode, Tone, badge, button,
    button_group, check_row, chip, count_badge, icon_button, key_sequence, keycaps,
    kit::*,
    loading_mark,
    menu::menu_body,
    mode_selector, page_button, segmented_choice, split_button, state_dot, switch,
    tooltip::{Explained, rich_tooltip_body, tooltip_body},
    view_switch,
};

pub(super) fn samples() -> Vec<Sample> {
    vec![
        Sample::new("Button", 170, || {
            rows(|| {
                line(|| {
                    button("Apply", nothing).kind(ButtonKind::Main);
                    button("Remesh", nothing).kind(ButtonKind::Main);
                    button("Cancel", nothing);
                    button("Restore all", nothing).kind(ButtonKind::Text);
                    button("Reset the keymap", nothing).kind(ButtonKind::Danger);
                    button("Install", nothing).enabled(false);
                });
                line(|| {
                    button("Open", nothing)
                        .kind(ButtonKind::Main)
                        .icon(DittoIcons::FOLDER_OPEN);
                    button("Clone", nothing).icon(DittoIcons::DOWNLOAD);
                    button("Copy link", nothing).icon(DittoIcons::LINK);
                    button("Delete", nothing)
                        .kind(ButtonKind::Delete)
                        .icon(DittoIcons::DELETE);
                    button("Run", nothing)
                        .kind(ButtonKind::Run)
                        .icon(DittoIcons::PLAY_ARROW);
                    button("Export", nothing)
                        .kind(ButtonKind::Main)
                        .icon(DittoIcons::DOWNLOAD)
                        .busy(true);
                });
                page_button("Export", nothing).icon(DittoIcons::DOWNLOAD);
            });
        }),
        Sample::new("IconButton", 76, || {
            line(|| {
                icon_button(DittoIcons::UNDO, "Undo", nothing);
                icon_button(DittoIcons::VISIBILITY, "Show", nothing);
                icon_button(DittoIcons::TUNE, "Grid", nothing).on(true);
                icon_button(DittoIcons::REDO, "Redo", nothing).enabled(false);
                icon_button(DittoIcons::CLOSE, "Close", nothing).size(IconSize::Small);
                icon_button(DittoIcons::EDIT, "Edit", nothing)
                    .size(IconSize::Tool)
                    .on(true);
            });
        }),
        Sample::new("SplitButton", 100, || {
            line(|| {
                split_button("Export 3 layers", nothing, Vec::new).icon(DittoIcons::DOWNLOAD);
                split_button("Export 3 layers", nothing, Vec::new)
                    .icon(DittoIcons::DOWNLOAD)
                    .large(true);
            });
        }),
        Sample::new("ButtonGroup", 200, || {
            rows(|| {
                let shapes = || {
                    vec![
                        Choice::new(0, "Round"),
                        Choice::new(1, "Smooth"),
                        Choice::new(2, "Chamfer"),
                    ]
                };
                let colors = Ditto::colors();
                segmented_choice(shapes(), 0, heard);
                segmented_choice(
                    vec![
                        Choice::new(0, "X").color(colors.axis_x),
                        Choice::new(1, "Y").color(colors.axis_y),
                        Choice::new(2, "Z").color(colors.axis_z),
                    ],
                    0,
                    heard,
                );
                button_group(shapes(), 0, heard);
            });
        }),
        Sample::new("ViewSwitch", 74, || {
            view_switch(
                vec![
                    Choice::new(0, "Live"),
                    Choice::new(1, "Source"),
                    Choice::new(2, "Split"),
                ],
                0,
                heard,
            );
        }),
        Sample::new("Chip", 68, || {
            line(|| {
                chip("Mine", true, heard);
                chip("Changed", false, heard);
                chip("Clashes", false, heard).icon(DittoIcons::WARNING);
                chip("Any label", false, heard).opens_menu(true);
                chip("panels", true, heard).on_remove(nothing);
            });
        }),
        Sample::new("Keycap", 60, || {
            line(|| {
                keycaps(words(&["Ctrl", "Shift", "P"]));
                key_sequence(vec![words(&["Ctrl", "K"]), words(&["Up"])]);
                keycaps(words(&["Alt", "4"])).refused(true);
            });
        }),
        Sample::new("Badge", 60, || {
            line(|| {
                badge("In progress").tone(Tone::Chosen);
                badge("On track").tone(Tone::Good).icon(DittoIcons::CHECK);
                badge("At risk")
                    .tone(Tone::Warning)
                    .icon(DittoIcons::WARNING);
                badge("Failed").tone(Tone::Failed).icon(DittoIcons::ERROR);
                badge("Linked").tone(Tone::Outside).icon(DittoIcons::LINK);
                badge("Inbox");
                count_badge(3);
                state_dot("Connected", Tone::Good);
            });
        }),
        Sample::new("LoadingMark", 90, || {
            line(|| {
                loading_mark().size(Dp(16.0)).at_once(true);
                loading_mark().at_once(true);
                loading_mark().size(Dp(48.0)).at_once(true);
            })
            .gap(24.0);
        }),
        Sample::new("Switch", 74, || {
            line(|| {
                switch(true, heard, "Tangent edges");
                switch(false, heard, "Keep edges");
                switch(Marked::Mixed, heard, "Mixed");
                switch(true, heard, "Ticked").tick(true);
                switch(true, heard, "Off").enabled(false);
            })
            .gap(28.0);
        }),
        Sample::new("Checkbox", 74, || {
            line(|| {
                check_row("3 of 5", Marked::Mixed, heard);
                check_row("Outline", true, heard);
                check_row("Bore", false, heard);
            });
        }),
        Sample::new("ModeSelector", 80, || {
            let modes = ["Edit", "Sculpt", "Paint", "UV", "Rig", "Nodes"];
            mode_selector(
                modes.map(|mode| Mode::new(mode, mode)).to_vec(),
                "Edit",
                heard,
            );
        }),
        Sample::new("Tooltip", 200, || {
            rows(|| {
                tooltip_body("Undo".to_owned(), words(&["Ctrl", "Z"]));
                rich_tooltip_body(Explained {
                    words: "Fillet".to_owned(),
                    about: "Rounds the picked edges.".to_owned(),
                    keys: words(&["F"]),
                    width: Dp(260.0),
                    picture: None,
                });
            });
        }),
        Sample::new("Menu", 330, || {
            let item =
                |words: &str, icon, keys: &str| MenuItem::new(words, nothing).icon(icon).keys(keys);
            menu_body(
                vec![
                    item("Edit", DittoIcons::EDIT, "Enter").into(),
                    item("Rename", DittoIcons::EDIT, "F2").into(),
                    item("Suppress", DittoIcons::VISIBILITY_OFF, "").into(),
                    item("Copy", DittoIcons::CONTENT_COPY, "Ctrl+C").into(),
                    MenuEntry::Line,
                    item("Move to", DittoIcons::FOLDER_OPEN, "")
                        .submenu(Vec::new)
                        .into(),
                    item("Paste", DittoIcons::CONTENT_COPY, "Ctrl+V")
                        .enabled(false)
                        .into(),
                    MenuEntry::Line,
                    item("Delete", DittoIcons::DELETE, "Del").deletes().into(),
                ],
                nothing,
            )
            .least(Dp(240.0))
            .lit(0);
        }),
    ]
}
