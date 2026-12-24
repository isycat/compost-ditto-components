use super::{Sample, heard, line, rows};
use crate::{
    AnyMaths, Limits, Measure, Parameters, Shared, Sums, field, kit::*, number_field, read_value,
    search_field, text_area, with_maths, with_parameters,
};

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
    ]
}
