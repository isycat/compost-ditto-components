//! Colours, and picking them.

use std::{cell::Cell, rc::Rc};

use compost_components::{
    canvas::{CanvasPaint, CanvasPath, DrawScope, canvas},
    flow_row::flow_row,
};
use compost_ui::{
    DownRequirement, PointerEventPass, PressKeyEventType, PxPosition,
    modifier::FocusModifierExt as _,
};

use crate::{
    Choice, Handler, Limits, Shared, Side, field, floating_content, icon_button,
    kit::*,
    layers::layer,
    number_field,
    place::{Along, Beside, PanelAround},
    press::{choosable, focus_ring},
    property_row, segmented_choice,
    select_field::{Opened, pressed_field},
    sums::{Refusal, written_number},
    tooltip,
};

/// What a [`colour_field`] holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Paint {
    /// A colour.
    Solid(Color),
    /// No colour at all, where there may be none.
    None,
    /// The things chosen disagree.
    Mixed,
}

impl From<Color> for Paint {
    fn from(color: Color) -> Self {
        Self::Solid(color)
    }
}

/// # colour_field
///
/// A colour, as a swatch and its value. A press opens the [`colour_picker`] beside it, clear of the panel.
///
/// ## Parameters
///
/// - `paint` — the colour.
/// - `on_set` — takes what it was changed to once the picker closes: one undo step for each time it is open.
/// - `name` — what it is called, for who cannot see its label.
/// - `modifier` — layout around it.
/// - `on_live` — hears each change at once.
/// - `swatches` — the document's own colours.
/// - `opacity` — whether it may let light through.
/// - `filled` — fills the whole field with the colour, its value on it in black or white.
/// - `enabled` — whether it can be changed.
/// - `on_pipette` — picks a colour from the screen, where the program can; its button is left out without it.
/// - `on_none` — takes the colour away, where there may be none.
/// - `on_add` — gives a first colour where there is none: the field then has a plus, and a press on it does that.
#[compost]
pub fn colour_field(
    #[prop(into)] paint: Paint,
    on_set: CallbackWith<Color>,
    #[prop(into)] name: String,
    modifier: Option<Modifier>,
    on_live: Option<CallbackWith<Color>>,
    swatches: Option<Vec<Color>>,
    opacity: Option<bool>,
    filled: Option<bool>,
    enabled: Option<bool>,
    on_pipette: Option<Callback>,
    on_none: Option<Callback>,
    on_add: Option<Callback>,
) {
    let adds = on_add.filter(|_| paint == Paint::None);
    let asked = adds.is_some();
    let opacity = opacity.unwrap_or(false);
    let filled = filled.unwrap_or(false);
    let swatches = swatches.unwrap_or_default();
    let color = match paint {
        Paint::Solid(color) => Some(color),
        Paint::None | Paint::Mixed => None,
    };
    let words = match paint {
        Paint::Solid(color) => hex_of(color, opacity && color.a < 1.0),
        Paint::None => Ditto::words().none(),
        Paint::Mixed => String::new(),
    };
    let opened = Handler::new(move |_: Opened| {
        picked_live(on_set, swatches.clone(), opacity)
            .color_optional(color)
            .on_live_optional(on_live)
            .on_pipette_optional(on_pipette)
            .on_none_optional(on_none);
    });
    let small = (paint != Paint::Mixed && !filled).then(|| {
        Handler::new(move |()| {
            swatch(Dp(16.0), Modifier::new())
                .color_optional(color)
                .asked(asked);
        })
    });
    pressed_field(name, words, opened)
        .modifier(modifier.unwrap_or_default())
        .enabled(enabled.unwrap_or(true))
        .picture_optional(small)
        .ground_optional(color.filter(|_| filled))
        .side(Side::Left)
        .gap(Dp(10.0))
        .arrow(color.is_some())
        .trail(move || {
            if asked {
                icon(DittoIcons::ADD).size(Dp(if Ditto::touch() { 20.0 } else { 14.0 }));
            }
        })
        .on_press_optional(adds);
}

/// # colour_field_of_light
///
/// A [`colour_field`] whose colour may be brighter than white: it then shows as the colour and its strength,
/// “#FF8000 ×4”, and the picker has its intensity.
///
/// ## Parameters
///
/// - `colour` — the colour, or [`Shared::Mixed`] where the things chosen disagree.
/// - `on_set` — takes what it was changed to once the picker closes: one undo step for each time it is open.
/// - `name` — what it is called, for who cannot see its label.
/// - `modifier` — layout around it.
/// - `on_live` — hears each change at once.
/// - `linear` — whether its numbers are amounts of light, as in a [`light_colour_field`].
/// - `swatches` — the document's own colours.
/// - `opacity` — whether it may let light through.
/// - `enabled` — whether it can be changed.
/// - `on_pipette` — picks a colour from the screen, where the program can.
#[compost]
pub fn colour_field_of_light(
    #[prop(into)] colour: Shared<LightColour>,
    on_set: CallbackWith<LightColour>,
    #[prop(into)] name: String,
    modifier: Option<Modifier>,
    on_live: Option<CallbackWith<LightColour>>,
    linear: Option<bool>,
    swatches: Option<Vec<Color>>,
    opacity: Option<bool>,
    enabled: Option<bool>,
    on_pipette: Option<Callback>,
) {
    let colour = colour.same();
    let linear = linear.unwrap_or(false);
    let opacity = opacity.unwrap_or(false);
    let swatches = swatches.unwrap_or_default();
    let words = colour.map(|colour| colour.written(linear, opacity));
    let small = colour.map(|colour| {
        Handler::new(move |()| {
            swatch(Dp(16.0), Modifier::new()).color(colour.drawn(linear));
        })
    });
    let opened = Handler::new(move |_: Opened| {
        let colour = colour.unwrap_or(LightColour::new(1.0, 1.0, 1.0));
        light_picker(colour, on_set, linear, swatches.clone(), opacity)
            .on_live_optional(on_live)
            .on_pipette_optional(on_pipette);
    });
    pressed_field(name, words.unwrap_or_default(), opened)
        .modifier(modifier.unwrap_or_default())
        .enabled(enabled.unwrap_or(true))
        .picture_optional(small)
        .side(Side::Left)
        .gap(Dp(10.0))
        .arrow(colour.is_some());
}

