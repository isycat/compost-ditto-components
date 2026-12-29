//! Text being typed, as every kind of field types it.

use std::{ops::Range, time::Duration};

use compost_components::md3::{
    self,
    text::{TextOverflow, TextSpan, TextSpanStyle},
    text_input::{
        DisplayTransformText, TextFieldLayout, TextInputValue, TextTransformation,
        VisualTransformation, basic_text_field,
    },
};
use compost_ui::{
    FocusState, PointerEventPass, Px, PxPosition, PxRect, PxSize,
    modifier::{CursorModifierExt as _, FocusModifierExt as _},
    popup::PopupPositionProvider,
    provide_context, use_context,
    winit::window::{CursorIcon, ImePurpose},
};

use crate::{
    Along, Side, Suggestion, Suggestions, floating_content,
    kit::*,
    layers::layer,
    parameters::{NamedIn, Parameters, around},
    place::Beside,
    platform,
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

/// Takes the keyboard as a field in it lets go of it by a key, where that would else go to nothing. It holds for fields of
/// the same window, not for those of a popup over it, which [`layer`] sees to.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct KeysBack(pub Option<FocusRequester>);

/// One value being typed: its text, and what every kind of field does alike with it. Enter keeps it, and in a value's
/// field leaves; Tab and leaving keep it, Escape puts the old one back and, pressed again, leaves. A value set from outside
/// waits while typing.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Typing {
    pub field: State<TextInputValue>,
    focused: State<bool>,
    typed: State<bool>,
    wrong: State<Option<String>>,
    /// Whether the text field itself stands, for one that rests as its text until the keyboard comes.
    engaged: State<bool>,
    given: State<String>,
    check: State<CallbackWith<String, Option<Refusal>>>,
    keep: State<CallbackWith<String>>,
    draft: State<CallbackWith<Option<String>>>,
    pub requester: FocusRequester,
    back: Option<FocusRequester>,
}

