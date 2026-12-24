//! Text being typed, as every kind of field types it.

use std::{cell::RefCell, ops::Range, rc::Rc, time::Duration};

use compost_components::md3::{
    text::{TextSpan, TextSpanStyle},
    text_input::{
        DisplayTransform, DisplayTransformText, TextInputController, TextInputValue, text_input,
    },
};
use compost_ui::{
    CursorEventContent, PressKeyEventType, PxPosition,
    modifier::{CursorModifierExt as _, FocusModifierExt as _},
    popup::{PopupPositionInput, PopupPositionPolicy, popup},
    winit::window::CursorIcon,
};

use crate::{
    Along, Side, Suggestion, Suggestions, floating_content,
    kit::*,
    parameters::{Parameters, names_in},
    place::{Edges, in_window, measured, pixels, place_beside},
    sums::Refusal,
};

/// What part of a field's text is chosen as it is entered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Chosen {
    #[default]
    All,
    NameWithoutEnding,
    None,
}

#[derive(Default)]
struct Hooks {
    check: Option<CallbackWith<String, Option<Refusal>>>,
    keep: Option<CallbackWith<String>>,
    draft: Option<CallbackWith<Option<String>>>,
}

/// One value being typed: its text, and what every kind of field does alike with it. Enter keeps it and stays, Tab and
/// leaving keep it, Escape puts the old one back and, pressed again, leaves. A value set from outside waits while
/// typing.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Typing {
    editor: State<TextInputController>,
    value: State<TextInputValue>,
    focused: State<bool>,
    typed: State<bool>,
    wrong: State<Option<String>>,
    given: State<String>,
    hooks: State<Rc<RefCell<Hooks>>>,
}

impl Typing {
    pub(crate) fn remember() -> Self {
        Self {
            editor: remember(|| {
                let body = Ditto::types().body;
                TextInputController::new(body.font_size, body.line_height)
            }),
            value: remember(TextInputValue::default),
            focused: remember(|| false),
            typed: remember(|| false),
            wrong: remember(|| None),
            given: remember(String::new),
            hooks: remember(|| Rc::new(RefCell::new(Hooks::default()))),
        }
    }

    pub(crate) fn text(self) -> String {
        self.value.with(|value| value.text.clone())
    }

    pub(crate) fn is_empty(self) -> bool {
        self.value.with(|value| value.text.is_empty())
    }

    /// What of the text is chosen, or where the caret stands.
    pub(crate) fn chosen(self) -> Range<usize> {
        self.value
            .with(|value| value.anchor.min(value.caret)..value.anchor.max(value.caret))
    }

    fn composing(self) -> bool {
        self.value.with(|value| value.composition.is_some())
    }

    pub(crate) fn focused(self) -> bool {
        self.focused.get()
    }

    /// Whether something was typed since it was entered or last kept.
    pub(crate) fn typed(self) -> bool {
        self.typed.get()
    }

    /// Why it cannot be kept as it stands, said once Enter was pressed on it or it can no longer come right.
    pub(crate) fn wrong(self) -> Option<String> {
        self.wrong.get()
    }

    pub(crate) fn focus(self) -> FocusRequester {
        self.editor.with(|editor| *editor.focus_requester())
    }

    /// The boxes round a part of the text, from the text's corner.
    pub(crate) fn bounds(self, range: Range<usize>) -> Option<Edges> {
        let boxes = self.editor.with(|editor| editor.range_bounds(range));
        let (first, last) = (boxes.first()?, boxes.last()?);
        Some(Edges {
            left: first.x.0,
            top: first.y.0,
            right: (last.x + last.width).0,
            bottom: (first.y + first.height).0,
        })
    }

    fn set(self, text: &str, chosen: Range<usize>) {
        self.editor
            .with_mut(|editor| editor.set_text_with_selection(text, chosen.start, chosen.end));
        self.value.set(TextInputValue {
            text: text.to_owned(),
            anchor: chosen.start,
            caret: chosen.end,
            composition: None,
        });
    }

    fn check(self, text: &str) -> Option<Refusal> {
        let check = self.hooks.with(|hooks| hooks.borrow().check);
        check.and_then(|check| check.call(text.to_owned()))
    }

    fn draft(self, text: Option<String>) {
        let draft = self.hooks.with(|hooks| hooks.borrow().draft);
        if let Some(draft) = draft {
            draft.call(text);
        }
    }