/// The colour of a light: how much of each there is, which is more than 1 where it glows, and how opaque it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightColour {
    /// How much red.
    pub red: f32,
    /// How much green.
    pub green: f32,
    /// How much blue.
    pub blue: f32,
    /// How opaque, 0 to 1.
    pub alpha: f32,
}

impl LightColour {
    /// So much of each, wholly opaque.
    pub const fn new(red: f32, green: f32, blue: f32) -> Self {
        Self {
            red,
            green,
            blue,
            alpha: 1.0,
        }
    }

    /// How opaque it is.
    pub const fn alpha(mut self, alpha: f32) -> Self {
        self.alpha = alpha;
        self
    }

    /// What the strongest of them is over 1, else 1.
    pub(crate) fn peak(self) -> f32 {
        self.red.max(self.green).max(self.blue).max(1.0)
    }

    /// As it is drawn, no brighter than a screen is.
    pub(crate) fn drawn(self, linear: bool) -> Color {
        let peak = self.peak();
        let parts = [self.red, self.green, self.blue].map(|part| (part / peak).clamp(0.0, 1.0));
        let [red, green, blue] = parts;
        if linear {
            let [red, green, blue, alpha] = Color::new(red, green, blue, self.alpha).to_srgba8();
            Color::from_srgba8(red, green, blue, alpha)
        } else {
            srgb([red, green, blue, self.alpha])
        }
    }

    /// As a colour's code, and over 1 how many times as strong.
    pub(crate) fn written(self, linear: bool, opacity: bool) -> String {
        let mut code = hex_of(self.drawn(linear), opacity && self.alpha < 1.0);
        if self.peak() > 1.0 {
            code.push_str(" ×");
            code.push_str(&written_number(f64::from(self.peak()), 2));
        }
        code
    }

    /// `color`, `peak` times as strong.
    pub(crate) fn of(color: Color, linear: bool, peak: f32) -> Self {
        let [red, green, blue] = if linear {
            [color.r, color.g, color.b]
        } else {
            let [red, green, blue, _] = color.to_srgba8();
            [red, green, blue].map(|part| f32::from(part) / 255.0)
        };
        Self::new(red * peak, green * peak, blue * peak).alpha(color.a)
    }

    /// Three numbers, one for all three, or a colour as a [`colour_field`] takes it.
    pub(crate) fn typed(text: &str, linear: bool) -> Option<Self> {
        let one = text.trim();
        match amount(one).filter(|_| one.chars().count() < 6) {
            Some(one) => Some(Self::new(one, one, one)),
            None => Self::read(text, linear),
        }
    }

    /// A colour as a [`colour_field`] takes it, with how many times as strong it is behind a cross where it says so; or
    /// [`numbers`](Self::numbers).
    pub(crate) fn read(text: &str, linear: bool) -> Option<Self> {
        if let Some(numbers) = Self::numbers(text) {
            return Some(numbers);
        }
        let strong = text.trim_end();
        let code = strong.trim_end_matches(|sign: char| sign.is_ascii_digit() || sign == '.');
        let times = &strong[code.len()..];
        let (code, times) = match code.trim_end().strip_suffix(['×', 'x', '*']) {
            Some(code) if !times.is_empty() => (code, amount(times)?),
            _ => (text, 1.0),
        };
        Some(Self::of(colour_of(code)?, linear, times))
    }

    /// Three numbers, and how opaque it is where there is a fourth.
    fn numbers(text: &str) -> Option<Self> {
        let parts: Vec<f32> = (text.split([',', ' ', ';']))
            .filter(|part| !part.trim().is_empty())
            .map(amount)
            .collect::<Option<_>>()?;
        match parts[..] {
            [red, green, blue] => Some(Self::new(red, green, blue)),
            [red, green, blue, alpha] => Some(Self::new(red, green, blue).alpha(alpha.min(1.0))),
            _ => None,
        }
    }
}

fn amount(text: &str) -> Option<f32> {
    let amount: f32 = text.trim().parse().ok()?;
    (amount.is_finite() && amount >= 0.0).then_some(amount)
}

