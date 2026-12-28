//! Text, icons and the grounds everything stands on.

use compost_components::{
    canvas::{CanvasPaint, DrawScope},
    md3::{
        self,
        text::{TextAlign, TextContent, TextLayoutResult, TextOverflow, TextSpan},
        theme::TextStyle,
    },
    modifier::{DropShadow, ModifierExt as _, Outline},
};
use compost_foundation::{
    modifier::ModifierExt as _,
    shape_def::{RoundedCorner, Shape},
};
use compost_ui::{
    CallbackWith, Color, Dp, Modifier, PointerEventPass, RenderSlot, compost, popup::popup_depth,
};

use crate::{
    Ditto, Ground, Scheme, SignFont, Symbol,
    place::with_panel_around,
    theme::{with_ground, with_ink, with_lifted},
};

/// Corners that are parts of a circle, all of `radius`.
pub(crate) const fn rounded(radius: Dp) -> Shape {
    corners([radius; 4])
}

/// Corners that are parts of a circle, clockwise from the top left.
pub(crate) const fn corners(radii: [Dp; 4]) -> Shape {
    Shape::RoundedRectangle {
        top_left: RoundedCorner::manual(radii[0], 2.0),
        top_right: RoundedCorner::manual(radii[1], 2.0),
        bottom_right: RoundedCorner::manual(radii[2], 2.0),
        bottom_left: RoundedCorner::manual(radii[3], 2.0),
    }
}

/// # text
///
/// Text in the theme's own style and colour, on one line and cut at its end unless `lines` says otherwise.
///
/// ## Usage
///
/// Words anywhere within a [`ditto_theme`](crate::ditto_theme).
///
/// ## Parameters
///
/// - `content` — the words.
/// - `spans` — parts of them in styles of their own.
/// - `modifier` — layout and drawing around them.
/// - `style` — the theme's body text unless said otherwise.
/// - `color` — [`Ditto::ink`] unless said otherwise.
/// - `lines` — the most lines they take, one unless said otherwise.
/// - `align` — where lines stand in the room they are given.
///
/// ## Examples
///
/// ```
/// use compost_ditto_components::{Ditto, ditto_theme, text};
/// use compost_ui::compost;
///
/// #[compost]
/// fn hint() {
///     ditto_theme(|| {
///         text("Drag to move").style(Ditto::types().caption);
///     });
/// }
/// ```
#[compost]
pub fn text(
    #[prop(into)] content: TextContent,
    spans: Option<Vec<TextSpan>>,
    modifier: Option<Modifier>,
    style: Option<TextStyle>,
    color: Option<Color>,
    lines: Option<usize>,
    align: Option<TextAlign>,
    on_layout: Option<CallbackWith<TextLayoutResult>>,
    strikethrough: Option<bool>,
) {
    let lines = lines.unwrap_or(1);
    let spans = match SignFont::current().map(|signs| signs.drawn(content.as_str())) {
        Some(signs) if !signs.is_empty() => {
            Some(spans.into_iter().flatten().chain(signs).collect())
        }
        _ => spans,
    };
    let mut drawn = md3::text::text(content)
        .modifier(modifier.unwrap_or_default())
        .style(style.unwrap_or_else(|| Ditto::types().body))
        .color(color.unwrap_or_else(Ditto::ink))
        .overflow(TextOverflow::Ellipsis)
        .strikethrough(strikethrough.unwrap_or(false));
    if let Some(spans) = spans {
        drawn = drawn.spans(spans);
    }
    if let Some(align) = align {
        drawn = drawn.text_align(align);
    }
    if let Some(on_layout) = on_layout {
        drawn = drawn.on_text_layout_shared(on_layout);
    }
    if lines == 1 {
        drawn.single_line(true);
    } else {
        drawn.max_lines(lines);
    }
}

/// # icon
///
/// A picture in the text's colour.
///
/// ## Usage
///
/// Beside a word, or alone where a part names it otherwise.
///
/// ## Parameters
///
/// - `symbol` — the picture.
/// - `label` — what a screen reader says, left out where words beside it say the same.
/// - `modifier` — layout and drawing around it.
/// - `size` — the theme's icon size unless said otherwise.
/// - `tint` — [`Ditto::quiet_ink`] unless said otherwise.
///
/// ## Examples
///
/// ```
/// use compost_ditto_components::{DittoIcons, ditto_theme, icon};
/// use compost_ui::compost;
///
/// #[compost]
/// fn mark() {
///     ditto_theme(|| {
///         icon(DittoIcons::CHECK).label("Done");
///     });
/// }
/// ```
#[compost]
pub fn icon(
    symbol: Symbol,
    #[prop(into)] label: Option<String>,
    modifier: Option<Modifier>,
    size: Option<Dp>,
    tint: Option<Color>,
) {
    let drawn = md3::icon::icon()
        .painter(symbol)
        .modifier(modifier.unwrap_or_default())
        .size(size.unwrap_or_else(|| Ditto::sizes().icon))
        .tint(tint.unwrap_or_else(Ditto::quiet_ink));
    if let Some(label) = label {
        drawn.content_description(label);
    }
}

