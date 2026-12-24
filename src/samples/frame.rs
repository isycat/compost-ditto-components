//! The window round the work.

use super::{Sample, heard, nothing, rows};
use crate::{
    Crumb, DocumentTab, Fact, History, NavPlace, SplitPlace, TabLook, TabSet, TitleWindow, Tone,
    breadcrumbs, kit::*, nav_rail, split, status_line, tabs, title_bar,
};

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

fn open_tabs(look: TabLook) -> TabSet {
    let solid = DittoIcons::VIEW_IN_AR;
    TabSet::new(
        vec![
            DocumentTab::new("a", "Bearing block", solid).on_close(nothing),
            DocumentTab::new("b", "Gearbox", DittoIcons::ACCOUNT_TREE)
                .unsaved(true)
                .on_close(nothing),
            DocumentTab::new("c", "Hinge pin", solid)
                .passing(true)
                .on_close(nothing),
        ],
        Some("a"),
        heard,
    )
    .on_add(nothing)
    .look(look)
}

#[compost]
fn tabs_on(width: f64, look: TabLook) {
    boxed()
        .modifier(
            Modifier::new()
                .width(Dp(width))
                .background(Ditto::colors().surface_container),
        )
        .children(move || {
            tabs(open_tabs(look));
        });
}

#[compost]
fn bar(width: f64) {
    title_bar("dittoCAD")
        .modifier(Modifier::new().width(Dp(width)))
        .mark(|| {
            icon(DittoIcons::JOIN_INNER)
                .size(Dp(20.0))
                .tint(Color::BLACK);
        })
        .window(TitleWindow::new(false, nothing, nothing, nothing))
        .menu(Vec::new)
        .on_home(nothing)
        .tabs(open_tabs(TabLook::Filled))
        .on_search(nothing)
        .history(History::new(
            vec!["Extrude".to_owned()],
            Vec::new(),
            heard,
            heard,
        ));
}

pub(super) fn samples() -> Vec<Sample> {
    vec![
        Sample::new("Tabs", 200, || {
            rows(|| {
                tabs_on(520.0, TabLook::Filled);
                tabs_on(520.0, TabLook::Underlined);
                tabs_on(330.0, TabLook::Filled);
            });
        }),
        Sample::new("TitleBar", 210, || {
            rows(|| {
                bar(680.0);
                bar(560.0);
                bar(460.0);
            })
            .gap(8.0);
        }),
        Sample::new("NavRail", 320, || {
            let places = vec![
                NavPlace::new(0, "Keymap", DittoIcons::KEYBOARD),
                NavPlace::new(1, "Behaviours", DittoIcons::TUNE).unread(3),
                NavPlace::new(2, "Typing", DittoIcons::EDIT),
            ];
            nav_rail(places, 0, heard).last(NavPlace::new(3, "Preferences", DittoIcons::SETTINGS));
        }),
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
