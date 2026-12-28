//! Rows of things.

use std::collections::HashSet;

use super::{Sample, heard, nothing, rows};
use compost_components::md3::lazy_list::remember_lazy_list_state;

use crate::{
    ButtonKind, CardKind, IconSize, Limits, ListItem, Measure, NameLook, NestedItem, ScrollMark,
    Shared, TableColumn, TableState, TabularGroup, TabularState, TreeItem, button, card,
    grouped_tabular_list, icon_button, item_list, item_list_of_many, kit::*, matched, nested_list,
    number_field, panel, popover, property_row, range_field, reorder_list, scrollbar, switch,
    table, tabular_list, tree,
};

fn model() -> Vec<TreeItem<&'static str>> {
    let colors = Ditto::colors();
    let row = |key, name: &str, symbol, detail: &str| {
        TreeItem::new(key, name)
            .icon(symbol)
            .detail(detail)
            .level(usize::from(key != "a"))
            .hidden(key == "f")
    };
    vec![
        row("a", "Bearing block", DittoIcons::JOIN_INNER, "part")
            .open(true)
            .troubled(true),
        row("b", "Base plate", DittoIcons::ADD_CIRCLE, "extrude").color(colors.success),
        row("c", "Bore", DittoIcons::DO_NOT_DISTURB_ON, "extrude").color(colors.error),
        row("d", "Rim", DittoIcons::JOIN_INNER, "revolve")
            .color(colors.error)
            .marks(vec![DittoIcons::LINK, DittoIcons::LOCK]),
        row("e", "Element fillet", DittoIcons::CROP_SQUARE, "fillet").suppressed(true),
        row(
            "f",
            "Seat plane with a name that is far too long",
            DittoIcons::CROP_SQUARE,
            "plane",
        )
        .color(colors.warning),
    ]
}

fn parts() -> Vec<NestedItem<usize>> {
    let part = |at, name: &str, level, open: Option<bool>| {
        let symbol = if open.is_none() {
            DittoIcons::CLOSE
        } else {
            DittoIcons::VISIBILITY
        };
        let item = NestedItem::new(at, name, level)
            .icon(DittoIcons::VIEW_IN_AR)
            .actions(move || {
                icon_button(symbol, "x", nothing).size(IconSize::Small);
            });
        match open {
            Some(open) => item.open(open),
            None => item,
        }
    };
    let (inner, leaf) = ("Example part", "Example item");
    vec![
        part(0, inner, 0, Some(true)),
        part(1, leaf, 1, None),
        part(2, inner, 1, Some(true)),
        part(3, leaf, 2, None),
        part(4, inner, 2, None),
        part(5, inner, 1, Some(true)),
        part(6, leaf, 2, None),
    ]
}

#[compost]
fn add_button() {
    icon_button(DittoIcons::ADD, "Add", nothing);
}

#[compost]
fn item_lists() {
    row().item_spacing(Dp(16.0)).children(|| {
        panel("Modifiers", || {
            let items = vec![
                ListItem::new(0, "Mirror").on(true),
                ListItem::new(1, "Bevel").on(true),
                ListItem::new(2, "Subdivision surface").on(false),
            ];
            item_list(items, 1, heard).on_remove(heard).on_move(heard);
        })
        .modifier(Modifier::new().width(Dp(288.0)))
        .actions(|| {
            add_button();
        });
        panel("Parameters", || {
            let items = vec![
                ListItem::new("seat", "seat_diameter")
                    .field(|| {
                        number_field(100.0, heard, "seat_diameter")
                            .modifier(Modifier::new().weight(1.0))
                            .unit(Measure::MILLIMETRES)
                            .limits(Limits::new(60.0, 140.0));
                    })
                    .settings(|| {
                        range_field(60.0, 140.0, heard, heard);
                    }),
                ListItem::new("wall", "wall").value("20 mm").hidden(false),
            ];
            item_list(items, "seat", heard).on_remove(heard);
        })
        .modifier(Modifier::new().width(Dp(300.0)))
        .actions(|| {
            add_button();
        });
    });
}

