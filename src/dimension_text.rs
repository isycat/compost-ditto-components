//! A size written on the view.

use compost_components::md3::text::{TextContent, TextSpan, TextSpanStyle};

use crate::{Measure, kit::*, theme::MEDIUM, written_number};

/// # dimension_text
///
/// A size written on the view while nobody types in it, with no box.
///
/// A press on one with `on_open` turns it into an [`on_model_field`](crate::on_model_field()); one without only informs,
/// and lets presses through. While a constraint waits for its picks give none an `on_open`, and say so with `opens`,
/// which keeps its colour.
///
/// ## Parameters
///
/// - `value` — the size.
/// - `unit` — what it is measured in.
/// - `modifier` — layout around it.
/// - `before` — a Ø or an R before it.
/// - `decimals` — the most digits shown after the point, 2 unless said otherwise.
/// - `on_open` — opens it to type.
/// - `opens` — whether it looks as if it opens, which it does with `on_open` unless said otherwise.
#[compost]
pub fn dimension_text(
    value: f64,
    unit: Option<Measure>,
    modifier: Option<Modifier>,
    #[prop(into)] before: Option<String>,
    decimals: Option<usize>,
    on_open: Option<Callback>,
    opens: Option<bool>,
) {
    let mut number = before.unwrap_or_default();
    if !number.is_empty() {
        number.push(' ');
    }
    number += &written_number(value, decimals.unwrap_or(2));
    // A hair of a space, and the unit a little smaller and fainter.
    let unit = unit.map(|unit| {
        let space = if CLOSE.contains(&unit.symbol()) {
            ""
        } else {
            "\u{200A}"
        };
        format!("{space}{}", unit.symbol())
    });
    let written = move |faint: Color| -> (TextContent, Vec<TextSpan>) {
        let Some(unit) = &unit else {
            return (number.as_str().into(), Vec::new());
        };
        let all = format!("{number}{unit}");
        let small = TextSpanStyle {
            color: Some(faint),
            font_size: Some(Dp(11.0)),
            ..TextSpanStyle::default()
        };
        let span = TextSpan::new(number.len()..all.len(), small);
        (all.into(), vec![span])
    };
    let color = if opens.unwrap_or(on_open.is_some()) {
        Ditto::colors().primary
    } else {
        Ditto::colors().on_surface_variant
    };
    let style = TextStyle {
        font_weight: MEDIUM,
        ..Ditto::types().small
    };
    let edge = TextStyle {
        stroke: Some(Dp(3.0)),
        ..style
    };
    let stands = modifier.unwrap_or_default();
    let stands = match on_open {
        Some(on_open) => pressable(stands, Pressable::new(Shape::RECTANGLE), on_open),
        None => stands,
    };
    boxed().modifier(stands).children(move || {
        let (words, spans) = written(Color::BLACK);
        text(words)
            .spans(spans)
            .modifier(Modifier::new().semantics(SemanticsArgs {
                hidden: true,
                ..SemanticsArgs::default()
            }))
            .style(edge)
            .color(Color::BLACK);
        let (words, spans) = written(color.with_alpha(0.75));
        text(words).spans(spans).style(style).color(color);
    });
}

/// What stands on its number, with nothing between.
const CLOSE: [&str; 3] = ["°", "%", "×"];
