//! Small toggles, filters and tags.

use crate::{Tone, badge::counted_name, kit::*, press::switchable, tooltip};

pub(crate) const CHIP: Shape = rounded(Dp(8.0));

/// # chip
///
/// A small toggle, filter or tag, of which several can be on. It keeps an outline while off, as nothing lies behind it.
///
/// On a page, as filters above a list, it is Material 3's, 32 high and round while on: inside [`ditto_page`](crate::ditto_page). A dialog's own is 40.
///
/// ## Parameters
///
/// - `words` — its name.
/// - `on` — whether it is on.
/// - `on_change` — told what it becomes.
/// - `modifier` — layout around it.
/// - `icon` — a picture before its name.
/// - `dot` — a colour of its own.
/// - `opens_menu` — gives it an arrow instead of a leading check.
/// - `menu_open` — whether the menu is showing, independent of the selected filters.
/// - `count` — a neutral count after the name, before the arrow.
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
    menu_open: Option<bool>,
    count: Option<usize>,
    enabled: Option<bool>,
    on_remove: Option<Callback>,
    on_dot: Option<Callback>,
    #[prop(into)] dot_name: Option<String>,
    tone: Option<Tone>,
) {
    let tone = tone.unwrap_or(Tone::Chosen);
    let look = ChipLook::here(on);
    let ground = if on {
        tone.fill().0
    } else {
        Color::TRANSPARENT
    };
    let mut under = modifier.unwrap_or_default().height(look.height);
    if enabled.unwrap_or(true)
        && let Some(open) = menu_open
    {
        under = menu_trigger(under, open);
    }
    let pressed = switchable(
        under,
        Pressable::new(look.shape)
            .role(Role::CheckBox)
            .enabled(enabled.unwrap_or(true))
            .ground(ground),
        on,
        on_change,
    );
    chip_face(words, on, look, pressed)
        .icon_optional(icon)
        .dot_optional(dot)
        .opens_menu(opens_menu.unwrap_or(false))
        .count_optional(count)
        .on_remove_optional(on_remove)
        .on_dot_optional(on_dot)
        .dot_name(dot_name.unwrap_or_else(|| Ditto::words().colour()))
        .ink(if on {
            tone.fill().1
        } else if look.page {
            Ditto::quiet_ink()
        } else {
            Ditto::ink()
        });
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
    let look = ChipLook::here(on);
    let ground = if on {
        color.with_alpha(color.a * CHIP_TINT)
    } else {
        Color::TRANSPARENT
    };
    let pressed = switchable(
        modifier.unwrap_or_default().height(look.height),
        Pressable::new(look.shape)
            .role(Role::CheckBox)
            .enabled(enabled.unwrap_or(true))
            .ground(ground),
        on,
        on_change,
    );
    chip_face(words, on, look, pressed)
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
const PAGE_CHIP: Shape = rounded(Dp(12.0));

/// A chip's sizes: `side` is its padding beside its word and `icon_side` beside an icon, `mark` the size of its check,
/// arrow and cross.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct ChipLook {
    pub height: Dp,
    pub side: Dp,
    pub icon_side: Dp,
    pub cross_side: Dp,
    pub gap: Dp,
    pub shape: Shape,
    pub icon: Dp,
    pub mark: Dp,
    pub page: bool,
}

impl ChipLook {
    /// One `height` high, with `side` beside its word.
    pub(crate) fn new(height: Dp, side: Dp) -> Self {
        Self {
            height,
            side,
            icon_side: side,
            cross_side: Dp(4.0),
            gap: Dp(6.0),
            shape: CHIP,
            icon: Dp(16.0),
            mark: Dp(14.0),
            page: false,
        }
    }

