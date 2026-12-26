//! The look every part is drawn in.

use std::rc::Rc;

use compost_components::{boxed::boxed, md3::theme::TextStyle};
use compost_foundation::modifier::ModifierExt as _;
use compost_ui::{
    Color, Dp, Modifier, RenderSlot, compost, provide_context, remember, use_context,
    winit::keyboard::NamedKey,
};

use crate::{
    CONTRAST_COLORS, DARK_COLORS, DittoColors, DittoFonts, DittoWords, English, Escapes,
    LIGHT_COLORS, fonts, lines::Lines,
};

/// The text styles, by what they are for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DittoType {
    /// The families they are set in.
    pub fonts: DittoFonts,
    /// What a drag is changing, large over the view.
    pub heads_up: TextStyle,
    /// A settings page's sections.
    pub headline: TextStyle,
    /// A dialog's title.
    pub title: TextStyle,
    /// A panel's title.
    pub panel_title: TextStyle,
    /// A section's name within a panel.
    pub heading: TextStyle,
    /// Values, rows and labels in panels.
    pub body: TextStyle,
    /// Text to be read on a page.
    pub page: TextStyle,
    /// What stands on a button, a choice, a tab.
    pub label: TextStyle,
    /// A tooltip, a shortcut, a search box in a bar.
    pub small: TextStyle,
    /// Details and hints: the smallest there is.
    pub caption: TextStyle,
    /// The name of a key, an id or a path.
    pub key: TextStyle,
    /// Code.
    pub code: TextStyle,
}

const NORMAL: u16 = 400;
pub(crate) const MEDIUM: u16 = 500;
pub(crate) const SEMI_BOLD: u16 = 600;
pub(crate) const BOLD: u16 = 700;

impl DittoType {
    fn new(fonts: DittoFonts, touch: bool) -> Self {
        let style = |size: f64, line: f64, weight, family| TextStyle {
            font_size: Dp(size),
            line_height: Some(Dp(line)),
            font_weight: weight,
            letter_spacing: Dp::ZERO,
            font_family: family,
            italic: false,
            font_features: None,
            stroke: None,
        };
        Self {
            fonts,
            heads_up: style(28.0, 34.0, MEDIUM, fonts.sans),
            headline: style(22.0, 28.0, SEMI_BOLD, fonts.sans_wider),
            title: style(16.0, 22.0, SEMI_BOLD, fonts.sans_wider),
            panel_title: style(14.0, 20.0, SEMI_BOLD, fonts.sans_wide),
            heading: style(12.0, 16.0, SEMI_BOLD, fonts.sans),
            body: if touch {
                style(16.0, 24.0, NORMAL, fonts.sans)
            } else {
                style(13.0, 18.0, NORMAL, fonts.sans)
            },
            page: style(14.0, 20.0, NORMAL, fonts.sans),
            label: if touch {
                style(14.0, 20.0, MEDIUM, fonts.sans)
            } else {
                style(13.0, 18.0, MEDIUM, fonts.sans)
            },
            small: style(12.0, 16.0, NORMAL, fonts.sans),
            caption: style(11.0, 14.0, NORMAL, fonts.sans),
            key: style(11.0, 14.0, NORMAL, fonts.mono),
            code: style(13.0, 20.0, NORMAL, fonts.code),
        }
    }
}

/// One size for each part, and one for narrow windows, as on a phone. A part takes no height from the app that uses it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DittoSizes {
    /// A button's height.
    pub button: Dp,
    /// A field, a choice, an icon button.
    pub control: Dp,
    /// A row of a tree.
    pub row: Dp,
    /// A row of a menu.
    pub menu_row: Dp,
    /// A piece of an item list.
    pub item: Dp,
    /// An icon on its own.
    pub icon: Dp,
    /// An icon in a row or beside a word.
    pub small_icon: Dp,
    /// The least a press may fall on.
    pub press: Dp,
    /// Between the rows of a panel.
    pub gap: Dp,
    /// A panel's padding at its sides.
    pub padding: Dp,
    /// A field's padding at its sides.
    pub field_padding: Dp,
    /// The radius of a field's corners.
    pub field_radius: Dp,
    /// A button's padding at its sides.
    pub button_padding: Dp,
    /// The column a row's name stands in.
    pub label: Dp,
    /// How far each level of a tree stands in.
    pub indent: Dp,
}

impl DittoSizes {
    /// The sizes for a pointer.
    pub const DESKTOP: Self = Self::of([
        32.0, 28.0, 28.0, 32.0, 36.0, 18.0, 16.0, 28.0, 6.0, 12.0, 8.0, 8.0, 14.0, 96.0, 16.0,
    ]);
    /// The sizes for fingers.
    pub const TOUCH: Self = Self::of([
        40.0, 48.0, 48.0, 48.0, 48.0, 24.0, 20.0, 48.0, 12.0, 16.0, 16.0, 12.0, 18.0, 140.0, 20.0,
    ]);