/// How far above what is behind it something floats.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Elevation {
    /// Panels, bars, tooltips.
    Panel,
    /// Menus, dialogs, what is carried.
    Popup,
}

impl Elevation {
    /// Shadows by how far down they lie, how wide they blur, both in dp as the standard's own CSS writes them, and how
    /// strong they are.
    fn shadows(self) -> [(f64, f64, f32); 2] {
        match self {
            Self::Panel => [(2.0, 6.0, 0.30), (6.0, 20.0, 0.28)],
            Self::Popup => [(6.0, 16.0, 0.38), (18.0, 48.0, 0.42)],
        }
    }
}

const LIGHT_SHARE: f32 = 0.43;

/// Compose's shadows spread by their radius × 0.577, CSS's by half their blur.
fn shadow_of(blur: f64, color: Color, down: f64) -> DropShadow {
    DropShadow {
        color,
        offset: [Dp::ZERO, Dp(down)],
        blur_radius: Dp(blur * 0.866),
    }
}

/// What a floating surface is. All but [`Dialog`](Self::Dialog) stand on one ground.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Floating {
    /// A panel.
    Panel,
    /// A panel or question that ends in an answer: the coloured outline and its glow.
    OneOff,
    /// A bar of tools.
    Bar,
    /// A tooltip.
    Tooltip,
    /// A menu.
    Menu,
    /// A dialog.
    Dialog,
}

impl Floating {
    /// Its corners.
    pub const fn shape(self) -> Shape {
        rounded(Dp(match self {
            Self::Panel | Self::OneOff | Self::Bar => 12.0,
            Self::Tooltip => 8.0,
            Self::Menu => 16.0,
            Self::Dialog => 18.0,
        }))
    }

    const fn elevation(self) -> Elevation {
        match self {
            Self::Menu | Self::Dialog => Elevation::Popup,
            _ => Elevation::Panel,
        }
    }
}

/// The grounds, lines and shadows of the parts.
pub trait DittoModifier {
    /// A shadow drawn only outside `shape`: under a see-through surface it would show as a dark middle in a lighter
    /// rim.
    fn outer_shadow(self, elevation: Elevation, shape: Shape) -> Modifier;

    /// The ground, line, corners and shadow of everything that floats, and the only place any of them is drawn. What
    /// is laid on it is told so ([`Ditto::ground`]) by [`floating_content`]. Its blank places keep the pointer from what
    /// is under it.
    fn floating(self, kind: Floating) -> Modifier;

    /// [`floating`](Self::floating) with corners of its own.
    fn floating_in(self, kind: Floating, shape: Shape) -> Modifier;

    /// A card's ground on the window: a step of tone, 16 corners, no line. What lies on it is told so by
    /// [`card_content`].
    fn card(self) -> Modifier;

    /// [`card`](Self::card) with corners of its own.
    fn card_in(self, shape: Shape) -> Modifier;

    /// Rings a view in the colour of an error while changes are being recorded, so that nobody records unawares.
    fn recording(self, on: bool) -> Modifier;
}

/// Takes part in every pointer event, and uses none: without it a press on a blank place would go to what lies under it.
fn keeps_pointer(modifier: Modifier) -> Modifier {
    modifier.pointer_input_once(|mut scope| async move {
        while !(scope.await_pointer_event(PointerEventPass::Main).await).is_cancelled() {}
    })
}

/// [`DittoModifier::floating_in`] where what is laid on it brings the grounds: here is only what lies behind, blurred
/// where that is on.
pub(crate) fn floating_bare(under: Modifier, kind: Floating, shape: Shape) -> Modifier {
    let blurred = kind == Floating::Dialog && blurs();
    keeps_pointer(floating_frame(under, kind, shape, blurred))
}

fn floating_frame(under: Modifier, kind: Floating, shape: Shape, blurred: bool) -> Modifier {
    let colors = Ditto::colors();
    let shadowed = under.outer_shadow(kind.elevation(), shape);
    let lined = match kind {
        Floating::OneOff => {
            glow(shadowed, colors.primary, shape).outside_line(shape, Dp(2.0), colors.line_tool)
        }
        _ => shadowed.outside_line(shape, Dp(1.0), colors.line),
    };
    let clipped = lined.clip_shape(shape);
    if blurred {
        clipped
            .kept_backdrop_blur(Dp(24.0), shape)
            .background(Shade::current())
    } else {
        clipped
    }
}

impl DittoModifier for Modifier {
    fn outer_shadow(self, elevation: Elevation, shape: Shape) -> Modifier {
        let share = if Ditto::scheme() == Scheme::Light {
            LIGHT_SHARE
        } else {
            1.0
        };
        elevation
            .shadows()
            .into_iter()
            .fold(self, |under, (down, blur, alpha)| {
                under.drop_shadow(
                    shadow_of(blur, Color::BLACK.with_alpha(alpha * share), down),
                    shape,
                )
            })
    }

    fn floating(self, kind: Floating) -> Modifier {
        self.floating_in(kind, kind.shape())
    }