    /// Keeps what is typed, if it can be: then true.
    pub(crate) fn commit(self) -> bool {
        if !self.typed.get() {
            return true;
        }
        let text = self.text();
        if let Some(refused) = self.check(&text) {
            self.wrong.set(Some(refused.why));
            return false;
        }
        self.typed.set(false);
        self.wrong.set_if_changed(None);
        let keep = self.hooks.with(|hooks| hooks.borrow().keep);
        if let Some(keep) = keep {
            keep.call(text);
        }
        true
    }

    pub(crate) fn revert(self) {
        self.typed.set_if_changed(false);
        self.wrong.set_if_changed(None);
        let given = self.given.get();
        self.set(&given, given.len()..given.len());
        self.draft(None);
    }

    pub(crate) fn leave(self) {
        self.focus().clear_focus();
    }

    pub(crate) fn select(self, chosen: Chosen) {
        let text = self.text();
        let end = match chosen {
            Chosen::All => text.len(),
            Chosen::NameWithoutEnding => text.rfind('.').filter(|&at| at > 0).unwrap_or(text.len()),
            Chosen::None => return,
        };
        self.set(&text, 0..end);
    }

    /// Has `text` whole in place of what is there, the caret at its end, as if it had been typed.
    pub(crate) fn replace(self, text: &str) {
        self.set(text, text.len()..text.len());
        self.typed.set_if_changed(true);
        self.wrong.set_if_changed(None);
        self.draft(Some(text.to_owned()));
    }

    /// Empties it, with nothing to keep: what was typed has gone elsewhere.
    pub(crate) fn clear(self) {
        self.set("", 0..0);
        self.typed.set_if_changed(false);
        self.wrong.set_if_changed(None);
    }

    /// Types `text` in place of what is chosen, as a key pressed elsewhere that belongs here.
    pub(crate) fn put(self, text: &str) {
        let chosen = self.chosen();
        let mut whole = self.text();
        whole.replace_range(chosen.clone(), text);
        let end = chosen.start + text.len();
        self.set(&whole, end..end);
        self.typed.set_if_changed(true);
        self.draft(Some(whole));
    }

    /// Hears what the editor did with a key, a press or a paste.
    fn heard(self, now: TextInputValue) {
        let changed = self.value.with(|value| value.text != now.text);
        let composing = now.composition.is_some();
        let text = now.text.clone();
        self.value.set(now);
        if !changed {
            return;
        }
        self.typed.set_if_changed(true);
        // Nothing is judged while a letter is still being put together from its parts.
        if !composing {
            let wrong = self
                .check(&text)
                .filter(|refused| !refused.unfinished)
                .map(|refused| refused.why);
            self.wrong.set_if_changed(wrong);
            self.draft(Some(text));
        }
    }
}

/// How a field's text is drawn: what stands behind it, and what of it is a unit.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct UnitDrawn {
    /// Right behind the text, dimmed, a touch smaller, and out of reach.
    pub suffix: String,
    pub quiet: Color,
    pub size: Dp,
    /// Units written in the text are dimmed there.
    pub written: bool,
}

const UNITS: [&str; 20] = [
    "mm", "cm", "m", "km", "µm", "in", "ft", "pt", "deg", "rad", "s", "ms", "Hz", "kHz", "kg", "g",
    "dB", "px", "°", "%",
];

/// Where units stand behind the numbers in `text`.
fn units_in(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut after = 0;
    for (at, here) in text.char_indices() {
        if at < after || !(here.is_ascii_digit() || here == '.' || here == ',') {
            continue;
        }
        let from = at + 1;
        let spaced = text[from..].starts_with(' ').then_some(from + 1);
        let unit = [spaced, Some(from)].into_iter().flatten().find_map(|from| {
            UNITS.iter().chain(&["×"]).find_map(|unit| {
                let rest = text[from..].strip_prefix(unit)?;
                let goes_on = rest
                    .chars()
                    .next()
                    .is_some_and(|next| next.is_alphanumeric() || "²³/".contains(next));
                (!goes_on).then_some(from..from + unit.len())
            })
        });
        if let Some(unit) = unit {
            after = unit.end;
            found.push(unit);
        }
    }
    found
}

fn is_word(unit: &str) -> bool {
    unit.starts_with(char::is_alphabetic)
}

impl UnitDrawn {
    /// Dims the units written in a text, and has none behind it.
    pub(crate) fn written() -> Self {
        Self::behind("", true)
    }

    pub(crate) fn behind(suffix: impl Into<String>, written: bool) -> Self {
        Self {
            suffix: suffix.into(),
            quiet: Ditto::colors().on_surface_variant,
            size: Dp(Ditto::types().body.font_size.0 * 0.9),
            written,
        }
    }

