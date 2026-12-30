use super::{Sample, heard, line, nothing, rows, words};
use crate::{
    ButtonKind, Choice, DittoSizes, IconSize, Kind, Limits, ListItem, Marked, Measure, MenuEntry,
    MenuHeading, MenuItem, MenuPart, MenuSetting, Mode, Pickable, Suggestion, Tone, Tool,
    ViewBarGroup, ViewFigure, action_item, axis_actions, back_button, badge, button, button_group,
    check_row, chip, choice_tiles, coloured_chip, count_badge, count_button, ditto_page,
    ditto_sized, icon_button, item_list, key_cross, key_sequence, key_tile, keycaps,
    kit::*,
    loading_mark,
    menu::menu_body,
    menu_button, menu_choices, mode_selector, number_field, page_button, panel, press_pad,
    search_menu, segmented_choice, select_field, snap_field, split_button, state_dot,
    suggestion_list, switch, time_ruler, tool_strip,
    tooltip::{Explained, rich_tooltip_body, tooltip_body},
    view_bar, view_figures, view_switch,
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
                button("Cut", nothing).keys(words(&["C"])).picture(|| {
                    let line = Modifier::new().width(Dp(18.0)).height(Dp(2.0));
                    boxed().modifier(line.background(Ditto::colors().error));
                });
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
        Sample::new("Chip", 330, || {
            rows(|| {
                chips(12.0);
                ditto_page(|| {
                    chips(8.0);
                });
                ditto_sized(DittoSizes::STANDARD, || {
                    chips(12.0);
                });
            });
        }),
        Sample::new("ChipTone", 60, || {
            chip("Mic muted", true, heard)
                .icon(MIC_OFF)
                .tone(Tone::Failed);
        }),
        Sample::new("PressPad", 320, || {
            rows(|| {
                let (tap, double) = ("Tap · 120 ms", "Double tap");
                tried("Press and hold the pad", 200, vec![120], tap);
                tried("Tap here once or twice", 300, vec![0, 220], double);
            })
            .gap(24.0);
        }),
        Sample::new("Keycap", 60, || {
            line(|| {
                keycaps(words(&["Ctrl", "Shift", "P"]));
                key_sequence(vec![words(&["Ctrl", "K"]), words(&["Up"])]);
                keycaps(words(&["Alt", "4"])).refused(true);
            });
        }),
        Sample::new("KeyTiles", 100, || {
            line(|| {
                key_cross("W", "A", "S", "D");
                key_cross("W", "A", "", "").waits(2);
                key_tile("Space");
                back_button("Example environment", nothing);
                state_dot("Playing", Tone::Good).small(true);
            });
        }),
        Sample::new("SearchMenu", 290, || {
            search_menu("Find a node", nothing, Dp(300.0), |_: String| {
                let item = |words: &str, icon| MenuItem::new(words, nothing).icon(icon);
                let heading = |words: &str, about: &str| {
                    MenuEntry::Heading(MenuHeading::new(words).about(about))
                };
                vec![
                    heading("Sources", "Where sound starts"),
                    item("Noise", DittoIcons::FUNCTION)
                        .matched(vec![0..2])
                        .into(),
                    item("Oscillator", DittoIcons::MOUSE).keys("in").into(),
                    heading("Shapes", "What changes it"),
                    item("Filter", DittoIcons::GAMEPAD)
                        .detail("low pass")
                        .into(),
                    item("Envelope", DittoIcons::SWAP_VERT).into(),
                ]
            });
        }),
        Sample::new("ViewFigures", 90, || {
            view_figures(vec![
                ViewFigure::new("60 fps"),
                ViewFigure::new("5.87 ms").beside("of 10"),
                ViewFigure::new("Grass 1.44 ms").beside("of 1.2").over(true),
            ]);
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
                check_row("Cut", true, heard).dot(Ditto::colors().error);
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
        Sample::new("KeysWhole", 190, || {
            rows(|| {
                let tip = |words: &str, keys| tooltip_body(words.to_owned(), keys);
                tip("Reload all pictures from their files (Ctrl+R)", Vec::new());
                tip("Play the environment  (Space)", Vec::new());
                tip("Push tracks aside", words(&["Ctrl+Shift+P"]));
                tip("Mirror horizontal (U)", Vec::new());
            })
            .gap(8.0);
        })
        .width(420),
        Sample::new("MenuKeys", 300, || {
            let item = |words: &str, keys: &str| MenuItem::new(words, nothing).keys(keys);
            menu_body(
                vec![
                    item("Finish this track", "F").icon(DittoIcons::EDIT).into(),
                    item("Width", "")
                        .icon(DittoIcons::TUNE)
                        .submenu(Vec::new)
                        .into(),
                    MenuEntry::Line,
                    item("Push tracks aside", "P")
                        .icon(DittoIcons::TUNE)
                        .checked(true)
                        .into(),
                    MenuEntry::Line,
                    item("Bus", "Shift+W").icon(DittoIcons::EDIT).into(),
                    item("Save all", "Ctrl+K Ctrl+S").into(),
                    item("Bitter", "18 styles").into(),
                ],
                nothing,
            );
        })
        .width(280),
        Sample::new("MenuChecked", 250, || {
            let item = |words: &str| MenuItem::new(words, nothing);
            menu_body(
                vec![
                    item("Bug")
                        .icon(DittoIcons::EDIT)
                        .checked(true)
                        .detail("12")
                        .icon_color(Ditto::colors().error)
                        .into(),
                    item("Task").icon(DittoIcons::TUNE).detail("3").into(),
                    MenuEntry::Line,
                    item("Enabled").keys("Ctrl+Alt+M").checked(true).into(),
                    item("Copy").keys("Ctrl+C").into(),
                    item("Off").checked(true).enabled(false).into(),
                    item("More").checked(true).submenu(Vec::new).into(),
                ],
                nothing,
            );
        }),
        Sample::new("MenuSetting", 270, || {
            let radius = MenuSetting::new("Radius", || {
                number_field(25.0, heard, "Radius")
                    .unit(Measure::CENTIMETRES)
                    .limits(Limits::new(0.0, 100.0));
            });
            let falloff = MenuSetting::new("Falloff", || {
                select_field(
                    vec![Pickable::new("Smooth", "Smooth").icon(DittoIcons::EDIT)],
                    "Smooth",
                    heard,
                    "Falloff",
                );
            });
            let time = MenuSetting::new("Time of day", || {
                number_field(8.5, heard, "Time of day")
                    .unit(Measure::new("h", Kind::Time, 3600.0))
                    .say(|_: f64| "08:30".to_owned())
                    .typed("8:30");
            });
            menu_body(
                vec![
                    MenuItem::new("Proportional edit", nothing)
                        .checked(true)
                        .into(),
                    MenuItem::new("Connected only", nothing).into(),
                    MenuEntry::Line,
                    MenuEntry::Setting(radius),
                    MenuEntry::Setting(falloff),
                    MenuEntry::Setting(time),
                    MenuItem::new("More", nothing).submenu(Vec::new).into(),
                ],
                nothing,
            )
            .least(Dp(250.0));
        }),
        Sample::new("MenuPart", 280, || {
            let part = MenuPart::new(|| {
                column().item_spacing(Dp(4.0)).children(|| {
                    for (name, value) in [
                        ("Season", Some(3.0)),
                        ("Snowfall", Some(0.5)),
                        ("Sunshine", None),
                    ] {
                        row()
                            .cross_axis_alignment(CrossAxisAlignment::Center)
                            .children(move || of_environment(name, value));
                    }
                    button("Clear", nothing).modifier(Modifier::new().align(Alignment::CenterEnd));
                });
            });
            menu_body(vec![MenuEntry::Part(part)], nothing).least(Dp(300.0));
        }),
        Sample::new("ViewTools", 170, view_tools),
        Sample::new("ToolPanes", 520, tool_panes),
        Sample::new("ViewBar", 130, || {
            column().item_spacing(Dp(8.0)).children(|| {
                for wide in [420.0, 170.0] {
                    let stands = Modifier::new().width(Dp(wide));
                    view_bar(vec![hands(), hands(), hands()])
                        .modifier(stands.background(Ditto::colors().surface_container))
                        .end(|| {
                            icon_button(DittoIcons::INFO, "Help", nothing);
                        });
                }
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
        Sample::new("MenuChoices", 210, || {
            line(|| {
                let item = |words: &str| MenuEntry::from(MenuItem::new(words, nothing));
                let entries = vec![
                    MenuEntry::Heading("Multiple occurrences found".into()),
                    item("Replace this occurrence only"),
                    item("Replace all 3 occurrences"),
                ];
                menu_choices(entries).lit(1);
                let said = "Following declarations are used outside of selected code fragment: \
                            draft";
                let entries = vec![
                    MenuEntry::Heading("Problems found".into()),
                    MenuEntry::Note(said.to_owned()),
                    item("Extract anyway"),
                    item("Cancel"),
                ];
                menu_choices(entries)
                    .lit(1)
                    .modifier(Modifier::new().width(Dp(320.0)));
            });
        }),
        Sample::new("SuggestionList", 460, || {
            let offer = |name: &str, detail: &str| {
                Suggestion::new(name)
                    .detail(detail)
                    .icon_color(Color::from_srgba8(0xE8, 0xC4, 0x6A, 0xFF))
                    .mark("p")
            };
            let long = "a detail far longer than the room that is left beside its name";
            let mut offers = vec![
                offer("onSurface", "Color"),
                offer("onSurfaceVariant", "Color"),
                offer("onPrimary", "Color"),
                offer("onPrimaryContainer", "Color"),
                offer("onError", long),
            ];
            offers.extend((0..20).map(|at| offer(&format!("onMore{at}"), "Color")));
            suggestion_list(offers, heard)
                .lit(1)
                .width(Dp(460.0))
                .most(12)
                .typed("on")
                .code(true)
                .foot("2 of 25");
        }),
    ]
}

#[compost]
fn chips(gap: f64) {
    rows(move || {
        line(|| {
            chip("Mine", true, heard);
            chip("Changed", false, heard);
            chip("Clashes", false, heard).icon(DittoIcons::WARNING);
            chip("Any label", false, heard).opens_menu(true);
            chip("panels", true, heard).on_remove(nothing);
        })
        .gap(gap);
        line(|| {
            let colors = Ditto::colors();
            coloured_chip("Base color", true, heard, colors.primary);
            coloured_chip("Emissive", true, heard, colors.axis_x);
            coloured_chip("Roughness", false, heard, colors.tertiary);
            coloured_chip("Wetness", true, heard, colors.axis_z)
                .on_remove(nothing)
                .on_dot(nothing);
        })
        .gap(gap);
    });
}

/// A value that stands, or is as it is elsewhere.
fn of_environment(name: &'static str, value: Option<f64>) {
    check_row(name, value.is_some(), heard).modifier(Modifier::new().width(Dp(104.0)));
    if let Some(value) = value {
        number_field(value, heard, name).modifier(Modifier::new().weight(1.0));
    } else {
        text("as the environment has it")
            .style(Ditto::types().small)
            .color(Ditto::colors().on_surface_variant);
    }
}

/// Two tools of a view.
fn hands() -> ViewBarGroup {
    ViewBarGroup::new(Vec::new, || {
        icon_button(DittoIcons::EDIT, "Move", nothing).on(true);
        icon_button(DittoIcons::SEARCH, "Turn", nothing);
    })
}

fn view_tools() {
    let snaps = ViewBarGroup::new(Vec::new, || {
        for (symbol, step, on) in [
            (DittoIcons::EDIT, "0.5 m", true),
            (DittoIcons::SEARCH, "15°", false),
        ] {
            snap_field(
                DittoIcons::LINK,
                symbol,
                step,
                on,
                heard,
                "Step",
                "Snap",
                Vec::new,
            );
        }
    });
    let menus = ViewBarGroup::new(Vec::new, || {
        menu_button("Brushes", DittoIcons::EDIT, Vec::new);
        menu_button("Previewing winter", DittoIcons::VISIBILITY, Vec::new).on(true);
    });
    column().children(move || {
        view_bar(vec![hands(), snaps.clone(), menus.clone()])
            .modifier(Modifier::new().background(Ditto::colors().surface_container))
            .end(|| {
                count_button(DittoIcons::INFO, 2, "2 playing", Vec::new);
            });
        let ground = Color::from_srgba8(0x88, 0x77, 0xAA, 0xFF);
        row()
            .modifier(Modifier::new().background(ground).padding_all(Dp(16.0)))
            .children(|| {
                view_figures(vec![
                    ViewFigure::new("60 fps"),
                    ViewFigure::new("16.60 ms, 16.4 to 16.9"),
                    ViewFigure::new("CPU 2.40 ms · GPU 5.90 ms"),
                ]);
            });
    });
}

fn tool_panes() {
    row()
        .modifier(Modifier::new().padding_all(Dp(8.0)))
        .item_spacing(Dp(12.0))
        .children(|| {
            let tool = |name: &str, symbol| Tool::new(name, symbol, nothing).on(name == "Block");
            tool_strip(vec![
                vec![tool("Select", DittoIcons::CROP_SQUARE)],
                vec![
                    tool("Block", DittoIcons::VIEW_IN_AR),
                    tool("Edit", DittoIcons::EDIT),
                    tool("Clip", DittoIcons::CONTENT_CUT),
                ],
            ]);
            panel("Block", block_pane).modifier(Modifier::new().width(Dp(256.0)));
            column()
                .modifier(Modifier::new().width(Dp(280.0)))
                .item_spacing(Dp(8.0))
                .children(|| {
                    let grows = |at: i32, name: &str, value: &str| {
                        ListItem::new(at, name).value(value).icon(DittoIcons::IMAGE)
                    };
                    let grass = vec![
                        grows(0, "Meadow grass", "4 812"),
                        grows(1, "Poppies", "236").tip("Poppies.foliage"),
                        grows(2, "Ferns", "No model").pickable(false),
                    ];
                    item_list(grass, 0, heard);
                    row().children(|| {
                        for symbol in [
                            DittoIcons::ALIGN_HORIZONTAL_LEFT,
                            DittoIcons::ALIGN_HORIZONTAL_CENTER,
                            DittoIcons::ALIGN_HORIZONTAL_RIGHT,
                            DittoIcons::ALIGN_VERTICAL_TOP,
                            DittoIcons::ALIGN_VERTICAL_BOTTOM,
                            DittoIcons::FIT_SCREEN,
                        ] {
                            icon_button(symbol, "Align", nothing);
                        }
                    });
                });
        });
}

fn block_pane() {
    let shapes = [
        "Box", "Wedge", "Cylinder", "Arch", "Sphere", "Spike", "Torus", "Stairs",
    ];
    let shapes = shapes.map(|name| Choice::new(name, name).icon(DittoIcons::VIEW_IN_AR));
    choice_tiles(shapes.to_vec(), "Box", heard);
    action_item("Remove corners", DittoIcons::DELETE, nothing);
    action_item("Carve", DittoIcons::CONTENT_CUT, nothing).end(|| {
        text("2")
            .style(Ditto::types().small)
            .color(Ditto::colors().on_surface_variant);
    });
    action_item("To the world", DittoIcons::LINK_OFF, nothing).enabled(false);
    axis_actions("Turn 90°", DittoIcons::UNDO, heard);
    axis_actions("Align min", DittoIcons::ALIGN_HORIZONTAL_LEFT, heard);
}

#[compost]
fn tried(#[prop(into)] pad: String, limit: i32, marks: Vec<i32>, #[prop(into)] said: String) {
    column()
        .modifier(Modifier::new().width(Dp(408.0)))
        .item_spacing(Dp(8.0))
        .children(move || {
            press_pad(pad.clone(), heard, heard);
            time_ruler(limit, 1200, "How long it was held").marks(marks.clone());
            text(said.clone())
                .style(Ditto::types().small)
                .color(Ditto::colors().tertiary);
        });
}

/// A program's own icon.
const MIC_OFF: Symbol = crate::symbol!(
    "M658-381q-10-8-11-20t7-22q10.89-16.84 17.89-35.97T682-498q2-13 10.68-22 8.67-9 21.5-9 12.82 0 21.32 9.07 8.5 9.08 6.5 21.93-4 30.21-14 59.1-10 28.9-28 53.9-8 10-19.94 11-11.93 1-22.06-7ZM461-586Zm2.94-294q42.06 0 71.56 29.46T565-779v226q0 15-9.32 22.5t-20.5 7.5q-11.18 0-20.68-7.94T505-554v-225q0-17.42-12-29.21T464-820q-17 0-29 11.79T423-779v83q0 15-9.32 22.5t-20.5 7.5q-11.18 0-20.68-7.68-9.5-7.69-9.5-22.32v-83q0-42.08 29.44-71.54Q421.88-880 463.94-880ZM434-150v-106q-96-11-166.5-77.5T186-498q-2-12.85 6.59-21.93 8.6-9.07 21.5-9.07 12.91 0 21.35 8.91 8.45 8.92 10.56 22.09 12 81 75 132.5T464.15-314q37.85 0 72.96-12.34Q572.22-338.67 601-361l43 43q-31 26-69.01 41.57Q536.97-260.86 494-256v106q0 12.75-8.68 21.37-8.67 8.63-21.5 8.63-12.82 0-21.32-8.63-8.5-8.62-8.5-21.37Zm378 76L55-831q-8-8-8-19t8-19q8-8 19-8t19 8l757 757q8 8 8 19t-8 19q-8 8-19 8t-19-8Z"
);