/// # light_colour_field
///
/// The colour of a light, or of anything given by three numbers: a swatch that opens the [`colour_picker`], and the
/// numbers to type, which may be above 1. The picker changes the colour and leaves how bright it is.
///
/// ## Parameters
///
/// - `colour` — the colour.
/// - `on_set` — takes what it was changed to.
/// - `name` — what it is called, for who cannot see its label.
/// - `modifier` — layout around it.
/// - `on_live` — hears each change at once.
/// - `linear` — whether they are amounts of light, and not the numbers of a colour as a screen has it.
/// - `swatches` — the document's own colours.
/// - `enabled` — whether it can be changed.
/// - `decimals` — how many are written, 2 unless said otherwise.
/// - `on_pipette` — picks a colour from the screen, where the program can.
/// - `opacity` — whether it may let light through: a fourth number says how opaque it is, where it is not wholly.
#[compost]
pub fn light_colour_field(
    colour: LightColour,
    on_set: CallbackWith<LightColour>,
    #[prop(into)] name: String,
    modifier: Option<Modifier>,
    on_live: Option<CallbackWith<LightColour>>,
    linear: Option<bool>,
    swatches: Option<Vec<Color>>,
    enabled: Option<bool>,
    decimals: Option<usize>,
    on_pipette: Option<Callback>,
    opacity: Option<bool>,
) {
    let linear = linear.unwrap_or(false);
    let opacity = opacity.unwrap_or(false);
    let enabled = enabled.unwrap_or(true);
    let decimals = decimals.unwrap_or(2);
    let swatches = swatches.unwrap_or_default();
    let not_one = Ditto::words().not_a_light();
    // How opaque it is stays as it is where that can't be set.
    let kept = move |to: LightColour| {
        if opacity { to } else { to.alpha(colour.alpha) }
    };
    let set = CallbackWith::new(move |to: LightColour| on_set.call(kept(to)));
    let live = CallbackWith::new(move |to: LightColour| {
        if let Some(on_live) = on_live {
            on_live.call(kept(to));
        }
    });
    let mut parts = vec![colour.red, colour.green, colour.blue];
    if opacity && colour.alpha < 1.0 {
        parts.push(colour.alpha);
    }
    let written: Vec<_> = (parts.into_iter())
        .map(|part| written_number(f64::from(part), decimals))
        .collect();
    field(
        written.join(", "),
        move |typed: String| {
            if let Some(to) = LightColour::typed(&typed, linear) {
                set.call(to);
            }
        },
        name.clone(),
    )
    .modifier(modifier.unwrap_or_default())
    .enabled(enabled)
    .check(move |typed: String| -> Option<Refusal> {
        (LightColour::typed(&typed, linear).is_none()).then(|| Refusal::unfinished(not_one.clone()))
    })
    .lead(move || {
        light_swatch(
            colour,
            move |to| set.call(to),
            name.clone(),
            move |to| live.call(to),
            linear,
            swatches.clone(),
            enabled,
            opacity,
        )
        .on_pipette_optional(on_pipette);
    });
}

#[compost]
fn light_swatch(
    colour: LightColour,
    on_set: CallbackWith<LightColour>,
    name: String,
    on_live: CallbackWith<LightColour>,
    linear: bool,
    swatches: Vec<Color>,
    enabled: bool,
    opacity: bool,
    on_pipette: Option<Callback>,
) {
    let open = remember(|| false);
    let place = Beside::new(Side::Left, Along::Start, Dp(10.0).into()).clear(PanelAround::here());
    boxed().children(move || {
        let look = Pressable::new(rounded(Dp(4.0)))
            .enabled(enabled)
            .role(Role::ComboBox);
        let named = Modifier::new().semantics(SemanticsArgs::labelled(name.clone()));
        let named = if enabled {
            menu_trigger(named, open.get())
        } else {
            named
        };
        swatch(Dp(16.0), pressable(named, look, move || open.set(true)))
            .color(colour.drawn(linear));
        if open.get() {
            let swatches = swatches.clone();
            layer(place, move || {
                light_picker(
                    colour,
                    move |to| on_set.call(to),
                    linear,
                    swatches.clone(),
                    opacity,
                )
                .on_live(move |to| on_live.call(to))
                .on_pipette_optional(on_pipette);
            })
            .on_close(move || open.set(false))
            .focusable(true);
        }
    });
}

