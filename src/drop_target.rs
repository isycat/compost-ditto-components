//! Files dropped on a program.

use std::path::PathBuf;

use compost_components::canvas::{CanvasPaint, CanvasPath, DrawScope, draw_behind};
use compost_ui::{DraggedFile, FileDrag, FileDragStep, FileDropModifierExt as _};

use crate::{button, floating_content, kit::*, theme::SEMI_BOLD};

/// A file let go over a program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DroppedFile {
    /// Its name.
    pub name: String,
    /// Where it lies on this computer. A browser does not tell.
    pub path: Option<PathBuf>,
    /// In a browser, the browser's own `File`.
    #[cfg(target_family = "wasm")]
    pub handle: Option<web_sys::File>,
}

impl From<&DraggedFile> for DroppedFile {
    fn from(file: &DraggedFile) -> Self {
        Self {
            name: file.name.clone(),
            path: file.path.clone(),
            #[cfg(target_family = "wasm")]
            handle: file.handle.clone(),
        }
    }
}

/// What a place does with files that are carried over it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dropped {
    /// It takes them, and says what it does with them: “Open”, “Place on the page”, “Use as texture”.
    Taken(String),
    /// It takes files, but not these: why is said while they are still in the air.
    Refused(String),
}

/// # drop_target
///
/// A place that takes files from the system's file manager.
///
/// As soon as files are carried over the program, every place that takes them has a ring and says what it does with
/// them, and the one under the pointer is tinted. The whole window is a place too, which the places in it go before.
///
/// ## Parameters
///
/// - `does` — what becomes of the files, or none where they are none of its business.
/// - `on_drop` — takes them.
/// - `content` — what stands there.
/// - `modifier` — layout around it.
/// - `shape` — its corners.
/// - `whole` — whether it is the whole window, and so shows only while the pointer is on none of the others.
#[compost]
pub fn drop_target(
    does: CallbackWith<Vec<DroppedFile>, Option<Dropped>>,
    on_drop: CallbackWith<Vec<DroppedFile>>,
    content: RenderSlot,
    modifier: Option<Modifier>,
    shape: Option<Shape>,
    whole: Option<bool>,
) {
    let would = remember(|| None::<Dropped>);
    let over = remember(|| false);
    let hears = CallbackWith::new(move |drag: FileDrag| {
        let files = || -> Vec<DroppedFile> { drag.files.iter().map(Into::into).collect() };
        match drag.step {
            FileDragStep::Started => {
                would.set_if_changed(does.call(files()));
            }
            FileDragStep::Entered => {
                over.set_if_changed(true);
            }
            FileDragStep::Moved(_) => {}
            FileDragStep::Exited => {
                over.set_if_changed(false);
            }
            FileDragStep::Dropped(_) => {
                let files = files();
                if !files.is_empty() && matches!(does.call(files.clone()), Some(Dropped::Taken(_)))
                {
                    on_drop.call(files);
                }
            }
            FileDragStep::Ended => {
                would.set_if_changed(None);
                over.set_if_changed(false);
            }
        }
    });
    let whole = whole.unwrap_or(false);
    let shape = shape.unwrap_or(rounded(Dp(8.0)));
    boxed()
        .modifier(modifier.unwrap_or_default().file_drop_target(hears))
        .children(move || {
            content.render();
            let over = over.get();
            let shown = would
                .get()
                .filter(|would| over || !whole && matches!(would, Dropped::Taken(_)));
            if let Some(shown) = shown {
                drop_sign(shown, over, shape).modifier(Modifier::new().match_parent_size());
            }
        });
}

/// What a [`drop_target`] shows over itself while files are carried.
#[compost]
pub(crate) fn drop_sign(what: Dropped, over: bool, shape: Shape, modifier: Option<Modifier>) {
    let mut lit = modifier.unwrap_or_default();
    if matches!(what, Dropped::Taken(_)) {
        let color = Ditto::colors().primary;
        if over {
            lit = lit.background_with_shape(color.with_alpha(0.12), shape);
        }
        lit = lit.inside_line(Dp(2.0), color, shape);
    }
    boxed()
        .modifier(lit)
        .alignment(Alignment::Center)
        .children(move || {
            let what = what.clone();
            row()
                .modifier(
                    Modifier::new()
                        .floating(Floating::Tooltip)
                        .padding_symmetric(Dp(8.0), Dp(5.0)),
                )
                .item_spacing(Dp(6.0))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    let what = what.clone();
                    floating_content(move || {
                        let says = match &what {
                            Dropped::Taken(says) => says,
                            Dropped::Refused(why) => {
                                icon(DittoIcons::BLOCK)
                                    .size(Dp(14.0))
                                    .tint(Ditto::colors().error);
                                why
                            }
                        };
                        text(says.clone()).style(Ditto::types().small).lines(3);
                    });
                });
        });
}

/// # drop_zone
///
/// Says, where nothing is carried, that files can be dropped: on a start page, over the kinds it opens. The window
/// round it is the [`drop_target`].
///
/// ## Parameters
///
/// - `kinds` — what it opens.
/// - `modifier` — layout around it.
/// - `title` — what dropping does, to open them unless said otherwise.
/// - `on_choose` — where files cannot be opened in another way, picks one.
#[compost]
pub fn drop_zone(
    #[prop(into)] kinds: String,
    modifier: Option<Modifier>,
    #[prop(into)] title: Option<String>,
    on_choose: Option<Callback>,
) {
    let line = Ditto::colors().outline;
    let title = title.unwrap_or_else(|| Ditto::words().drop_to_open());
    let stands = modifier
        .unwrap_or_default()
        .size_in(None, Some(Dp(420.0)), None, None)
        .fill_max_width();
    let dashed = draw_behind(stands, move |draw: DrawScope| {
        let wide = Dp(1.5).to_pixels_f32();
        // Two in from the edge, and as round as that leaves its 20.
        let inset = Dp(2.0).to_pixels_f32() - wide / 2.0;
        let mut edge = CanvasPath::new();
        edge.add_round_rect(
            [inset, inset],
            [draw.width - inset * 2.0, draw.height - inset * 2.0],
            [Dp(20.0).to_pixels_f32() - inset; 4],
        );
        draw.draw_path(
            &edge,
            CanvasPaint::stroke(line, wide).dashed(wide * 2.0, wide * 2.0),
        );
    });
    row()
        .modifier(dashed.padding_symmetric(Dp(20.0), Dp(16.0)))
        .item_spacing(Dp(14.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            let colors = Ditto::colors();
            icon(DittoIcons::UPLOAD_FILE)
                .size(Dp(24.0))
                .tint(colors.primary);
            let (title, kinds) = (title.clone(), kinds.clone());
            column()
                .modifier(Modifier::new().weight(1.0))
                .item_spacing(Dp(2.0))
                .children(move || {
                    let mut heavy = Ditto::types().body;
                    heavy.font_weight = SEMI_BOLD;
                    text(title.clone()).style(heavy).lines(2);
                    if !kinds.is_empty() {
                        text(kinds.clone())
                            .style(Ditto::types().caption)
                            .color(Ditto::colors().on_surface_variant)
                            .lines(2);
                    }
                });
            if let Some(on_choose) = on_choose {
                button(Ditto::words().choose_file(), move || on_choose.call());
            }
        });
}
