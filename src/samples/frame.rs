//! The window round the work.

use super::{Sample, nothing, rows};
use crate::{Crumb, Fact, SplitPlace, Tone, breadcrumbs, kit::*, split, status_line};

#[compost]
fn pane(#[prop(into)] name: String) {
    boxed()
        .modifier(
            Modifier::new()
                .fill_max_size()
                .background(Ditto::colors().surface_low)
                .padding_all(Dp(12.0)),
        )
        .children(move || {
            text(name.clone())
                .style(Ditto::types().panel_title)
                .color(Ditto::colors().primary);
        });
}

pub(super) fn samples() -> Vec<Sample> {
    vec![
        Sample::new("StatusLine", 110, || {
            column()
                .modifier(Modifier::new().width(Dp(640.0)))
                .item_spacing(Dp(12.0))
                .children(|| {
                    status_line(
                        vec![
                            Fact::new("No problems").state(Tone::Good),
                            Fact::new("fields"),
                        ],
                        vec![
                            Fact::new("23:63").slot(Dp(40.0)),
                            Fact::new("UTF-8"),
                            Fact::new("Kotlin"),
                        ],
                    );
                    status_line(
                        vec![Fact::new("Evaluated in 40 ms").state(Tone::Good)],
                        vec![Fact::new("x 62.4  y 18.0  z 42.0 mm"), Fact::new("100%")],
                    )
                    .on_view(true);
                });
        }),
        Sample::new("Breadcrumbs", 170, || {
            rows(|| {
                let path: Vec<_> = ["Bearing block", "Base plate", "Outline"]
                    .map(|name| Crumb::new(name, nothing).others(Vec::new))
                    .into();
                breadcrumbs(path.clone());
                breadcrumbs(path.clone()).docked(true);
                breadcrumbs(path).modifier(Modifier::new().width(Dp(160.0)));
            })
            .gap(8.0);
        }),
        Sample::new("Splitter", 140, || {
            boxed()
                .modifier(Modifier::new().size(Dp(420.0), Dp(100.0)))
                .children(|| {
                    let place = SplitPlace::remember(Dp(160.0), None);
                    split(
                        place,
                        || {
                            pane("Tree");
                        },
                        || {
                            pane("Editor");
                        },
                    )
                    .least(Dp(100.0));
                });
        }),
    ]
}