/// The [`colour_picker`] of a light, with how strong it is. What is set in it is one undo step for each time it is open.
#[compost]
pub(crate) fn light_picker(
    colour: LightColour,
    on_set: CallbackWith<LightColour>,
    linear: bool,
    swatches: Vec<Color>,
    opacity: bool,
    on_live: Option<CallbackWith<LightColour>>,
    on_pipette: Option<Callback>,
) {
    // Held apart, so that a darker colour picked leaves the strength where it was set.
    let picked = remember(|| None::<Color>);
    let strength = remember(|| colour.peak());
    let keeps = keeps_last(on_set);
    let change = CallbackWith::new(move |(to, color, times): (LightColour, Color, f32)| {
        let alpha = if opacity { to.alpha } else { colour.alpha };
        picked.set(Some(color.with_alpha(alpha)));
        strength.set(times);
        let to = to.alpha(alpha);
        keeps.set(Some(to));
        if let Some(on_live) = on_live {
            on_live.call(to);
        }
    });
    let recolours = move |to: Color| {
        let times = strength.get();
        change.call((LightColour::of(to, linear, times), to, times));
    };
    let color = picked.get().unwrap_or_else(|| colour.drawn(linear));
    floating_content(move || {
        picker(color, recolours, swatches.clone(), opacity)
            .modifier(
                Modifier::new()
                    .floating(Floating::Panel)
                    .padding_all(Dp(12.0)),
            )
            .on_pipette_optional(on_pipette)
            .reads(move |typed: String| -> Option<Handler> {
                // A code alone changes the colour, as the square does, and leaves how strong it is.
                if let Some(code) = colour_of(&typed) {
                    return Some(Handler::new(move |()| recolours(code)));
                }
                let to = LightColour::read(&typed, linear)?;
                Some(Handler::new(move |()| {
                    change.call((to, to.drawn(linear), to.peak()));
                }))
            })
            .more(move || {
                let set = move |to: f64| {
                    let times = to as f32;
                    change.call((LightColour::of(color, linear, times), color, times));
                };
                let words = Ditto::words().intensity();
                property_row(words.clone(), move || {
                    number_field(f64::from(strength.get()), set, words.clone())
                        .modifier(Modifier::new().weight(1.0))
                        .on_live(set)
                        .limits(Limits {
                            fills: false,
                            ..Limits::soft(1.0, 100.0)
                        })
                        .decimals(2);
                });
            });
    });
}

/// Keeps the last colour picked as what shows it goes.
struct Kept<T: Copy + 'static> {
    last: Rc<Cell<Option<T>>>,
    on_set: CallbackWith<T>,
}

impl<T: Copy + 'static> Drop for Kept<T> {
    fn drop(&mut self) {
        if let Some(last) = self.last.get() {
            self.on_set.call(last);
        }
    }
}

/// Holds the last colour picked, for `on_set` to have as what shows it goes: also when that is the window.
fn keeps_last<T: Copy + 'static>(on_set: CallbackWith<T>) -> Rc<Cell<Option<T>>> {
    let last = remember(Rc::<Cell<Option<T>>>::default).get();
    let keeps = last.clone();
    // A task is ended while the program can still be told.
    launch((), async move {
        let _kept = Kept {
            last: keeps,
            on_set,
        };
        std::future::pending::<()>().await;
    });
    last
}

#[compost]
fn picked_live(
    on_set: CallbackWith<Color>,
    swatches: Vec<Color>,
    opacity: bool,
    color: Option<Color>,
    on_live: Option<CallbackWith<Color>>,
    on_pipette: Option<Callback>,
    on_none: Option<Callback>,
) {
    let last = remember(|| None::<Color>);
    let keeps = keeps_last(on_set);
    let live = CallbackWith::new(move |to: Color| {
        last.set(Some(to));
        keeps.set(Some(to));
        if let Some(on_live) = on_live {
            on_live.call(to);
        }
    });
    floating_content(move || {
        colour_picker(last.get().or(color).unwrap_or(Color::WHITE), move |to| {
            live.call(to);
        })
        .modifier(
            Modifier::new()
                .floating(Floating::Panel)
                .padding_all(Dp(12.0)),
        )
        .swatches(swatches.clone())
        .opacity(opacity)
        .on_pipette_optional(on_pipette)
        .on_none_optional(on_none);
    });
}

fn round_path(scope: &DrawScope, corner: f32) -> CanvasPath {
    let mut path = CanvasPath::new();
    path.add_round_rect([0.0, 0.0], [scope.width, scope.height], [corner; 4]);
    path
}

/// `color` on a small square, over a checker where it lets light through; none is a line across, or a dashed edge where
/// one is to be `asked` for.
#[compost]
pub(crate) fn swatch(size: Dp, modifier: Modifier, color: Option<Color>, asked: Option<bool>) {
    let asked = asked.unwrap_or(false) && color.is_none();
    let line = Ditto::colors().outline;
    let edge = if color.is_none() {
        line
    } else {
        Ditto::colors().edge
    };
    canvas(move |scope: DrawScope| {
        scope.clipped(&round_path(&scope, Dp(4.0).to_pixels_f32()), |scope| {
            let whole = [scope.width, scope.height];
            if asked {
                let edge = Dp(1.5).to_pixels_f32();
                let mut path = CanvasPath::new();
                path.add_round_rect(
                    [edge / 2.0; 2],
                    [scope.width - edge, scope.height - edge],
                    [Dp(4.0).to_pixels_f32() - edge / 2.0; 4],
                );
                let line = CanvasPaint::stroke(line, edge)
                    .dashed(Dp(3.0).to_pixels_f32(), Dp(2.0).to_pixels_f32());
                scope.draw_path(&path, line);
                return;
            }
            let Some(color) = color else {
                scope.draw_line(
                    [scope.width, 0.0],
                    [0.0, scope.height],
                    CanvasPaint::stroke(line, Dp(1.5).to_pixels_f32()),
                );
                return;
            };
            if color.a < 1.0 {
                checker(scope, Dp(4.0).to_pixels_f32());
            }
            scope.draw_rect([0.0, 0.0], whole, color);
        });
    })
    .modifier(if asked {
        modifier.size(size, size)
    } else {
        (modifier.size(size, size)).inside_line(Dp(1.0), edge, rounded(Dp(4.0)))
    });
}

