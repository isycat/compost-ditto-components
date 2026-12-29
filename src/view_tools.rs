//! What stands in the row over a view, and figures over it.

use compost_components::{
    md3,
    md3::text::{TextShadow, TextSpan, TextSpanStyle},
};
use compost_ui::PxPosition;

use crate::{
    IconSize, MenuEntry, icon_button,
    kit::*,
    menu,
    theme::{MEDIUM, SEMI_BOLD},
    tooltip,
};

fn small() -> Dp {
    Dp(if Ditto::touch() { 16.0 } else { 12.0 })
}

/// The style of the words on these buttons.
fn worded() -> TextStyle {
    let types = Ditto::types();
    if Ditto::touch() {
        types.label
    } else {
        types.small
    }
}

/// A `button` with the menu that its press opens.
#[compost]
fn menu_door(
    tip: String,
    least: Dp,
    entries: CallbackWith<(), Vec<MenuEntry>>,
    button: CallbackWith<Callback>,
    modifier: Option<Modifier>,
) {
    let open = remember(|| false);
    let turns = Callback::new(move || open.set(!open.get()));
    boxed()
        .modifier(menu_trigger(modifier.unwrap_or_default(), open.get()))
        .children(move || {
            tooltip(tip.clone(), move || button.call(turns));
            if open.get() {
                menu(move || open.set(false), move || entries.call(())).least(least);
            }
        });
}

/// # menu_button
///
/// A quiet button that opens the menu its text names, in a [`view_bar`](crate::view_bar()) or over a view: “Brushes”.
///
/// ## Parameters
///
/// - `words` — what the menu is of.
/// - `symbol` — its picture.
/// - `entries` — what the menu lists.
/// - `modifier` — layout around it.
/// - `on` — lit while what it names is on, as a preview that is shown.
/// - `enabled` — whether it can be pressed.
/// - `tip` — more about it, in a tooltip.
#[compost]
pub fn menu_button(
    #[prop(into)] words: String,
    symbol: Symbol,
    entries: CallbackWith<(), Vec<MenuEntry>>,
    modifier: Option<Modifier>,
    on: Option<bool>,
    enabled: Option<bool>,
    #[prop(into)] tip: Option<String>,
) {
    let (on, enabled) = (on.unwrap_or(false), enabled.unwrap_or(true));
    menu_door(
        tip.unwrap_or_default(),
        Dp(200.0),
        move || entries.call(()),
        move |open: Callback| {
            let colors = Ditto::colors();
            let ink = if on {
                colors.accent_text
            } else {
                colors.on_surface
            };
            let ground = if on {
                colors.primary_container
            } else {
                Color::TRANSPARENT
            };
            let tall = Dp(if Ditto::touch() { 48.0 } else { 26.0 });
            let look = Pressable::new(rounded(Dp(5.0)))
                .enabled(enabled)
                .ground(ground);
            let stands = pressable(Modifier::new().height(tall), look, open);
            let words = words.clone();
            row()
                .modifier(stands.padding(Padding::new(Dp(8.0), Dp::ZERO, Dp(6.0), Dp::ZERO)))
                .item_spacing(Dp(6.0))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    icon(symbol).size(Ditto::sizes().small_icon).tint(ink);
                    text(words.clone())
                        .style(TextStyle {
                            font_weight: MEDIUM,
                            ..worded()
                        })
                        .color(ink);
                    icon(DittoIcons::KEYBOARD_ARROW_DOWN)
                        .size(small())
                        .tint(ink);
                });
        },
    )
    .modifier_optional(modifier);
}

