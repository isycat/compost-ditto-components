//! Code to be edited.

use std::ops::Range;

use compost_components::{
    boxed::box_with_constraints,
    canvas::{DrawScope, draw_behind},
    md3::{
        modifier::ModifierExt as _,
        scrollable::remember_scroll_state,
        text::{TextAlign, TextSpan, TextSpanStyle},
        text_input::{
            DisplayTransformText, TextFieldLayout, TextInputValue, TextTransformation,
            basic_text_field,
        },
    },
};
use compost_foundation::pointer_gestures::{TapGesture, TapGestureConfig, detect_tap_gestures};
use compost_ui::{Constraint, modifier::FocusModifierExt as _};

use crate::{
    DittoColors,
    frame::{Ring, field_frame},
    kit::*,
    scrollbar,
};

/// What a piece of code is, which is what colours it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Syntax {
    /// A word of the language.
    Keyword,
    /// The name of a function where it is made.
    Declaration,
    /// A function called.
    Function,
    /// What belongs to no one thing.
    Static,
    /// A part of a thing.
    Field,
    /// A name of a function's own.
    Local,
    /// What a function is given.
    Parameter,
    /// What is said of a thing.
    Annotation,
    /// A kind of thing.
    Type,
    /// Text.
    String,
    /// A number.
    Number,
    /// Words for who reads it.
    Comment,
}

impl Syntax {
    fn style(self, colors: &DittoColors) -> TextSpanStyle {
        let color = match self {
            Self::Keyword => colors.syntax_keyword,
            Self::Declaration => colors.syntax_declaration,
            Self::Function => colors.syntax_function,
            Self::Static => colors.syntax_static,
            Self::Field => colors.syntax_field,
            Self::Local => colors.syntax_local,
            Self::Parameter => colors.syntax_parameter,
            Self::Annotation => colors.syntax_annotation,
            Self::Type => colors.syntax_type,
            Self::String => colors.syntax_string,
            Self::Number => colors.syntax_number,
            Self::Comment => colors.syntax_comment,
        };
        TextSpanStyle {
            font_weight: (self == Self::Keyword).then_some(crate::theme::BOLD),
            italic: matches!(self, Self::Static | Self::Comment),
            ..TextSpanStyle::color(color)
        }
    }
}

/// The letters of a text at `range`, in bytes, are `syntax`. What no span covers is plain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodeSpan {
    /// Which letters.
    pub range: Range<usize>,
    /// What they are.
    pub syntax: Syntax,
}

impl CodeSpan {
    /// The letters at `range` are `syntax`.
    pub fn new(range: Range<usize>, syntax: Syntax) -> Self {
        Self { range, syntax }
    }
}

