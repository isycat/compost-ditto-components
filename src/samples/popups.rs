//! What comes up over the rest.

use super::{Sample, heard, line, nothing, rows};
use crate::{
    Attached, ButtonKind, Day, Days, DaysShortcut, Feedback, Job, NoticeAction, Progress, Said,
    SearchItem, Tone, bug_report, button, date_picker, date_range_picker, dialog, dialog_layer,
    empty_state, icon_button, jobs_list, jobs_sign, kit::*, notice_bar, panel,
    quick_search::quick_search_box, status_bubble::status_word,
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
        Sample::new("BugReport", 460, || {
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
        }),
        Sample::new("NoticeBar", 330, || {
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
        Sample::new("QuickSearch", 400, || {
            let command =
                |name, symbol, keys| SearchItem::new(name, nothing).icon(symbol).keys(keys);
            let quick = vec![
                command("Element fillet", DittoIcons::JOIN_INNER, "F"),
                command("Extrude", DittoIcons::VIEW_IN_AR, "E"),
            ];
            let items = vec![
                command("Export", DittoIcons::UPLOAD_FILE, "Ctrl E"),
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