    const fn of(sizes: [f64; 15]) -> Self {
        Self {
            button: Dp(sizes[0]),
            control: Dp(sizes[1]),
            row: Dp(sizes[2]),
            menu_row: Dp(sizes[3]),
            item: Dp(sizes[4]),
            icon: Dp(sizes[5]),
            small_icon: Dp(sizes[6]),
            press: Dp(sizes[7]),
            gap: Dp(sizes[8]),
            padding: Dp(sizes[9]),
            field_padding: Dp(sizes[10]),
            field_radius: Dp(sizes[11]),
            button_padding: Dp(sizes[12]),
            label: Dp(sizes[13]),
            indent: Dp(sizes[14]),
        }
    }
}

/// How long things take, in milliseconds. With reduced motion everything that moves does so at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DittoMotion {
    /// Whether nothing is to move.
    pub reduced: bool,
}

impl DittoMotion {
    /// A press held this long opens what is under a tool, or lifts a row by touch.
    pub const HOLD: u64 = 280;
    /// The pointer resting this long shows a tooltip...
    pub const TIP: u64 = 350;
    /// ...and this long where another closed within the last [`TIP_WARM_FOR`](Self::TIP_WARM_FOR).
    pub const TIP_WARM: u64 = 50;
    /// How long after a tooltip closed the next one shows sooner.
    pub const TIP_WARM_FOR: u64 = 600;

    fn of(self, millis: u64) -> u64 {
        if self.reduced { 0 } else { millis }
    }

    /// A step of tone or colour.
    pub fn fast(self) -> u64 {
        self.of(120)
    }

    /// Something opening, closing or moving.
    pub fn standard(self) -> u64 {
        self.of(200)
    }

    /// Something large.
    pub fn slow(self) -> u64 {
        self.of(320)
    }
}

/// A set of colours.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Scheme {
    /// Light on dark.
    #[default]
    Dark,
    /// Dark on light.
    Light,
    /// As far apart as they go, on solid grounds.
    Contrast,
}

impl Scheme {
    /// Its colours.
    pub fn colors(self) -> DittoColors {
        match self {
            Self::Dark => *DARK_COLORS,
            Self::Light => *LIGHT_COLORS,
            Self::Contrast => *CONTRAST_COLORS,
        }
    }
}

/// What a part lies on. The same fill reads as a grey slab on see-through glass and as nothing on the window, so
/// resting fills are fainter on glass, and never two tiers above it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Ground {
    /// The window's own ground.
    #[default]
    Window,
    /// A card.
    Card,
    /// A panel, bar, menu, popup or dialog.
    Glass,
}

#[derive(Clone)]
struct Theme {
    scheme: Scheme,
    colors: DittoColors,
    touch: bool,
    types: DittoType,
    motion: DittoMotion,
    blur_dialogs: bool,
    words: Rc<dyn DittoWords>,
}

impl PartialEq for Theme {
    fn eq(&self, other: &Self) -> bool {
        self.scheme == other.scheme
            && self.colors == other.colors
            && self.touch == other.touch
            && self.types == other.types
            && self.motion == other.motion
            && self.blur_dialogs == other.blur_dialogs
            && Rc::ptr_eq(&self.words, &other.words)
    }
}

/// The colour text and icons are drawn in where nothing says otherwise: a button, a chosen row and the like set it.
#[derive(Clone, Copy, PartialEq)]
struct Ink(Option<Color>);

fn read<T>(of: impl FnOnce(&Theme) -> T, without: impl FnOnce() -> T) -> T {
    match use_context::<Theme>() {
        Some(theme) => theme.with(of),
        None => without(),
    }
}

/// The theme, read where a part is drawn.
pub struct Ditto;

impl Ditto {
    /// The set of colours.
    pub fn scheme() -> Scheme {
        read(|theme| theme.scheme, Scheme::default)
    }

    /// The colours.
    pub fn colors() -> DittoColors {
        read(|theme| theme.colors, || Scheme::default().colors())
    }

    /// The text styles.
    pub fn types() -> DittoType {
        read(
            |theme| theme.types,
            || {
                fonts::carry();
                DittoType::new(DittoFonts::CARRIED, false)
            },
        )
    }

    /// The sizes.
    pub fn sizes() -> DittoSizes {
        if Self::touch() {
            DittoSizes::TOUCH
        } else {
            DittoSizes::DESKTOP
        }
    }

    /// How long things take.
    pub fn motion() -> DittoMotion {
        read(|theme| theme.motion, || DittoMotion { reduced: false })
    }

    /// The words the parts themselves say, which a program translates.
    pub fn words() -> Rc<dyn DittoWords> {
        read(|theme| theme.words.clone(), || Rc::new(English))
    }

