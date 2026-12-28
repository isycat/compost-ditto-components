//! A field for one thing a value points at.

use compost_foundation::modifier::ClickableArgs;
use compost_ui::{modifier::CursorModifierExt as _, winit::window::CursorIcon};

use crate::{
    frame::{Ring, field_button, field_frame},
    kit::*,
};

/// # single_reference_field
///
/// What a value points at, such as another thing of the document or a file of the project, by its icon and name. A
/// press opens the program's own list of what it can point at.
///
/// ## Parameters
///
/// - `value` — the thing's name, or none where it points at nothing.
/// - `on_open` — opens the list.
/// - `name` — what it is called, for who cannot see its label.
/// - `modifier` — layout around it.
/// - `icon` — the thing's picture.
/// - `picture` — in place of `icon`, what the value looks like, small before its name: a material's ball, a texture. It
///   shows where there is a value.
/// - `placeholder` — what shows where it points at nothing.
/// - `open` — whether the list shows.
/// - `warns` — where it has to point at something and does not.
/// - `enabled` — whether it can be changed.
/// - `on_go` — goes to the thing.
/// - `goes` — says where that leads.
/// - `on_clear` — takes the thing away.
/// - `go_icon` — a picture of the program's own for `on_go`, as a target that shows an asset where its files are listed: it
///   stands alone at the end, without the arrow.
/// - `icon_color` — what the icon's colour says, as a file kind's.
#[compost]
pub fn single_reference_field(
    #[prop(into)] value: ThingName,
    on_open: Callback,
    #[prop(into)] name: String,
    modifier: Option<Modifier>,
    icon: Option<Symbol>,
    picture: Option<RenderSlot>,
    #[prop(into)] placeholder: Option<String>,
    open: Option<bool>,
    warns: Option<bool>,
    enabled: Option<bool>,
    on_go: Option<Callback>,
    #[prop(into)] goes: Option<String>,
    on_clear: Option<Callback>,
    go_icon: Option<Symbol>,
    icon_color: Option<Color>,
) {
    let ThingName(value) = value;
    let source = remember(InteractionState::new);
    let focus = remember(FocusRequester::new).get();
    let pointed = source.with(InteractionState::is_hovered);
    let enabled = enabled.unwrap_or(true);
    let placeholder = placeholder.unwrap_or_else(|| Ditto::words().none());
    let goes = goes.unwrap_or_else(|| Ditto::words().go_to());
    let quiet = Ditto::colors().on_surface_variant;
    let ring = if open.unwrap_or(false) || focus.is_focus_visible() {
        Ring::Focused
    } else if warns.unwrap_or(false) {
        Ring::Warned
    } else if pointed {
        Ring::Pointed
    } else {
        Ring::Rest
    };
    let shown = value.clone().unwrap_or(placeholder);
    let mut heard = modifier
        .unwrap_or_default()
        .fill_max_width()
        .semantics(SemanticsArgs {
            label: Some(name),
            state_description: Some(shown.clone()),
            ..SemanticsArgs::default()
        });
    if enabled {
        heard = heard.hover_cursor_icon(CursorIcon::Pointer);
    }
    let heard = heard.clickable(ClickableArgs {
        on_click: on_open,
        enabled,
        role: Some(Role::ComboBox),
        interaction_state: Some(source),
        focus_requester: Some(focus),
        ..ClickableArgs::default()
    });
    let ink = if value.is_none() {
        quiet
    } else {
        Ditto::colors().on_surface
    };
    let stands = value.is_some();
    let clears = on_clear.filter(|_| value.is_some());
    field_frame(ring, move || {
        text(shown.clone())
            .modifier(Modifier::new().weight(1.0))
            .style(Ditto::field_text())
            .color(ink);
    })
    .modifier(heard)
    .enabled(enabled)
    .lead(move || {
        if let Some(picture) = picture {
            if stands {
                let size = Ditto::control_icon();
                boxed()
                    .modifier(
                        Modifier::new()
                            .size(size, size)
                            .clip_shape(rounded(Dp(3.0))),
                    )
                    .propagate_min_constraints(true)
                    .children_shared(picture);
            }
        } else if let Some(symbol) = icon {
            crate::icon(symbol)
                .size(Ditto::field_icon())
                .tint(icon_color.unwrap_or(quiet));
        }
    })
    .trail(move || {
        let own = on_go.zip(go_icon);
        if let Some(on_go) = on_go.filter(|_| own.is_none()) {
            field_button(DittoIcons::ARROW_FORWARD, goes.clone(), on_go);
        }
        if let Some(on_clear) = clears {
            field_button(DittoIcons::CLOSE, Ditto::words().clear(), on_clear);
        }
        if let Some((on_go, symbol)) = own {
            field_button(symbol, goes.clone(), on_go);
        } else {
            crate::icon(DittoIcons::KEYBOARD_ARROW_DOWN)
                .size(Ditto::control_icon())
                .tint(quiet);
        }
    });
}

/// The name of a thing, or none.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ThingName(pub Option<String>);

impl From<Option<String>> for ThingName {
    fn from(name: Option<String>) -> Self {
        Self(name)
    }
}

impl From<String> for ThingName {
    fn from(name: String) -> Self {
        Self(Some(name))
    }
}

impl From<&str> for ThingName {
    fn from(name: &str) -> Self {
        Self(Some(name.to_owned()))
    }
}
