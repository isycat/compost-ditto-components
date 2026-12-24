//! Text being typed, as every kind of field types it.

use std::{ops::Range, time::Duration};

use compost_components::md3::{
    text::{TextSpan, TextSpanStyle},
    text_input::{
        DisplayTransformText, TextFieldLayout, TextInputValue, TextTransformation,
        VisualTransformation, basic_text_field,
    },
};
use compost_ui::{
    FocusState, PointerEventPass, Px, PxPosition, PxRect, PxSize,
    modifier::{CursorModifierExt as _, FocusModifierExt as _},
    popup::{PopupPositionProvider, popup},
    winit::window::CursorIcon,
};

use crate::{
    Along, Side, Suggestion, Suggestions, floating_content,
    kit::*,
    parameters::{Parameters, names_in},
    place::Beside,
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

/// One value being typed: its text, and what every kind of field does alike with it. Enter keeps it and stays, Tab and
/// leaving keep it, Escape puts the old one back and, pressed again, leaves. A value set from outside waits while
/// typing.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Typing {
    pub field: State<TextInputValue>,
    focused: State<bool>,
    typed: State<bool>,
    wrong: State<Option<String>>,
    given: State<String>,
    check: State<CallbackWith<String, Option<Refusal>>>,
    keep: State<CallbackWith<String>>,
    draft: State<CallbackWith<Option<String>>>,
    pub requester: FocusRequester,
}

impl Typing {
    pub(crate) fn remember() -> Self {
        Self {
            field: remember(TextInputValue::default),
            focused: remember(|| false),
            typed: remember(|| false),
            wrong: remember(|| None),
            given: remember(String::new),
            check: remember(CallbackWith::default_value),
            keep: remember(CallbackWith::default_value),
            draft: remember(CallbackWith::default_value),
            requester: remember(FocusRequester::new).get(),
        }
    }

