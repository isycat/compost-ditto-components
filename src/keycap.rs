//! Keys, drawn small.

use compost_components::canvas::{CanvasPaint, DrawScope};

use crate::kit::*;

/// Arrows are drawn from the icons, so no font can lack them.
fn arrow(key: &str) -> Option<Symbol> {
    Some(match key {
        "Up" | "↑" => DittoIcons::ARROW_UPWARD,
        "Down" | "↓" => DittoIcons::ARROW_DOWNWARD,
        "Left" | "←" => DittoIcons::ARROW_BACK,
        "Right" | "→" => DittoIcons::ARROW_FORWARD,
        _ => return None,
    })
}

/// # keycap
///
/// A key, drawn small, under its name as the computer writes it.
///
/// ## Parameters
///
/// - `key` — its name.
/// - `modifier` — layout around it.
#[compost]
pub fn keycap(#[prop(into)] key: String, modifier: Option<Modifier>) {
    let shape = rounded(Dp(4.0));
    let colors = Ditto::colors();
    boxed()
        .modifier(
            modifier
                .unwrap_or_default()
                .size_in(Some(Dp(20.0)), None, None, None)
                .height(Dp(18.0))
                .background_with_shape(Ditto::tile(), shape)
                .inside_line(Dp(1.0), colors.edge, shape)
                .padding_symmetric(Dp(5.0), Dp::ZERO),
        )
        .alignment(Alignment::Center)
        .children(move || {
            if let Some(arrow) = arrow(&key) {
                icon(arrow)
                    .label(key.clone())
                    .size(Dp(12.0))
                    .tint(colors.on_surface_variant);
            } else {
                text(key.clone())
                    .style(Ditto::types().key)
                    .color(colors.on_surface_variant);
            }
        });
}

/// # keycaps
///
/// The keys of one shortcut held together, such as Ctrl and D.
///
/// ## Parameters
///
/// - `keys` — the keys, in the order they are named.
/// - `modifier` — layout around them.
/// - `refused` — strikes them through: the system keeps them for itself.
#[compost]
pub fn keycaps(keys: Vec<String>, modifier: Option<Modifier>, refused: Option<bool>) {
    let color = Ditto::colors().on_surface;
    let modifier = modifier.unwrap_or_default();
    let modifier = if refused.unwrap_or(false) {
        modifier.draw_over(move |scope: DrawScope| {
            let middle = scope.height / 2.0;
            let line = CanvasPaint::stroke(color, Dp(1.0).to_pixels_f32());
            scope.draw_line([0.0, middle], [scope.width, middle], line);
        })
    } else {
        modifier
    };
    row()
        .modifier(modifier)
        .item_spacing(Dp(3.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            for key in &keys {
                keycap(key.clone());
            }
        });
}

/// # key_sequence
///
/// A shortcut whose steps are pressed one after another, such as R then R.
///
/// ## Parameters
///
/// - `steps` — the keys of each step.
/// - `modifier` — layout around them.
#[compost]
pub fn key_sequence(steps: Vec<Vec<String>>, modifier: Option<Modifier>) {
    row()
        .modifier(modifier.unwrap_or_default())
        .item_spacing(Dp(8.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            for step in &steps {
                keycaps(step.clone());
            }
        });
}

/// `keys` held together in one line, as a menu writes them: “Ctrl+Shift+S”, and a Mac's signs with nothing between,
/// “⇧⌘S”.
pub(crate) fn written(keys: &[String]) -> String {
    let signs = |held: &[String]| held.iter().all(|key| MAC_MODIFIERS.contains(&key.as_str()));
    match keys {
        [held @ .., _] if !held.is_empty() && signs(held) => keys.concat(),
        _ => keys.join("+"),
    }
}

const MAC_MODIFIERS: [&str; 4] = ["⌃", "⌥", "⇧", "⌘"];

#[cfg(test)]
mod tests {
    use super::written;

    #[test]
    fn a_macs_signs_have_nothing_between_them() {
        let says =
            |keys: &[&str]| written(&keys.iter().map(|&key| key.to_owned()).collect::<Vec<_>>());
        assert_eq!(says(&["⇧", "⌘", "S"]), "⇧⌘S");
        assert_eq!(says(&["Ctrl", "Shift", "S"]), "Ctrl+Shift+S");
        assert_eq!(says(&["R"]), "R");
        assert_eq!(says(&[]), "");
    }
}
