//! What takes files.

use super::{Sample, heard, nothing};
use crate::{Dropped, drop_target::drop_sign, drop_zone, file_types_bar, kit::*};

fn column_of(gap: f64, modifier: Modifier, content: impl Into<RenderSlot>) {
    column()
        .modifier(modifier)
        .item_spacing(Dp(gap))
        .children_shared(content.into());
}

pub(super) fn samples() -> Vec<Sample> {
    vec![
        Sample::new("DropZone", 420, || {
            column_of(
                20.0,
                Modifier::new(),
                RenderSlot::new(|| {
                    let wide = || Modifier::new().width(Dp(420.0));
                    drop_zone("STEP, IGES, STL, 3MF, OBJ, DXF, SVG").modifier(wide());
                    drop_zone("STEP, IGES, STL")
                        .modifier(wide())
                        .on_choose(nothing);
                    row().item_spacing(Dp(20.0)).children(|| {
                        let sign = |what, over| {
                            drop_sign(what, over, rounded(Dp(8.0)))
                                .modifier(Modifier::new().size(Dp(200.0), Dp(120.0)));
                        };
                        sign(Dropped::Taken("Place on the page".into()), false);
                        sign(Dropped::Taken("Use as texture".into()), true);
                        sign(Dropped::Refused("No program here opens .mp3".into()), true);
                    });
                }),
            );
        }),
        Sample::new("FileTypesBar", 220, || {
            column_of(
                16.0,
                Modifier::new().width(Dp(680.0)),
                RenderSlot::new(|| {
                    file_types_bar("dittoCAD", ".dittocad, .step and .stp", heard, heard);
                    file_types_bar("dittoCAD", "", heard, heard)
                        .failure("Windows keeps this choice to itself: access denied");
                }),
            );
        }),
    ]
}
