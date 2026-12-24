//! Shortcuts, as keys to press.

use std::time::Duration;

use compost_foundation::modifier::ClickableArgs;
use compost_ui::{
    modifier::{CursorModifierExt as _, FocusModifierExt as _},
    winit::{
        keyboard::{Key, KeyCode, PhysicalKey},
        window::CursorIcon,
    },
};

use crate::{
    frame::{Ring, field_frame},
    key_sequence,
    kit::*,
};

/// A shortcut as keys to press: one chord, or two for a sequence such as R R; each chord's keys in the order they are
/// written.
pub type Shortcut = Vec<Vec<String>>;

/// How long a second chord may take to make a sequence.
const BETWEEN: Duration = Duration::from_millis(600);

/// # key_field
///
/// Records a shortcut: a press or Enter starts it, and the next chord is taken, with a second where it follows within
/// 600 ms.
///
/// Escape leaves it as it was and Backspace alone clears it. The keys the computer keeps for itself never reach a
/// program, so they can't be taken.
///
/// ## Parameters
///
/// - `shortcut` — the keys that stand.
/// - `on_set` — takes the new ones.
/// - `name` — what they do, for who cannot see its label.
/// - `modifier` — layout around it.
/// - `clash` — names what else has these keys: it warns, and does not stop anyone.
/// - `width` — how wide the field is, 200 dp unless said otherwise.
/// - `enabled` — whether it can be changed.
/// - `sequences` — whether a second chord may follow.
#[compost]
pub fn key_field(
    shortcut: Shortcut,
    on_set: CallbackWith<Shortcut>,
    #[prop(into)] name: String,
    modifier: Option<Modifier>,
    #[prop(into)] clash: Option<String>,
    width: Option<Dp>,
    enabled: Option<bool>,
    sequences: Option<bool>,
) {
    let clash = clash.unwrap_or_default();
    let width = width.unwrap_or(Dp(200.0));
    let enabled = enabled.unwrap_or(true);
    let sequences = sequences.unwrap_or(true);
    let source = remember(InteractionState::new);
    let focus = remember(FocusRequester::new).get();
    let listening = remember(|| false);
    let first = remember(|| None::<Vec<String>>);
    let keep = CallbackWith::new(move |taken: Shortcut| {
        listening.set(false);
        first.set(None);
        on_set.call(taken);
    });
    let chord = first.get();
    launch(chord.clone(), async move {
        let Some(chord) = chord else { return };
        delay(BETWEEN).await;
        keep.call(vec![chord]);
    });
    let mut heard = Modifier::new()
        .width(width)
        .semantics(SemanticsArgs::labelled(name))
        .on_focus_changed(move |now: compost_ui::FocusState| {
            if now.has_focus() || !listening.get() {
                return;
            }
            match first.get() {
                Some(chord) => keep.call(vec![chord]),
                None => listening.set(false),
            }
        });
    heard = heard.on_preview_key_event(move |event| {
        if !listening.get() {
            return false;
        }
        if !event.is_key_down() {
            return true;
        }
        let before = first.get();
        let plain = event.modifiers().is_empty();
        if plain && event.is(NamedKey::Escape) {
            listening.set(false);
            first.set(None);
        } else if plain && event.is(NamedKey::Backspace) && before.is_none() {
            keep.call(Vec::new());
        } else if let Some(chord) = chord_of(event) {
            match before {
                Some(before) => keep.call(vec![before, chord]),
                None if sequences => first.set(Some(chord)),
                None => keep.call(vec![chord]),
            }
        }
        true
    });
    if enabled {
        heard = heard.hover_cursor_icon(CursorIcon::Pointer);
    }
    let heard = heard.clickable(ClickableArgs {
        on_click: Callback::new(move || {
            listening.set(true);
            focus.request_focus();
        }),
        enabled,
        interaction_state: Some(source),
        focus_requester: Some(focus),
        ..ClickableArgs::default()
    });
    let ring = if listening.get() {
        Ring::Focused
    } else if !clash.is_empty() {
        Ring::Warned
    } else if source.with(InteractionState::is_hovered) {
        Ring::Pointed
    } else {
        Ring::Rest
    };
    row()
        .modifier(modifier.unwrap_or_default())
        .item_spacing(Dp(8.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            let shortcut = shortcut.clone();
            field_frame(ring, move || {
                let shown = match first.get() {
                    Some(chord) => vec![chord],
                    None if listening.get() => Vec::new(),
                    None => shortcut.clone(),
                };
                if shown.is_empty() {
                    let words = Ditto::words();
                    text(if listening.get() {
                        words.press_keys()
                    } else {
                        words.none()
                    })
                    .color(Ditto::colors().on_surface_variant);
                } else {
                    key_sequence(shown);
                }
            })
            .modifier(heard.clone());
            if !clash.is_empty() {
                let clash = clash.clone();
                row()
                    .item_spacing(Dp(6.0))
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .children(move || {
                        icon(DittoIcons::WARNING)
                            .size(Dp(16.0))
                            .tint(Ditto::colors().warning);
                        text(clash.clone())
                            .style(Ditto::types().caption)
                            .color(Ditto::colors().on_surface_variant);
                    });
            }
        });
}