#[compost]
fn deck() {
    let state = TableState::remember(Some("sort|name|false"));
    let rows = vec![
        ("Ember", "Fire", 4),
        ("Grove", "Forest", 5),
        ("Tide", "Water", 3),
    ];
    type Card = (&'static str, &'static str, i32);
    let columns = vec![
        TableColumn::new("name", "name", |card: &Card| card.0.to_owned()),
        TableColumn::new("element", "element", |card: &Card| card.1.to_owned()),
        TableColumn::new("cost", "cost", |card: &Card| card.2.to_string())
            .width(Dp(80.0))
            .numeric(true),
    ];
    table(rows, columns, |card: Card| card.0)
        .chosen(HashSet::from(["Grove"]))
        .state(state)
        .numbers(true);
}

#[compost]
fn found() {
    let list = remember_lazy_list_state();
    row().children(move || {
        let results: Vec<_> = (1..=90)
            .map(|at| TreeItem::new(at, format!("Result {at}")).icon(DittoIcons::DESCRIPTION))
            .collect();
        tree(results, HashSet::new(), heard)
            .modifier(Modifier::new().weight(1.0).padding(Padding::new(
                Dp(12.0),
                Dp::ZERO,
                Dp::ZERO,
                Dp::ZERO,
            )))
            .lazy(list);
        scrollbar(list)
            .marks(vec![
                ScrollMark::new(0.5, Ditto::colors().primary),
                ScrollMark::new(0.7, Ditto::colors().error),
            ])
            .always(true);
    });
}

#[compost]
fn layer(name: String) {
    row()
        .modifier(
            Modifier::new()
                .fill_max_width()
                .height(Ditto::sizes().row)
                .padding_symmetric(Dp(24.0), Dp::ZERO),
        )
        .item_spacing(Dp(6.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            icon(DittoIcons::EDIT).size(Dp(16.0));
            text(name.clone()).modifier(Modifier::new().weight(1.0));
            text("100%").style(Ditto::types().caption);
        });
}

