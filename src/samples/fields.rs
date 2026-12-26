use super::{Sample, heard, line, rows};
use crate::{
    Anchor, AnyMaths, Axis, Choice, Limits, Measure, MenuEntry, MenuItem, Paint, Parameters, Part,
    Pick, Pickable, Reference, Shared, Sums, anchor_picker, axis_choice, axis_field, axis_toggles,
    code_editor, colour_field, colour_picker, dial, field, floating_content, inline_edit,
    key_field, kit::*, menu::menu_body, number_field, on_model_field, pair_field, path_field,
    pick_field, picker_grid, property_row, property_rows, range_field, read_value, reference_field,
    rust_syntax, search_field, segmented_choice, select_field, single_reference_field, slider,
    switch_row, tag_field, text_area, triple_field, with_maths, with_parameters,
};
use compost_components::canvas::{DrawScope, canvas};

/// A part with a word under it.
#[compost]
fn said(#[prop(into)] under: String, width: f64, part: RenderSlot) {
    column()
        .modifier(Modifier::new().width(Dp(width)))
        .item_spacing(Dp(6.0))
        .children(move || {
            part.render();
            text(under.clone())
                .style(Ditto::types().caption)
                .color(Ditto::colors().on_surface_variant);
        });
}

pub(super) fn samples() -> Vec<Sample> {
    vec![
        Sample::new("Field", 150, || {
            rows(|| {
                line(|| {
                    said("Rest", 200.0, || {
                        field("Bearing block", heard, "Name");
                    });
                    said("Empty", 200.0, || {
                        field("", heard, "Name").placeholder("Name");
                    });
                    said("", 200.0, || {
                        field("Bore/2", heard, "Name").error("A name cannot hold a slash.");
                    });
                });
                line(|| {
                    said("Read only", 200.0, || {
                        read_value("1 482.6").unit("cm³");
                    });
                    said("Mixed", 200.0, || {
                        field(Shared::Mixed, heard, "Name");
                    });
                    said("Off", 200.0, || {
                        field("Set by the sketch", heard, "Name").enabled(false);
                    });
                });
            });
        }),
        Sample::new("NumberField", 150, || {
            let maths = remember(|| {
                AnyMaths::new(Sums::new(|name, _| {
                    (name == "seat_diameter").then_some(96.0)
                }))
            });
            let parameters = remember(|| Parameters::new(["seat_diameter"], heard));
            with_maths(maths.get(), || {
                with_parameters(parameters.get(), || {
                    rows(|| {
                        line(|| {
                            said("With a range", 150.0, || {
                                number_field(48.0, heard, "Size")
                                    .unit(Measure::PIXELS)
                                    .limits(Limits::new(0.0, 130.0));
                            });
                            said("A wide range", 150.0, || {
                                number_field(1.0, heard, "Scale")
                                    .limits(Limits::new(0.01, 100.0).logarithmic());
                            });
                            said("No range", 150.0, || {
                                number_field(12.5, heard, "Width").unit(Measure::MILLIMETRES);
                            });
                            said("Wrong", 150.0, || {
                                number_field(180.0, heard, "Width")
                                    .unit(Measure::MILLIMETRES)
                                    .error("Past the sheet’s edge");
                            });
                        });
                        line(|| {
                            said("With a parameter, and what it comes to", 230.0, || {
                                number_field(48.0, heard, "Seat")
                                    .unit(Measure::MILLIMETRES)
                                    .sum("seat_diameter / 2")
                                    .on_sum(heard);
                            });
                            said("A count, with steps", 150.0, || {
                                number_field(60.0, heard, "Count")
                                    .decimals(0)
                                    .steppers(true);
                            });
                            said("The unit as text", 150.0, || {
                                number_field(5.0, heard, "Size")
                                    .unit(Measure::MILLIMETRES)
                                    .written(true);
                            });
                        });
                    });
                });
            });
        }),
        Sample::new("SearchField", 74, || {
            line(|| {
                search_field("", heard, "Find an element")
                    .modifier(Modifier::new().width(Dp(264.0)));
                search_field("bolt", heard, "Find an element")
                    .modifier(Modifier::new().width(Dp(264.0)))
                    .working(true);
            });
        }),
        Sample::new("TextArea", 120, || {
            text_area(
                "Two bolts were too few.\nFour holds the seat flat.",
                heard,
                "Note",
            )
            .modifier(Modifier::new().width(Dp(360.0)));
        }),
        Sample::new("AxisField", 340, || {
            line(|| {
                let still = || Part::new(0.0, heard);
                ground(320.0, move || {
                    let cm = Measure::CENTIMETRES;
                    axis_field("Location", still(), still(), Part::new(12.0, heard))
                        .unit(cm.clone());
                    axis_field("Rotation", still(), still(), Part::new(-8.0, heard))
                        .unit(Measure::DEGREES);
                    let (width, height) = (Part::new(63.0, heard), Part::new(88.0, heard));
                    pair_field("Size", ["W", "H"], width, height)
                        .unit(cm.clone())
                        .linked(true);
                    range_field(0.8, Shared::Mixed, heard, heard).unit(cm.clone());
                });
                // Too narrow for three beside the name: they stand under it.
                ground(210.0, || {
                    axis_field(
                        "Location",
                        Part::new(120.25, heard),
                        Part::new(-1200.5, heard),
                        Part::new(12.0, heard),
                    )
                    .unit(Measure::CENTIMETRES);
                });
            })
            .gap(16.0);
        }),
        Sample::new("TripleField", 280, || {
            ground(284.0, || {
                let part = |value: f64| Part::new(value, heard);
                triple_field(
                    "Inside",
                    ["W", "H", "D"],
                    part(200.0),
                    part(52.0),
                    part(148.0),
                )
                .unit(Measure::MILLIMETRES);
                let words = ["W", "H", "D"];
                triple_field(
                    "Outside of it",
                    words,
                    part(1207.5),
                    part(57.0),
                    part(1153.0),
                )
                .unit(Measure::MILLIMETRES);
            });
        }),
        Sample::new("AxisChoice", 110, || {
            line(|| {
                ground(260.0, || {
                    property_row("Axis", || {
                        axis_choice(Axis::Z, heard).fill(true);
                    });
                });
                ground(260.0, || {
                    property_row("Planes", || {
                        axis_toggles(vec![Axis::X, Axis::Z], heard)
                            .planes(true)
                            .fill(true);
                    });
                });
            })
            .gap(16.0);
        }),
        Sample::new("Slider", 150, || {
            column().item_spacing(Dp(20.0)).children(|| {
                let limits = Limits::new(0.0, 100.0);
                line(move || {
                    text("Brightness")
                        .modifier(Modifier::new().width(Dp(80.0)))
                        .style(Ditto::types().page);
                    slider(70.0, heard, limits, "Brightness", "70%")
                        .modifier(Modifier::new().width(Dp(420.0)));
                })
                .gap(24.0);
                ground(268.0, move || {
                    slider(72.0, heard, limits, "Fold", "72%").small(true);
                });
            });
        }),
        Sample::new("SelectField", 270, || {
            row().item_spacing(Dp(28.0)).children(|| {
                let falloffs = [
                    ("Smooth", Some(DittoIcons::TUNE)),
                    ("Linear", Some(DittoIcons::EDIT)),
                    ("Constant", None),
                ];
                column()
                    .modifier(Modifier::new().width(Dp(200.0)))
                    .item_spacing(Dp(6.0))
                    .children(move || {
                        let options = falloffs.map(|(name, icon)| {
                            let mut option = Pickable::new(name, name);
                            option.icon = icon;
                            option
                        });
                        select_field(options.to_vec(), "Smooth", heard, "Falloff");
                        let entries = falloffs.map(|(name, icon)| {
                            let mut item = MenuItem::new(name, || {}).checked(name == "Smooth");
                            item.icon = icon;
                            item.into()
                        });
                        menu_body(entries.to_vec(), || {}).most(12);
                    });
                column()
                    .modifier(Modifier::new().width(Dp(240.0)))
                    .item_spacing(Dp(6.0))
                    .children(|| {
                        select_field(vec![Pickable::new(0, "Bitter")], 0, heard, "Font");
                        let font =
                            |name: &str, styles: &str| MenuItem::new(name, || {}).keys(styles);
                        let entries = vec![
                            MenuEntry::Heading("In this document".to_owned()),
                            font("Bitter", "18 styles").checked(true).into(),
                            font("Lobster", "1 style").into(),
                            MenuEntry::Heading("All fonts".to_owned()),
                            font("Caveat", "4 styles").into(),
                        ];
                        menu_body(entries, || {}).least(Dp(240.0)).most(12).head(
                            |on_key: CallbackWith<KeyEvent, bool>| {
                                search_field("", heard, "Search fonts")
                                    .on_key_shared(on_key)
                                    .modifier(Modifier::new().fill_max_width().padding(
                                        Padding::new(Dp::ZERO, Dp::ZERO, Dp::ZERO, Dp(4.0)),
                                    ));
                            },
                        );
                    });
            });
        }),
        Sample::new("PathField", 150, || {
            rows(|| {
                said("A place on disk", 360.0, || {
                    path_field("D:/w/parts/bearing-block.step", heard, || {}, "File");
                });
                said("", 360.0, || {
                    path_field("cards/art/fen.png", heard, || {}, "Picture")
                        .icon(DittoIcons::IMAGE)
                        .missing("Not there any more");
                });
                let long = "D:/projects/parts/2026/bearings/large/bearing-block-with-seat.step";
                path_field(long, heard, || {}, "File").modifier(Modifier::new().width(Dp(260.0)));
            });
        }),
        Sample::new("ReferenceField", 320, || {
            rows(|| {
                said("Holds two edges", 240.0, || {
                    let edges = vec![
                        Reference::new("Edge 1").icon(DittoIcons::TUNE),
                        Reference::new("Edge 2"),
                    ];
                    reference_field(edges, false, heard, heard, "Edges", "Pick edges")
                        .counted(|count: usize| format!("{count} edges"));
                });
                said("With a picture", 240.0, || {
                    single_reference_field("Brushed steel", || {}, "Material")
                        .picture(|| {
                            let steel = Color::from_srgba8(0x8A, 0x93, 0xA6, 0xFF);
                            spacer().modifier(Modifier::new().background(steel));
                        })
                        .on_clear(|| {});
                });
                said("Picking", 240.0, || {
                    reference_field(vec![], true, heard, heard, "Faces", "Pick faces");
                });
                said("Gone", 240.0, || {
                    let seat = vec![Reference::new("Seat").gone("It was deleted")];
                    reference_field(seat, false, heard, heard, "Element", "Pick an element");
                });
                said("One thing, from the program’s own picker", 240.0, || {
                    single_reference_field("Oak, oiled", || {}, "Finish");
                });
            });
        }),
        Sample::new("CodeEditor", 602, || {
            rows(|| {
                code_editor(RUST, heard, "lamp.rs")
                    .modifier(Modifier::new().height(Dp(430.0)))
                    .syntax(rust_syntax);
                code_editor(RUST, heard, "Longer than its room")
                    .modifier(Modifier::new().height(Dp(120.0)))
                    .syntax(rust_syntax);
            });
        })
        .width(918),
        Sample::new("ColourField", 272, || {
            let orange = Color::from_srgba8(0xD9, 0x7A, 0x35, 0xFF);
            row().item_spacing(Dp(28.0)).children(move || {
                column()
                    .modifier(Modifier::new().width(Dp(170.0)))
                    .item_spacing(Dp(12.0))
                    .children(move || {
                        colour_field(orange, heard, "Colour");
                        row().item_spacing(Dp(6.0)).children(|| {
                            let half = Modifier::new().weight(1.0);
                            colour_field(Paint::None, heard, "Colour").modifier(half.clone());
                            colour_field(Paint::Mixed, heard, "Colour").modifier(half);
                        });
                        colour_field(orange, heard, "Colour").filled(true);
                    });
                floating_content(move || {
                    colour_picker(orange, heard)
                        .modifier(
                            Modifier::new()
                                .floating(Floating::Panel)
                                .padding_all(Dp(12.0)),
                        )
                        .swatches(vec![
                            orange,
                            Color::from_srgba8(0x8A, 0x4B, 0x22, 0xFF),
                            Color::from_srgba8(0xF5, 0xEC, 0xDD, 0xFF),
                            Color::from_srgba8(0x57, 0xA0, 0x5A, 0xFF),
                            Color::from_srgba8(0x27, 0x4F, 0x9B, 0xFF),
                            Color::from_srgba8(0x5D, 0x2A, 0x8C, 0x80),
                        ])
                        .on_pipette(|| {});
                });
            });
        }),
        Sample::new("KeyField", 74, || {
            line(|| {
                let chord = |keys: &[&str]| vec![keys.iter().map(ToString::to_string).collect()];
                key_field(chord(&["Shift", "E"]), heard, "Extrude");
                key_field(chord(&["Ctrl", "Alt", "X"]), heard, "Cut")
                    .clash("Also Cut plane")
                    .width(Dp(140.0));
            });
        }),
        Sample::new("TagField", 74, || {
            tag_field(vec!["panels".to_owned(), "ux".to_owned()], heard, "Tags")
                .modifier(Modifier::new().width(Dp(360.0)));
        }),
        Sample::new("InlineEdit", 74, || {
            row()
                .modifier(
                    Modifier::new()
                        .width(Dp(300.0))
                        .height(Ditto::sizes().row)
                        .background_with_shape(Ditto::colors().primary_container, rounded(Dp(8.0)))
                        .padding(Padding::new(Dp(28.0), Dp::ZERO, Dp(6.0), Dp::ZERO)),
                )
                .item_spacing(Dp(6.0))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(|| {
                    icon(DittoIcons::TUNE).size(Dp(14.0));
                    inline_edit("Seat", heard, heard).modifier(Modifier::new().weight(1.0));
                });
        }),
        Sample::new("OnModelField", 114, || {
            line(|| {
                let mm = Measure::MILLIMETRES;
                on_model_field(12.0, heard, "Height")
                    .unit(mm.clone())
                    .axis(Ditto::colors().axis_z);
                on_model_field(50.0, heard, "Width").unit(mm.clone());
                on_model_field(13.0, heard, "Radius")
                    .unit(mm.clone())
                    .word("Radius")
                    .width(Dp(150.0))
                    .focused(true);
            })
            .gap(28.0);
        }),
        Sample::new("Dial", 80, || {
            line(|| {
                dial(35.0, heard, "Angle").size(Dp(40.0));
                number_field(35.0, heard, "Angle")
                    .modifier(Modifier::new().width(Dp(90.0)))
                    .unit(Measure::DEGREES);
                dial(35.0, heard, "Angle");
            })
            .gap(6.0);
        }),
        Sample::new("AnchorPicker", 180, || {
            anchor_picker(Anchor::Centre, heard, "Held by");
        }),
        Sample::new("PickField", 476, || {
            let picks: Vec<Pick<usize>> = NAMES
                .into_iter()
                .enumerate()
                .map(|(at, name)| Pick::new(at, name, move || picture(at % 3 == 2)))
                .collect();
            row().item_spacing(Dp(16.0)).children(move || {
                let fields = picks.clone();
                ground(260.0, move || {
                    for (name, search, chosen) in [
                        ("Alpha", "Search alphas and stamps", 1),
                        ("Stencil", "Search stencils", 2),
                    ] {
                        let picks = fields.clone();
                        property_row(name, move || {
                            pick_field(picks.clone(), chosen, heard, name, search)
                                .modifier(Modifier::new().weight(1.0));
                        });
                    }
                });
                let picks = picks.clone();
                floating_content(move || {
                    let picks = picks.clone();
                    boxed()
                        .modifier(
                            Modifier::new()
                                .floating(Floating::Menu)
                                .width(Dp(288.0))
                                .padding_all(Dp(8.0)),
                        )
                        .children(move || {
                            picker_grid(picks.clone(), 1, heard, "Search alphas and stamps");
                        });
                });
            });
        }),
        Sample::new("PropertyRow", 330, || {
            ground(300.0, || {
                let mm = Measure::MILLIMETRES;
                let number = |value: f64, name: &str| {
                    number_field(value, heard, name)
                        .modifier(Modifier::new().weight(1.0))
                        .unit(Measure::MILLIMETRES)
                };
                property_row("Radius", move || {
                    number(2.0, "Radius").limits(Limits::new(0.0, 30.0));
                });
                property_row("Profile", || {
                    let ways = vec![Choice::new(0, "Round"), Choice::new(1, "Chamfer")];
                    segmented_choice(ways, 0, heard).fill(true);
                });
                let still = || Part::new(0.0, heard);
                axis_field("Position", still(), still(), Part::new(12.4, heard)).unit(mm.clone());
                property_row("Clearance", move || {
                    number(0.2, "Clearance");
                })
                .changed("0.1 mm");
                property_row("Volume", || {
                    read_value("1 482.6").unit("cm³");
                });
                switch_row("Cast shadows", true, heard);
                switch_row("Limit", true, heard).value(move || {
                    number(40.0, "Limit");
                });
            });
        }),
    ]
}

