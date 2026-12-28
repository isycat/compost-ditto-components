//! What comes up over the rest.

use super::{Sample, heard, line, nothing, rows};
use crate::{
    Attached, ButtonKind, Choice, DIALOG_KINDS_WIDTH, Day, Days, DaysShortcut, DialogKind,
    Feedback, Job, LabelColumn, Measure, NoticeAction, Pickable, Progress, Said, SearchItem, Tone,
    answer_row, bug_report, button, button_group, chip, date_picker, date_range_picker, dialog,
    dialog_kinds, dialog_layer, dialog_row, empty_state, field, icon_button, jobs_list, jobs_sign,
    kit::*, list_dialog_frame, notice_bar, number_field, panel, path_field, property_row,
    property_rows, quick_search::quick_search_box, select_field, status_bubble::status_word,
};

pub(super) fn samples() -> Vec<Sample> {
    vec![
        Sample::new("DatePicker", 440, || {
            let day = |text| Day::read(text).expect("a day");
            let today = day("2026-12-23");
            row().item_spacing(Dp(8.0)).children(move || {
                date_picker(day("2027-01-09"), today, heard, nothing).optional(true);
                let once = Days {
                    from: today,
                    to: today,
                };
                let shortcuts =
                    ["7d", "30d", "This month", "90d", "YTD"].map(|name| DaysShortcut {
                        name: name.to_owned(),
                        days: once,
                    });
                let picked = Days {
                    from: day("2026-12-14"),
                    to: day("2026-12-20"),
                };
                date_range_picker(picked, today, heard, nothing).shortcuts(shortcuts.to_vec());
            });
        }),
        Sample::new("BugReport", 620, || {
            boxed()
                .modifier(Modifier::new().fill_max_size())
                .children(|| {
                    let feedback = Feedback::remember(Said {
                        kind: Some(0),
                        vibe: "🙂".to_owned(),
                        ..Said::default()
                    });
                    bug_report(feedback, "dittoCAD", nothing, nothing)
                        .on_submit(nothing)
                        .files(vec![
                            Attached::new("dittocad.log", "14 kB"),
                            Attached::new("example.mov", "120 MB")
                                .too_big(true)
                                .on_remove(nothing),
                        ])
                        .on_attach(nothing)
                        .offers_document(true);
                });
        })
        .width(1000),
        Sample::new("NoticeBar", 400, || {
            rows(|| {
                notice_bar("bearing-block.step is already here. Exporting replaces it.")
                    .modifier(Modifier::new().width(Dp(520.0)))
                    .tone(Tone::Warning)
                    .actions(vec![NoticeAction::new("Keep both", nothing)])
                    .on_close(nothing);
                notice_bar("The fillet is larger than the edge allows, 8.4 mm.")
                    .tone(Tone::Failed)
                    .count(3)
                    .actions(vec![NoticeAction::new("Use 8.4 mm", nothing)])
                    .on_close(nothing);
                notice_bar("2 degrees of freedom left.").on_close(nothing);
                notice_bar("Exporting bearing-block.step")
                    .modifier(Modifier::new().width(Dp(300.0)))
                    .progress(Progress::Share(0.4))
                    .in_panel(true)
                    .on_close(nothing);
                notice_bar("Exporting for Android")
                    .about("Signing the package")
                    .progress(Progress::Share(0.6))
                    .actions(vec![NoticeAction::new("Cancel", nothing)]);
            });
        }),
        Sample::new("StatusBubble", 76, || {
            line(|| {
                status_word("Copied".to_owned());
                button("Copy link", nothing).icon(DittoIcons::LINK);
                button("Save", nothing);
            });
        }),
        Sample::new("EmptyState", 230, || {
            panel("Layers", || {
                empty_state("No layers yet")
                    .about("Drop a picture here, or add a layer.")
                    .action("Add a layer")
                    .icon(DittoIcons::ADD);
            })
            .modifier(Modifier::new().width(Dp(288.0)))
            .actions(|| {
                icon_button(DittoIcons::ADD, "Add a layer", nothing);
            });
        }),
        Sample::new("Dialog", 260, || {
            dialog_layer(
                || {
                    dialog(
                        "Save changes to Example document?",
                        "Save",
                        nothing,
                        nothing,
                    )
                    .about("Your changes are lost if you don’t save them.")
                    .aside(|| {
                        button("Don’t save", nothing).kind(ButtonKind::Text);
                    });
                },
                || {
                    panel("Behind", || {
                        empty_state("Behind")
                            .about("Shows through, blurred.")
                            .action("Behind");
                    })
                    .modifier(Modifier::new().width(Dp(360.0)));
                },
            )
            .modifier(Modifier::new().fill_max_size());
        }),
        Sample::new("DialogDeletes", 240, || {
            let deletes = || {
                dialog("Delete Example file?", "Delete", nothing, nothing)
                    .about("It goes to the recycle bin.")
                    .deletes(true);
            };
            dialog_layer(deletes, || {}).modifier(Modifier::new().fill_max_size());
        }),
        Sample::new("DialogRow", 420, || {
            let adds = || {
                dialog("Add channel", "Add channel", nothing, nothing).content(new_channel);
            };
            dialog_layer(adds, || {}).modifier(Modifier::new().fill_max_size());
        })
        .width(560),
        Sample::new("ListDialog", 420, || {
            dialog_layer(exporting, || {}).modifier(Modifier::new().fill_max_size());
        })
        .width(800),
        Sample::new("QuickSearch", 400, || {
            let command =
                |name, symbol, keys| SearchItem::new(name, nothing).icon(symbol).keys(keys);
            let quick = vec![
                command("Element fillet", DittoIcons::JOIN_INNER, "F"),
                command("Extrude", DittoIcons::VIEW_IN_AR, "E")
                    .kind("Command")
                    .detail("Create"),
            ];
            let items = vec![
                command("Export", DittoIcons::UPLOAD_FILE, "Ctrl+Shift+E")
                    .kind("Command")
                    .detail("File"),
                command("Find in file", DittoIcons::SEARCH, "Ctrl F"),
                command("Files and saving", DittoIcons::SETTINGS, "").kind("Preferences"),
                command("Fit to window", DittoIcons::OPEN_IN_FULL, "Shift 1"),
            ];
            quick_search_box(
                move |_| items.clone(),
                nothing,
                "Search commands and files".to_owned(),
            )
            .quick(quick);
        }),
        Sample::new("Jobs", 330, || {
            let jobs = vec![
                Job::new("Remeshing Body").share(0.64).on_stop(nothing),
                Job::new("Reading gearbox.step").on_stop(nothing),
                Job::new("Exporting hinge.step")
                    .failed("The disk is full.")
                    .on_retry(nothing),
                Job::new("Exported bearing-block.step")
                    .done("14:20")
                    .on_open(nothing),
            ];
            row().item_spacing(Dp(16.0)).children(move || {
                jobs_list(jobs.clone());
                let jobs = jobs.clone();
                rows(move || {
                    jobs_sign(jobs.clone());
                    jobs_sign(jobs[..1].to_vec());
                });
            });
        }),
    ]
}

