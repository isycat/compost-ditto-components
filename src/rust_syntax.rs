//! Rust in the colours of a [`code_editor`](crate::code_editor).

use std::collections::HashSet;

use crate::{CodeSpan, Syntax};

const KEYWORDS: [&str; 38] = [
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub",
    "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true", "type",
    "unsafe", "use", "where", "while",
];

fn in_word(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_'
}

/// Rust's [`Syntax`], for a [`code_editor`](crate::code_editor): well enough to read it by, from the words alone and
/// whatever state `code` is in while it is typed. What it means is the compiler's to say, so types are plain, as the
/// names they are.
pub fn rust_syntax(code: &str) -> Vec<CodeSpan> {
    let mut spans = Vec::new();
    let mut parameters = HashSet::new();
    let mut locals = HashSet::new();
    let mut before = "";
    // Between `fn name` and its body, a name before a colon is a parameter.
    let mut signature = false;
    let mut at = 0;
    let letter_at = |at: usize| code.get(at..).and_then(|rest| rest.chars().next());
    let after = |at: usize| at + letter_at(at).map_or(1, char::len_utf8);
    // Where the text quoted from `from` by `quote` ends, or the text does.
    let quoted = |from: usize, quote: char, in_line: bool| {
        let mut end = from;
        while let Some(letter) = letter_at(end) {
            if letter == quote || in_line && letter == '\n' {
                break;
            }
            end = after(end);
            if letter == '\\' {
                end = after(end);
            }
        }
        if letter_at(end) == Some('\n') {
            end
        } else {
            after(end).min(code.len())
        }
    };
    let word_end = |from: usize| {
        let mut end = from;
        while letter_at(end).is_some_and(in_word) {
            end = after(end);
        }
        end
    };
    while let Some(letter) = letter_at(at) {
        let from = at;
        let next = letter_at(after(at));
        if letter.is_whitespace() {
            at = after(at);
            continue;
        }
        let syntax = match letter {
            '/' if next == Some('/') => {
                at = code[at..].find('\n').map_or(code.len(), |end| at + end);
                Some(Syntax::Comment)
            }
            '/' if next == Some('*') => {
                at = (code[at + 2..].find("*/")).map_or(code.len(), |end| at + 2 + end + 2);
                Some(Syntax::Comment)
            }
            '"' => {
                at = quoted(at + 1, '"', false);
                Some(Syntax::String)
            }
            // One letter between quotes; a quote before a name alone is a lifetime.
            '\'' if next == Some('\\') || letter_at(after(at + 1)) == Some('\'') => {
                at = quoted(at + 1, '\'', true);
                Some(Syntax::String)
            }
            '#' if matches!(next, Some('[' | '!')) => {
                let mut depth = 0;
                loop {
                    let here = letter_at(at);
                    match here {
                        Some('[') => depth += 1,
                        Some(']') => depth -= 1,
                        _ => {}
                    }
                    at = after(at);
                    let closed = depth == 0 && here == Some(']');
                    if at >= code.len() || letter_at(at) == Some('\n') || closed {
                        break;
                    }
                }
                Some(Syntax::Annotation)
            }
            '0'..='9' => {
                at = word_end(at);
                Some(Syntax::Number)
            }
            _ if in_word(letter) => {
                at = word_end(at);
                let word = &code[from..at];
                let mut follows = code[at..].trim_start().chars();
                let (after, then) = (follows.next(), follows.next());
                if KEYWORDS.contains(&word) {
                    if word == "fn" {
                        signature = true;
                        parameters.clear();
                        locals.clear();
                    }
                    Some(Syntax::Keyword)
                } else if before == "fn" {
                    Some(Syntax::Declaration)
                } else if before == "." {
                    Some(if after == Some('(') {
                        Syntax::Function
                    } else {
                        Syntax::Field
                    })
                } else if signature && after == Some(':') && then != Some(':') {
                    parameters.insert(word);
                    Some(Syntax::Parameter)
                } else if !signature && matches!(before, "let" | "mut") {
                    locals.insert(word);
                    Some(Syntax::Local)
                } else if locals.contains(word) {
                    Some(Syntax::Local)
                } else if parameters.contains(word) {
                    Some(Syntax::Parameter)
                } else if after == Some('(') || after == Some('!') && then != Some('=') {
                    Some(Syntax::Function)
                } else {
                    None
                }
            }
            _ => {
                if matches!(letter, '{' | ';') {
                    signature = false;
                }
                at = after(at);
                None
            }
        };
        before = &code[from..at];
        if let Some(syntax) = syntax {
            spans.push(CodeSpan::new(from..at, syntax));
        }
    }
    spans
}
