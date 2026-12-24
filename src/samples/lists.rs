//! Rows of things.

use super::{Sample, nothing};
use crate::{ButtonKind, CardKind, button, card, kit::*};

pub(super) fn samples() -> Vec<Sample> {
    vec![Sample::new("Card", 180, || {
        row().item_spacing(Dp(16.0)).children(|| {
            card(|| {
                text("0.5.0 is ready.")
                    .style(Ditto::types().page)
                    .color(Ditto::colors().on_surface_variant);
                button("Install", nothing).kind(ButtonKind::Main);
            })
            .modifier(Modifier::new().width(Dp(220.0)))
            .title("Firmware");
            card(|| {
                card(|| {
                    text("CAD-142").style(Ditto::types().key);
                })
                .title("Panels fold to their header")
                .kind(CardKind::Item)
                .modifier(Modifier::new().fill_max_width());
                card(|| {})
                    .title("STEP export drops part names")
                    .kind(CardKind::Item)
                    .modifier(Modifier::new().fill_max_width());
            })
            .modifier(Modifier::new().width(Dp(240.0)))
            .on_click(nothing)
            .chosen(true);
        });
    })]
}