/// # swatch_button
///
/// One colour among others to choose, with a line round the one chosen.
///
/// ## Parameters
///
/// - `color` — the colour.
/// - `chosen` — whether it is the one.
/// - `on_choose` — makes it so.
/// - `name` — what it is called.
/// - `modifier` — layout around it.
#[compost]
pub fn swatch_button(
    color: Color,
    chosen: bool,
    on_choose: Callback,
    #[prop(into)] name: String,
    modifier: Option<Modifier>,
) {
    let shape = rounded(Dp(6.0));
    tooltip(name.clone(), move || {
        let mut under = Modifier::new()
            .size(Dp(24.0), Dp(24.0))
            .semantics(SemanticsArgs::labelled(name.clone()));
        if chosen {
            under = under.inside_line(Dp(2.0), Ditto::colors().primary, shape);
        }
        let look = Pressable::new(shape).role(Role::RadioButton);
        boxed()
            .modifier(choosable(under, look, chosen, on_choose))
            .alignment(Alignment::Center)
            .children(move || {
                swatch(Dp(16.0), Modifier::new()).color(color);
            });
    })
    .modifier(modifier.unwrap_or_default());
}

fn checker(scope: &DrawScope, cell: f32) {
    scope.draw_rect([0.0, 0.0], [scope.width, scope.height], Color::WHITE);
    let grey = Color::from_srgba8(0xBD, 0xBD, 0xBD, 0xFF);
    let (mut y, mut row) = (0.0, 0);
    while y < scope.height {
        let mut x = cell * (row % 2) as f32;
        while x < scope.width {
            scope.draw_rect([x, y], [cell, cell], grey);
            x += 2.0 * cell;
        }
        y += cell;
        row += 1;
    }
}

/// # colour_picker
///
/// The square of strength and light, the bar of hues, and the value to type: the one colour picker, laid open only in
/// what a [`colour_field`] opens or a panel of its own.
///
/// ## Parameters
///
/// - `color` — the colour that stands.
/// - `on_live` — hears every change.
/// - `modifier` — layout around it.
/// - `swatches` — the document's own colours.
/// - `opacity` — whether it may let light through.
/// - `on_pipette` — picks a colour from the screen, where the program can.
/// - `on_none` — takes the colour away, where there may be none.
#[compost]
pub fn colour_picker(
    color: Color,
    on_live: CallbackWith<Color>,
    modifier: Option<Modifier>,
    swatches: Option<Vec<Color>>,
    opacity: Option<bool>,
    on_pipette: Option<Callback>,
    on_none: Option<Callback>,
) {
    picker(
        color,
        move |to| on_live.call(to),
        swatches.unwrap_or_default(),
        opacity.unwrap_or(false),
    )
    .modifier_optional(modifier)
    .on_pipette_optional(on_pipette)
    .on_none_optional(on_none);
}