    fn floating_in(self, kind: Floating, shape: Shape) -> Modifier {
        let colors = Ditto::colors();
        let blurred = kind == Floating::Dialog && blurs();
        let frame = floating_frame(self, kind, shape, blurred);
        keeps_pointer(frame.background(if blurred { colors.dialog } else { colors.glass }))
    }

    fn card(self) -> Modifier {
        self.card_in(rounded(Dp(16.0)))
    }

    fn card_in(self, shape: Shape) -> Modifier {
        self.clip_shape(shape).background(Ditto::colors().card)
    }

    fn recording(self, on: bool) -> Modifier {
        if !on {
            return self;
        }
        let color = Ditto::colors().error;
        self.draw_over(move |scope: DrawScope| {
            let (edge, [wide, tall]) = (Dp(1.0).to_pixels_f32(), [scope.width, scope.height]);
            let paint = CanvasPaint::stroke(color, 2.0 * edge);
            scope.draw_rect([edge, edge], [wide - 2.0 * edge, tall - 2.0 * edge], paint);
        })
    }
}

/// What lies behind a window's dialogs, kept as drawn so that a dialog can blur it.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Backdrop {
    /// How many popups what is kept lies in, where a dialog may be part of it.
    pub within: Option<usize>,
}

impl Backdrop {
    /// Whether what is called here is in what is kept: a dialog there cannot blur it, being part of it.
    fn holds_this(self) -> bool {
        self.within.is_some_and(|depth| popup_depth() <= depth)
    }
}

/// What shades the window under a dialog: it lies on what the dialog blurs, and so dims that too.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Shade(pub(crate) Color);

impl Shade {
    fn current() -> Color {
        compost_ui::use_context::<Self>().map_or(Color::TRANSPARENT, |shade| shade.get().0)
    }
}

/// Whether a dialog called here blurs what it lies on.
pub(crate) fn blurs() -> bool {
    compost_ui::use_context::<Backdrop>().is_some_and(|backdrop| !backdrop.get().holds_this())
        && Ditto::blur_dialogs()
        && Ditto::colors().dialog.a < 1.0
}

/// The soft glow round what ends in an answer.
pub(crate) fn glow(under: Modifier, color: Color, shape: Shape) -> Modifier {
    under.drop_shadow(shadow_of(18.0, color.with_alpha(0.22), 0.0), shape)
}

pub(crate) trait Lines {
    /// A line just outside `shape`, so it takes nothing from what is inside and never doubles with a see-through
    /// ground.
    fn outside_line(self, shape: Shape, width: Dp, color: Color) -> Modifier;

    /// A line just inside `shape`, so nothing moves as it comes and goes.
    fn inside_line(self, width: Dp, color: Color, shape: Shape) -> Modifier;
}

impl Lines for Modifier {
    fn outside_line(self, shape: Shape, width: Dp, color: Color) -> Modifier {
        self.outline(
            Outline {
                color,
                width,
                gap: Dp::ZERO,
                behind: true,
                keep_corners: false,
            },
            shape,
        )
    }

    fn inside_line(self, width: Dp, color: Color, shape: Shape) -> Modifier {
        self.border_with_shape(width, color, shape)
    }
}

/// # floating_content
///
/// Tells what lies on a floating surface so, for the fills that depend on it.
///
/// ## Usage
///
/// Inside a container with [`DittoModifier::floating`].
///
/// ## Parameters
///
/// - `content` — what lies on it.
///
/// ## Examples
///
/// ```
/// use compost_components::boxed::boxed;
/// use compost_ditto_components::{DittoModifier as _, Floating, ditto_theme, floating_content, text};
/// use compost_ui::{Modifier, compost};
///
/// #[compost]
/// fn panel() {
///     ditto_theme(|| {
///         boxed()
///             .modifier(Modifier::new().floating(Floating::Panel))
///             .children(|| {
///                 floating_content(|| {
///                     text("Layers");
///                 });
///             });
///     });
/// }
/// ```
#[compost]
pub fn floating_content(content: RenderSlot) {
    // What opens from a panel is no part of it: a colour in a dialog opens beside its own field.
    let inside = || with_panel_around(None, || content.render());
    let level = || with_lifted(false, inside);
    with_ground(Ground::Glass, || with_ink(None, level));
}

/// # card_content
///
/// Tells what lies on a card so, for the fills that depend on it.
///
/// ## Usage
///
/// Inside a container with [`DittoModifier::card`].
///
/// ## Parameters
///
/// - `content` — what lies on it.
///
/// ## Examples
///
/// ```
/// use compost_components::boxed::boxed;
/// use compost_ditto_components::{DittoModifier as _, card_content, ditto_theme, text};
/// use compost_ui::{Modifier, compost};
///
/// #[compost]
/// fn page() {
///     ditto_theme(|| {
///         boxed().modifier(Modifier::new().card()).children(|| {
///             card_content(|| {
///                 text("Export");
///             });
///         });
///     });
/// }
/// ```
#[compost]
pub fn card_content(content: RenderSlot) {
    with_ground(Ground::Card, || content.render());
}