    pub(crate) fn text(self) -> String {
        self.field.with(|field| field.text.clone())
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

    /// Keeps what is typed, if it can be: then true.
    pub(crate) fn commit(self) -> bool {
        if !self.typed.get() {
            return true;
        }
        if let Some(refused) = self.check.get().call(self.text()) {
            self.wrong.set(Some(refused.why));
            return false;
        }
        self.typed.set(false);
        self.wrong.set(None);
        self.keep.get().call(self.text());
        true
    }

    pub(crate) fn revert(self) {
        self.typed.set(false);
        self.wrong.set(None);
        let given = self.given.get();
        let end = given.len();
        self.field.set(TextInputValue::new(given, end..end));
        self.draft.get().call(None);
    }

    pub(crate) fn leave(self) {
        self.requester.clear_focus();
    }

    pub(crate) fn select(self, chosen: Chosen) {
        let text = self.text();
        let end = match chosen {
            Chosen::All => text.len(),
            Chosen::NameWithoutEnding => text.rfind('.').filter(|&at| at > 0).unwrap_or(text.len()),
            Chosen::None => return,
        };
        self.field.set(TextInputValue::new(text, 0..end));
    }

    /// Has `text` whole in place of what is there, the caret at its end, as if it had been typed.
    pub(crate) fn replace(self, text: &str) {
        self.field
            .set(TextInputValue::new(text, text.len()..text.len()));
        self.typed.set(true);
        self.wrong.set(None);
        self.draft.get().call(Some(text.to_owned()));
    }

    /// Empties it, with nothing to keep: what was typed has gone elsewhere.
    pub(crate) fn clear(self) {
        self.field.set(TextInputValue::default());
        self.typed.set(false);
        self.wrong.set(None);
    }

    /// Types `text` in place of what is chosen, as a key pressed elsewhere that belongs here.
    pub(crate) fn put(self, text: &str) {
        let chosen = self.field.with(TextInputValue::selection);
        let mut whole = self.text();
        whole.replace_range(chosen.clone(), text);
        let caret = chosen.start + text.len();
        self.field
            .set(TextInputValue::new(whole.clone(), caret..caret));
        self.typed.set(true);
        self.draft.get().call(Some(whole));
    }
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
    #[prop(into)] draw: Option<VisualTransformation>,
    /// Enter in one line, once kept: true where it was used, so nothing outside hears it.
    on_enter: Option<CallbackWith<(), bool>>,
    on_key: Option<CallbackWith<KeyEvent, bool>>,
    source: Option<State<InteractionState>>,
) {
    let placeholder = placeholder.unwrap_or_default();
    let enabled = enabled.unwrap_or(true);
    let style = style.unwrap_or_else(|| Ditto::types().body);
    let chosen = chosen.unwrap_or_default();
    let chosen_by_press = chosen_by_press.unwrap_or(false);
    let single_line = single_line.unwrap_or(true);
    let draw = draw.unwrap_or_default();
    let draft = on_draft.unwrap_or_else(CallbackWith::default_value);
    let check = check.unwrap_or_else(CallbackWith::default_value);
    typing.check.set_if_changed(check);
    typing.keep.set_if_changed(keep);
    typing.draft.set_if_changed(draft);
    if !(typing.focused() && typing.typed()) && typing.given.with(|given| *given != value) {
        typing.given.set(value.clone());
        let caret = if typing.focused() { value.len() } else { 0 };
        typing.field.set(TextInputValue::new(value, caret..caret));
    }
    let parameters = Parameters::current();
    let layout = remember(|| None::<TextFieldLayout>);
    let lit = remember(|| None::<Range<usize>>);
    let ink = Ditto::ink();
    let links = match &parameters {
        None => draw,
        Some(parameters) => VisualTransformation::from(Links {
            names: parameters.names.clone(),
            color: Ditto::colors().primary,
            lit: lit.get(),
            under: draw,
        }),
    };
    // The press that enters it chooses all as it ends: the text's own caret comes down before that.
    let entering = remember(|| false);
    let named = parameters.clone();
    let name_at = move |at: PxPosition| {
        let drawn = layout.get()?;
        let parameters = named.as_ref()?;
        if at.x > drawn.line_right(0) && drawn.line_count() == 1 {
            return None;
        }
        let letter = drawn.offset_for_position(at);
        names_in(&typing.text(), &parameters.names)
            .into_iter()
            .find(|name| (name.start..=name.end).contains(&letter))
    };

    let (keyed, pointed) = (parameters.clone(), parameters.clone());
    let mut typed = modifier
        .unwrap_or_default()
        .focus_requester(typing.requester)
        .semantics(SemanticsArgs::labelled(name))
        .on_focus_changed(move |now: FocusState| {
            if now.is_focused() == typing.focused() {
                return;
            }
            typing.focused.set(now.is_focused());
            if now.is_focused() {
                if typing.requester.is_focus_visible() {
                    typing.select(chosen);
                } else {
                    entering.set(chosen_by_press);
                }
            } else {
                if !typing.commit() {
                    typing.revert();
                }
                typing
                    .field
                    .with_mut(|field| *field = TextInputValue::new(&*field.text, 0..0));
            }
        })
        .on_preview_key_event(move |event| {
            if !event.is_key_down() {
                return false;
            }
            let composing = typing.field.with(|field| field.composition.is_some());
            if !composing && on_key.is_some_and(|on_key| on_key.call(event.clone())) {
                return true;
            }
            match event.named() {
                Some(NamedKey::Enter) => {
                    if let Some(parameters) = &keyed
                        && event.is_ctrl_pressed()
                    {
                        let text = typing.text();
                        let caret = typing.field.with(TextInputValue::selection).start;
                        let here = names_in(&text, &parameters.names)
                            .into_iter()
                            .find(|name| (name.start..=name.end).contains(&caret));
                        if let Some(here) = here {
                            parameters.go_to.call(text[here].to_owned());
                            return true;
                        }
                    }
                    if composing
                        || !single_line && !(event.is_ctrl_pressed() || event.is_meta_pressed())
                    {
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
        })
        .pointer_input(parameters.clone(), move |mut scope| {
            let (parameters, name_at) = (pointed.clone(), name_at.clone());
            async move {
                loop {
                    let mut event = scope.await_pointer_event(PointerEventPass::Initial).await;
                    if event.is_cancelled() {
                        return;
                    }
                    let held = event.key_modifiers.control_key() || event.key_modifiers.super_key();
                    let under = event
                        .cursor_position
                        .filter(|_| held && event.is_pointer_inside())
                        .and_then(&name_at);
                    lit.set_if_changed(under.clone());
                    if event.is_press()
                        && let (Some(under), Some(parameters)) = (under, &parameters)
                    {
                        event.consume();
                        parameters.go_to.call(typing.text()[under].to_owned());
                    }
                    if event.is_release() && entering.get() {
                        entering.set(false);
                        // After the text has put its caret down.
                        scope.await_pointer_event(PointerEventPass::Final).await;
                        typing.select(chosen);
                    }
                }
            }
        });
    if lit.with(Option::is_some) {
        typed = typed.hover_cursor_icon(CursorIcon::Pointer);
    }
    basic_text_field(
        typing.field.get(),
        CallbackWith::new(move |now: TextInputValue| {
            let changed = typing.field.with(|field| field.text != now.text);
            typing.field.set(now.clone());
            if changed {
                typing.typed.set(true);
                // Nothing is judged while a letter is still being put together from its parts.
                if now.composition.is_none() {
                    let refused = check.call(now.text.clone());
                    let wrong = refused.filter(|refused| !refused.unfinished);
                    typing.wrong.set(wrong.map(|refused| refused.why));
                    draft.call(Some(now.text));
                }
            }
        }),
    )
    .modifier(typed)
    .enabled(enabled)
    .style(style)
    .color(ink)
    .single_line(single_line)
    .visual_transformation(links)
    .interaction_source_optional(source)
    .cursor_color(Ditto::colors().primary)
    .selection_color(Ditto::colors().primary.with_alpha(0.4))
    .on_text_layout(move |now| layout.set(Some(now)))
    .decoration(move |inner: RenderSlot| {
        let (placeholder, parameters) = (placeholder.clone(), parameters.clone());
        boxed().children(move || {
            if typing.text().is_empty() && !placeholder.is_empty() {
                text(placeholder.clone())
                    .style(style)
                    .color(Ditto::colors().on_surface_variant);
            }
            inner.render();
            if let Some(parameters) = parameters.clone()
                && typing.focused()
            {
                go_to(typing, layout.get(), parameters);
            }
        });
    });
    launch(typing.focused(), async move {
        if !typing.focused() {
            lit.set_if_changed(None);
        }
    });
}

/// The small pill right above a parameter's name that is chosen: goes to where it is set.
fn go_to(typing: Typing, layout: Option<TextFieldLayout>, parameters: Parameters) {
    let chosen = typing.field.with(TextInputValue::selection);
    let Some(layout) = layout.filter(|layout| !chosen.is_empty() && chosen.end <= layout.len())
    else {
        return;
    };
    let name = typing.text()[chosen.clone()].to_owned();
    if !parameters.names.contains(&name) {
        return;
    }
    let bounds = layout.bounding_box(chosen.start);
    let last = name.chars().next_back().map_or(0, char::len_utf8);
    let end = layout.bounding_box(chosen.end - last);
    let at = PxRect::new(
        bounds.x,
        bounds.y,
        end.x + end.width - bounds.x,
        end.y + end.height - bounds.y,
    );
    popup(AboveName(at, Dp(10.0).into()))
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

/// A gap above a name, which stands this far into the text it is called in.
#[derive(Clone, Copy, PartialEq)]
struct AboveName(PxRect, Px);

impl PopupPositionProvider for AboveName {
    fn calculate_position(
        &self,
        anchor_bounds: PxRect,
        window_size: PxSize,
        popup_content_size: PxSize,
    ) -> PxPosition {
        let at = PxPosition::new(anchor_bounds.x, anchor_bounds.y);
        Beside::new(Side::Above, Along::Middle, self.1).calculate_position(
            self.0.translate(at),
            window_size,
            popup_content_size,
        )
    }
}

/// Draws `names` as links over what `under` draws, the `lit` one brighter.
#[derive(PartialEq)]
struct Links {
    names: std::collections::BTreeSet<String>,
    color: Color,
    lit: Option<Range<usize>>,
    under: VisualTransformation,
}

impl TextTransformation for Links {
    fn filter(&self, text: &str) -> DisplayTransformText {
        let drawn = self.under.filter(text);
        let mut spans = drawn.spans().to_vec();
        for range in names_in(text, &self.names) {
            let lit = self.lit.as_ref() == Some(&range);
            let from = drawn.original_to_transformed(range.start);
            let to = drawn.original_to_transformed(range.end);
            let style = TextSpanStyle {
                color: Some(self.color),
                underline: true,
                background: lit.then(|| self.color.with_alpha(0.18)),
                ..TextSpanStyle::default()
            };
            spans.push(TextSpan::new(from..to, style));
        }
        drawn.with_spans(spans)
    }
}

/// A value with its unit right behind it, dimmed and a touch smaller: `suffix` cannot be reached; one written in the
/// text is dimmed there.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct UnitDrawn {
    pub suffix: String,
    pub quiet: Color,
    pub size: Dp,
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

impl TextTransformation for UnitDrawn {
    fn filter(&self, text: &str) -> DisplayTransformText {
        let quiet = |unit: &str| TextSpanStyle {
            color: Some(self.quiet),
            font_size: unit.starts_with(char::is_alphabetic).then_some(self.size),
            ..TextSpanStyle::default()
        };
        let mut out = Vec::new();
        if self.written {
            for unit in units_in(text) {
                out.push(TextSpan::new(unit.clone(), quiet(&text[unit])));
            }
        }
        if self.suffix.is_empty() || text.is_empty() {
            return DisplayTransformText::identity(text.to_owned()).with_spans(out);
        }
        // A narrow gap before a word; °, % and × stand against the number.
        if self.suffix.starts_with(char::is_alphabetic) {
            let last = text.char_indices().next_back().map_or(0, |(at, _)| at);
            let gap = TextSpanStyle {
                letter_spacing: Some(self.size * 0.13),
                ..TextSpanStyle::default()
            };
            out.push(TextSpan::new(last..text.len(), gap));
        }
        let whole = format!("{text}{}", self.suffix);
        out.push(TextSpan::new(text.len()..whole.len(), quiet(&self.suffix)));
        DisplayTransformText::from_mapping(text, whole, |at| at).with_spans(out)
    }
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
