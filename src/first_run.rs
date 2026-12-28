//! What a program asks once.

use compost_components::canvas::{CanvasPaint, DrawScope, draw_behind};

use crate::{dialog_frame, kit::*, press::choosable};

/// How much the action bar holds: its tools alone, or buttons as well for what every selection can do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BarFill {
    /// Its tools alone.
    #[default]
    Slick,
    /// Buttons as well.
    Clicky,
}

/// # first_run
///
/// Asked once, the first time a program opens, and never again: the same choice is “Action bar” in Preferences. A press
/// on either chooses it and closes; Escape keeps the one that stands.
///
/// ## Parameters
///
/// - `on_choose` — takes the one chosen.
/// - `slick`, `clicky` — pieces of the program's own bar.
/// - `modifier` — layout around it.
/// - `chosen` — the one that stands, the slick one unless said otherwise.
#[compost]
pub fn first_run(
    on_choose: CallbackWith<BarFill>,
    slick: RenderSlot,
    clicky: RenderSlot,
    modifier: Option<Modifier>,
    chosen: Option<BarFill>,
) {
    let chosen = chosen.unwrap_or_default();
    let words = Ditto::words();
    let under = words.slick_or_clicky();
    dialog_frame(
        words.how_many_buttons(),
        move || on_choose.call(chosen),
        move || {
            let words = Ditto::words();
            row()
                .modifier(Modifier::new().fill_max_width().padding(Padding::new(
                    Dp(24.0),
                    Dp(6.0),
                    Dp(24.0),
                    Dp(24.0),
                )))
                .item_spacing(Dp(8.0))
                .children(move || {
                    let picks = move |fill| move || on_choose.call(fill);
                    way(
                        words.slick(),
                        chosen == BarFill::Slick,
                        picks(BarFill::Slick),
                        move || slick.render(),
                    );
                    way(
                        words.clicky(),
                        chosen == BarFill::Clicky,
                        picks(BarFill::Clicky),
                        move || clicky.render(),
                    );
                });
        },
    )
    .modifier(modifier.unwrap_or_default().width(Dp(760.0)))
    .under(under)
    .on_enter(move || on_choose.call(chosen));
}

#[compost]
fn way(name: String, on: bool, on_choose: Callback, bar: RenderSlot) {
    let shape = rounded(Dp(12.0));
    let colors = Ditto::colors();
    let (ground, line) = if on {
        (colors.secondary_container, colors.primary)
    } else {
        (Color::TRANSPARENT, Color::TRANSPARENT)
    };
    let look = Pressable::new(shape).ground(ground);
    column()
        .modifier(
            choosable(Modifier::new().weight(1.0), look, on, on_choose)
                .inside_line(Dp(2.0), line, shape)
                .padding(Padding::new(Dp(8.0), Dp(8.0), Dp(8.0), Dp(12.0))),
        )
        .item_spacing(Dp(10.0))
        .children(move || {
            bar_picture(move || bar.render());
            text(name.clone())
                .modifier(Modifier::new().padding_symmetric(Dp(6.0), Dp::ZERO))
                .style(Ditto::types().title)
                .color(Ditto::colors().on_surface);
        });
}

/// A piece of the view with the bar in it: a picture, which takes no presses.
#[compost]
fn bar_picture(bar: RenderSlot) {
    let line = Ditto::colors().outline_variant.with_alpha(0.4);
    let stands = Modifier::new()
        .fill_max_width()
        .height(Dp(150.0))
        .clip_shape(rounded(Dp(8.0)))
        .background(Ditto::colors().surface_lowest);
    let ruled = draw_behind(stands, move |draw: DrawScope| {
        let step = Dp(24.0).to_pixels_f32();
        let mut at = step;
        while at < draw.width {
            let thin = CanvasPaint::stroke(line, 1.0);
            draw.draw_line([at, 0.0], [at, draw.height], thin);
            if at < draw.height {
                draw.draw_line([0.0, at], [draw.width, at], thin);
            }
            at += step;
        }
    });
    boxed()
        .modifier(
            ruled.semantics(compost_foundation::modifier::SemanticsArgs {
                hidden: true,
                ..Default::default()
            }),
        )
        .children(move || {
            boxed()
                .modifier(
                    Modifier::new()
                        .align(Alignment::BottomStart)
                        .padding(Padding::new(Dp(14.0), Dp::ZERO, Dp::ZERO, Dp(14.0))),
                )
                .children_shared(bar);
            // Lies over the bar and hears nothing itself, so that a press goes to the card.
            boxed().modifier(
                Modifier::new()
                    .match_parent_size()
                    .pointer_input_once(|_| async {}),
            );
        });
}