impl Typing {
    pub(crate) fn remember() -> Self {
        Self {
            field: remember(TextInputValue::default),
            focused: remember(|| false),
            typed: remember(|| false),
            wrong: remember(|| None),
            engaged: remember(|| false),
            given: remember(String::new),
            check: remember(CallbackWith::default_value),
            keep: remember(CallbackWith::default_value),
            draft: remember(CallbackWith::default_value),
            requester: remember(FocusRequester::new).get(),
            back: use_context::<KeysBack>().and_then(|back| back.get().0),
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
    /// What it has now is not the person's: there is nothing for Escape to put back.
    pub(crate) fn untyped(self) {
        self.typed.set_if_changed(false);
    }

    pub(crate) fn wrong(self) -> Option<String> {
        self.wrong.get()
    }

    pub(crate) fn engaged(self) -> bool {
        self.engaged.get()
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
        // What is shown now is what was typed: a program that then says another value, the one before too, is heard.
        self.given.set(self.text());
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

    /// Leaves by a key: the keyboard goes to what is around the field.
    pub(crate) fn give_back(self) {
        self.leave();
        if let Some(back) = self.back {
            back.request_focus();
        }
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

/// What a program puts on every text that is typed in.
#[derive(Clone, PartialEq)]
struct TypedIn(Modifier);

/// Puts `modifier` on every text that is typed in within `content`, whatever part it is in, as to keep some keys from its
/// surroundings while one has the keyboard. It lies outside the text's own modifiers.
pub fn with_typed_in<R>(modifier: Modifier, content: impl FnOnce() -> R) -> R {
    provide_context(TypedIn(modifier), content)
}

/// What the surroundings put on every text that is typed in.
pub(crate) fn typed_in() -> Modifier {
    use_context::<TypedIn>().map_or_else(Modifier::new, |typed_in| typed_in.get().0)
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
    /// What of a text is chosen as it is entered, or set anew from outside, in place of `chosen`.
    selection: Option<CallbackWith<String, Range<usize>>>,
    /// Everything is chosen by a press too, as a number's is; a second press puts the caret down.
    chosen_by_press: Option<bool>,
    single_line: Option<bool>,
    /// Kept at each letter: there is then nothing to put back, and a value set from outside takes the place of what is
    /// typed.
    live: Option<bool>,
    /// Drawn as its text until the keyboard comes, for one a press does not enter by itself: so a panel of many costs
    /// little.
    rests: Option<bool>,
    /// Hears a space typed, for a text that has none: the key is then its surroundings' to use. However it is typed, as a
    /// key or from a phone's keyboard.
    on_space: Option<Callback>,
    /// Escape, with nothing typed, in place of leaving: false where it is still to be heard outside.
    on_escape: Option<CallbackWith<(), bool>>,
    /// Kept from screen readers, as a password is.
    secret: Option<bool>,
    /// What is typed, for the keyboard of a phone.
    purpose: Option<ImePurpose>,
    #[prop(into)] draw: Option<VisualTransformation>,
    /// Enter that keeps the value gives up the keyboard too, as in every value's field; one that is refused stays.
    leaves: Option<bool>,
    /// Enter in one line, once kept: true where it was used, so nothing outside hears it, and where the keyboard then goes
    /// is its own to say.
    on_enter: Option<CallbackWith<(), bool>>,
    on_key: Option<CallbackWith<KeyEvent, bool>>,
    source: Option<State<InteractionState>>,
    on_layout: Option<CallbackWith<TextFieldLayout>>,
) {
    let placeholder = placeholder.unwrap_or_default();
    let enabled = enabled.unwrap_or(true);
    let style = style.unwrap_or_else(Ditto::field_text);
    let chosen = chosen.unwrap_or_default();
    let chosen_by_press = chosen_by_press.unwrap_or(false);
    let single_line = single_line.unwrap_or(true);
    let live = live.unwrap_or(false);
    let rests = rests.unwrap_or(false);
    let leaves = leaves.unwrap_or(false);
    let draw = draw.unwrap_or_default();
    let draft = on_draft.unwrap_or_else(CallbackWith::default_value);
    let check = check.unwrap_or_else(CallbackWith::default_value);
    typing.check.set_if_changed(check);
    typing.keep.set_if_changed(keep);
    typing.draft.set_if_changed(draft);
    if !(typing.focused() && typing.typed()) && typing.given.with(|given| *given != value) {
        typing.given.set(value.clone());
        // What a live field kept comes back as its value: its caret stays where the typing left it.
        if typing.text() != value {
            let chosen = match selection.filter(|_| typing.focused()) {
                Some(selection) => selection.call(value.clone()),
                None if typing.focused() => value.len()..value.len(),
                None => 0..0,
            };
            typing.field.set(TextInputValue::new(value.clone(), chosen));
        }
    }
    let parameters = Parameters::current();
    let ink = Ditto::ink();
    // A name in it is a link to be pressed, which only the text field itself has.
    let linked = rests
        && parameters
            .as_ref()
            .is_some_and(|parameters| !parameters.find(&value).is_empty());
    if rests && !linked && !typing.engaged() {
        resting_text(typing, name, draw, style, placeholder, enabled)
            .modifier(modifier.unwrap_or_default());
        return;
    }
    launch((), async move {
        if rests && typing.engaged() {
            typing.requester.request_focus();
        }
    });
    let layout = remember(|| None::<TextFieldLayout>);
    let lit = remember(|| None::<NamedIn>);
    let links = match &parameters {
        None => draw,
        Some(parameters) => VisualTransformation::from(Links {
            parameters: parameters.clone(),
            color: Ditto::colors().primary,
            lit: lit.get().map(|named| named.range),
            under: draw,
        }),
    };
    // The press that enters it chooses all as it ends: the text's own caret comes down before that.
    let entering = remember(|| false);
    let pressing = remember(|| false);
    let enter = move || match selection {
        Some(selection) => {
            let text = typing.text();
            let chosen = selection.call(text.clone());
            typing.field.set(TextInputValue::new(text, chosen));
        }
        None => typing.select(chosen),
    };
    let named = parameters.clone();
    let name_at = move |at: PxPosition| {
        let drawn = layout.get()?;
        let parameters = named.as_ref()?;
        if at.x > drawn.line_right(0) && drawn.line_count() == 1 {
            return None;
        }
        let letter = drawn.offset_for_position(at);
        around(parameters.find(&typing.text()), letter)
    };
    // Enter: true where it was used, as it is by a value that is refused.
    let entered = move || {
        // With nothing to keep, Enter is the dialog's or the tool's.
        let had = typing.typed();
        if !typing.commit() {
            return true;
        }
        let used = on_enter.is_some_and(|on_enter| on_enter.call(()));
        // A live value is kept as it is typed, but stands in red while it is refused.
        if leaves && !used && typing.focused() && typing.wrong().is_none() {
            typing.give_back();
        }
        used || had
    };

    let (keyed, pointed) = (parameters.clone(), parameters.clone());
    let mut typed = typed_in()
        .then(modifier.unwrap_or_default())
        .focus_requester(typing.requester)
        .semantics(SemanticsArgs::labelled(name))
        .on_focus_changed(move |now: FocusState| {
            if now.is_focused() == typing.focused() {
                return;
            }
            typing.focused.set(now.is_focused());
            if now.is_focused() {
                if rests {
                    typing.engaged.set(true);
                }
                if !pressing.get() || typing.requester.is_focus_visible() {
                    enter();
                } else {
                    entering.set(chosen_by_press);
                }
            } else {
                if rests {
                    typing.engaged.set(false);
                }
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
                        if let Some(here) = around(parameters.find(&text), caret) {
                            parameters.go_to.call(here.name);
                            return true;
                        }
                    }
                    if composing
                        || !single_line && !(event.is_ctrl_pressed() || event.is_meta_pressed())
                    {
                        return false;
                    }
                    entered()
                }
                Some(NamedKey::Escape) => {
                    if typing.typed() && single_line {
                        typing.revert();
                    } else if let Some(on_escape) = on_escape {
                        return on_escape.call(());
                    } else {
                        typing.give_back();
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
                    if event.is_press() && event.is_pointer_inside() {
                        pressing.set_if_changed(true);
                    }
                    if event.is_release() {
                        pressing.set_if_changed(false);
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
                        parameters.go_to.call(under.name);
                    }
                    if event.is_release() && entering.get() {
                        entering.set(false);
                        // After the text has put its caret down.
                        scope.await_pointer_event(PointerEventPass::Final).await;
                        enter();
                    }
                }
            }
        });
    if lit.with(Option::is_some) {
        typed = typed.hover_cursor_icon(CursorIcon::Pointer);
    }
    // Done on a phone's or a browser's keyboard is Enter, though no key is pressed. Elsewhere the text field would take the
    // key itself for it, which is then no longer the dialog's.
    let done = (single_line && platform::types_on_screen()).then(|| {
        Callback::new(move || {
            entered();
        })
    });
    basic_text_field(
        typing.field.get(),
        CallbackWith::new(move |now: TextInputValue| {
            let changed = typing.field.with(|field| field.text != now.text);
            if let Some(on_space) = on_space
                && now.text.contains(' ')
                && !typing.field.with(|field| field.text.contains(' '))
            {
                on_space.call();
                return;
            }
            typing.field.set(now.clone());
            if changed {
                typing.typed.set(!live);
                if live {
                    keep.call(now.text.clone());
                }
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
    .secure(secret.unwrap_or(false))
    .ime_purpose_optional(purpose)
    .on_text_layout(move |now| {
        layout.set(Some(now));
        if let Some(on_layout) = on_layout {
            on_layout.call(now);
        }
    })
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
    })
    .on_done_optional(done);
    launch(typing.focused(), async move {
        if !typing.focused() {
            lit.set_if_changed(None);
        }
    });
}

/// A field's text while the keyboard is elsewhere: takes it as the text field would, by Tab or [`Typing::requester`],
/// which then stands in its place.
#[compost]
fn resting_text(
    typing: Typing,
    name: String,
    draw: VisualTransformation,
    style: TextStyle,
    placeholder: String,
    enabled: bool,
    modifier: Option<Modifier>,
) {
    let words = typing.text();
    let ink = if words.is_empty() {
        Ditto::colors().on_surface_variant
    } else {
        Ditto::ink()
    };
    let drawn = if words.is_empty() && !placeholder.is_empty() {
        md3::text::text(placeholder)
    } else {
        let drawn = draw.filter(&words);
        md3::text::text(drawn.text()).spans(drawn.spans().to_vec())
    };
    drawn
        .modifier(engages(modifier.unwrap_or_default(), typing, name, enabled))
        .style(style)
        .color(ink)
        .overflow(TextOverflow::Ellipsis)
        .single_line(true);
}

/// Takes the keyboard for the text field of `typing`, which then stands.
pub(crate) fn engages(modifier: Modifier, typing: Typing, name: String, enabled: bool) -> Modifier {
    let taking =
        modifier
            .focus_requester(typing.requester)
            .on_focus_changed(move |now: FocusState| {
                if now.is_focused() {
                    typing.engaged.set(true);
                }
            });
    let taking = if enabled { taking.focusable() } else { taking };
    taking.semantics(SemanticsArgs::labelled(name))
}

/// The small pill right above a parameter's name that is chosen: goes to where it is set.
fn go_to(typing: Typing, layout: Option<TextFieldLayout>, parameters: Parameters) {
    let chosen = typing.field.with(TextInputValue::selection);
    let Some(layout) = layout.filter(|layout| !chosen.is_empty() && chosen.end <= layout.len())
    else {
        return;
    };
    let found = parameters.find(&typing.text());
    let Some(NamedIn { name, .. }) = found.into_iter().find(|named| named.range == chosen) else {
        return;
    };
    let bounds = layout.bounding_box(chosen.start);
    let last = typing.text()[chosen.clone()]
        .chars()
        .next_back()
        .map_or(0, char::len_utf8);
    let end = layout.bounding_box(chosen.end - last);
    let at = PxRect::new(
        bounds.x,
        bounds.y,
        end.x + end.width - bounds.x,
        end.y + end.height - bounds.y,
    );
    layer(AboveName(at, Dp(10.0).into()), move || {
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

/// Draws the names of `parameters` as links over what `under` draws, the `lit` one brighter.
#[derive(PartialEq)]
struct Links {
    parameters: Parameters,
    color: Color,
    lit: Option<Range<usize>>,
    under: VisualTransformation,
}

impl TextTransformation for Links {
    fn filter(&self, text: &str) -> DisplayTransformText {
        let drawn = self.under.filter(text);
        let mut spans = drawn.spans().to_vec();
        for NamedIn { range, .. } in self.parameters.find(text) {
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
pub(crate) fn units_in(text: &str) -> Vec<Range<usize>> {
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