pub(super) fn samples() -> Vec<Sample> {
    vec![
        Sample::new("TreeLocks", 190, || {
            popover(|| {
                let row = |key, name: &str, locked, icon| {
                    TreeItem::new(key, name)
                        .on_remove(nothing)
                        .locked(locked)
                        .icon(icon)
                };
                let rows = vec![
                    row("a", "Lantern", false, DittoIcons::FOLDER_OPEN)
                        .open(true)
                        .hidden(false),
                    row("b", "Frame", true, DittoIcons::VIEW_IN_AR)
                        .level(1)
                        .hidden(false),
                    row("c", "Glass", false, DittoIcons::VIEW_IN_AR)
                        .level(1)
                        .hidden(true),
                ];
                tree(rows, HashSet::from(["b"]), heard);
            })
            .modifier(Modifier::new().width(Dp(280.0)));
        }),
        Sample::new("TreeFound", 190, || {
            popover(|| {
                let found = |key: i32, name: &str| {
                    TreeItem::new(key, name)
                        .level(1)
                        .icon(DittoIcons::VIEW_IN_AR)
                        .hidden(false)
                        .hits(matched(name, "la").unwrap_or_default())
                };
                let rows = vec![
                    TreeItem::new(0, "Courtyard")
                        .icon(DittoIcons::FOLDER_OPEN)
                        .open(true)
                        .hidden(false),
                    found(1, "Lantern"),
                    found(2, "Lamp post").inactive(true),
                    found(3, "Plaza"),
                ];
                tree(rows, HashSet::from([3]), heard);
            })
            .modifier(Modifier::new().width(Dp(280.0)));
        }),
        Sample::new("TreeRow", 270, || {
            row().item_spacing(Dp(12.0)).children(|| {
                popover(|| {
                    tree(model(), HashSet::from(["c", "d"]), heard);
                })
                .modifier(Modifier::new().width(Dp(280.0)));
                popover(|| {
                    let files = ["crate.gltf", "wood_c.png", "stone.material"].map(|name| {
                        let gone = if name == "wood_c.png" {
                            "This file is gone."
                        } else {
                            ""
                        };
                        TreeItem::new(name, name)
                            .icon(DittoIcons::DESCRIPTION)
                            .wrong(gone)
                    });
                    tree(files.to_vec(), HashSet::new(), heard);
                })
                .modifier(Modifier::new().width(Dp(230.0)));
            });
        }),
        Sample::new("NestedList", 290, || {
            popover(|| {
                nested_list(parts(), 0, heard);
            })
            .modifier(Modifier::new().width(Dp(280.0)));
        }),
        Sample::new("ItemList", 270, || {
            item_lists();
        }),
        Sample::new("ItemListColumns", 230, || {
            rows(|| {
                let items = (0..7).map(|at| {
                    ListItem::new(at, format!("Example item {}", at + 1))
                        .value(if at % 2 == 0 { "12 mm" } else { "" })
                        .icon(DittoIcons::TUNE)
                });
                item_list(items.collect(), 1, heard).modifier(Modifier::new().width(Dp(640.0)));
                let rules = (0..3).map(|at| {
                    ListItem::new(at, format!("Example rule {}", at + 1))
                        .on(at != 1)
                        .about("What it holds")
                });
                item_list(rules.collect(), Shared::Mixed, heard)
                    .modifier(Modifier::new().width(Dp(660.0)));
            });
        }),
        Sample::new("ItemListKinds", 420, item_kinds),
        Sample::new("NestedListKinds", 150, || {
            popover(|| {
                let part = |at: usize, name: &str| {
                    NestedItem::new(at, name, at.min(1)).icon(DittoIcons::VIEW_IN_AR)
                };
                let parts = vec![
                    part(0, "Example part")
                        .open(true)
                        .color(Color::from_srgba8(0x7F, 0xC9, 0x7A, 0xFF)),
                    part(1, "Switched off").faded(true),
                    part(2, "In trouble").wrong("Example reason"),
                ];
                nested_list(parts, 0, heard).lit(vec![2]).naming(1);
            })
            .modifier(Modifier::new().width(Dp(280.0)));
        }),
        Sample::new("ScrollHints", 290, || {
            row()
                .item_spacing(Dp(16.0))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(|| {
                    for (name, count) in [("Ends soon", 12), ("Long", 60)] {
                        let size = Modifier::new().width(Dp(260.0)).height(Dp(250.0));
                        panel(name, move || {
                            let items = (0..count)
                                .map(|at| {
                                    TreeItem::new(at, format!("Part {}", at + 1))
                                        .icon(DittoIcons::CROP_SQUARE)
                                        .hidden(at == 1)
                                })
                                .collect();
                            tree(items, HashSet::from([2]), heard);
                        })
                        .modifier(size);
                    }
                });
        }),
        Sample::new("ReorderList", 180, || {
            popover(|| {
                let layers = vec!["Whiskers", "Fur shadows", "Cheeks", "Base orange"];
                reorder_list(layers, |name: &'static str| {
                    layer(name.to_owned());
                })
                .on_move(heard);
            })
            .modifier(Modifier::new().width(Dp(300.0)));
        }),
        Sample::new("Table", 190, || {
            panel("deck.xlsx", || {
                deck();
            })
            .modifier(Modifier::new().width(Dp(420.0)))
            .scrolls(false)
            .actions(|| {
                text("24 rows")
                    .style(Ditto::types().caption)
                    .color(Ditto::colors().on_surface_variant);
            });
        }),
        Sample::new("Scrollbar", 260, || {
            panel("Find in project", || {
                found();
            })
            .modifier(Modifier::new().width(Dp(250.0)).height(Dp(210.0)))
            .scrolls(false);
        }),
        Sample::new("Card", 180, || {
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
        }),
        Sample::new("TabularList", 420, tabular_lists),
    ]
}