/// # back_button
///
/// The way back from what was opened out of something else, at the start of a [`view_bar`](crate::view_bar()): an arrow and
/// the name of that.
///
/// ## Parameters
///
/// - `name` — what it goes back to.
/// - `on_back` — goes there.
/// - `modifier` — layout around it.
#[compost]
pub fn back_button(#[prop(into)] name: String, on_back: Callback, modifier: Option<Modifier>) {
    let tall = Dp(if Ditto::touch() { 48.0 } else { 26.0 });
    let look = Pressable::new(rounded(Dp(5.0)));
    let stands = pressable(modifier.unwrap_or_default().height(tall), look, on_back);
    row()
        .modifier(
            stands
                .clear_and_set_semantics(SemanticsArgs {
                    label: Some(Ditto::words().back_to(&name)),
                    role: Some(Role::Button),
                    on_click: Some(on_back),
                    ..SemanticsArgs::default()
                })
                .padding(Padding::new(Dp(8.0), Dp::ZERO, Dp(6.0), Dp::ZERO)),
        )
        .item_spacing(Dp(6.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            let colors = Ditto::colors();
            icon(DittoIcons::ARROW_BACK)
                .size(Ditto::sizes().small_icon)
                .tint(colors.primary);
            text(name.clone())
                .style(TextStyle {
                    font_weight: MEDIUM,
                    ..worded()
                })
                .color(colors.on_surface);
        });
}

/// # count_button
///
/// A quiet button with an icon and how many of it there are, which opens the menu that sets it: how many play the game.
///
/// ## Parameters
///
/// - `symbol` — what is counted.
/// - `count` — how many there are.
/// - `name` — says it whole.
/// - `entries` — what the menu lists.
/// - `modifier` — layout around it.
/// - `enabled` — whether it can be pressed.
#[compost]
pub fn count_button(
    symbol: Symbol,
    count: usize,
    #[prop(into)] name: String,
    entries: CallbackWith<(), Vec<MenuEntry>>,
    modifier: Option<Modifier>,
    enabled: Option<bool>,
) {
    let enabled = enabled.unwrap_or(true);
    let called = name.clone();
    menu_door(
        name,
        Dp::ZERO,
        move || entries.call(()),
        move |open: Callback| {
            let look = Pressable::new(rounded(Dp(8.0))).enabled(enabled);
            let stands = pressable(Modifier::new().height(Ditto::sizes().button), look, open);
            row()
                .modifier(
                    stands
                        .semantics(SemanticsArgs::labelled(called.clone()))
                        .padding_symmetric(Dp(6.0), Dp::ZERO),
                )
                .item_spacing(Dp(4.0))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    icon(symbol).size(Ditto::sizes().small_icon);
                    text(count.to_string())
                        .style(TextStyle {
                            font_features: Some("tnum"),
                            ..Ditto::types().label
                        })
                        .color(Ditto::quiet_ink());
                });
        },
    )
    .modifier_optional(modifier);
}

/// # snap_field
///
/// One kind of snapping: the magnet turns it on for good, and beside it stands its step, picked from others.
///
/// ## Parameters
///
/// - `magnet` — turns it on.
/// - `symbol` — what it snaps.
/// - `step` — how far apart.
/// - `on` — whether it snaps.
/// - `on_change` — takes whether it shall.
/// - `name` — what the step is called.
/// - `tip` — what the magnet does.
/// - `steps` — the steps there are.
/// - `modifier` — layout around it.
/// - `enabled` — whether it can be used.
#[compost]
pub fn snap_field(
    magnet: Symbol,
    symbol: Symbol,
    #[prop(into)] step: String,
    on: bool,
    on_change: CallbackWith<bool>,
    #[prop(into)] name: String,
    #[prop(into)] tip: String,
    steps: CallbackWith<(), Vec<MenuEntry>>,
    modifier: Option<Modifier>,
    enabled: Option<bool>,
) {
    let enabled = enabled.unwrap_or(true);
    let shape = rounded(Dp(8.0));
    let tall = Dp(if Ditto::touch() { 40.0 } else { 24.0 });
    let well = Ditto::colors().well;
    let stands = modifier.unwrap_or_default().height(tall);
    row()
        .modifier(stands.background_with_shape(well, shape))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            icon_button(magnet, tip.clone(), move || on_change.call(!on))
                .size(IconSize::Small)
                .on(on)
                .enabled(enabled);
            let (step, name) = (step.clone(), name.clone());
            menu_door(
                String::new(),
                Dp::ZERO,
                move || steps.call(()),
                move |open: Callback| {
                    let look = Pressable::new(shape).enabled(enabled);
                    let stands = pressable(Modifier::new().height(tall), look, open)
                        .semantics(SemanticsArgs::labelled(format!("{name}: {step}")))
                        .padding(Padding::new(Dp(4.0), Dp::ZERO, Dp(6.0), Dp::ZERO));
                    let step = step.clone();
                    row()
                        .modifier(stands)
                        .item_spacing(Dp(4.0))
                        .cross_axis_alignment(CrossAxisAlignment::Center)
                        .children(move || {
                            let colors = Ditto::colors();
                            let ink = if on {
                                colors.on_surface
                            } else {
                                colors.on_surface_variant
                            };
                            icon(symbol).size(small()).tint(ink);
                            text(step.clone())
                                .style(TextStyle {
                                    font_features: Some("tnum"),
                                    ..worded()
                                })
                                .color(ink);
                            icon(DittoIcons::KEYBOARD_ARROW_DOWN).size(small());
                        });
                },
            );
        });
}