/// [`colour_picker`], with what a program's field `reads` besides of what is typed for a colour, as what then sets it,
/// and `more` under the value.
#[compost]
fn picker(
    color: Color,
    on_live: CallbackWith<Color>,
    swatches: Vec<Color>,
    opacity: bool,
    modifier: Option<Modifier>,
    on_pipette: Option<Callback>,
    on_none: Option<Callback>,
    reads: Option<CallbackWith<String, Option<Handler>>>,
    more: Option<RenderSlot>,
) {
    // Held as hue, strength and light, so a grey keeps the hue it was made from.
    let holds = remember(|| Hsv::of(color, None));
    if holds.with(|held| held.color(color.a).to_srgba8() != color.to_srgba8()) {
        holds.set(Hsv::of(color, Some(holds.get())));
    }
    let held = holds.get();
    let change = CallbackWith::new(move |(to, alpha): (Hsv, f32)| {
        holds.set(to);
        on_live.call(to.color(alpha));
    });
    let alpha = color.a;
    let start = move || Handler::new(move |()| change.call((held, alpha)));
    let way = remember(|| 0_u8);
    column()
        .modifier(modifier.unwrap_or_default().width(Dp(216.0)))
        .item_spacing(Dp(6.0))
        .children(move || {
            let bar = Modifier::new().fill_max_width().height(Dp(12.0));
            pad(
                Ditto::words().brightness(),
                Modifier::new().fill_max_width().height(Dp(96.0)),
                Dp(4.0),
                start,
                move |[strength, down]: [f32; 2]| {
                    let light = 1.0 - down;
                    change.call((
                        Hsv {
                            strength,
                            light,
                            ..held
                        },
                        alpha,
                    ));
                },
                move |[across, down]: [f32; 2]| {
                    let to = Hsv {
                        strength: (held.strength + across * 0.01).clamp(0.0, 1.0),
                        light: (held.light - down * 0.01).clamp(0.0, 1.0),
                        ..held
                    };
                    change.call((to, alpha));
                },
                move |scope: DrawScope| draw_strengths(&scope, held),
            );
            pad(
                Ditto::words().hue(),
                bar.clone(),
                Dp(6.0),
                start,
                move |[across, _]: [f32; 2]| {
                    let hue = across * 360.0;
                    change.call((Hsv { hue, ..held }, alpha));
                },
                move |[across, _]: [f32; 2]| {
                    let hue = (held.hue + across * 3.6).clamp(0.0, 360.0);
                    change.call((Hsv { hue, ..held }, alpha));
                },
                move |scope: DrawScope| {
                    let hues: Vec<_> = (0..=6)
                        .map(|at| {
                            (
                                at as f32 / 6.0,
                                hsv(at as f32 * 60.0 % 360.0, 1.0, 1.0, 1.0),
                            )
                        })
                        .collect();
                    scope.draw_linear_gradient([0.0, 0.0], [scope.width, 0.0], &hues);
                    mark(&scope, held.hue / 360.0);
                },
            );
            if opacity {
                pad(
                    Ditto::words().opacity(),
                    bar,
                    Dp(6.0),
                    start,
                    move |[across, _]: [f32; 2]| change.call((held, across)),
                    move |[across, _]: [f32; 2]| {
                        change.call((held, (alpha + across * 0.01).clamp(0.0, 1.0)));
                    },
                    move |scope: DrawScope| {
                        checker(&scope, Dp(4.0).to_pixels_f32());
                        let ends = [(0.0, held.color(0.0)), (1.0, held.color(1.0))];
                        scope.draw_linear_gradient([0.0, 0.0], [scope.width, 0.0], &ends);
                        mark(&scope, alpha);
                    },
                );
            }
            segmented_choice(
                vec![
                    Choice::new(0, "Hex"),
                    Choice::new(1, "RGB"),
                    Choice::new(2, "HSV"),
                ],
                way.get(),
                move |to| way.set(to),
            );
            row()
                .modifier(Modifier::new().fill_max_width())
                .item_spacing(Dp(6.0))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    match way.get() {
                        0 => {
                            hex_field(color, held, opacity, change).reads_optional(reads);
                        }
                        way => {
                            parts_fields(color, held, way == 1, change);
                        }
                    }
                    if let Some(on_pipette) = on_pipette {
                        icon_button(
                            DittoIcons::COLORIZE,
                            Ditto::words().pick_from_screen(),
                            move || on_pipette.call(),
                        );
                    }
                });
            if let Some(more) = more {
                more.render();
            }
            if swatches.is_empty() && on_none.is_none() {
                return;
            }
            let swatches = swatches.clone();
            flow_row()
                .modifier(Modifier::new().padding(Padding::new(
                    Dp::ZERO,
                    Dp(2.0),
                    Dp::ZERO,
                    Dp::ZERO,
                )))
                .item_spacing(Dp(6.0))
                .line_spacing(Dp(6.0))
                .children(move || {
                    let look = Pressable::new(rounded(Dp(4.0)));
                    if let Some(on_none) = on_none {
                        let pressed = pressable(Modifier::new(), look.clone(), on_none);
                        tooltip(Ditto::words().none(), move || {
                            swatch(Dp(20.0), pressed.clone());
                        });
                    }
                    for &one in &swatches {
                        let pressed = pressable(Modifier::new(), look.clone(), move || {
                            change.call((Hsv::of(one, Some(held)), one.a));
                        });
                        tooltip(hex_of(one, one.a < 1.0), move || {
                            swatch(Dp(20.0), pressed.clone()).color(one);
                        });
                    }
                });
        });
}

#[compost]
fn hex_field(
    color: Color,
    held: Hsv,
    opacity: bool,
    change: CallbackWith<(Hsv, f32)>,
    reads: Option<CallbackWith<String, Option<Handler>>>,
) {
    let not_one = if reads.is_none() {
        Ditto::words().not_a_colour()
    } else {
        Ditto::words().not_a_light()
    };
    // A change to make, or none where it is no colour.
    let read = move |typed: String| -> Option<Handler> {
        if let Some(reads) = reads {
            return reads.call(typed);
        }
        let to = colour_of(&typed)?;
        Some(Handler::new(move |()| {
            change.call((Hsv::of(to, Some(held)), to.a));
        }))
    };
    field(
        hex_of(color, opacity),
        move |typed: String| {
            if let Some(set) = read(typed) {
                set.call(());
            }
        },
        "Hex",
    )
    .modifier(Modifier::new().weight(1.0))
    .check(move |typed: String| -> Option<Refusal> {
        let unfinished = reads.is_some() || typed.chars().count() < 7;
        read(typed).is_none().then(|| {
            if unfinished {
                Refusal::unfinished(not_one.clone())
            } else {
                Refusal::new(not_one.clone())
            }
        })
    });
}

