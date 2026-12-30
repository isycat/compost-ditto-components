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
/// The keys of one shortcut held together, such as Ctrl and D; a shortcut written whole, “Ctrl+D”, is drawn as its keys
/// too.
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
    let steps = match keys.as_slice() {
        [key] => apart(key),
        _ => vec![keys.iter().flat_map(|key| apart(key).concat()).collect()],
    };
    row()
        .modifier(modifier)
        .item_spacing(Dp(8.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            for step in &steps {
                let step = step.clone();
                row()
                    .item_spacing(Dp(3.0))
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .children(move || {
                        for key in &step {
                            inked_keycap(key.clone()).ink_optional(ink);
                        }
                    });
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

/// `keys` held together in one line, as a menu says them: “Ctrl+Shift+S”, and a Mac's signs with nothing between,
/// “⇧⌘S”.
pub(crate) fn written(keys: &[String]) -> String {
    let signs = |held: &[String]| held.iter().all(|key| MAC_MODIFIERS.contains(&key.as_str()));
    match keys {
        [held @ .., _] if !held.is_empty() && signs(held) => keys.concat(),
        _ => keys.join("+"),
    }
}

/// What a menu or a program writes of a shortcut, “Ctrl+Shift+S”, “Ctrl E” or “⇧⌘S”, as the keys of each of its steps:
/// “Ctrl+K Ctrl+S” has two, as has “G P”. A key's own name may have a space or a plus in it, “Page Up” and “Ctrl++”. Of
/// several shortcuts for the same, “Delete, Backspace”, it is the first.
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
    let first = text.split(", ").next().unwrap_or_default();
    for word in first.split(' ').filter(|word| !word.is_empty()) {
        match steps.last_mut() {
            Some(last) if !begins(word) && !(one_sign(word) && one_sign(last)) => {
                last.push(' ');
                last.push_str(word);
            }
            _ => steps.push(word.to_owned()),
        }
    }
    steps.iter().map(|one| step(one)).collect()
}

fn one_sign(text: &str) -> bool {
    text.encode_utf16().count() == 1
}

/// A shortcut as it is read out, and found by its text, however the program wrote it: “Ctrl V” and “Ctrl+V” both say
/// “Ctrl+V”, and the steps of one with several stay apart, “G P”.
pub(crate) fn keys_written(text: &str) -> String {
    let steps: Vec<String> = caps_of(text).iter().map(|step| written(step)).collect();
    steps.join(" ")
}

/// Whether `steps` are keys, and not other words a program puts where a menu has its keys, as “18 styles” or “× 1”: only
/// keys are drawn as such. A key's name is in the reader's language, so it is told by its look: one sign, or a capital
/// first.
pub(crate) fn are_keys(steps: &[Vec<String>]) -> bool {
    let looks = |key: &String| {
        let capital = |first: char| first.is_alphabetic() && !first.is_lowercase();
        key != "×" && one_sign(key) || key.chars().next().is_some_and(capital)
    };
    let holds = |key: &str| MODIFIERS.contains(&key) || MAC_MODIFIERS.contains(&key);
    !steps.is_empty()
        && steps.iter().all(|step| {
            // With one held down goes what the mouse does as well, “Alt+click”.
            step.len() > 1 && holds(&step[0]) && step.iter().all(|key| !key.is_empty())
                || !step.is_empty() && step.iter().all(looks)
        })
}

/// The keys of each step in `key`, a name for one cap that may hold a whole shortcut, “Ctrl+D” or “R R”; a key's own name
/// stays whole.
fn apart(key: &str) -> Vec<Vec<String>> {
    let mut signs = key.char_indices();
    let first = signs.next().map(|(_, sign)| sign.to_string());
    let more = signs.as_str().len() > 0;
    let held = first.is_some_and(|first| MAC_MODIFIERS.contains(&first.as_str()));
    let joined = signs
        .find(|(_, sign)| *sign == '+')
        .is_some_and(|(at, _)| at + 1 < key.len());
    let spaced = key.contains(' ') && key.split(' ').all(one_sign);
    if more && (held || joined || spaced) {
        caps_of(key)
    } else {
        vec![vec![key.to_owned()]]
    }
}

/// A tooltip's `text` and the shortcut a program wrote after it, “Reload (Ctrl+R)”, which is drawn as keys; none for any
/// other words in brackets. A key alone, “Play  (Space)”, stands two spaces after the text, as one there may be a unit or
/// an axis.
pub(crate) fn keys_at_end(text: &str) -> (&str, Option<&str>) {
    let Some((before, keys)) = (text.strip_suffix(')')).and_then(|text| text.rsplit_once(" ("))
    else {
        return (text, None);
    };
    let words = before.trim_end();
    let steps = caps_of(keys);
    let function = keys.strip_prefix('F').is_some_and(|number| {
        (1..=2).contains(&number.len()) && number.bytes().all(|digit| digit.is_ascii_digit())
    });
    let sure = before.ends_with(' ') || steps.iter().any(|step| step.len() > 1) || function;
    if !words.is_empty() && sure && are_keys(&steps) {
        (words, Some(keys))
    } else {
        (text, None)
    }
}

const MAC_MODIFIERS: [&str; 4] = ["⌃", "⌥", "⇧", "⌘"];
const MODIFIERS: [&str; 6] = ["Ctrl", "Shift", "Alt", "Cmd", "Option", "Win"];

#[cfg(test)]
mod tests {
    use super::{are_keys, caps_of, keys_at_end, written};

    #[test]
    fn a_macs_signs_have_nothing_between_them() {
        let says =
            |keys: &[&str]| written(&keys.iter().map(|&key| key.to_owned()).collect::<Vec<_>>());
        assert_eq!(says(&["⇧", "⌘", "S"]), "⇧⌘S");
        assert_eq!(says(&["Ctrl", "Shift", "S"]), "Ctrl+Shift+S");
        assert_eq!(says(&["R"]), "R");
        assert_eq!(says(&[]), "");
    }

    #[test]
    fn only_keys_are_drawn_as_keys() {
        for keys in [
            "P",
            "Ctrl+Shift+S",
            "Ctrl+K Ctrl+S",
            "⇧⌘S",
            "Ctrl++",
            "Page Up",
            "Shift+double-click",
            "Alt+click",
            "G P",
            "F2",
            "Entf",
            "2",
        ] {
            assert!(are_keys(&caps_of(keys)), "{keys}");
        }
        for words in [
            "",
            "18 styles",
            "1920 × 1080",
            "× 1",
            "@ella",
            "coordinator",
        ] {
            assert!(!are_keys(&caps_of(words)), "{words}");
        }
    }

    #[test]
    fn a_shortcut_of_two_letters_has_two_steps() {
        assert_eq!(caps_of("G P"), [["G"], ["P"]]);
        assert_eq!(caps_of("Ctrl V"), [["Ctrl", "V"]]);
        assert_eq!(caps_of("Page Up"), [["Page Up"]]);
        assert_eq!(caps_of("Delete, Backspace"), [["Delete"]]);
        assert_eq!(caps_of("Ctrl+,"), [["Ctrl", ","]]);
        assert_eq!(
            caps_of("Ctrl+Y  Ctrl+Shift+Z"),
            [vec!["Ctrl", "Y"], vec!["Ctrl", "Shift", "Z"]]
        );
    }

    #[test]
    fn a_tooltips_keys_are_found_at_its_end() {
        assert_eq!(keys_at_end("Reload (Ctrl+R)"), ("Reload", Some("Ctrl+R")));
        assert_eq!(keys_at_end("Save (⌘S)"), ("Save", Some("⌘S")));
        assert_eq!(keys_at_end("Play  (Space)"), ("Play", Some("Space")));
        assert_eq!(keys_at_end("Rename (F2)"), ("Rename", Some("F2")));
        for text in [
            "Mirror horizontal (U)",
            "Width (mm)",
            "Size (W + H)",
            "Alt + numpad (CP1252)",
            "Reload",
            "(Ctrl+R)",
            "Two files  (copy)",
        ] {
            assert_eq!(keys_at_end(text), (text, None));
        }
    }
}
