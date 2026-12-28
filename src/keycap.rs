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
    inked_keycap(key).modifier_optional(modifier);
}

/// A [`keycap`]. On a ground of its own colour, as the main action's, a key is in that ground's `ink`, and what it lies on a
/// little of it.
#[compost]
fn inked_keycap(key: String, ink: Option<Color>, modifier: Option<Modifier>) {
    let shape = rounded(Dp(4.0));
    let colors = Ditto::colors();
    boxed()
        .modifier(
            modifier
                .unwrap_or_default()
                .size_in(Some(Dp(20.0)), None, None, None)
                .height(Dp(18.0))
                .background_with_shape(
                    ink.map_or_else(Ditto::tile, |ink| ink.with_alpha(0.14)),
                    shape,
                )
                .inside_line(Dp(1.0), colors.edge, shape)
                .padding_symmetric(Dp(5.0), Dp::ZERO),
        )
        .alignment(Alignment::Center)
        .children(move || {
            let color = ink.unwrap_or(colors.on_surface_variant);
            if let Some(arrow) = arrow(&key) {
                icon(arrow).label(key.clone()).size(Dp(12.0)).tint(color);
            } else {
                text(key.clone()).style(Ditto::types().key).color(color);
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
    inked_keycaps(keys, refused.unwrap_or(false)).modifier_optional(modifier);
}

#[compost]
pub(crate) fn inked_keycaps(
    keys: Vec<String>,
    refused: bool,
    ink: Option<Color>,
    modifier: Option<Modifier>,
) {
    let color = Ditto::colors().on_surface;
    let modifier = modifier.unwrap_or_default();
    let modifier = if refused {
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
                inked_keycap(key.clone()).ink_optional(ink);
            }
        });
}

/// # key_tile
///
/// A key as large as it is pressed, where keys are bound.
///
/// ## Parameters
///
/// - `key` — its name.
/// - `modifier` — layout around it.
/// - `lit` — while it waits for its press.
/// - `faint` — before its turn.
#[compost]
pub fn key_tile(
    #[prop(into)] key: String,
    modifier: Option<Modifier>,
    lit: Option<bool>,
    faint: Option<bool>,
) {
    let shape = rounded(Dp(4.0));
    let colors = Ditto::colors();
    let lit = lit.unwrap_or(false);
    let stands = modifier
        .unwrap_or_default()
        .size_in(Some(Dp(26.0)), None, None, None)
        .height(Dp(26.0));
    let stands = if faint.unwrap_or(false) {
        stands.alpha(0.4)
    } else {
        stands
    };
    let ground = if lit {
        stands.inside_line(Dp(2.0), colors.primary, shape)
    } else {
        stands.background_with_shape(colors.well, shape)
    };
    boxed()
        .modifier(ground.padding_symmetric(Dp(5.0), Dp::ZERO))
        .alignment(Alignment::Center)
        .children(move || {
            let ink = if lit {
                colors.primary
            } else {
                colors.on_surface
            };
            if let Some(arrow) = arrow(&key) {
                icon(arrow).label(key.clone()).size(Dp(14.0)).tint(ink);
            } else {
                text(key.clone())
                    .style(TextStyle {
                        font_size: Dp(12.0),
                        line_height: Some(Dp(14.0)),
                        ..Ditto::types().key
                    })
                    .color(ink);
            }
        });
}

/// # key_cross
///
/// Four keys as they lie under the hand, the first over the others.
///
/// ## Parameters
///
/// - `up`, `left`, `down`, `right` — their names.
/// - `modifier` — layout around them.
/// - `waits` — while they are bound one after another, the one waited for, counted in that order: those after it are faint.
#[compost]
pub fn key_cross(
    #[prop(into)] up: String,
    #[prop(into)] left: String,
    #[prop(into)] down: String,
    #[prop(into)] right: String,
    modifier: Option<Modifier>,
    waits: Option<usize>,
) {
    let tile = move |at: usize, key: &str| {
        key_tile(key)
            .lit(waits == Some(at))
            .faint(waits.is_some_and(|waits| at > waits));
    };
    column()
        .modifier(modifier.unwrap_or_default())
        .item_spacing(Dp(4.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            tile(0, &up);
            let under = [left.clone(), down.clone(), right.clone()];
            row().item_spacing(Dp(4.0)).children(move || {
                for (at, name) in under.iter().enumerate() {
                    tile(at + 1, name);
                }
            });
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

/// What a menu or a program writes of a shortcut, “Ctrl+Shift+S”, “Ctrl E” or “⇧⌘S”, as the keys of each of its steps:
/// “Ctrl+K Ctrl+S” has two. A key's own name may have a space or a plus in it, “Page Up” and “Ctrl++”.
pub(crate) fn caps_of(text: &str) -> Vec<Vec<String>> {
    fn sign(text: &str) -> Option<(&str, &str)> {
        let first = text.chars().next()?;
        let (sign, rest) = text.split_at(first.len_utf8());
        MAC_MODIFIERS.contains(&sign).then_some((sign, rest))
    }
    fn step(text: &str) -> Vec<String> {
        if text.is_empty() {
            return Vec::new();
        }
        if let Some((sign, rest)) = sign(text).filter(|(_, rest)| !rest.is_empty()) {
            return [vec![sign.to_owned()], step(rest)].concat();
        }
        if text == "+" {
            return vec![text.to_owned()];
        }
        if let Some(held) = text.strip_suffix('+') {
            let (before, last) = held.rsplit_once('+').unwrap_or(("", held));
            return [step(before), vec![format!("{last}+")]].concat();
        }
        if text.contains('+') {
            return text.split('+').map(str::to_owned).collect();
        }
        if let Some((first, rest)) = text.split_once(' ')
            && MODIFIERS.contains(&first)
        {
            return [vec![first.to_owned()], step(rest)].concat();
        }
        vec![text.to_owned()]
    }
    let begins = |word: &str| {
        sign(word).is_some()
            || (word.split_once('+')).is_some_and(|(first, _)| MODIFIERS.contains(&first))
    };
    let mut steps: Vec<String> = Vec::new();
    for word in text.split(' ') {
        match steps.last_mut() {
            Some(last) if !begins(word) => {
                last.push(' ');
                last.push_str(word);
            }
            _ => steps.push(word.to_owned()),
        }
    }
    steps.iter().map(|one| step(one)).collect()
}

const MAC_MODIFIERS: [&str; 4] = ["⌃", "⌥", "⇧", "⌘"];
const MODIFIERS: [&str; 6] = ["Ctrl", "Shift", "Alt", "Cmd", "Option", "Win"];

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
