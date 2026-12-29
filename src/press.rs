//! Whatever can be pressed.

use std::{rc::Rc, time::Duration};

use compost_components::modifier::{ModifierExt as _, Outline};
use compost_foundation::{
    modifier::{
        ClickableArgs, CombinedClickableArgs, InteractionState, ModifierExt as _, SelectableArgs,
        ToggleableArgs,
    },
    shape_def::Shape,
};
use compost_ui::{
    Callback, CallbackWith, Color, Dp, FocusRequester, Modifier, State,
    accesskit::Role,
    modifier::{
        BuildModifierNode, CursorModifierExt as _, ModifierBuildContext, ModifierCapabilityExt as _,
    },
    winit::window::CursorIcon,
};

use crate::{Ditto, drawing::rounded};

/// What cannot be pressed now is drawn at this strength, in its own colours.
pub(crate) const OFF: f32 = 0.38;

/// Two presses closer together than this are a double one.
pub(crate) const DOUBLE_TAP: Duration = Duration::from_millis(300);

/// How something pressed looks and stands.
#[derive(Clone)]
pub struct Pressable {
    /// Its corners, which clip what it holds.
    pub shape: Shape,
    /// Whether it can be pressed now.
    pub enabled: bool,
    /// What a screen reader calls it.
    pub role: Role,
    /// Told whether it is pointed at, pressed or focused, for a part that draws more of it.
    pub source: Option<State<InteractionState>>,
    /// Its own ground.
    pub ground: Color,
}

impl Pressable {
    /// A button in `shape`.
    pub fn new(shape: Shape) -> Self {
        Self {
            shape,
            enabled: true,
            role: Role::Button,
            source: None,
            ground: Color::TRANSPARENT,
        }
    }

    /// Whether it can be pressed now.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// What a screen reader calls it.
    pub fn role(mut self, role: Role) -> Self {
        self.role = role;
        self
    }

    /// Told whether it is pointed at, pressed or focused.
    pub fn source(mut self, source: State<InteractionState>) -> Self {
        self.source = Some(source);
        self
    }

    /// Its own ground.
    pub fn ground(mut self, ground: Color) -> Self {
        self.ground = ground;
        self
    }
}

#[derive(Clone)]
enum Take {
    Press(Callback),
    Words(Callback),
    Hold(String, Callback, Callback),
    Choose(bool, Callback),
    Switch(bool, CallbackWith<bool>),
    Own(Rc<Taken>),
}

/// How something hears its presses itself: over its ground, told of in this source, the keys on it asked for by this.
type Taken = dyn Fn(Modifier, State<InteractionState>, FocusRequester) -> Modifier;

/// Something pressed: its ground in its shape, the hand, the theme's step of tone under the pointer, a ring while the
/// keys are on it, and all of it dimmed where it cannot be pressed now.
pub fn pressable(under: Modifier, look: Pressable, on_click: impl Into<Callback>) -> Modifier {
    under.push_build(Pressed {
        look,
        take: Take::Press(on_click.into()),
    })
}

/// [`pressable`] for words that lie on the surface itself, in no box of their own: a name in a row, a heading. No tone
/// comes under the pointer, as its edges would touch the words.
pub(crate) fn words_pressable(
    under: Modifier,
    look: Pressable,
    on_click: impl Into<Callback>,
) -> Modifier {
    under.push_build(Pressed {
        look,
        take: Take::Words(on_click.into()),
    })
}

/// [`pressable`] for one of several, of which one is chosen.
pub(crate) fn choosable(
    under: Modifier,
    look: Pressable,
    chosen: bool,
    on_click: impl Into<Callback>,
) -> Modifier {
    under.push_build(Pressed {
        look,
        take: Take::Choose(chosen, on_click.into()),
    })
}

/// [`pressable`] for what is on or off by itself.
pub(crate) fn switchable(
    under: Modifier,
    look: Pressable,
    on: bool,
    on_change: impl Into<CallbackWith<bool>>,
) -> Modifier {
    under.push_build(Pressed {
        look,
        take: Take::Switch(on, on_change.into()),
    })
}

