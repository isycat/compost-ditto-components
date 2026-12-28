//! The window round the work.

use std::rc::Rc;

use super::{Sample, heard, nothing, rows};
use crate::{
    BarPlace, Choice, Crumb, Diagram, Diagrams, DocumentTab, Fact, History, IconSize, ListItem,
    Measure, NavPlace, PanelTab, Pickable, Preset, PresetGroup, RecentDocument, Scheme, Setting,
    SettingsAside, SettingsPage, SettingsSection, SplitPlace, StartAction, TabLook, TabSet,
    TitleWindow, Tone, Tool, about, action_bar, as_setting_wide, bottom_bar, breadcrumbs, button,
    button_group, diagram, diagram_tile, ditto_theme, field, first_run, icon_button, item_list,
    kit::*, nav_rail, number_field, panel_tabs, path_field, preferences, property_row,
    select_field, split, start_form, start_page, status_line, switch, tabs, title_bar,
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

/// A window that nothing happens to.
struct StillWindow;

impl TitleWindow for StillWindow {
    fn maximised(&self) -> bool {
        false
    }
    fn minimise(&self) {}
    fn toggle_maximised(&self) {}
    fn close(&self) {}
}

#[compost]
fn bar(width: f64) {
    let window = remember(|| Rc::new(StillWindow) as Rc<dyn TitleWindow>).get();
    title_bar("dittoCAD")
        .modifier(Modifier::new().width(Dp(width)))
        .mark(DittoIcons::JOIN_INNER)
        .window(window)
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

fn bar_tools() -> Vec<Tool> {
    vec![
        Tool::new("Sketch", DittoIcons::EDIT, nothing),
        Tool::new("Measure", DittoIcons::STRAIGHTEN, nothing),
    ]
}

fn settings() -> Vec<SettingsPage> {
    let interface = vec![
        Setting::new("Interface size", || {
            let sizes = [90, 100, 125].map(|size| Choice::new(size, format!("{size}%")));
            button_group(sizes.to_vec(), 125, heard);
        })
        .about("Makes everything larger or smaller")
        .changed("100%", nothing),
        Setting::new("Blur dialog backgrounds", || {
            switch(true, heard, "Blur dialog backgrounds");
        }),
    ];
    let files = Setting::new("Keep unsaved work", || {
        switch(true, heard, "Keep unsaved work");
    })
    .about("Brings it back the next time you open the app");
    vec![
        SettingsPage::new(
            "general",
            "General",
            DittoIcons::TUNE,
            vec![
                SettingsSection::new("Interface", interface),
                SettingsSection::new("Files", vec![files]),
            ],
        )
        .on_reset(nothing),
        SettingsPage::new("keyboard", "Keyboard", DittoIcons::KEYBOARD, Vec::new()),
    ]
}

fn starting() {
    let actions = vec![
        StartAction::new("New document", "One empty part", DittoIcons::ADD, nothing)
            .keys(&["Ctrl", "N"]),
        StartAction::new(
            "Open…",
            "A document saved before",
            DittoIcons::FOLDER_OPEN,
            nothing,
        )
        .keys(&["Ctrl", "O"]),
    ];
    let recent = vec![
        RecentDocument::new("Bearing block", "", nothing).picture(|| {
            diagram(Diagrams::bracket());
        }),
        RecentDocument::new("Hinge pin", "", nothing)
            .picture(|| {
                diagram(Diagrams::cube());
            })
            .missing(nothing)
            .on_remove(nothing),
    ];
    let presets = vec![PresetGroup {
        name: "Samples".to_owned(),
        presets: vec![Preset::new("Sample model", Diagrams::cube(), nothing)],
    }];
    start_page(
        "dittoCAD",
        "Parts, assemblies and drawings, made by hand or in code.",
        DittoIcons::JOIN_INNER,
        actions,
        recent,
        presets,
    );
}

pub(super) fn samples() -> Vec<Sample> {
    vec![
        Sample::new("About", 400, || {
            let line = "Precise parts, from sketch to solid";
            about("dittoCAD", line, "0.9.4", DittoIcons::HOME, nothing).on_copy(nothing);
        }),
        Sample::new("AboutFacts", 460, || {
            let facts = [
                ("Graphics", "Example card"),
                ("Java", "Example version"),
                ("Kotlin", "Example version"),
            ];
            let line = "Example line on what it is for";
            about("moonshine", line, "0.9.4", DittoIcons::HOME, nothing)
                .on_copy(nothing)
                .facts(
                    facts
                        .map(|(what, says)| (what.into(), says.into()))
                        .to_vec(),
                );
        }),
        Sample::new("StartPagePresets", 900, || {
            let recent = RecentDocument::new("Example page", "", nothing)
                .line("Page")
                .picture(|| {
                    diagram(Diagrams::page());
                });
            let group = |name: &str, presets: &[(&str, &str)]| PresetGroup {
                name: name.to_owned(),
                presets: (presets.iter())
                    .map(|&(name, line)| Preset::new(name, Diagrams::page(), nothing).line(line))
                    .collect(),
            };
            let cards = [
                ("Card sheet", "63 × 88 mm, 9 on A4"),
                ("Tarot sheet", "70 × 120 mm, 4 on A4"),
            ];
            let presets = vec![
                group("Pages", &[("Page", "A4, 210 × 297 mm")]),
                group("Labels", &[("Address labels", "63.5 × 38.1 mm")]),
                group("Cards", &cards),
            ];
            let line = "Pages, cards, stickers and folded boxes, to print and cut.";
            let mark = DittoIcons::JOIN_INNER;
            start_page("dittoPRINT", line, mark, vec![], vec![recent], presets)
                .presets_name("New from a preset");
        }),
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
        Sample::new("PhoneBar", 420, || {
            ditto_theme(|| {
                column()
                    .modifier(
                        (Modifier::new().width(Dp(390.0)).height(Dp(400.0)))
                            .background(Ditto::colors().surface),
                    )
                    .children(|| {
                        title_bar("dittoCAD")
                            .mark(DittoIcons::JOIN_INNER)
                            .menu(Vec::new)
                            .on_home(nothing)
                            .tabs(open_tabs(TabLook::Filled))
                            .on_search(nothing);
                        spacer().modifier(Modifier::new().weight(1.0));
                        let steps = vec!["Extrude".to_owned()];
                        bottom_bar().history(History::new(steps, Vec::new(), heard, heard));
                    });
            })
            .scheme(Scheme::Dark)
            .touch(true);
        }),
        Sample::new("NavRail", 320, || {
            let places = vec![
                NavPlace::new(0, "Keymap", DittoIcons::KEYBOARD),
                NavPlace::new(1, "Behaviours", DittoIcons::TUNE).unread(3),
                NavPlace::new(2, "Typing", DittoIcons::EDIT),
            ];
            nav_rail(places, 0, heard).last(NavPlace::new(3, "Preferences", DittoIcons::SETTINGS));
        }),
        Sample::new("Preferences", 400, || {
            preferences(settings(), "general", heard);
        }),
        Sample::new("SettingsSection", 400, || {
            let interface = vec![
                Setting::new("Interface size", || {
                    let sizes = [90, 100, 125].map(|size| Choice::new(size, format!("{size}%")));
                    button_group(sizes.to_vec(), 125, heard);
                }),
                Setting::new("Blur dialog backgrounds", || {
                    switch(true, heard, "Blur dialog backgrounds");
                })
                .changed("Off", nothing),
            ];
            let channels = Setting::new("Base color", || {
                switch(true, heard, "Base color");
            });
            let sections = vec![
                SettingsSection::new("", interface),
                SettingsSection::new("Channels", vec![channels])
                    .note("Press a channel to pick what it is made from.")
                    .action(|| {
                        button("Add channel", nothing).icon(DittoIcons::ADD);
                    }),
            ];
            let view = SettingsPage::new("view", "View", DittoIcons::TUNE, sections)
                .on_reset(nothing)
                .changed(true);
            let mouse = SettingsPage::new("mouse", "3D mouse", DittoIcons::ROTATION_3D, Vec::new());
            preferences(vec![view, mouse], "view", heard);
        }),
        Sample::new("StartPage", 560, || {
            column().children(|| {
                row().item_spacing(Dp(16.0)).children(|| {
                    for (name, drawing) in [
                        ("Page", Diagrams::page()),
                        ("Card sheet", Diagrams::cards()),
                        ("Mailer", Diagrams::mailer()),
                        ("From spreadsheet", Diagrams::sheet_to_cards()),
                    ] {
                        diagram_tile(name, drawing, nothing)
                            .chosen(name == "Mailer")
                            .line(if name == "Mailer" { "FEFCO 0427" } else { "" });
                    }
                });
                boxed()
                    .modifier(
                        Modifier::new()
                            .padding(Padding::new(Dp::ZERO, Dp(12.0), Dp::ZERO, Dp::ZERO))
                            .weight(1.0),
                    )
                    .children(starting);
            });
        }),
        Sample::new("PreferencesAside", 420, preferences_aside).width(1240),
        Sample::new("PreferencesPhone", 700, preferences_phone),
        Sample::new("StartPageNew", 1000, start_page_new),
        Sample::new("StartPageNarrow", 1100, || {
            let tall = Modifier::new().width(Dp(520.0)).fill_max_height();
            boxed().modifier(tall).children(|| {
                let drawn = |drawing: Diagram| {
                    RecentDocument::new("Example item", "", nothing).picture(move || {
                        diagram(drawing.clone());
                    })
                };
                let presets = (0..4)
                    .map(|_| Preset::new("Example", Diagrams::page(), nothing))
                    .collect();
                start_page(
                    "Example",
                    "Example line on what it is for",
                    DittoIcons::JOIN_INNER,
                    vec![
                        StartAction::new("New project", "", DittoIcons::ADD, nothing),
                        StartAction::new("Open…", "", DittoIcons::FOLDER_OPEN, nothing),
                    ],
                    vec![
                        drawn(Diagrams::bracket()).line("14 min ago"),
                        drawn(Diagrams::cube()),
                    ],
                    vec![PresetGroup {
                        name: "Examples".to_owned(),
                        presets,
                    }],
                );
            });
        }),
        Sample::new("FirstRun", 400, || {
            first_run(
                heard,
                || {
                    action_bar(vec![bar_tools()], BarPlace::remember(None));
                },
                || {
                    let more = vec![
                        Tool::new("Hide", DittoIcons::VISIBILITY_OFF, nothing),
                        Tool::new("Delete", DittoIcons::DELETE, nothing),
                    ];
                    action_bar(vec![bar_tools(), more], BarPlace::remember(None));
                },
            );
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
        Sample::new("PanelTabs", 130, || {
            column().item_spacing(Dp(12.0)).children(|| {
                for wide in [380.0, 200.0] {
                    let stands = Modifier::new().width(Dp(wide));
                    boxed()
                        .modifier(stands.background(Ditto::colors().surface_container))
                        .children(|| {
                            let tabs = vec![
                                PanelTab::new("a", "Example thing")
                                    .icon(DittoIcons::VIEW_IN_AR)
                                    .on_close(nothing),
                                PanelTab::new("b", "Materials"),
                                PanelTab::new("c", "A thing with a long name").most(Dp(100.0)),
                            ];
                            panel_tabs(tabs, heard)
                                .chosen(Key::from("a"))
                                .word("Emitter")
                                .end(|| {
                                    icon_button(DittoIcons::LOCK, "Keep this one", nothing)
                                        .size(IconSize::Small);
                                });
                        });
                }
            });
        }),
        Sample::new("Splitter", 260, || {
            column().item_spacing(Dp(20.0)).children(|| {
                for line in [false, true] {
                    boxed()
                        .modifier(Modifier::new().size(Dp(420.0), Dp(100.0)))
                        .children(move || {
                            let place = SplitPlace::remember(Dp(160.0), None);
                            let tree = || {
                                pane("Tree");
                            };
                            let editor = || {
                                pane("Editor");
                            };
                            split(place, tree, editor).least(Dp(100.0)).line(line);
                        });
                }
            });
        }),
    ]
}

fn page(key: &str, name: &str, icon: Symbol, sections: Vec<SettingsSection>) -> SettingsPage {
    SettingsPage::new(key, name, icon, sections)
}

fn preferences_aside() {
    let rules = SettingsSection::new("Rules", Vec::new()).more(|| {
        let rules = (0..5).map(|at| {
            ListItem::new(at, format!("Example rule {}", at + 1)).value(if at == 2 {
                "0.2 mm"
            } else {
                ""
            })
        });
        item_list(rules.collect(), 2, heard);
    });
    let sends = Setting::new("Send reports", || {
        switch(true, heard, "Send reports");
    })
    .about("What a report holds")
    .note("Sends the open file with each report.");
    let sections = vec![rules, SettingsSection::new("Reports", vec![sends])];
    let aside = SettingsAside::new("Example rule 3", nothing, || {
        property_row("Width", || {
            number_field(0.2, heard, "Width").unit(Measure::MILLIMETRES);
        });
        property_row("Shown", || {
            switch(true, heard, "Shown");
        });
    })
    .icon(DittoIcons::TUNE);
    let description = DittoIcons::DESCRIPTION;
    let rules = page("rules", "Rules", DittoIcons::CODE, sections)
        .on_reset(nothing)
        .pages(vec![
            page("rust", "Rust", description, Vec::new()),
            page("kotlin", "Kotlin", description, Vec::new()),
        ])
        .aside(Some(aside));
    let keyboard = page("keyboard", "Keyboard", DittoIcons::KEYBOARD, Vec::new())
        .pages(vec![page("folded", "Folded", description, Vec::new())]);
    let general = page("general", "General", DittoIcons::TUNE, Vec::new());
    preferences(vec![general, rules, keyboard], "rules", heard);
}

fn preferences_phone() {
    let theme = vec![
        Setting::new("Theme", || {
            select_field(vec![Pickable::new(0, "isycat")], 0, heard, "Theme")
                .modifier(as_setting_wide(Modifier::new()));
        }),
        Setting::new("Theme background", || {
            switch(false, heard, "Theme background");
        }),
        Setting::new("Import", || {
            button("Import a theme…", nothing).icon(DittoIcons::UPLOAD_FILE);
        }),
    ];
    let saving = vec![
        Setting::new("Save files automatically", || {
            switch(true, heard, "Save files automatically");
        }),
        Setting::new("Save after", || {
            number_field(15.0, heard, "Save after").modifier(as_setting_wide(Modifier::new()));
        }),
    ];
    let sections = vec![
        SettingsSection::new("Colour theme", theme),
        SettingsSection::new("Saving", saving),
    ];
    let kotlin = page("kotlin", "Kotlin", DittoIcons::DESCRIPTION, Vec::new());
    let pages = vec![
        page("general", "General", DittoIcons::TUNE, Vec::new()),
        page("code", "Code", DittoIcons::CODE, sections)
            .on_reset(nothing)
            .changed(true)
            .pages(vec![kotlin]),
        page("keyboard", "Keyboard", DittoIcons::KEYBOARD, Vec::new()),
    ];
    row().item_spacing(Dp(20.0)).children(move || {
        for listed in [true, false] {
            let pages = pages.clone();
            boxed()
                .modifier(Modifier::new().width(Dp(350.0)).fill_max_height())
                .children(move || {
                    preferences(pages.clone(), "code", heard).listed(listed);
                });
        }
    });
}

fn start_page_new() {
    let lost = "~/example/lost";
    let recent = vec![
        RecentDocument::new("Example item", "", nothing)
            .line("14 min ago")
            .picture(|| {
                diagram(Diagrams::bracket());
            }),
        RecentDocument::new("Example item", lost, nothing)
            .missing(nothing)
            .on_remove(nothing)
            .picture(|| {}),
        RecentDocument::new("Example directory", lost, nothing)
            .missing(nothing)
            .on_remove(nothing),
    ];
    let filled = || {
        let ground = Ditto::colors().tertiary;
        boxed().modifier(Modifier::new().fill_max_size().background(ground));
    };
    let presets = vec![PresetGroup {
        name: "Examples".to_owned(),
        presets: vec![Preset::pictured("Example", filled, nothing)],
    }];
    let line = "Example line on what it is for";
    let mark = DittoIcons::JOIN_INNER;
    start_page("Example", line, mark, Vec::new(), recent, presets).form(|| {
        start_form("New project", "Create project", nothing, nothing, || {
            let wide = || Modifier::new().weight(1.0);
            property_row("Name", move || {
                field("Example name", heard, "Name").modifier(wide());
            });
            property_row("Location", move || {
                path_field("~/example", heard, nothing, "Location").modifier(wide());
            });
        });
    });
}