fn item_kinds() {
    row().item_spacing(Dp(16.0)).children(|| {
        panel("Clips", || {
            let clip = |key: &'static str, name: &str| ListItem::new(key, name);
            let clips = vec![
                clip("walk", "Example clip")
                    .value("a long quiet summary that gives way")
                    .icon(DittoIcons::PLAY_ARROW)
                    .settings(|| {}),
                clip("run", "Example clip two")
                    .icon(DittoIcons::PLAY_ARROW)
                    .settings(|| {
                        property_row("Speed", || {
                            number_field(1.0, heard, "Speed");
                        });
                    })
                    .open(true),
                clip("jump", "Jump")
                    .keys(["Ctrl", "Space"])
                    .open(true)
                    .settings(|| {
                        property_row("Held", || {
                            switch(true, heard, "Held");
                        });
                    }),
            ];
            item_list(clips, "walk", heard)
                .on_remove(heard)
                .on_open(heard)
                .naming("run")
                .on_name(heard);
        })
        .modifier(Modifier::new().width(Dp(300.0)));
        panel("Composition", || {
            let flame = |key: &'static str, name: &str, value: &str| {
                ListItem::new(key, name).value(value).level(1).mono(true)
            };
            let scene = vec![
                ListItem::new("a", "hearth")
                    .icon(DittoIcons::VIEW_IN_AR)
                    .color(Color::from_srgba8(0x7F, 0xC9, 0x7A, 0xFF))
                    .look(NameLook::Strong)
                    .open(true),
                flame("b", "flame_01", "own"),
                flame("c", "smoke_02", "from the base").look(NameLook::Inherited),
                flame("d", "ember_03", "removed")
                    .look(NameLook::Removed)
                    .trail(|| {
                        icon_button(DittoIcons::UNDO, "Restore", nothing).size(IconSize::Small);
                    }),
            ];
            item_list_of_many(scene, vec!["b", "c"], heard).on_open(heard);
        })
        .modifier(Modifier::new().width(Dp(320.0)));
    });
}

fn tabular_lists() {
    type Made = [&'static str; 4];
    let column = |at: usize, key: &str, name: &str, wide: f64| {
        TableColumn::new(key, name, move |row: &Made| row[at].to_owned()).width(Dp(wide))
    };
    let columns = vec![
        column(0, "part", "Part", 70.0),
        column(1, "value", "Value", 80.0),
        column(2, "footprint", "Footprint", 86.0),
        column(3, "maker", "Maker", 76.0),
    ];
    let parts: Vec<Made> = ["C2", "C4", "C8", "C12", "C13"]
        .map(|name| [name, "100 nF", "0402", "Murata"])
        .to_vec();
    row().item_spacing(Dp(20.0)).children(move || {
        let wide = || Modifier::new().width(Dp(330.0));
        let picked = HashSet::from(["C8", "C12"]);
        tabular_list(
            parts.clone(),
            columns.clone(),
            |row: Made| row[0],
            picked,
            heard,
        )
        .modifier(wide())
        .state(TabularState::remember_sorted(Some("part"), false, &[]));
        let resistors = vec![
            ["R1", "10 k", "0402", "Yageo"],
            ["R2", "22 k", "0402", "Yageo"],
        ];
        let groups = vec![
            TabularGroup::new("Capacitors", parts.clone()),
            TabularGroup::new("Resistors", resistors),
            TabularGroup::new("Connectors", vec![["J1", "USB-C", "", "GCT"]]),
        ];
        let picked = HashSet::from(["R1"]);
        grouped_tabular_list(groups, columns.clone(), |row: Made| row[0], picked, heard)
            .modifier(wide())
            .state(TabularState::remember_sorted(None, false, &["Connectors"]));
    });
}
