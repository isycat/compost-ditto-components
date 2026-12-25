//! Nine places to hold something by.

use compost_ui::{FocusProperties, keyboard_modifiers, modifier::FocusModifierExt as _};

use crate::{Shared, kit::*, press::focus_ring};

/// One of nine places, row by row from the top left.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[allow(missing_docs)]
pub enum Anchor {
    TopLeft,
    Top,
    TopRight,
    Left,
    Centre,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}

impl Anchor {
    /// All nine, row by row.
    pub const ALL: [Self; 9] = [
        Self::TopLeft,
        Self::Top,
        Self::TopRight,
        Self::Left,
        Self::Centre,
        Self::Right,
        Self::BottomLeft,
        Self::Bottom,
        Self::BottomRight,
    ];

    /// How far across what it holds it is: 0, 0.5 or 1.
    pub const fn across(self) -> f32 {
        (self as usize % 3) as f32 / 2.0
    }

    /// How far down what it holds it is: 0, 0.5 or 1.
    pub const fn down(self) -> f32 {
        (self as usize / 3) as f32 / 2.0
    }
}

/// # anchor_picker
///
/// Nine places to hold something by, with the name of the one chosen beside them. Arrows move the choice.
///
/// ## Parameters
///
/// - `at` — the one chosen, or that the chosen things disagree.
/// - `on_change` — takes another.
/// - `name` — what it is called, for who cannot see its label.
/// - `modifier` — layout around it.
/// - `stretched` — the places held at both ends of a way.
/// - `on_stretch` — where a thing may hold two sides at once, hears a side pressed with Shift: it then keeps to both
///   ends of that way.
/// - `said` — names what is stretched in place of the one chosen.
#[compost]
pub fn anchor_picker(
    #[prop(into)] at: Shared<Anchor>,
    on_change: CallbackWith<Anchor>,
    #[prop(into)] name: String,
    modifier: Option<Modifier>,
    stretched: Option<Vec<Anchor>>,
    on_stretch: Option<CallbackWith<Anchor>>,
    #[prop(into)] said: Option<String>,
) {
    let at = at.same();
    let stretched = stretched.unwrap_or_default();
    let places = Ditto::words().anchors();
    let said = said.unwrap_or_else(|| {
        at.map_or_else(
            || Ditto::words().mixed(),
            |at| places[at as usize].to_string(),
        )
    });
    let focus = remember(FocusRequester::new).get();
    let shape = rounded(Dp(8.0));
    let grid = focus_ring(Modifier::new(), shape, focus).semantics(SemanticsArgs {
        label: Some(name),
        state_description: Some(said.clone()),
        ..SemanticsArgs::default()
    });
    let grid = grid.focus_requester(focus).on_key_event(move |event| {
        let from = at.unwrap_or(Anchor::Centre) as usize;
        let to = match event.named() {
            Some(NamedKey::ArrowLeft) if !from.is_multiple_of(3) => from - 1,
            Some(NamedKey::ArrowRight) if from % 3 < 2 => from + 1,
            Some(NamedKey::ArrowUp) if from > 2 => from - 3,
            Some(NamedKey::ArrowDown) if from < 6 => from + 3,
            Some(
                NamedKey::ArrowLeft
                | NamedKey::ArrowRight
                | NamedKey::ArrowUp
                | NamedKey::ArrowDown,
            ) => from,
            _ => return false,
        };
        if event.is_key_down() && to != from {
            on_change.call(Anchor::ALL[to]);
        }
        true
    });
    let grid = grid
        .focusable()
        .background_with_shape(Ditto::colors().surface_lowest, shape)
        .padding_all(Dp(4.0));
    row()
        .modifier(modifier.unwrap_or_default())
        .item_spacing(Dp(12.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            let (stretched, places) = (stretched.clone(), places.clone());
            column()
                .modifier(grid.clone())
                .item_spacing(Dp(2.0))
                .children(move || {
                    for line in Anchor::ALL.chunks(3) {
                        let (stretched, places) = (stretched.clone(), places.clone());
                        row().item_spacing(Dp(2.0)).children(move || {
                            for &anchor in line {
                                let chosen = at == Some(anchor) || stretched.contains(&anchor);
                                place(places[anchor as usize].to_string(), chosen, move || {
                                    match on_stretch.filter(|_| keyboard_modifiers().shift_key()) {
                                        Some(on_stretch) => on_stretch.call(anchor),
                                        None => on_change.call(anchor),
                                    }
                                });
                            }
                        });
                    }
                });
            text(said.clone());
        });
}

#[compost]
fn place(name: String, chosen: bool, on_press: Callback) {
    let cell = Dp(if Ditto::touch() { 40.0 } else { 20.0 });
    let look = Pressable::new(rounded(Dp(6.0))).role(Role::RadioButton);
    let square = Modifier::new()
        .size(cell, cell)
        .focus_properties(FocusProperties::new().can_focus(false));
    boxed()
        .modifier(pressable(square, look, on_press).semantics(SemanticsArgs::labelled(name)))
        .alignment(Alignment::Center)
        .children(move || {
            let colors = Ditto::colors();
            let (size, color) = if chosen {
                (Dp(10.0), colors.primary)
            } else {
                (Dp(4.0), colors.outline)
            };
            spacer().modifier(
                Modifier::new()
                    .size(size, size)
                    .background_with_shape(color, Shape::Ellipse),
            );
        });
}