    pub(crate) fn drawn(&self, text: &str) -> (String, Vec<TextSpan>) {
        let quiet = |unit: &str| TextSpanStyle {
            color: Some(self.quiet),
            font_size: is_word(unit).then_some(self.size),
            ..TextSpanStyle::default()
        };
        let mut spans = Vec::new();
        if self.written {
            spans.extend(
                units_in(text)
                    .into_iter()
                    .map(|unit| TextSpan::new(unit.clone(), quiet(&text[unit]))),
            );
        }
        let Some((last, _)) = text
            .char_indices()
            .next_back()
            .filter(|_| !self.suffix.is_empty())
        else {
            return (text.to_owned(), spans);
        };
        // A narrow gap before a word; °, % and × stand against the number.
        if is_word(&self.suffix) {
            spans.push(TextSpan::new(
                last..text.len(),
                TextSpanStyle {
                    letter_spacing: Some(Dp(self.size.0 * 0.13)),
                    ..TextSpanStyle::default()
                },
            ));
        }
        let whole = format!("{text}{}", self.suffix);
        spans.push(TextSpan::new(text.len()..whole.len(), quiet(&self.suffix)));
        (whole, spans)
    }
}

/// `value` with its unit dimmed as fields draw it.
#[compost]
pub(crate) fn united(
    value: String,
    draws: UnitDrawn,
    modifier: Option<Modifier>,
    style: Option<TextStyle>,
    color: Option<Color>,
) {
    let (value, spans) = draws.drawn(&value);
    text(value)
        .spans(spans)
        .modifier(modifier.unwrap_or_default())
        .style(style.unwrap_or_else(|| Ditto::types().body))
        .color(color.unwrap_or_else(Ditto::ink));
}