/// The chord `stroke` presses, as this computer writes it, or none while only Ctrl, Alt, Shift and the like are down.
pub fn chord_of(event: &KeyEvent) -> Option<Vec<String>> {
    let key = key_name(event)?;
    let held = event.modifiers();
    let down = [
        held.control_key(),
        held.alt_key(),
        held.shift_key(),
        held.super_key(),
    ];
    let names = if cfg!(target_os = "macos") {
        ["⌃", "⌥", "⇧", "⌘"]
    } else {
        ["Ctrl", "Alt", "Shift", "Win"]
    };
    let mut chord: Vec<String> = names
        .into_iter()
        .zip(down)
        .filter(|(_, down)| *down)
        .map(|(name, _)| name.to_owned())
        .collect();
    chord.push(key);
    Some(chord)
}

/// What stands on the key `stroke` presses, or none for one that is only held with others, or has no name here.
pub fn key_name(event: &KeyEvent) -> Option<String> {
    let event = event.event();
    // Letters stand where the keyboard's layout has them.
    if let Key::Character(letter) = &event.logical_key
        && let [letter] = letter.as_bytes()
        && letter.is_ascii_alphabetic()
    {
        return Some(char::from(letter.to_ascii_uppercase()).to_string());
    }
    let named = match &event.logical_key {
        Key::Named(key) => name_of(*key),
        _ => None,
    };
    let placed = match event.physical_key {
        PhysicalKey::Code(code) => name_at(code),
        PhysicalKey::Unidentified(_) => None,
    };
    let known = match (&event.logical_key, placed) {
        // The number pad's own Enter and digits are keys of their own.
        (_, Some(placed)) if placed.starts_with("Num ") => Some(placed),
        (Key::Named(_), _) => named,
        (_, placed) => placed,
    };
    known
        .map(str::to_owned)
        .or_else(|| match &event.logical_key {
            Key::Character(written) => {
                let written = written.chars().next()?;
                (written.is_ascii_digit() || "-=,./\\;'[]`".contains(written))
                    .then(|| written.to_string())
            }
            _ => None,
        })
}

const fn name_of(key: NamedKey) -> Option<&'static str> {
    Some(match key {
        NamedKey::ArrowUp => "Up",
        NamedKey::ArrowDown => "Down",
        NamedKey::ArrowLeft => "Left",
        NamedKey::ArrowRight => "Right",
        NamedKey::Enter => "Enter",
        NamedKey::Space => "Space",
        NamedKey::Tab => "Tab",
        NamedKey::Escape => "Esc",
        NamedKey::Backspace => "Backspace",
        NamedKey::Delete => "Del",
        NamedKey::Insert => "Ins",
        NamedKey::Home => "Home",
        NamedKey::End => "End",
        NamedKey::PageUp => "PgUp",
        NamedKey::PageDown => "PgDn",
        NamedKey::F1 => "F1",
        NamedKey::F2 => "F2",
        NamedKey::F3 => "F3",
        NamedKey::F4 => "F4",
        NamedKey::F5 => "F5",
        NamedKey::F6 => "F6",
        NamedKey::F7 => "F7",
        NamedKey::F8 => "F8",
        NamedKey::F9 => "F9",
        NamedKey::F10 => "F10",
        NamedKey::F11 => "F11",
        NamedKey::F12 => "F12",
        _ => return None,
    })
}

const fn name_at(code: KeyCode) -> Option<&'static str> {
    Some(match code {
        KeyCode::Digit0 => "0",
        KeyCode::Digit1 => "1",
        KeyCode::Digit2 => "2",
        KeyCode::Digit3 => "3",
        KeyCode::Digit4 => "4",
        KeyCode::Digit5 => "5",
        KeyCode::Digit6 => "6",
        KeyCode::Digit7 => "7",
        KeyCode::Digit8 => "8",
        KeyCode::Digit9 => "9",
        KeyCode::Numpad0 => "Num 0",
        KeyCode::Numpad1 => "Num 1",
        KeyCode::Numpad2 => "Num 2",
        KeyCode::Numpad3 => "Num 3",
        KeyCode::Numpad4 => "Num 4",
        KeyCode::Numpad5 => "Num 5",
        KeyCode::Numpad6 => "Num 6",
        KeyCode::Numpad7 => "Num 7",
        KeyCode::Numpad8 => "Num 8",
        KeyCode::Numpad9 => "Num 9",
        KeyCode::NumpadEnter => "Num Enter",
        KeyCode::NumpadAdd => "Num +",
        KeyCode::NumpadSubtract => "Num -",
        KeyCode::NumpadMultiply => "Num *",
        KeyCode::NumpadDivide => "Num /",
        KeyCode::NumpadDecimal => "Num .",
        KeyCode::Minus => "-",
        KeyCode::Equal => "=",
        KeyCode::Comma => ",",
        KeyCode::Period => ".",
        KeyCode::Slash => "/",
        KeyCode::Backslash => "\\",
        KeyCode::Semicolon => ";",
        KeyCode::Quote => "'",
        KeyCode::BracketLeft => "[",
        KeyCode::BracketRight => "]",
        KeyCode::Backquote => "`",
        _ => return None,
    })
}
