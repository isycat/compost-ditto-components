//! Whatever can be pressed.

use compost_components::modifier::{ModifierExt as _, Outline, outline};
use compost_foundation::{
    modifier::{ClickableArgs, InteractionState, ModifierExt as _, SelectableArgs, ToggleableArgs},
    shape_def::{RoundedCorner, Shape},
};
use compost_ui::{
    Callback, CallbackWith, Color, Dp, FocusProperties, FocusRequester, Modifier, State,
    accesskit::Role,
    modifier::{
        BuildModifierNode, CursorModifierExt as _, ModifierBuildContext, ModifierCapabilityExt as _,
    },
    winit::window::CursorIcon,
};

use crate::{Ditto, drawing::rounded};

/// What cannot be pressed now is drawn at this strength, in its own colours.
pub(crate) const OFF: f32 = 0.38;

/// How something pressed looks and stands.
#[derive(Clone)]
pub struct Pressable {
    /// Its corners, which clip what it holds.
    pub shape: Shape,
    /// Whether it can be pressed now.
    pub enabled: bool,
    /// What a screen reader calls it.
    pub role: Role,
    /// What a screen reader says of it, where nothing in it does.
    pub label: Option<String>,
    /// Told whether it is pointed at, pressed or focused, for a part that draws more of it.
    pub source: Option<State<InteractionState>>,
    /// Takes and gives it the keys.
    pub focus: Option<FocusRequester>,
    /// Its own ground.
    pub ground: Color,
    pub(crate) unfocusable: bool,
}

impl Pressable {
    /// A button in `shape`.
    pub fn new(shape: Shape) -> Self {
        Self {
            shape,
            enabled: true,
            role: Role::Button,
            label: None,
            source: None,
            focus: None,
            ground: Color::TRANSPARENT,
            unfocusable: false,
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

    /// What a screen reader says of it.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Told whether it is pointed at, pressed or focused.
    pub fn source(mut self, source: State<InteractionState>) -> Self {
        self.source = Some(source);
        self
    }

    /// Takes and gives it the keys.
    pub fn focus(mut self, focus: FocusRequester) -> Self {
        self.focus = Some(focus);
        self
    }

    /// Its own ground.
    pub fn ground(mut self, ground: Color) -> Self {
        self.ground = ground;
        self
    }

    /// Leaves the keyboard to what it stands in.
    pub(crate) fn unfocusable(mut self) -> Self {
        self.unfocusable = true;
        self
    }
}

#[derive(Clone)]
enum Take {
    Press(Callback),
    Choose(bool, Callback),
    Switch(bool, CallbackWith<bool>),
}

/// Something pressed: its ground in its shape, the hand, the theme's step of tone under the pointer, a ring while the
/// keys are on it, and all of it dimmed where it cannot be pressed now.
pub fn pressable(under: Modifier, look: Pressable, on_click: impl Into<Callback>) -> Modifier {
    under.push_build(Pressed {
        look,
        take: Take::Press(on_click.into()),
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

struct Pressed {
    look: Pressable,
    take: Take,
}

impl BuildModifierNode for Pressed {
    fn materialize(&self, context: &mut ModifierBuildContext) -> Option<Modifier> {
        let look = self.look.clone();
        let own = context.state(InteractionState::new);
        let source = look.source.unwrap_or(own);
        let requester = context.state(FocusRequester::new).get();
        let focus = look.focus.unwrap_or(requester);
        let enabled = look.enabled;
        let ringed = focus_ring(Modifier::new(), look.shape, focus);
        let standing = if enabled {
            ringed.hover_cursor_icon(CursorIcon::Pointer)
        } else {
            ringed.alpha(OFF)
        };
        let ground = standing.clip_shape(look.shape).background(look.ground);
        let role = Some(look.role);
        let focus_properties = look
            .unfocusable
            .then(|| FocusProperties::new().can_focus(false));
        let taking = match self.take.clone() {
            Take::Press(on_click) => ground.clickable(ClickableArgs {
                on_click,
                enabled,
                role,
                label: look.label,
                interaction_state: Some(source),
                focus_requester: Some(focus),
                focus_properties,
                ..ClickableArgs::default()
            }),
            Take::Choose(selected, on_click) => ground.selectable(SelectableArgs {
                selected,
                on_click,
                enabled,
                role,
                label: look.label,
                interaction_state: Some(source),
                focus_requester: Some(focus),
                ..SelectableArgs::default()
            }),
            Take::Switch(value, on_value_change) => ground.toggleable(ToggleableArgs {
                value,
                on_value_change,
                enabled,
                role,
                label: look.label,
                interaction_state: Some(source),
                focus_requester: Some(focus),
                ..ToggleableArgs::default()
            }),
        };
        Some(state_layer(taking, source))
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
    outline(
        under,
        Outline {
            color: Ditto::colors().primary,
            width: Dp(2.0),
            gap: Dp(2.0),
            behind: false,
        },
        ring_shape(shape),
    )
}

/// The ring is the shape itself drawn 3 px further out each way, so a fixed corner keeps its radius there.
fn ring_shape(shape: Shape) -> Shape {
    let inner = |corner| match corner {
        RoundedCorner::Manual { radius, g2_k_value } => RoundedCorner::Manual {
            radius: Dp(radius.0 - 3.0),
            g2_k_value,
        },
        corner => corner,
    };
    match shape {
        Shape::RoundedRectangle {
            top_left,
            top_right,
            bottom_right,
            bottom_left,
        } => Shape::RoundedRectangle {
            top_left: inner(top_left),
            top_right: inner(top_right),
            bottom_right: inner(bottom_right),
            bottom_left: inner(bottom_left),
        },
        Shape::Ellipse => Shape::Ellipse,
    }
}

/// The corners of a small button within something else.
pub(crate) const SMALL: Shape = rounded(Dp(6.0));
