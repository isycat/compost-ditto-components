//! Switches and boxes to tick.

use compost_ui::accesskit::Toggled;

use crate::{kit::*, press::switchable, property_row::PageRowKind};

/// Whether something is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Marked {
    /// It is.
    On,
    /// It is not.
    Off,
    /// It is for some of the things chosen and not for others.
    Mixed,
}

impl From<bool> for Marked {
    fn from(on: bool) -> Self {
        if on { Self::On } else { Self::Off }
    }
}

impl From<Option<bool>> for Marked {
    fn from(on: Option<bool>) -> Self {
        on.map_or(Self::Mixed, Self::from)
    }
}

/// What a screen reader says of something on, off, or on for some.
fn toggled(under: Modifier, name: Option<String>, on: Marked) -> Modifier {
    under.semantics(SemanticsArgs {
        label: name,
        toggled: Some(match on {
            Marked::On => Toggled::True,
            Marked::Off => Toggled::False,
            Marked::Mixed => Toggled::Mixed,
        }),
        ..SemanticsArgs::default()
    })
}

/// # switch
///
/// Turns one thing on or off, at once: slim on a desktop, larger by touch.
///
/// ## Parameters
///
/// - `on` — whether it is on; [`Mixed`](Marked::Mixed) where the things chosen disagree, and the first press then turns them all on.
/// - `on_change` — told what it becomes.
/// - `name` — what a screen reader calls it.
/// - `modifier` — layout around it.
/// - `enabled` — whether it can be pressed now.
/// - `tick` — draws a tick in the knob while on.
#[compost]
pub fn switch(
    #[prop(into)] on: Marked,
    on_change: CallbackWith<bool>,
    #[prop(into)] name: String,
    modifier: Option<Modifier>,
    enabled: Option<bool>,
    tick: Option<bool>,
) {
    let touch = Ditto::touch();
    let colors = Ditto::colors();
    let mut stands = modifier.unwrap_or_default();
    if let Some(row) = PageRowKind::current() {
        row.told();
        stands = row.placed(stands);
    }
    let fast = AnimationSpec::tween(Ditto::motion().fast());
    let lit = on == Marked::On;
    let track =
        animate_color_as_state(if lit { colors.primary } else { colors.track }, fast).value();
    let knob = animate_color_as_state(
        match on {
            Marked::Mixed => colors.outline,
            Marked::On => colors.surface_high,
            Marked::Off => colors.on_surface,
        },
        fast,
    )
    .value();
    let at = animate_dp_as_state(
        match on {
            Marked::On => Dp(22.0),
            Marked::Mixed => Dp(12.0),
            Marked::Off => Dp(2.0),
        },
        settle(),
    )
    .value();
    let (width, height, across) = if touch {
        (52.0, 32.0, 28.0)
    } else {
        (44.0, 24.0, 20.0)
    };
    let pressed = switchable(
        toggled(stands.size(Dp(width), Dp(height)), Some(name), on),
        Pressable::new(Shape::CAPSULE)
            .role(Role::Switch)
            .enabled(enabled.unwrap_or(true))
            .ground(track),
        lit,
        on_change,
    );
    let keyed = pressed.on_key_event(move |event| {
        let to = match event.named() {
            Some(NamedKey::ArrowLeft) => false,
            Some(NamedKey::ArrowRight) => true,
            _ => return false,
        };
        if event.is_key_down() && on != to.into() {
            on_change.call(to);
        }
        true
    });
    let tick = tick.unwrap_or(false);
    boxed().modifier(keyed).children(move || {
        boxed()
            .modifier(
                Modifier::new()
                    .offset(at, Dp(2.0))
                    .size(Dp(across), Dp(across))
                    .background_with_shape(knob, Shape::CAPSULE),
            )
            .alignment(Alignment::Center)
            .children(move || {
                if on == Marked::Mixed {
                    icon(DittoIcons::REMOVE)
                        .size(Dp(16.0))
                        .tint(colors.surface_highest);
                } else if tick && lit {
                    icon(DittoIcons::CHECK).size(Dp(14.0)).tint(colors.primary);
                }
            });
    });
}

