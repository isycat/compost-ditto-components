//! Panels and what floats over a view.

use super::{Sample, heard, nothing};
use crate::{
    Answer, BarPlace, Choice, Edge, IconSize, Limits, Measure, MenuEntry, MenuItem, Tool,
    ToolStock, action_bar, action_bar::hold_menu, heads_up, icon_button, kit::*, menu::menu_body,
    number_field, one_off_panel, panel, prompt, property_row, read_value, search_field,
    second_view, section, segmented_choice, switch_row, tool_button, view_eye,
};

/// A row of a panel that holds a number.
#[compost]
fn number(
    #[prop(into)] name: String,
    value: f64,
    unit: Option<Measure>,
    limits: Option<Limits>,
    decimals: Option<usize>,
) {
    let says = name.clone();
    property_row(name, move || {
        number_field(value, heard, says.clone())
            .unit_optional(unit.clone())
            .limits_optional(limits)
            .decimals_optional(decimals);
    });
}

fn side_by_side(content: impl Into<RenderSlot>) {
    row().item_spacing(Dp(16.0)).children_shared(content.into());
}

fn wide(width: f64) -> Modifier {
    Modifier::new().width(Dp(width))
}

fn choices(words: &'static [&'static str]) -> Vec<Choice<&'static str>> {
    words.iter().map(|word| Choice::new(*word, *word)).collect()
}

fn item(name: &str) -> MenuEntry {
    MenuItem::new(name, nothing).into()
}

fn tool(name: &str, symbol: Symbol) -> Tool {
    Tool::new(name, symbol, nothing)
}

fn fillets() -> Vec<Tool> {
    vec![
        tool("Element fillet", DittoIcons::JOIN_INNER).keys(&["F"]),
        tool("Chamfer", DittoIcons::CROP).keys(&["Shift", "F"]),
        tool("Face fillet", DittoIcons::CROP_SQUARE),
        tool("Draft", DittoIcons::EDIT).keys(&["D"]),
    ]
}

/// The one in hand, with the others under it.
fn fillet() -> Tool {
    fillets().remove(0).on(true).family(fillets())
}