fn new_channel() {
    row().item_spacing(Dp(6.0)).children(|| {
        for name in ["Opacity", "Subsurface", "Coat", "Sheen"] {
            chip(name, name == "Subsurface", heard);
        }
    });
    let wide = || Modifier::new().weight(1.0);
    dialog_row("Name", move || {
        field("Subsurface", heard, "Name").modifier(wide());
    });
    dialog_row("Format", move || {
        let formats = vec![Pickable::new(0, "L8 (8-bit Gray)")];
        select_field(formats, 0, heard, "Format").modifier(wide());
    });
    property_rows(move || {
        property_row("Default", move || {
            number_field(0.0, heard, "Default")
                .modifier(wide())
                .unit(Measure::PERCENT);
        });
        property_row("Method", || {
            let ways = vec![Choice::new(0, "Low"), Choice::new(1, "High")];
            button_group(ways, 0, heard).fill(true);
        });
    });
}

fn exporting() {
    let kinds = || {
        let kind =
            |at: i32, name: &str, icon, about: &str| DialogKind::new(at, name, icon).about(about);
        let any = "From any computer";
        let kinds = vec![
            kind(0, "Linux", DittoIcons::TERMINAL, "This computer"),
            kind(1, "Windows", DittoIcons::DESKTOP_WINDOWS, any),
            kind(2, "macOS", DittoIcons::LAPTOP_MAC, any),
            kind(3, "Android", DittoIcons::ANDROID, "Phones and tablets"),
        ];
        dialog_kinds(kinds, 3, heard);
    };
    let answers = || {
        answer_row("Export", nothing).on_cancel(nothing);
    };
    list_dialog_frame("Export", nothing, answers, kinds, || {
        let wide = || Modifier::new().weight(1.0);
        property_rows(move || {
            property_row("Build for", move || {
                let targets = vec![Pickable::new(0, "Export target: phone")];
                select_field(targets, 0, heard, "Build for").modifier(wide());
            });
            property_row("Key alias", move || {
                field("meadow", heard, "Key alias").modifier(wide());
            });
            property_row("Into", move || {
                path_field("~/games/Meadow-build", heard, nothing, "Into").modifier(wide());
            });
        })
        .modifier(Modifier::new().padding_all(Dp(20.0)))
        .names(LabelColumn::remember(Dp(128.0)));
    })
    .modifier(Modifier::new().width(Dp(750.0)).height(Dp(371.0)))
    .list_width(DIALOG_KINDS_WIDTH);
}