#[compost]
fn parts_fields(color: Color, held: Hsv, rgb: bool, change: CallbackWith<(Hsv, f32)>) {
    let [red, green, blue, _] = color.to_srgba8();
    let parts = if rgb {
        [("R", red.into()), ("G", green.into()), ("B", blue.into())]
    } else {
        [
            ("H", held.hue.round()),
            ("S", (held.strength * 100.0).round()),
            ("V", (held.light * 100.0).round()),
        ]
    };
    for (at, (letter, value)) in parts.into_iter().enumerate() {
        let most = match (rgb, at) {
            (true, _) => 255.0,
            (false, 0) => 360.0,
            (false, _) => 100.0,
        };
        let set = move |to: f64| {
            let mut now = parts.map(|(_, value): (&str, f32)| value);
            now[at] = to.round() as f32;
            let to = if rgb {
                let [red, green, blue] = now.map(|part| part as u8);
                Hsv::of(Color::from_srgba8(red, green, blue, 0xFF), Some(held))
            } else {
                Hsv {
                    hue: now[0],
                    strength: now[1] / 100.0,
                    light: now[2] / 100.0,
                }
            };
            change.call((to, color.a));
        };
        key((rgb, at), || {
            number_field(f64::from(value), set, letter)
                .modifier(Modifier::new().weight(1.0))
                .on_live(set)
                .limits(Limits::new(0.0, most))
                .decimals(0);
        });
    }
}

fn draw_strengths(scope: &DrawScope, held: Hsv) {
    let across = [(0.0, Color::WHITE), (1.0, hsv(held.hue, 1.0, 1.0, 1.0))];
    scope.draw_linear_gradient([0.0, 0.0], [scope.width, 0.0], &across);
    let down = [(0.0, Color::TRANSPARENT), (1.0, Color::BLACK)];
    scope.draw_linear_gradient([0.0, 0.0], [0.0, scope.height], &down);
    let at = [
        scope.width * held.strength,
        scope.height * (1.0 - held.light),
    ];
    scope.draw_circle(
        at,
        Dp(8.5).to_pixels_f32(),
        CanvasPaint::stroke(Color::BLACK, Dp(1.0).to_pixels_f32()),
    );
    scope.draw_circle(at, Dp(7.0).to_pixels_f32(), held.color(1.0));
    scope.draw_circle(
        at,
        Dp(7.0).to_pixels_f32(),
        CanvasPaint::stroke(Color::WHITE, Dp(2.0).to_pixels_f32()),
    );
}

fn mark(scope: &DrawScope, share: f32) {
    let x = (scope.width * share).clamp(
        Dp(4.0).to_pixels_f32(),
        scope.width - Dp(4.0).to_pixels_f32(),
    );
    scope.draw_circle(
        [x, scope.height / 2.0],
        Dp(5.0).to_pixels_f32(),
        CanvasPaint::stroke(Color::WHITE, Dp(2.0).to_pixels_f32()),
    );
}

/// Something dragged about in: `on_move` hears where the pointer is, 0 to 1 each way, and `on_step` the arrows, ten at
/// a time with Shift. `start` comes first, and gives what puts all back where the drag turns out to be for what is
/// around. What `draws` draws is cut to its corners.
#[compost]
fn pad(
    name: String,
    modifier: Modifier,
    corner: Dp,
    start: CallbackWith<(), Handler>,
    on_move: CallbackWith<[f32; 2]>,
    on_step: CallbackWith<[f32; 2]>,
    draws: CallbackWith<DrawScope>,
) {
    let focus = remember(FocusRequester::new).get();
    let ringed = focus_ring(modifier, rounded(corner), focus);
    let keyed = ringed
        .semantics(SemanticsArgs::labelled(name))
        .focus_requester(focus)
        .on_key_event(move |event| {
            let by = match event.named() {
                Some(NamedKey::ArrowLeft) => [-1.0, 0.0],
                Some(NamedKey::ArrowRight) => [1.0, 0.0],
                Some(NamedKey::ArrowUp) => [0.0, -1.0],
                Some(NamedKey::ArrowDown) => [0.0, 1.0],
                _ => return false,
            };
            if event.is_key_down() {
                let times = if event.is_shift_pressed() { 10.0 } else { 1.0 };
                on_step.call(by.map(|by| by * times));
            }
            true
        });
    let takes = keyed
        .focusable()
        .pointer_input_once(move |mut scope| async move {
            scope
                .await_each_gesture(|mut scope| async move {
                    let (pass, left) = (PointerEventPass::Main, Some(PressKeyEventType::Left));
                    let wanted = DownRequirement::Unconsumed;
                    let Some(mut down) = scope.await_first_down(pass, left, wanted).await else {
                        return;
                    };
                    let (width, height) = (down.size.width.to_f32(), down.size.height.to_f32());
                    let at = |place: PxPosition| {
                        let share = [place.x / width, place.y / height];
                        on_move.call(share.map(|share| share.clamp(0.0, 1.0)));
                    };
                    down.consume();
                    let back = start.call(());
                    at(down.local_position.unwrap_or(PxPosition::ZERO));
                    let whole = scope
                        .drag(&down, |change| {
                            change.consume();
                            at(change.position);
                        })
                        .await;
                    if !whole {
                        back.call(());
                    }
                })
                .await;
        });
    canvas(move |scope: DrawScope| {
        let shape = round_path(&scope, corner.to_pixels_f32());
        scope.clipped(&shape, |scope| draws.call(scope.clone()));
    })
    .modifier(takes);
}