pub(super) fn samples() -> Vec<Sample> {
    vec![
        Sample::new("Panel", 260, || {
            side_by_side(RenderSlot::new(|| {
                panel("Elements", || {
                    search_field("", heard, "Find an element");
                    property_row("Volume", || {
                        read_value("12.4").unit("cm³");
                    });
                })
                .modifier(wide(272.0))
                .folded(false)
                .on_fold(heard)
                .actions(|| {
                    icon_button(DittoIcons::ADD, "Add", nothing);
                });
                column().item_spacing(Dp(12.0)).children(|| {
                    panel("Datums", || {})
                        .modifier(wide(272.0))
                        .folded(true)
                        .on_fold(heard)
                        .actions(|| {
                            icon_button(DittoIcons::ADD, "Add", nothing);
                        });
                    one_off_panel("Element fillet", nothing, || {
                        number("Radius", 2.0)
                            .unit(Measure::MILLIMETRES)
                            .limits(Limits::new(0.0, 20.0));
                        switch_row("Tangent edges", true, heard);
                    })
                    .on_cancel(nothing)
                    .modifier(wide(272.0))
                    .icon(DittoIcons::JOIN_INNER)
                    .aside(|| {
                        icon_button(DittoIcons::DELETE, "Delete", nothing);
                    });
                });
            }));
        }),
        Sample::new("OneOffPanel", 290, || {
            side_by_side(RenderSlot::new(|| {
                one_off_panel("Bevel", nothing, || {
                    number("Width", 1.5)
                        .unit(Measure::CENTIMETRES)
                        .limits(Limits::new(0.0, 5.0));
                    number("Segments", 3.0)
                        .limits(Limits::new(0.0, 10.0))
                        .decimals(0);
                    number("Angle", 30.0)
                        .unit(Measure::DEGREES)
                        .limits(Limits::new(0.0, 180.0));
                    switch_row("Clamp overlap", true, heard);
                })
                .on_cancel(nothing)
                .modifier(wide(288.0))
                .main("Done");
                one_off_panel("Plane", nothing, || {
                    property_row("From", || {
                        segmented_choice(choices(&["XY", "XZ", "YZ"]), "XY", heard).fill(true);
                    });
                    number("Offset", 0.0).unit(Measure::MILLIMETRES);
                })
                .on_cancel(nothing)
                .modifier(wide(288.0));
            }));
        }),
        Sample::new("Section", 310, || {
            panel("Unwrap", || {
                number("Margin", 4.0)
                    .unit(Measure::PIXELS)
                    .limits(Limits::new(0.0, 32.0));
                section("Quality", || {
                    property_row("Colour by", || {
                        let ways = choices(&["Stretch", "Island", "None"]);
                        segmented_choice(ways, "Stretch", heard).fill(true);
                    });
                    property_row("Stretch", || {
                        read_value("4.2").unit("% average");
                    });
                });
                section("Brush", || {
                    number("Size", 48.0)
                        .unit(Measure::PIXELS)
                        .limits(Limits::new(1.0, 1000.0).logarithmic());
                })
                .icon(DittoIcons::EDIT)
                .actions(|| {
                    icon_button(DittoIcons::ADD, "New brush", nothing).size(IconSize::Small);
                })
                .summary("Soft round");
            })
            .modifier(wide(300.0))
            .docked(Edge::Right);
        }),
        Sample::new("PanelMenu", 190, || {
            side_by_side(RenderSlot::new(|| {
                panel("Layers", || {
                    number("Opacity", 100.0)
                        .unit(Measure::PERCENT)
                        .limits(Limits::new(0.0, 100.0));
                })
                .modifier(wide(240.0))
                .folded(false)
                .on_fold(heard);
                let folds = || vec![item("Fold"), item("Dock left"), item("Float")];
                menu_body(folds(), nothing);
                let more = MenuItem::new("New parameter", nothing).icon(DittoIcons::ADD);
                let above = vec![more.into(), MenuEntry::Line];
                menu_body([above, folds()].concat(), nothing);
            }));
        }),
        Sample::new("ActionBar", 300, || {
            side_by_side(RenderSlot::new(|| {
                let sketch = tool("Sketch", DittoIcons::EDIT);
                let solid = tool("Box", DittoIcons::VIEW_IN_AR).family(fillets());
                let rest = vec![
                    tool("Measure", DittoIcons::STRAIGHTEN),
                    tool("Delete", DittoIcons::DELETE),
                ];
                let first = vec![sketch, solid];
                let long = [first.clone(), vec![fillet()]].concat();
                bar_on(400.0, vec![long.clone(), rest.clone()]);
                bar_on(60.0, vec![long, rest.clone()]).place("Left");
                bar_on(180.0, vec![first, rest, vec![fillet()]]).place("Free|0|40");
            }));
        }),
        Sample::new("ToolStock", 200, || {
            side_by_side(RenderSlot::new(|| {
                let rest = vec![
                    tool("Measure", DittoIcons::STRAIGHTEN).on(true),
                    tool("Delete", DittoIcons::DELETE),
                ];
                let (drop, none) = ("Drop to move to More tools", "All are on the bar");
                let stock = ToolStock::new("More tools", rest, drop, none, |_, _| {});
                let first = vec![tool("Sketch", DittoIcons::EDIT), fillet()];
                let groups = vec![first, vec![tool("Box", DittoIcons::VIEW_IN_AR)]];
                bar_on(400.0, groups.clone())
                    .height(160.0)
                    .stock(stock.clone());
                bar_on(60.0, groups)
                    .height(160.0)
                    .stock(stock)
                    .place("Left");
            }));
        }),
        Sample::new("HoldMenu", 180, || {
            row().item_spacing(Dp(10.0)).children(|| {
                tool_button(fillet());
                hold_menu(fillet(), nothing);
            });
        }),
        Sample::new("ViewEye", 100, || {
            side_by_side(RenderSlot::new(|| {
                for ground in [0x11_1118, 0x8A_8F98, 0xF2_F2F2_u32] {
                    let [_, red, green, blue] = ground.to_be_bytes();
                    let ground = Color::from_srgba8(red, green, blue, 0xFF);
                    boxed()
                        .modifier(Modifier::new().size(Dp(60.0), Dp(60.0)).background(ground))
                        .alignment(Alignment::Center)
                        .children(|| {
                            view_eye(Vec::new);
                        });
                }
            }));
        }),
        Sample::new("SecondView", 540, || {
            let sized = |wide: f64| Modifier::new().size(Dp(wide), Dp(240.0));
            let eye = || {
                let stands = Modifier::new().align(Alignment::BottomEnd);
                view_eye(Vec::new)
                    .modifier(stands.padding_all(Dp(6.0)))
                    .small(true);
            };
            let tabs = || ["Schematic", "Board", "3D"].map(str::to_owned).to_vec();
            column().item_spacing(Dp(16.0)).children(move || {
                side_by_side(RenderSlot::new(move || {
                    second_view("3D View", nothing, eye)
                        .modifier(sized(264.0))
                        .on_swap(nothing);
                    second_view("2D View", nothing, eye)
                        .modifier(sized(264.0))
                        .remark("Island 4")
                        .on_expand(nothing);
                }));
                side_by_side(RenderSlot::new(move || {
                    second_view("Schematic", nothing, || {})
                        .modifier(sized(264.0))
                        .on_swap(nothing)
                        .tabs(tabs());
                    second_view("Board", nothing, || {})
                        .modifier(sized(320.0))
                        .remark("Island 4")
                        .on_swap(nothing)
                        .tabs(tabs())
                        .shown(1);
                }));
            });
        }),
        Sample::new("HeadsUp", 80, || {
            boxed()
                .modifier(Modifier::new().fill_max_width())
                .alignment(Alignment::Center)
                .children(|| {
                    heads_up("+2 mm");
                });
        }),
        Sample::new("Prompt", 160, || {
            side_by_side(RenderSlot::new(|| {
                let answer = |text| Answer::new(text, nothing);
                prompt("Create link?", vec![answer("No"), answer("Yes")]);
                prompt("wall is locked", vec![answer("Dismiss"), answer("Unlock")])
                    .about("Unlock it to change it")
                    .icon(DittoIcons::LOCK);
                prompt(
                    "Bore is used",
                    vec![answer("Cancel"), answer("Delete all 3").deletes(true)],
                )
                .about("Fillet 2, Chamfer 1");
            }));
        }),
    ]
}

/// An action bar on a view of this width.
#[compost]
fn bar_on(
    width: f64,
    groups: Vec<Vec<Tool>>,
    #[prop(into)] place: Option<String>,
    height: Option<f64>,
    stock: Option<ToolStock>,
) {
    let height = height.unwrap_or(260.0);
    let place = BarPlace::remember(place.as_deref());
    boxed()
        .modifier(Modifier::new().size(Dp(width), Dp(height)))
        .children(move || {
            action_bar(groups.clone(), place)
                .modifier(Modifier::new().fill_max_size())
                .stock_optional(stock.clone());
        });
}