/// [`pressable`] for what `takes` its presses itself.
pub(crate) fn pressed(
    under: Modifier,
    look: Pressable,
    takes: impl Fn(Modifier, State<InteractionState>, FocusRequester) -> Modifier + 'static,
) -> Modifier {
    under.push_build(Pressed {
        look,
        take: Take::Own(Rc::new(takes)),
    })
}

/// [`pressable`] where a long press does something else, which `holds` names.
pub(crate) fn holdable(
    under: Modifier,
    look: Pressable,
    holds: String,
    on_hold: impl Into<Callback>,
    on_click: impl Into<Callback>,
) -> Modifier {
    under.push_build(Pressed {
        look,
        take: Take::Hold(holds, on_hold.into(), on_click.into()),
    })
}

struct Pressed {
    look: Pressable,
    take: Take,
}

impl BuildModifierNode for Pressed {
    fn materialize(&self, context: &mut ModifierBuildContext) -> Option<Modifier> {
        let look = self.look.clone();
        let own = context.state(InteractionState::new);
        let source = look.source.unwrap_or(own);
        let focus = context.state(FocusRequester::new).get();
        let enabled = look.enabled;
        let ringed = focus_ring(Modifier::new(), look.shape, focus);
        let standing = if enabled {
            ringed.hover_cursor_icon(CursorIcon::Pointer)
        } else {
            ringed.alpha(OFF)
        };
        let ground = standing
            .background_with_shape(look.ground, look.shape)
            .clip_shape(look.shape);
        let role = Some(look.role);
        let toned = !matches!(self.take, Take::Words(_));
        let taking = match self.take.clone() {
            Take::Own(takes) => return Some(takes(ground, source, focus)),
            Take::Press(on_click) | Take::Words(on_click) => ground.clickable(ClickableArgs {
                on_click,
                enabled,
                role,
                interaction_state: Some(source),
                focus_requester: Some(focus),
                ..ClickableArgs::default()
            }),
            Take::Hold(holds, on_hold, on_click) => {
                ground.combined_clickable(CombinedClickableArgs {
                    on_click: Some(on_click),
                    on_long_click: Some(on_hold),
                    enabled,
                    role,
                    description: Some(holds),
                    interaction_state: Some(source),
                    focus_requester: Some(focus),
                    ..CombinedClickableArgs::default()
                })
            }
            Take::Choose(selected, on_click) => ground.selectable(SelectableArgs {
                selected,
                on_click,
                enabled,
                role,
                interaction_state: Some(source),
                focus_requester: Some(focus),
                ..SelectableArgs::default()
            }),
            Take::Switch(value, on_value_change) => ground.toggleable(ToggleableArgs {
                value,
                on_value_change,
                enabled,
                role,
                interaction_state: Some(source),
                focus_requester: Some(focus),
                ..ToggleableArgs::default()
            }),
        };
        Some(if toned {
            state_layer(taking, source)
        } else {
            taking
        })
    }
}

/// Lays the theme's violet step over what is under the pointer, and a stronger one while it is pressed.
pub(crate) fn state_layer(under: Modifier, source: State<InteractionState>) -> Modifier {
    let now = source.get();
    if now.is_pressed() {
        under.background(Ditto::colors().state_pressed)
    } else if now.is_hovered() {
        under.background(Ditto::colors().state_hover)
    } else {
        under
    }
}

/// A 2 px ring, 2 px outside `shape`, while the keyboard is on it; never for a press of the pointer.
pub(crate) fn focus_ring(under: Modifier, shape: Shape, focus: FocusRequester) -> Modifier {
    if !focus.is_focus_visible() {
        return under;
    }
    under.outline(
        Outline {
            color: Ditto::colors().primary,
            width: Dp(2.0),
            gap: Dp(2.0),
            behind: false,
            // The shape itself, 3 px further out each way.
            keep_corners: true,
        },
        shape,
    )
}

/// The corners of a small button within something else.
pub(crate) const SMALL: Shape = rounded(Dp(6.0));
