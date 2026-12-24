//! Small toggles, filters and tags.

use crate::{kit::*, press::switchable};

pub(crate) const CHIP: Shape = rounded(Dp(8.0));

/// # chip
///
/// A small toggle, filter or tag, of which several can be on. It keeps an outline while off, as nothing lies behind it.
///
/// ## Parameters
///
/// - `words` — its name.
/// - `on` — whether it is on.
/// - `on_change` — told what it becomes.
/// - `modifier` — layout around it.
/// - `icon` — a picture before its name.
/// - `dot` — a colour of its own.
/// - `opens_menu` — gives it an arrow.
/// - `enabled` — whether it can be pressed now.
/// - `on_remove` — gives it a cross at its end, which does this.
#[compost]
pub fn chip(
    #[prop(into)] words: String,
    on: bool,
    on_change: CallbackWith<bool>,
    modifier: Option<Modifier>,
    icon: Option<Symbol>,
    dot: Option<Color>,
    opens_menu: Option<bool>,
    enabled: Option<bool>,
    on_remove: Option<Callback>,
) {
    let height = if Ditto::touch() {
        Dp(40.0)
    } else {
        Ditto::sizes().control
    };
    let ground = if on {
        Ditto::colors().secondary_container
    } else {
        Color::TRANSPARENT
    };
    let pressed = switchable(
        modifier.unwrap_or_default().height(height),
        Pressable::new(CHIP)
            .role(Role::CheckBox)
            .enabled(enabled.unwrap_or(true))
            .ground(ground),
        on,
        on_change,
    );
    chip_face(words, on, pressed)
        .icon_optional(icon)
        .dot_optional(dot)
        .opens_menu(opens_menu.unwrap_or(false))
        .on_remove_optional(on_remove);
}

/// A chip's looks in `pressed`, its height and what makes it one.
#[compost]
pub(crate) fn chip_face(
    words: String,
    on: bool,
    pressed: Modifier,
    icon: Option<Symbol>,
    dot: Option<Color>,
    opens_menu: Option<bool>,
    on_remove: Option<Callback>,
    side: Option<Dp>,
) {
    let symbol = icon;
    let side = side.unwrap_or(Dp(if Ditto::touch() { 16.0 } else { 10.0 }));
    let colors = Ditto::colors();
    let ink = if on {
        colors.on_secondary_container
    } else {
        Ditto::ink()
    };
    let line = if on {
        Color::TRANSPARENT
    } else {
        colors.outline_variant
    };
    let end = if on_remove.is_some() { 4.0 } else { side.0 };
    row()
        .modifier(
            pressed
                .inside_line(Dp(1.0), line, CHIP)
                .padding(Padding::new(Dp(side.0), Dp::ZERO, Dp(end), Dp::ZERO)),
        )
        .item_spacing(Dp(6.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            if let Some(dot) = dot {
                spacer().modifier(
                    Modifier::new()
                        .size(Dp(8.0), Dp(8.0))
                        .background_with_shape(dot, Shape::CAPSULE),
                );
            } else if let Some(symbol) = symbol {
                crate::icon(symbol)
                    .size(Ditto::sizes().small_icon)
                    .tint(ink);
            } else if on {
                crate::icon(DittoIcons::CHECK).size(Dp(14.0)).tint(ink);
            }
            text(words.clone()).style(Ditto::types().label).color(ink);
            if opens_menu.unwrap_or(false) {
                crate::icon(DittoIcons::KEYBOARD_ARROW_DOWN)
                    .size(Dp(14.0))
                    .tint(ink);
            }
            if let Some(on_remove) = on_remove {
                let words = words.clone();
                boxed()
                    .modifier(pressable(
                        Modifier::new().size(Dp(20.0), Dp(20.0)),
                        Pressable::new(crate::press::SMALL),
                        on_remove,
                    ))
                    .alignment(Alignment::Center)
                    .children(move || {
                        crate::icon(DittoIcons::CLOSE)
                            .label(Ditto::words().remove_named(&words))
                            .size(Dp(14.0))
                            .tint(ink);
                    });
            }
        });
}