    /// Those of a chip standing here, `on` or not.
    pub(crate) fn here(on: bool) -> Self {
        let sizes = Ditto::sizes();
        if crate::theme::on_a_page() {
            Self {
                icon_side: Dp(8.0),
                cross_side: Dp(8.0),
                gap: Dp(4.0),
                shape: if on { Shape::CAPSULE } else { PAGE_CHIP },
                icon: Dp(18.0),
                mark: Dp(18.0),
                page: true,
                ..Self::new(Dp(32.0), Dp(16.0))
            }
        } else if Ditto::touch() {
            Self {
                icon: sizes.small_icon,
                ..Self::new(Dp(40.0), Dp(16.0))
            }
        } else {
            Self {
                icon: sizes.small_icon,
                ..Self::new(sizes.control, Dp(10.0))
            }
        }
    }
}

/// A chip's looks in `pressed`, its height and what makes it one.
#[compost]
pub(crate) fn chip_face(
    words: String,
    on: bool,
    look: ChipLook,
    pressed: Modifier,
    icon: Option<Symbol>,
    dot: Option<Color>,
    opens_menu: Option<bool>,
    count: Option<usize>,
    on_remove: Option<Callback>,
    on_dot: Option<Callback>,
    dot_name: Option<String>,
    ink: Option<Color>,
    line: Option<Color>,
) {
    let dot_name = dot_name.unwrap_or_default();
    let opens_menu = opens_menu.unwrap_or(false);
    let symbol = icon;
    let ink = ink.unwrap_or_else(|| {
        if on {
            Ditto::colors().on_secondary_container
        } else if look.page {
            Ditto::quiet_ink()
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
    // A menu's arrow says what it is, so its check is its colour alone.
    let checked = on && !opens_menu;
    // On a page the check takes the icon's place; a dot stays, as its colour says which chip it is.
    let symbol = symbol.filter(|_| !(look.page && checked));
    let start = if dot.is_some() || symbol.is_some() || checked {
        look.icon_side
    } else {
        look.side
    };
    let end = if on_remove.is_some() {
        look.cross_side
    } else if opens_menu {
        look.icon_side
    } else {
        look.side
    };
    row()
        .modifier(
            pressed
                .inside_line(Dp(1.0), line, look.shape)
                .padding(Padding::new(start, Dp::ZERO, end, Dp::ZERO)),
        )
        .item_spacing(look.gap)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            if let (Some(dot), Some(on_dot)) = (dot, on_dot) {
                let named = dot_name.clone();
                tooltip(dot_name.clone(), move || {
                    boxed()
                        .modifier(pressable(
                            part(look).semantics(SemanticsArgs::labelled(named.clone())),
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
                let place = if look.page {
                    Modifier::new().size(look.icon, look.icon)
                } else {
                    Modifier::new()
                };
                boxed()
                    .modifier(place)
                    .alignment(Alignment::Center)
                    .children(move || {
                        spacer().modifier(
                            Modifier::new()
                                .size(Dp(8.0), Dp(8.0))
                                .background_with_shape(dot, Shape::CAPSULE),
                        );
                    });
            } else if let Some(symbol) = symbol {
                crate::icon(symbol).size(look.icon).tint(ink);
            } else if checked {
                crate::icon(DittoIcons::CHECK).size(look.mark).tint(ink);
            }
            counted_name(
                words.clone(),
                count,
                Ditto::control_label(),
                ink,
                Modifier::new(),
            );
            if opens_menu {
                crate::icon(DittoIcons::KEYBOARD_ARROW_DOWN)
                    .size(look.mark)
                    .tint(ink);
            }
            if let Some(on_remove) = on_remove {
                let words = words.clone();
                boxed()
                    .modifier(pressable(
                        part(look),
                        Pressable::new(crate::press::SMALL),
                        on_remove,
                    ))
                    .alignment(Alignment::Center)
                    .children(move || {
                        crate::icon(DittoIcons::CLOSE)
                            .label(Ditto::words().remove_named(&words))
                            .size(look.mark)
                            .tint(ink);
                    });
            }
        });
}

/// Where a press on the cross or the dot is heard: on a page further than the 18 it is drawn in.
fn part(look: ChipLook) -> Modifier {
    if look.page {
        Modifier::new()
            .size(look.mark, look.mark)
            .required_size(Dp(24.0), Dp(24.0))
    } else {
        Modifier::new().size(Dp(20.0), Dp(20.0))
    }
}