const TICK_BOX: Shape = rounded(Dp(4.0));

/// # checkbox
///
/// Marks some of many. One thing that applies at once is a [`switch`].
///
/// ## Parameters
///
/// - `on` — whether it is marked; [`Mixed`](Marked::Mixed) for some of them.
/// - `on_change` — told what it becomes.
/// - `name` — what a screen reader calls it.
/// - `modifier` — layout around it.
/// - `enabled` — whether it can be pressed now.
#[compost]
pub fn checkbox(
    #[prop(into)] on: Marked,
    on_change: CallbackWith<bool>,
    #[prop(into)] name: String,
    modifier: Option<Modifier>,
    enabled: Option<bool>,
) {
    let mut stands = modifier.unwrap_or_default();
    if let Some(row) = PageRowKind::current() {
        if !row.above {
            row.told();
        }
        stands = row.placed(stands);
    }
    let pressed = switchable(
        toggled(stands, Some(name), on),
        Pressable::new(TICK_BOX)
            .role(Role::CheckBox)
            .enabled(enabled.unwrap_or(true)),
        on == Marked::On,
        on_change,
    );
    boxed().modifier(pressed).children(move || {
        tick_box(on);
    });
}

/// # check_row
///
/// A [`checkbox`] with its name beside it, all of which presses. Before the name may stand a dot in the colour of what it
/// marks, as a layer's.
///
/// ## Parameters
///
/// - `words` — its name.
/// - `on` — whether it is marked; [`Mixed`](Marked::Mixed) for some of them.
/// - `on_change` — told what it becomes.
/// - `modifier` — layout around it.
/// - `enabled` — whether it can be pressed now.
/// - `dot` — the colour of the dot before its name.
#[compost]
pub fn check_row(
    #[prop(into)] words: String,
    #[prop(into)] on: Marked,
    on_change: CallbackWith<bool>,
    modifier: Option<Modifier>,
    enabled: Option<bool>,
    dot: Option<Color>,
) {
    let pressed = switchable(
        toggled(
            modifier
                .unwrap_or_default()
                .size_in(None, None, Some(Ditto::sizes().row), None),
            None,
            on,
        ),
        Pressable::new(rounded(Dp(4.0)))
            .role(Role::CheckBox)
            .enabled(enabled.unwrap_or(true)),
        on == Marked::On,
        on_change,
    );
    row()
        .modifier(pressed.padding(Padding::new(Dp::ZERO, Dp::ZERO, Dp(4.0), Dp::ZERO)))
        .item_spacing(Dp(6.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            tick_box(on);
            if let Some(dot) = dot {
                let across = Modifier::new().padding_symmetric(Dp(4.0), Dp::ZERO);
                boxed().modifier(
                    (across.size(Dp(8.0), Dp(8.0))).background_with_shape(dot, Shape::CAPSULE),
                );
            }
            text(words.clone());
        });
}

#[compost]
fn tick_box(on: Marked) {
    let colors = Ditto::colors();
    let marked = on != Marked::Off;
    let across = Dp(if Ditto::touch() { 20.0 } else { 16.0 });
    let square = Modifier::new().size(across, across);
    let square = if marked {
        square.background_with_shape(colors.primary, TICK_BOX)
    } else {
        square.inside_line(Dp(2.0), colors.outline, TICK_BOX)
    };
    boxed()
        .modifier(square)
        .alignment(Alignment::Center)
        .children(move || {
            if marked {
                let mark = if on == Marked::Mixed {
                    DittoIcons::REMOVE
                } else {
                    DittoIcons::CHECK
                };
                icon(mark).size(Dp(14.0)).tint(colors.on_primary);
            }
        });
}
