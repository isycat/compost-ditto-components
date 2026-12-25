//! What a program is.

use compost_components::{image::image, painter::Painter};

use crate::{dialog_frame, icon_button, kit::*};

/// # about
///
/// What the program is: its mark, its name, what it is for and its version.
///
/// The mark lies behind it once more, large and faint, running off the corner.
///
/// ## Parameters
///
/// - `name` — the program's.
/// - `line` — what it is for.
/// - `version` — which one it is.
/// - `mark` — its mark.
/// - `on_close` — closes it.
/// - `modifier` — layout around it.
/// - `on_copy` — puts the name and the version on the clipboard.
/// - `wordmark` — the name as the program writes it, in place of plain text.
#[compost]
pub fn about(
    #[prop(into)] name: String,
    #[prop(into)] line: String,
    #[prop(into)] version: String,
    #[prop(into)] mark: Painter,
    on_close: Callback,
    modifier: Option<Modifier>,
    on_copy: Option<Callback>,
    wordmark: Option<RenderSlot>,
) {
    dialog_frame(
        "",
        move || on_close.call(),
        move || {
            let (name, line, version) = (name.clone(), line.clone(), version.clone());
            let mark = mark.clone();
            boxed()
                .modifier(Modifier::new().fill_max_width())
                .children(move || {
                    let faint = mark.clone();
                    boxed()
                        .modifier(Modifier::new().match_parent_size().clip_to_bounds())
                        .children(move || {
                            image().painter(faint.clone()).modifier(
                                Modifier::new()
                                    .align(Alignment::TopEnd)
                                    .offset(Dp(96.0), Dp(-30.0))
                                    .required_size(Dp(340.0), Dp(340.0))
                                    .rotate(-14.0)
                                    .alpha(0.07),
                            );
                        });
                    let (name, line, version) = (name.clone(), line.clone(), version.clone());
                    let mark = mark.clone();
                    column()
                        .modifier(Modifier::new().fill_max_width().padding(Padding::new(
                            Dp(36.0),
                            Dp(36.0),
                            Dp(24.0),
                            Dp(24.0),
                        )))
                        .item_spacing(Dp(4.0))
                        .children(move || {
                            let colors = Ditto::colors();
                            image().painter(mark.clone()).modifier(
                                Modifier::new()
                                    .offset(Dp(-6.0), Dp::ZERO)
                                    .size(Dp(120.0), Dp(120.0)),
                            );
                            spacer().modifier(Modifier::new().height(Dp(14.0)));
                            if let Some(wordmark) = wordmark {
                                wordmark.render();
                            } else {
                                let mut large = Ditto::types().headline;
                                large.font_size = Dp(40.0);
                                large.line_height = Some(Dp(48.0));
                                text(name.clone())
                                    .modifier(Modifier::new().semantics(SemanticsArgs {
                                        heading_level: Some(1),
                                        ..SemanticsArgs::default()
                                    }))
                                    .style(large)
                                    .color(colors.on_surface);
                            }
                            text(line.clone())
                                .style(Ditto::types().page)
                                .color(colors.on_surface_variant)
                                .lines(4);
                            version_line(version.clone()).on_copy_optional(on_copy);
                        });
                });
        },
    )
    .modifier(modifier.unwrap_or_default().width(Dp(480.0)))
    .closes(true)
    .on_enter(move || on_close.call());
}

#[compost]
fn version_line(version: String, on_copy: Option<Callback>) {
    row()
        .modifier(Modifier::new().fill_max_width().padding(Padding::new(
            Dp::ZERO,
            Dp(24.0),
            Dp::ZERO,
            Dp::ZERO,
        )))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            let (words, colors) = (Ditto::words(), Ditto::colors());
            text(words.version())
                .modifier(Modifier::new().width(Dp(72.0)))
                .style(Ditto::types().caption)
                .color(colors.on_surface_variant);
            text(version.clone())
                .modifier(Modifier::new().weight(1.0))
                .style(Ditto::types().caption)
                .color(colors.on_surface);
            if let Some(on_copy) = on_copy {
                icon_button(DittoIcons::CONTENT_COPY, words.copy_about(), move || {
                    on_copy.call();
                });
            }
        });
}