    /// What the part lies on.
    pub fn ground() -> Ground {
        use_context::<Ground>()
            .map(|ground| ground.get())
            .unwrap_or_default()
    }

    /// Whether it is drawn for fingers.
    pub fn touch() -> bool {
        read(|theme| theme.touch, || false)
    }

    pub(crate) fn blur_dialogs() -> bool {
        read(|theme| theme.blur_dialogs, || true)
    }

    /// A resting button or a piece of a list, for the ground it lies on.
    pub fn raised() -> Color {
        let raised = Self::colors().raised;
        if Self::ground() == Ground::Glass && raised.a < 1.0 {
            raised.with_alpha(raised.a * GLASS_SHARE)
        } else {
            raised
        }
    }

    /// A resting tile, chip, key or badge: never two tiers above what it lies on.
    pub fn tile() -> Color {
        if Self::ground() == Ground::Glass {
            Self::colors().surface_high
        } else {
            Self::colors().surface_highest
        }
    }

    pub(crate) fn given_ink() -> Option<Color> {
        use_context::<Ink>().and_then(|ink| ink.get().0)
    }

    /// Text and icons here.
    pub fn ink() -> Color {
        Self::given_ink().unwrap_or(Self::colors().on_surface)
    }

    /// Labels and resting icons here: quieter, unless what they lie on set a colour of its own.
    pub fn quiet_ink() -> Color {
        Self::given_ink().unwrap_or(Self::colors().on_surface_variant)
    }
}

/// 7% on glass where it is 12% on the window.
const GLASS_SHARE: f32 = 7.0 / 12.0;

/// Draws `content` with text and icons in `ink` where nothing in it says otherwise. None is the theme's own.
pub fn with_ink<R>(ink: Option<Color>, content: impl FnOnce() -> R) -> R {
    provide_context(Ink(ink), content)
}

pub(crate) fn with_ground<R>(ground: Ground, content: impl FnOnce() -> R) -> R {
    provide_context(ground, content)
}

/// # ditto_theme
///
/// The look every ditto part is drawn in.
///
/// ## Usage
///
/// A window's content goes inside one.
///
/// ## Parameters
///
/// - `content` — what is drawn in it.
/// - `scheme` — the set of colours, dark unless said otherwise.
/// - `touch` — gives every part its larger size, for a window under 600 wide, whatever points at it. A program asks once,
///   as it opens.
/// - `fonts` — the families written in, the library's own unless said otherwise.
/// - `reduce_motion` — everything that moves does so at once.
/// - `blur_dialogs` — Preferences' "Blur dialog backgrounds": off, dialogs take the panels' ground.
/// - `words` — what the parts themselves say, for a program that is translated.
/// - `colors` — the scheme's, but in a program that still has some of its own.
///
/// ## Examples
///
/// ```
/// use compost_ditto_components::{ditto_theme, text};
/// use compost_ui::compost;
///
/// #[compost]
/// fn window() {
///     ditto_theme(|| {
///         text("Ready");
///     });
/// }
/// ```
#[compost]
pub fn ditto_theme(
    content: RenderSlot,
    scheme: Option<Scheme>,
    touch: Option<bool>,
    fonts: Option<DittoFonts>,
    reduce_motion: Option<bool>,
    blur_dialogs: Option<bool>,
    #[prop(skip_eq)] words: Option<Rc<dyn DittoWords>>,
    colors: Option<DittoColors>,
) {
    let scheme = scheme.unwrap_or_default();
    let own: Rc<dyn DittoWords> = remember(|| Rc::new(English) as Rc<dyn DittoWords>).get();
    let escapes = remember(Escapes::default).get();
    // A theme within another keeps the lines that one keeps.
    let lines = Lines::current();
    let fonts = fonts.unwrap_or(DittoFonts::CARRIED);
    remember(fonts::carry);
    let touch = touch.unwrap_or(false);
    let theme = Theme {
        scheme,
        colors: colors.unwrap_or_else(|| scheme.colors()),
        touch,
        types: DittoType::new(fonts, touch),
        motion: DittoMotion {
            reduced: reduce_motion.unwrap_or(false),
        },
        blur_dialogs: blur_dialogs.unwrap_or(true),
        words: words.unwrap_or(own),
    };
    let root = {
        let escapes = escapes.clone();
        Modifier::new().on_preview_key_event(move |event| {
            event.is_key_down() && event.is(NamedKey::Escape) && escapes.escape()
        })
    };
    provide_context(theme, move || {
        with_ground(Ground::Window, move || {
            with_ink(None, move || {
                provide_context(escapes, move || {
                    provide_context(lines, move || {
                        boxed()
                            .modifier(root)
                            .propagate_min_constraints(true)
                            .children_shared(content);
                    });
                });
            });
        });
    });
}