/// A line of [`view_figures`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ViewFigure {
    /// The figure.
    pub text: String,
    /// Quieter, as what it may take at most.
    pub beside: String,
    /// Whether it is over that, and coloured.
    pub over: bool,
}

impl ViewFigure {
    /// `text` alone.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }

    /// What it may take at most.
    pub fn beside(mut self, beside: impl Into<String>) -> Self {
        self.beside = beside.into();
        self
    }

    /// Whether it is over that.
    pub fn over(mut self, over: bool) -> Self {
        self.over = over;
        self
    }
}

impl<T: Into<String>> From<T> for ViewFigure {
    fn from(text: T) -> Self {
        Self::new(text)
    }
}

/// # view_figures
///
/// Figures over a view, as how long its frames take, one line under another with the first the heaviest. White with a
/// shadow, so that they read on any picture. They take no press.
///
/// ## Parameters
///
/// - `figures` — the lines, of which some may say how much there may be of them.
/// - `modifier` — layout around them.
#[compost]
pub fn view_figures(figures: Vec<ViewFigure>, modifier: Option<Modifier>) {
    column()
        .modifier(modifier.unwrap_or_default())
        .children(move || {
            for (at, figure) in figures.iter().enumerate() {
                let figure = figure.clone();
                boxed().children(move || {
                    let caption = Ditto::types().caption;
                    let style = TextStyle {
                        font_weight: if at == 0 {
                            SEMI_BOLD
                        } else {
                            caption.font_weight
                        },
                        line_height: Some(Dp(15.0)),
                        font_features: Some("tnum"),
                        ..caption
                    };
                    let ink = if figure.over {
                        Ditto::colors().error
                    } else {
                        Color::WHITE
                    };
                    let mut line = figure.text.clone();
                    let mut quiet = Vec::new();
                    if !figure.beside.is_empty() {
                        line = format!("{line}  {}", figure.beside);
                        let look = TextSpanStyle {
                            color: Some(Color::WHITE.with_alpha(0.7)),
                            font_weight: Some(400),
                            ..TextSpanStyle::default()
                        };
                        quiet.push(TextSpan::new(figure.text.len()..line.len(), look));
                    }
                    let drawn = |shadow: TextShadow, modifier: Modifier| {
                        md3::text::text(line.clone())
                            .modifier(modifier)
                            .spans(quiet.clone())
                            .style(style)
                            .color(ink)
                            .shadow(shadow)
                            .single_line(true);
                    };
                    // A text has one shadow, so the wider one lies under a text of its own.
                    let unread = Modifier::new().clear_and_set_semantics(SemanticsArgs::default());
                    drawn(shadow(0.55, 0.0, 5.0), unread);
                    drawn(shadow(0.9, 1.0, 2.0), Modifier::new());
                });
            }
        });
}

/// A black shadow `blur` wide as a page's style has it: twice the deviation.
fn shadow(share: f32, down: f64, blur: f64) -> TextShadow {
    TextShadow {
        color: Color::BLACK.with_alpha(share),
        offset: PxPosition::from_f32_xy(0.0, Dp(down).to_pixels_f32()),
        blur_sigma: Dp(blur).to_pixels_f32() / 2.0,
    }
}
