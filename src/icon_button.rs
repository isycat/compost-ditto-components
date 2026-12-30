//! Actions known by an icon alone.

use compost_components::canvas::{CanvasPath, DrawScope};

use crate::{Side, keycap::keys_at_end, kit::*, tooltip};

/// The sizes an icon button comes in, by where it stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum IconSize {
    /// Inside a field, a row or a heading.
    Small,
    /// Anywhere else.
    #[default]
    Normal,
    /// In an action bar, and the bare eye over a view.
    Tool,
}

impl IconSize {
    pub(crate) fn across(self) -> Dp {
        let touch = Ditto::touch();
        match self {
            Self::Small => Dp(if touch { 40.0 } else { 20.0 }),
            Self::Normal => Ditto::sizes().control,
            Self::Tool => Dp(if touch { 48.0 } else { 36.0 }),
        }
    }

    pub(crate) fn icon(self) -> Dp {
        let touch = Ditto::touch();
        match self {
            Self::Small => Dp(if touch { 20.0 } else { 14.0 }),
            Self::Normal => Ditto::sizes().icon,
            Self::Tool => Dp(if touch { 24.0 } else { 20.0 }),
        }
    }

    pub(crate) const fn shape(self) -> Shape {
        rounded(Dp(match self {
            Self::Small => 6.0,
            _ => 8.0,
        }))
    }
}

/// # icon_button
///
/// An action known by its icon alone: its name and keys are the tooltip, and what a screen reader says.
///
/// ## Parameters
///
/// - `symbol` — its picture.
/// - `name` — what it does.
/// - `on_click` — does it.
/// - `modifier` — layout around it.
/// - `size` — by where it stands.
/// - `keys` — its shortcut.
/// - `on` — fills its box.
/// - `enabled` — whether it can be pressed now.
/// - `opens_menu` — gives it the small corner triangle.
/// - `menu_open` — the current state of a menu opened by a click, independent of the icon's tint.
/// - `tint` — a colour of its own.
/// - `tip_side` — where the tooltip opens.
/// - `bare` — it floats over a view, on no bar or panel: a soft dark shadow of its icon's own shape has it seen over any
///   picture.
#[compost]
pub fn icon_button(
    symbol: Symbol,
    #[prop(into)] name: String,
    on_click: Callback,
    modifier: Option<Modifier>,
    size: Option<IconSize>,
    keys: Option<Vec<String>>,
    on: Option<bool>,
    enabled: Option<bool>,
    opens_menu: Option<bool>,
    menu_open: Option<bool>,
    tint: Option<Color>,
    tip_side: Option<Side>,
    bare: Option<bool>,
) {
    let size = size.unwrap_or_default();
    let on = on.unwrap_or(false);
    let enabled = enabled.unwrap_or(true);
    let opens_menu = opens_menu.unwrap_or(false);
    let bare = bare.unwrap_or(false);
    let face = name.clone();
    let (words, own) = keys_at_end(&name);
    let mut keys = keys.unwrap_or_default();
    if keys.is_empty() {
        keys.extend(own.map(str::to_owned));
    }
    tooltip(words, move || {
        let ground = if on {
            Ditto::colors().primary_container
        } else {
            Color::TRANSPARENT
        };
        let look = Pressable::new(size.shape()).enabled(enabled).ground(ground);
        let mut under = square(size);
        if enabled && let Some(open) = menu_open {
            under = menu_trigger(under, open);
        }
        icon_button_face(
            Face {
                symbol,
                name: face.clone(),
                size,
                on,
                opens_menu,
                tint,
                bare,
            },
            pressable(under, look, on_click),
        );
    })
    .modifier(modifier.unwrap_or_default())
    .keys(keys)
    .side(tip_side.unwrap_or_default());
}

/// The box of an icon button, before what makes it one.
pub(crate) fn square(size: IconSize) -> Modifier {
    Modifier::new().size(size.across(), size.across())
}

#[derive(Clone, PartialEq)]
pub(crate) struct Face {
    pub symbol: Symbol,
    pub name: String,
    pub size: IconSize,
    pub on: bool,
    pub opens_menu: bool,
    pub tint: Option<Color>,
    pub bare: bool,
}

/// An icon button's icon in `pressed`, its box and what makes it one.
#[compost]
pub(crate) fn icon_button_face(face: Face, pressed: Modifier) {
    let ink = face.tint.unwrap_or_else(|| {
        if face.on {
            Ditto::colors().accent_text
        } else {
            Ditto::quiet_ink()
        }
    });
    let corner = Ditto::colors().on_surface_variant;
    let modifier = if face.on {
        pressed.semantics(SemanticsArgs {
            selected: Some(true),
            ..SemanticsArgs::default()
        })
    } else {
        pressed
    };
    let modifier = if face.opens_menu {
        modifier.draw_over(move |scope: DrawScope| draw_corner(scope, corner))
    } else {
        modifier
    };
    boxed()
        .modifier(modifier)
        .alignment(Alignment::Center)
        .children(move || {
            if face.bare {
                // Black at 80%, 1 below the icon and spread by a deviation of 2, as the design's drop-shadow of 2 has it.
                icon(face.symbol)
                    .modifier(Modifier::new().offset(Dp::ZERO, Dp(1.0)).blur_unbounded(
                        Dp::from_pixels_f32(((Dp(2.0).to_pixels_f32() - 0.5) / 0.57735).max(0.1)),
                    ))
                    .size(face.size.icon())
                    .tint(Color::BLACK.with_alpha(0.8));
            }
            icon(face.symbol)
                .label(face.name.clone())
                .size(face.size.icon())
                .tint(ink);
        });
}

/// The mark of a button that holds more under it: a triangle in its bottom right corner.
fn draw_corner(scope: DrawScope, color: Color) {
    let right = scope.width - Dp(3.0).to_pixels_f32();
    let foot = scope.height - Dp(3.0).to_pixels_f32();
    let side = Dp(6.0).to_pixels_f32();
    let mut path = CanvasPath::new();
    path.move_to([right, foot])
        .line_to([right - side, foot])
        .line_to([right, foot - side])
        .close();
    scope.draw_path(&path, color);
}