/// Hue 0 to 360, strength and light 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Hsv {
    pub hue: f32,
    pub strength: f32,
    pub light: f32,
}

impl Hsv {
    pub(crate) fn color(self, alpha: f32) -> Color {
        hsv(self.hue.clamp(0.0, 360.0), self.strength, self.light, alpha)
    }

    /// `color`, with the hue and strength of `before` where it has none of its own to tell.
    pub(crate) fn of(color: Color, before: Option<Self>) -> Self {
        let [red, green, blue, _] = color.to_srgba8().map(|part| f32::from(part) / 255.0);
        let most = red.max(green).max(blue);
        let spread = most - red.min(green).min(blue);
        let hue = if spread < 0.002 {
            before.map_or(0.0, |before| before.hue)
        } else if most == red {
            ((green - blue) / spread * 60.0 + 360.0) % 360.0
        } else if most == green {
            (blue - red) / spread * 60.0 + 120.0
        } else {
            (red - green) / spread * 60.0 + 240.0
        };
        let strength = if most == 0.0 {
            before.map_or(0.0, |before| before.strength)
        } else {
            spread / most
        };
        Self {
            hue,
            strength,
            light: most,
        }
    }
}

fn srgb([red, green, blue, alpha]: [f32; 4]) -> Color {
    let part = |part: f32| (part.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    Color::from_srgba8(part(red), part(green), part(blue), part(alpha))
}

fn hsv(hue: f32, strength: f32, light: f32, alpha: f32) -> Color {
    let part = |from: f32| {
        let k = (from + hue / 60.0) % 6.0;
        light - light * strength * k.min(4.0 - k).clamp(0.0, 1.0)
    };
    srgb([part(5.0), part(3.0), part(1.0), alpha])
}

/// `#RRGGBB`, with the opacity last where it is asked for: `#RRGGBBAA`.
pub(crate) fn hex_of(color: Color, opacity: bool) -> String {
    let [red, green, blue, alpha] = color.to_srgba8();
    if opacity {
        format!("#{red:02X}{green:02X}{blue:02X}{alpha:02X}")
    } else {
        format!("#{red:02X}{green:02X}{blue:02X}")
    }
}

/// A colour as typed: `#RGB`, `#RRGGBB`, `#RRGGBBAA` with or without the sign, `rgb(217, 122, 53)`, or one of the plain
/// names.
pub(crate) fn colour_of(typed: &str) -> Option<Color> {
    let text = typed.trim().to_lowercase();
    if let Some((_, rgb)) = NAMED.iter().find(|(name, _)| *name == text) {
        let [_, red, green, blue] = rgb.to_be_bytes();
        return Some(Color::from_srgba8(red, green, blue, 0xFF));
    }
    let within = text
        .strip_prefix("rgba(")
        .or_else(|| text.strip_prefix("rgb("))
        .and_then(|rest| rest.strip_suffix(')'));
    if let Some(within) = within {
        let parts: Vec<f32> = within
            .split([',', ' ', '/'])
            .filter(|part| !part.trim().is_empty())
            .map(|part| part.trim().parse().ok())
            .collect::<Option<_>>()?;
        let (&[red, green, blue], rest) = parts.split_first_chunk::<3>()?;
        let lit = |part: f32| (0.0..=255.0).contains(&part);
        if rest.len() > 1 || !(lit(red) && lit(green) && lit(blue)) {
            return None;
        }
        let alpha = rest.first().copied().unwrap_or(1.0);
        return Some(srgb([red / 255.0, green / 255.0, blue / 255.0, alpha]));
    }
    let hex = text.strip_prefix('#').unwrap_or(&text);
    if !hex.bytes().all(|sign| sign.is_ascii_hexdigit()) {
        return None;
    }
    let full: String = if matches!(hex.len(), 3 | 4) {
        hex.chars().flat_map(|sign| [sign, sign]).collect()
    } else {
        hex.to_owned()
    };
    let number = match full.len() {
        6 => u32::from_str_radix(&full, 16).ok()? << 8 | 0xFF,
        8 => u32::from_str_radix(&full, 16).ok()?,
        _ => return None,
    };
    let [red, green, blue, alpha] = number.to_be_bytes();
    Some(Color::from_srgba8(red, green, blue, alpha))
}

const NAMED: [(&str, u32); 21] = [
    ("black", 0x00_0000),
    ("white", 0xFF_FFFF),
    ("red", 0xFF_0000),
    ("green", 0x00_8000),
    ("blue", 0x00_00FF),
    ("yellow", 0xFF_FF00),
    ("cyan", 0x00_FFFF),
    ("magenta", 0xFF_00FF),
    ("orange", 0xFF_A500),
    ("purple", 0x80_0080),
    ("pink", 0xFF_C0CB),
    ("brown", 0xA5_2A2A),
    ("grey", 0x80_8080),
    ("gray", 0x80_8080),
    ("silver", 0xC0_C0C0),
    ("gold", 0xFF_D700),
    ("navy", 0x00_0080),
    ("teal", 0x00_8080),
    ("olive", 0x80_8000),
    ("maroon", 0x80_0000),
    ("lime", 0x00_FF00),
];