/// Rows in a panel, as fields stand in most places.
#[compost]
pub(super) fn ground(width: f64, content: RenderSlot) {
    boxed()
        .modifier(
            Modifier::new()
                .floating(Floating::Panel)
                .width(Dp(width))
                .padding_all(Dp(12.0)),
        )
        .children(move || {
            floating_content(move || {
                property_rows(move || content.render());
            });
        });
}

/// A soft dab, or a hard one.
fn picture(hard: bool) {
    if hard {
        let light = Color::from_srgba8(0xE9, 0xE7, 0xF2, 0xFF);
        boxed().modifier(
            Modifier::new()
                .fill_max_size()
                .padding_all(Dp(6.0))
                .background_with_shape(light, Shape::CAPSULE),
        );
        return;
    }
    canvas(|scope: DrawScope| {
        let middle = [scope.width / 2.0, scope.height / 2.0];
        let away = [(0.0, Color::WHITE), (1.0, Color::WHITE.with_alpha(0.0))];
        scope.draw_radial_gradient(middle, middle[0].min(middle[1]), &away);
    })
    .modifier(Modifier::new().fill_max_size());
}

const NAMES: [&str; 14] = [
    "None",
    "Soft",
    "Hard",
    "Slash",
    "Star",
    "Rivet",
    "Scales",
    "Cracks",
    "Bricks",
    "SkinPores",
    "Weave",
    "Horn",
    "Ear",
    "Scale",
];

/// A little Rust, with something of most kinds in it.
pub(crate) const RUST: &str = r#"//! How bright a lamp is, and when it goes out.
use super::*;

pub fn dimmed(lamp: &mut Lamp, by: u8) {
    let level = lamp.level.saturating_sub(by);
    if level == 0 {
        lamp.lit = false;
    }
    lamp.level = level;
}

pub fn named(lamp: &Lamp) -> String {
    format!("Lamp {}", lamp.number)
}"#;
