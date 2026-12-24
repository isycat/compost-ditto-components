//! Whether a program opens its kinds of file.

use crate::{ButtonKind, NoticeAction, Tone, check_row, kit::*, notice_bar};

/// # file_types_bar
///
/// Offers once, as a program starts, to open its kinds of file with it.
///
/// It is the notice every other message is, with no cross, since it is answered. What failed stands in place of the
/// question.
///
/// ## Parameters
///
/// - `program` — its name.
/// - `types` — how its kinds are said together: “.dittocad, .step and .stp”.
/// - `on_decline` — not now, or Close after a failure; takes whether it shall never ask again.
/// - `on_accept` — yes; takes the same.
/// - `modifier` — layout around it.
/// - `failure` — what went wrong.
/// - `working` — whether it is being done.
/// - `question` — in place of the usual one, as where a program asks to be listed among those that open the files.
/// - `answer` — the yes to that.
#[compost]
pub fn file_types_bar(
    #[prop(into)] program: String,
    #[prop(into)] types: String,
    on_decline: CallbackWith<bool>,
    on_accept: CallbackWith<bool>,
    modifier: Option<Modifier>,
    #[prop(into)] failure: Option<String>,
    working: Option<bool>,
    #[prop(into)] question: Option<String>,
    #[prop(into)] answer: Option<String>,
) {
    let never = remember(|| false);
    let words = Ditto::words();
    let modifier = modifier.unwrap_or_default();
    let working = working.unwrap_or(false);
    if let Some(failure) = failure {
        let close = NoticeAction::new(words.close(), move || on_decline.call(never.get()))
            .kind(ButtonKind::Plain);
        notice_bar(failure)
            .modifier(modifier)
            .tone(Tone::Failed)
            .actions(vec![close]);
        return;
    }
    let question = question.unwrap_or_else(|| words.open_types(&program, &types));
    let answer = answer.unwrap_or_else(|| words.open_them_with(&program));
    let says = move |takes: CallbackWith<bool>| {
        move || {
            if !working {
                takes.call(never.get());
            }
        }
    };
    notice_bar(question)
        .modifier(modifier)
        .icon(DittoIcons::FOLDER_OPEN)
        .aside(move || {
            check_row(Ditto::words().dont_ask_again(), never.get(), move |now| {
                never.set(now)
            })
            .enabled(!working);
        })
        .actions(vec![
            NoticeAction::new(words.not_now(), says(on_decline)).kind(ButtonKind::Plain),
            NoticeAction::new(answer, says(on_accept)).kind(ButtonKind::Main),
        ]);
}