/// Hears each key before the field does; answers whether it had a use for it.
#[derive(Clone)]
pub struct OnKey(Rc<dyn Fn(&Stroke<'_>) -> bool>);

impl OnKey {
    /// Hears keys with `takes`.
    pub fn new(takes: impl Fn(&Stroke<'_>) -> bool + 'static) -> Self {
        Self(Rc::new(takes))
    }

    /// Hears one key.
    pub fn call(&self, stroke: &Stroke<'_>) -> bool {
        (self.0)(stroke)
    }
}

impl PartialEq for OnKey {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// The display of a field's text, drawn anew where how it is drawn changes.
fn display(
    draw: Option<UnitDrawn>,
    parameters: Option<&Parameters>,
    lit: Option<Range<usize>>,
) -> Option<DisplayTransform> {
    if draw.is_none() && parameters.is_none() {
        return None;
    }
    let names = parameters.map(|parameters| parameters.names.clone());
    let link = Ditto::colors().primary;
    let changes = format!("{draw:?}{names:?}{lit:?}{link:?}");
    Some(key(changes, || {
        CallbackWith::new(move |raw: String| {
            let (whole, mut spans) = match &draw {
                Some(draw) => draw.drawn(&raw),
                None => (raw.clone(), Vec::new()),
            };
            for name in names.iter().flat_map(|names| names_in(&raw, names)) {
                let background = (lit.as_ref() == Some(&name)).then(|| link.with_alpha(0.18));
                spans.push(TextSpan::new(
                    name,
                    TextSpanStyle {
                        color: Some(link),
                        underline: true,
                        background,
                        ..TextSpanStyle::default()
                    },
                ));
            }
            DisplayTransformText::from_mapping(&raw, whole, |at| at).with_spans(spans)
        })
    }))
}

/// The text of a field, typed in as [`Typing`] says. `check` refuses what cannot be kept, `keep` takes the rest, and
/// `on_draft` hears each letter, or none as the old value comes back. `draw` styles it.
#[compost]
pub(crate) fn typed_text(
    typing: Typing,
    value: String,
    name: String,
    keep: CallbackWith<String>,
    modifier: Option<Modifier>,
    check: Option<CallbackWith<String, Option<Refusal>>>,
    on_draft: Option<CallbackWith<Option<String>>>,
    #[prop(into)] placeholder: Option<String>,
    enabled: Option<bool>,
    style: Option<TextStyle>,
    chosen: Option<Chosen>,
    /// Everything is chosen by a press too, as a number's is; a second press puts the caret down.
    chosen_by_press: Option<bool>,
    single_line: Option<bool>,
    draw: Option<UnitDrawn>,
    /// Enter in one line, once kept: true where it was used, so nothing outside hears it.
    on_enter: Option<CallbackWith<(), bool>>,
    on_key: Option<OnKey>,
    source: Option<State<InteractionState>>,
) {
    let chosen = chosen.unwrap_or_default();
    let chosen_by_press = chosen_by_press.unwrap_or(false);
    let single_line = single_line.unwrap_or(true);
    let style = style.unwrap_or_else(|| Ditto::types().body);
    let placeholder = placeholder.unwrap_or_default();
    typing.hooks.with(|hooks| {
        *hooks.borrow_mut() = Hooks {
            check,
            keep: Some(keep),
            draft: on_draft,
        };
    });
    if !(typing.focused() && typing.typed()) && typing.given.with(|given| *given != value) {
        typing.given.set(value.clone());
        let caret = if typing.focused() { value.len() } else { 0 };
        typing.set(&value, caret..caret);
    }
    let parameters = Parameters::current();
    let lit = remember(|| None::<Range<usize>>);
    // The press that enters it chooses all as it ends: the text's own caret comes down before that.
    let entering = remember(|| false);

    let mut heard = modifier.unwrap_or_default();
    if let Some(source) = source {
        heard = heard.hoverable(source, true);
    }
    let heard = heard.on_focus_changed(move |now: compost_ui::FocusState| {
        let now = now.is_focused();
        if now == typing.focused() {
            return;
        }
        typing.focused.set(now);
        if now {
            if typing.focus().is_focus_visible() {
                typing.select(chosen);
            } else {
                entering.set(chosen_by_press);
            }
        } else {
            if !typing.commit() {
                typing.revert();
            }
            lit.set_if_changed(None);
            let text = typing.text();
            typing.set(&text, 0..0);
        }
    });
    let here = parameters.clone();
    let heard = on_keys_first(heard, move |stroke| {
        if !stroke.down() {
            return false;
        }
        if !typing.composing() && on_key.as_ref().is_some_and(|on_key| on_key.call(stroke)) {
            return true;
        }
        match stroke.named() {
            Some(NamedKey::Enter) => {
                if let Some(here) = here.as_ref().filter(|_| stroke.held().control_key()) {
                    let text = typing.text();
                    let caret = typing.chosen().start;
                    let name = names_in(&text, &here.names)
                        .into_iter()
                        .find(|name| (name.start..=name.end).contains(&caret));
                    if let Some(name) = name {
                        here.go_to.call(text[name].to_owned());
                        return true;
                    }
                }
                if typing.composing() || !single_line && !stroke.command() {
                    return false;
                }
                // With nothing to keep, Enter is the dialog's or the tool's.
                let had = typing.typed();
                if typing.commit() {
                    on_enter.is_some_and(|on_enter| on_enter.call(())) || had
                } else {
                    true
                }
            }
            Some(NamedKey::Escape) => {
                if typing.typed() && single_line {
                    typing.revert();
                } else {
                    typing.leave();
                }
                true
            }
            _ => false,
        }
    });
    let here = parameters.clone();
    let heard = on_pointer_first(heard, move |mut input| {
        let held = input.key_modifiers.control_key() || input.key_modifiers.super_key();
        let under = here
            .as_ref()
            .filter(|_| held)
            .zip(inside(&input))
            .and_then(|(here, at)| name_at(typing, here, at));
        lit.set_if_changed(under.clone());
        let pressed = input
            .pointer_changes
            .iter()
            .any(|change| matches!(change.content, CursorEventContent::Pressed(_)));
        if let (true, Some(here), Some(name)) = (pressed, &here, under) {
            input.consume_pointer_changes();
            here.go_to.call(typing.text()[name].to_owned());
        }
        let released = input.pointer_changes.iter().any(|change| {
            matches!(
                change.content,
                CursorEventContent::Released(PressKeyEventType::Left)
            )
        });
        if released && entering.get() {
            entering.set(false);
            typing.select(chosen);
        }
    });
    let heard = if lit.with(Option::is_some) {
        heard.hover_cursor_icon(CursorIcon::Pointer)
    } else {
        heard
    };
    let colors = Ditto::colors();
    let shown = display(draw, parameters.as_ref(), lit.get());
    text_input()
        .controller(typing.editor)
        .modifier(heard)
        .enabled(enabled.unwrap_or(true))
        .single_line(single_line)
        .leave_on_press_outside(false)
        .on_change(|text| text)
        .on_value_change(move |now| typing.heard(now))
        .min_width(Dp::ZERO)
        .min_height(Dp::ZERO)
        .padding(Dp::ZERO)
        .border_width(Dp::ZERO)
        .focus_border_width(Dp::ZERO)
        .shape(rounded(Dp::ZERO))
        .style(style)
        .text_color(Ditto::ink())
        .cursor_color(colors.primary)
        .selection_color(colors.primary.with_alpha(0.4))
        .accessibility_label(name)
        .display_transform_optional(shown)
        .decoration(move |inner: RenderSlot| {
            let (placeholder, parameters) = (placeholder.clone(), parameters.clone());
            boxed().propagate_min_constraints(true).children(move || {
                if typing.is_empty() && !placeholder.is_empty() {
                    text(placeholder.clone())
                        .style(style)
                        .color(Ditto::colors().on_surface_variant);
                }
                inner.render();
                if let Some(parameters) = parameters.clone().filter(|_| typing.focused()) {
                    go_to(typing, parameters);
                }
            });
        });
}

fn name_at(typing: Typing, parameters: &Parameters, at: PxPosition) -> Option<Range<usize>> {
    let text = typing.text();
    let end = typing.bounds(0..text.len())?;
    if at.x > end.right as f32 && !text.contains('\n') {
        return None;
    }
    let letter = typing.editor.with(|editor| editor.offset_at(at))?;
    names_in(&text, &parameters.names)
        .into_iter()
        .find(|name| (name.start..=name.end).contains(&letter))
}

/// Over a part of what it is called in.
#[derive(Clone, Copy, PartialEq)]
struct Over(Edges);

impl PopupPositionPolicy for Over {
    fn position(&self, input: &PopupPositionInput) -> PxPosition {
        let (owner, size, window) = measured(input);
        let at = Edges {
            left: owner.left + self.0.left,
            top: owner.top + self.0.top,
            right: owner.left + self.0.right,
            bottom: owner.top + self.0.bottom,
        };
        in_window(
            input,
            place_beside(
                at,
                size,
                window,
                Side::Above,
                Along::Middle,
                pixels(Dp(10.0)),
                0,
            ),
        )
    }
}

/// The small pill right above a parameter's name that is chosen: goes to where it is set.
#[compost]
fn go_to(typing: Typing, parameters: Parameters) {
    let chosen = typing.chosen();
    let name = typing.text()[chosen.clone()].to_owned();
    if !parameters.names.contains(&name) {
        return;
    }
    let Some(at) = typing.bounds(chosen) else {
        return;
    };
    popup(Over(at))
        .preserve_focus_on_pointer_press(true)
        .child(move || {
            let (name, parameters) = (name.clone(), parameters.clone());
            floating_content(move || {
                let (name, parameters) = (name.clone(), parameters.clone());
                text(Ditto::words().go_to())
                    .modifier(
                        pressable(
                            Modifier::new().floating_in(Floating::Tooltip, Shape::CAPSULE),
                            Pressable::new(Shape::CAPSULE),
                            move || parameters.go_to.call(name.clone()),
                        )
                        .padding_symmetric(Dp(10.0), Dp(4.0)),
                    )
                    .style(Ditto::types().small);
            });
        });
}

/// Calls `then` once `value` has stood still for 300 ms: what follows typing does so a little behind it.
pub(crate) fn after_rest(value: Option<String>, then: CallbackWith<String>) {
    launch(value.clone(), async move {
        let Some(value) = value else { return };
        delay(Duration::from_millis(300)).await;
        then.call(value);
    });
}

/// What `suggest` offers for the text as it is typed, from its first letter; nothing while it stands as it was.
pub(crate) fn remember_suggestions(
    typing: Typing,
    suggest: Option<CallbackWith<String, Vec<Suggestion>>>,
    first_lit: bool,
    on_take: impl Fn(Suggestion) + 'static,
) -> Suggestions {
    let offered = Suggestions::remember(first_lit, on_take);
    let text = typing.text();
    let open = typing.focused() && typing.typed() && !text.is_empty();
    launch((open, text.clone()), async move {
        match suggest.filter(|_| open) {
            Some(suggest) => offered.offer(&text, suggest.call(text.clone())),
            None => offered.close(),
        }
    });
    offered
}

/// Keys handed to what stands over a field before the field hears them.
pub(crate) fn keys_to(offered: Suggestions) -> OnKey {
    OnKey::new(move |stroke| offered.keyed(stroke))
}

#[cfg(test)]
mod tests {
    use super::units_in;

    #[test]
    fn units_stand_behind_numbers() {
        let units = |text: &str| -> Vec<String> {
            units_in(text)
                .into_iter()
                .map(|unit| text[unit].to_owned())
                .collect()
        };
        assert_eq!(units("12.5 mm + 3cm"), ["mm", "cm"]);
        assert_eq!(units("5 ms, 30° and 20%"), ["ms", "°", "%"]);
        assert_eq!(units("4 metres, 1482.6 cm³"), Vec::<String>::new());
    }
}