/// # code_editor
///
/// Code to be edited: its lines numbered and never wrapped. It is as high as the place gives it and scrolls both ways,
/// with a bar; where the place sets no height it is as high as its lines. A tab is four spaces, typed or pasted, and
/// Escape leaves.
///
/// ## Parameters
///
/// - `code` — the text.
/// - `on_code` — hears each letter.
/// - `name` — what it is called, for who cannot see its label.
/// - `modifier` — layout around it.
/// - `enabled` — whether it can be changed.
/// - `syntax` — finds the colours in it, as [`rust_syntax`](crate::rust_syntax) does.
#[compost]
pub fn code_editor(
    #[prop(into)] code: String,
    on_code: CallbackWith<String>,
    #[prop(into)] name: String,
    modifier: Option<Modifier>,
    enabled: Option<bool>,
    syntax: Option<fn(&str) -> Vec<CodeSpan>>,
) {
    let enabled = enabled.unwrap_or(true);
    let syntax = syntax.unwrap_or(|_| Vec::new());
    let given = code.replace('\t', TAB);
    let field = remember(|| TextInputValue::new(given.clone(), 0..0));
    // Set from outside: the caret stays as near as it can.
    if field.with(|field| field.text != given) {
        let caret = field.with(TextInputValue::selection).end.min(given.len());
        let caret = (0..=caret).rev().find(|&at| given.is_char_boundary(at));
        let caret = caret.unwrap_or(0);
        field.set(TextInputValue::new(given, caret..caret));
    }
    let source = remember(InteractionState::new);
    let (pointed, focused) = source.with(|now| (now.is_hovered(), now.is_focused()));
    let keys = remember(FocusRequester::new).get();
    let colors = Ditto::colors();
    let style = TextStyle {
        line_height: Some(Dp(22.0)),
        ..Ditto::types().code
    };
    let layout = remember(|| None::<TextFieldLayout>);
    let down = remember_scroll_state();
    let across = remember_scroll_state();
    let lines = field.with(|field| line_of(&field.text, field.text.len())) + 1;
    let caret_line = focused.then(|| field.with(|now| line_of(&now.text, now.selection().end)));
    let mut stands = modifier.unwrap_or_default();
    if enabled {
        // Beside or under the lines it is the editor all the same.
        stands = stands.pointer_input_once(move |mut scope| async move {
            detect_tap_gestures(&mut scope, TapGestureConfig::default(), |gesture| {
                if matches!(gesture, TapGesture::Tapped(..)) {
                    keys.request_focus();
                }
            })
            .await;
        });
    }
    field_frame(Ring::of(false, focused, pointed), move || {
        let name = name.clone();
        box_with_constraints(move |given: Constraint| {
            let high = given.height.max.map(Dp::from);
            let name = name.clone();
            row()
                .modifier(if high.is_none() {
                    Modifier::new()
                } else {
                    Modifier::new().vertical_scroll(down.controller())
                })
                .item_spacing(Dp(16.0))
                .children(move || {
                    let (numbers, lit) = numbers(lines, caret_line, colors.on_surface);
                    text(numbers)
                        .spans(lit)
                        .modifier(
                            Modifier::new()
                                .padding_symmetric(Dp::ZERO, Dp(12.0))
                                .size_in(Some(Dp(34.0)), None, None, None)
                                .semantics(SemanticsArgs {
                                    hidden: true,
                                    ..SemanticsArgs::default()
                                }),
                        )
                        .style(style)
                        .color(colors.on_surface_variant)
                        .lines(usize::MAX)
                        .align(TextAlign::End);
                    let name = name.clone();
                    box_with_constraints(move |given: Constraint| {
                        let least = given.width.max.map(Dp::from);
                        let lined = draw_behind(Modifier::new(), move |draw: DrawScope| {
                            let at = layout.get().zip(caret_line);
                            let Some((at, line)) = at.filter(|(at, line)| *line < at.line_count())
                            else {
                                return;
                            };
                            let (top, bottom) = (at.line_top(line), at.line_bottom(line));
                            draw.draw_rect(
                                [0.0, top + Dp(12.0).to_pixels_f32()],
                                [draw.width, bottom - top],
                                colors.syntax_line,
                            );
                        });
                        let typed = lined
                            .horizontal_scroll(across.controller())
                            .size_in(least, None, Some(high.unwrap_or(Dp::ZERO)), None)
                            .padding(Padding::new(Dp::ZERO, Dp(12.0), Dp(8.0), Dp(12.0)))
                            .focus_requester(keys)
                            .semantics(SemanticsArgs::labelled(name.clone()))
                            .on_preview_key_event(move |event| {
                                let leaves = event.is_key_down() && event.is(NamedKey::Escape);
                                if leaves {
                                    keys.clear_focus();
                                }
                                leaves
                            });
                        basic_text_field(
                            field.get(),
                            CallbackWith::new(move |now: TextInputValue| {
                                let typed = spaced(now);
                                let changed = field.with(|field| field.text != typed.text);
                                field.set(typed.clone());
                                if changed {
                                    on_code.call(typed.text);
                                }
                            }),
                        )
                        .modifier(typed)
                        .enabled(enabled)
                        .style(style)
                        .color(colors.syntax_text)
                        .visual_transformation(CodeDrawn { colors, syntax })
                        .interaction_source(source)
                        .cursor_color(colors.primary)
                        .selection_color(colors.primary.with_alpha(0.4))
                        .on_text_layout(move |now| layout.set(Some(now)));
                    })
                    .modifier(Modifier::new().weight(1.0));
                });
        })
        .modifier(Modifier::new().weight(1.0));
        // A code's bar is always there, as a place in it is looked for by it.
        box_with_constraints(move |given: Constraint| {
            if given.height.max.is_some() {
                scrollbar(down)
                    .modifier(Modifier::new().padding_symmetric(Dp::ZERO, Dp(2.0)))
                    .always(true);
            }
        });
    })
    .modifier(stands)
    .enabled(enabled)
    .height(Dp::ZERO)
    .lines(true)
    .gap(Dp::ZERO)
    .ground(colors.syntax_ground)
    .side(Dp(8.0))
    .end(Dp(2.0));
}

const TAB: &str = "    ";

/// Which line `at` lies in, from 0.
fn line_of(text: &str, at: usize) -> usize {
    text[..at].matches('\n').count()
}

/// The numbers of the lines, that of the caret's in `lit`.
fn numbers(lines: usize, caret: Option<usize>, lit: Color) -> (String, Vec<TextSpan>) {
    let mut words = String::new();
    let mut spans = Vec::new();
    for line in 0..lines {
        if line > 0 {
            words.push('\n');
        }
        let from = words.len();
        words += &(line + 1).to_string();
        if Some(line) == caret {
            spans.push(TextSpan::new(from..words.len(), TextSpanStyle::color(lit)));
        }
    }
    (words, spans)
}

/// With its tabs as spaces, the caret where it was among the letters.
fn spaced(value: TextInputValue) -> TextInputValue {
    if !value.text.contains('\t') {
        return value;
    }
    let moved = |at: usize| at + (TAB.len() - 1) * value.text[..at].matches('\t').count();
    let chosen = value.selection();
    TextInputValue::new(
        value.text.replace('\t', TAB),
        moved(chosen.start)..moved(chosen.end),
    )
}

/// Draws code in the colours of what `syntax` finds in it.
#[derive(Clone, Copy)]
struct CodeDrawn {
    colors: DittoColors,
    syntax: fn(&str) -> Vec<CodeSpan>,
}

impl PartialEq for CodeDrawn {
    fn eq(&self, other: &Self) -> bool {
        self.colors == other.colors && std::ptr::fn_addr_eq(self.syntax, other.syntax)
    }
}

impl TextTransformation for CodeDrawn {
    fn filter(&self, text: &str) -> DisplayTransformText {
        let spans = (self.syntax)(text)
            .into_iter()
            .map(|span| TextSpan::new(span.range, span.syntax.style(&self.colors)))
            .collect::<Vec<_>>();
        DisplayTransformText::identity(text.to_owned()).with_spans(spans)
    }
}
