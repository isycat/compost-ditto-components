//! Small toggles, filters and tags.

use crate::{Tone, kit::*, press::switchable, tooltip};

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
/// - `on_dot` — makes the dot press by itself, to choose another colour.
/// - `dot_name` — what that dot is called.
/// - `tone` — what it is filled in while on: where being on is worth a warning or has cut something off, as a muted
///   microphone has, it says so.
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
    on_dot: Option<Callback>,
    #[prop(into)] dot_name: Option<String>,
    tone: Option<Tone>,
) {
    let tone = tone.unwrap_or(Tone::Chosen);
    let height = if Ditto::touch() {
        Dp(40.0)
    } else {
        Ditto::sizes().control
    };
    let ground = if on {
        tone.fill().0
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
        .on_remove_optional(on_remove)
        .on_dot_optional(on_dot)
        .dot_name(dot_name.unwrap_or_else(|| Ditto::words().colour()))
        .ink(if on { tone.fill().1 } else { Ditto::ink() });
}

/// # coloured_chip
///
/// A [`chip`] with a colour of its own, as each channel painted into has: a dot of it, and while it is on an outline and
/// a tint of it too.
///
/// ## Parameters
///
/// - `words` — its name.
/// - `on` — whether it is on.
/// - `on_change` — told what it becomes.
/// - `color` — its colour.
/// - `modifier` — layout around it.
/// - `enabled` — whether it can be pressed now.
/// - `on_remove` — gives it a cross at its end, which does this.
/// - `on_dot` — makes the dot press by itself, to choose another colour.
/// - `dot_name` — what that dot is called.
#[compost]
pub fn coloured_chip(
    #[prop(into)] words: String,
    on: bool,
    on_change: CallbackWith<bool>,
    color: Color,
    modifier: Option<Modifier>,
    enabled: Option<bool>,
    on_remove: Option<Callback>,
    on_dot: Option<Callback>,
    #[prop(into)] dot_name: Option<String>,
) {
    let colors = Ditto::colors();
    let height = if Ditto::touch() {
        Dp(40.0)
    } else {
        Ditto::sizes().control
    };
    let ground = if on {
        color.with_alpha(color.a * CHIP_TINT)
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
        .dot(if on {
            color
        } else {
            color.with_alpha(color.a / 2.0)
        })
        .on_remove_optional(on_remove)
        .on_dot_optional(on_dot)
        .dot_name(dot_name.unwrap_or_else(|| Ditto::words().colour()))
        .ink(if on {
            colors.on_surface
        } else {
            colors.on_surface_variant
        })
        .line(if on { color } else { colors.outline_variant });
}

const CHIP_TINT: f32 = 0.2;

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
    on_dot: Option<Callback>,
    dot_name: Option<String>,
    ink: Option<Color>,
    line: Option<Color>,
) {
    let dot_name = dot_name.unwrap_or_default();
    let symbol = icon;
    let side = side.unwrap_or(Dp(if Ditto::touch() { 16.0 } else { 10.0 }));
    let ink = ink.unwrap_or_else(|| {
        if on {
            Ditto::colors().on_secondary_container
        } else {
            Ditto::ink()
        }
    });
    let line = line.unwrap_or_else(|| {
        if on {
            Color::TRANSPARENT
        } else {
            Ditto::colors().outline_variant
        }
    });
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
            if let (Some(dot), Some(on_dot)) = (dot, on_dot) {
                let named = dot_name.clone();
                tooltip(dot_name.clone(), move || {
                    boxed()
                        .modifier(pressable(
                            Modifier::new()
                                .size(Dp(20.0), Dp(20.0))
                                .semantics(SemanticsArgs::labelled(named.clone())),
                            Pressable::new(Shape::Ellipse),
                            on_dot,
                        ))
                        .alignment(Alignment::Center)
                        .children(move || {
                            spacer().modifier(
                                Modifier::new()
                                    .size(Dp(12.0), Dp(12.0))
                                    .background_with_shape(dot, Shape::Ellipse),
                            );
                        });
                });
            } else if let Some(dot) = dot {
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
