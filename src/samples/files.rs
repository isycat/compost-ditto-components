//! What takes files.

use std::rc::Rc;

use super::{Sample, heard, memory_disk::MemoryDisk, nothing};
use crate::{
    Disk, Dropped, FileBrowser, FileChoice, FileKind, FileWork, drop_target::drop_sign, drop_zone,
    file_picker, file_types_bar, kit::*,
};

fn parts_disk() -> MemoryDisk {
    let mut disk = MemoryDisk::new(&[
        "/home/",
        "/home/parts/",
        "/home/parts/bearing block/",
        "/home/parts/bearing block/fixtures/",
        "/home/parts/bearing block/old revisions/",
        "/home/parts/bearing block/bearing-block.step",
        "/home/parts/bearing block/flange-4-bolt.step",
        "/home/parts/bearing block/gearbox.step",
        "/home/parts/bearing block/hinge-pin.step",
        "/home/parts/bearing block/shelf-bracket.step",
    ]);
    disk.dates = vec![
        ("fixtures", "12 Dec 2026"),
        ("old revisions", "2 Dec 2026"),
        ("bearing-block.step", "Today, 14:20"),
        ("flange-4-bolt.step", "Today, 11:02"),
        ("gearbox.step", "18 Dec 2026"),
        ("hinge-pin.step", "17 Dec 2026"),
        ("shelf-bracket.step", "14 Dec 2026"),
    ];
    disk.sizes = vec![
        ("bearing-block.step", 284_000),
        ("flange-4-bolt.step", 96_000),
        ("gearbox.step", 2_100_000),
        ("hinge-pin.step", 31_000),
        ("shelf-bracket.step", 58_000),
    ];
    disk
}

#[compost]
fn picker(title: String, work: FileWork, presses: Option<usize>) {
    let disk = remember(|| Rc::new(parts_disk()) as Rc<dyn Disk>).get();
    let kinds = if work == FileWork::Directory {
        Vec::new()
    } else {
        vec![FileKind::new("STEP files", [".step"])]
    };
    let choice = FileChoice::new().kinds(kinds);
    let browser = FileBrowser::remember(disk.clone(), Some("/home/parts/bearing block"), choice);
    let there = !browser.shown().is_empty();
    launch(there, async move {
        if let Some(row) = presses.filter(|_| there) {
            browser.press(row, false, false);
        }
    });
    boxed()
        .modifier(Modifier::new().size(Dp(940.0), Dp(560.0)))
        .children(move || {
            let disk = disk.clone();
            let name = if work == FileWork::Save {
                "bearing-block.step"
            } else {
                ""
            };
            file_picker(
                title.clone(),
                work,
                disk,
                browser,
                |_: Vec<String>| (),
                nothing,
            )
            .name(name);
        });
}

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
        Sample::new("FilePicker", 2420, || {
            column_of(
                20.0,
                Modifier::new(),
                RenderSlot::new(|| {
                    picker("Export as STEP".into(), FileWork::Save).presses(2);
                    picker("Open".into(), FileWork::Open).presses(2);
                    picker("Choose directory".into(), FileWork::Directory);
                }),
            );
        })
        .width(980),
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
