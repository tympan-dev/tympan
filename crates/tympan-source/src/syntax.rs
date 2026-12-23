//! TOML: the nesting bound, then the tree and its syntax errors.

use toml::Spanned;
use toml::de::DeTable;
use toml_parser::Source;
use toml_parser::lexer::TokenKind;
use tympan_model::diag::Code;
use tympan_model::span::Span;

use crate::sink::{Sink, quote};

/// The most brackets and braces open at once. A figure needs four.
const MAX_OPEN: usize = 16;
/// The most dots between two of `[ ] { } , =` or line ends: the length of a dotted key.
const MAX_DOTS: usize = 8;

/// Where the text nests deeper than the bounds. The tree is built, walked and dropped by
/// recursion, so this runs first, over the lexer's tokens.
fn too_deep(text: &str) -> Option<Span> {
    let mut open: Vec<TokenKind> = Vec::new();
    let mut dots = 0usize;
    for token in Source::new(text).lex() {
        let span = Span::new(token.span().start(), token.span().end());
        match token.kind() {
            opener @ (TokenKind::LeftSquareBracket | TokenKind::LeftCurlyBracket) => {
                open.push(opener);
                dots = 0;
            }
            // A stray closer must not lower the count, or it would hide nesting.
            TokenKind::RightSquareBracket => {
                open.pop_if(|t| *t == TokenKind::LeftSquareBracket);
                dots = 0;
            }
            TokenKind::RightCurlyBracket => {
                open.pop_if(|t| *t == TokenKind::LeftCurlyBracket);
                dots = 0;
            }
            TokenKind::Comma | TokenKind::Equals | TokenKind::Newline => dots = 0,
            TokenKind::Dot => dots = dots.saturating_add(1),
            TokenKind::Whitespace
            | TokenKind::Comment
            | TokenKind::LiteralString
            | TokenKind::BasicString
            | TokenKind::MlLiteralString
            | TokenKind::MlBasicString
            | TokenKind::Atom
            | TokenKind::Eof => {}
        }
        if open.len() > MAX_OPEN || dots > MAX_DOTS {
            return Some(span);
        }
    }
    None
}

/// The id of a `[box.<id>]` header whose key is at `at`, else `None`.
fn box_header<'a>(text: &'a str, at: &std::ops::Range<usize>) -> Option<&'a str> {
    let before = text.get(..at.start)?;
    let line = before.get(before.rfind('\n').map_or(0, |i| i.saturating_add(1))..)?;
    let head = line.trim_start().strip_prefix('[')?.trim_start();
    let dot = head.strip_prefix("box")?.trim_start().strip_prefix('.')?;
    let id = text.get(at.clone())?;
    (dot.trim_start().is_empty()).then_some(id)
}

/// The tree of the file. `None` when it is not TOML: the errors are then all in the sink. A
/// second `[box.<id>]` is reported as a duplicate id and reading goes on.
pub(crate) fn read<'a>(sink: &mut Sink, text: &'a str) -> Option<Spanned<DeTable<'a>>> {
    if let Some(span) = too_deep(text) {
        sink.error(Code::S016, None, None, span, || {
            format!(
                "The file nests too deeply here: at most {MAX_OPEN} brackets and braces may be \
                 open and a key may have at most {MAX_DOTS} dots. A figure needs no nested \
                 tables."
            )
        });
        return None;
    }
    let (root, errors) = DeTable::parse_recoverable(text);
    let mut broken = false;
    // Where each second header starts and its section ends: what is "duplicate" in there is a
    // consequence of the header.
    let mut repeated: Vec<std::ops::Range<usize>> = Vec::new();
    for error in errors {
        let at = error.span().unwrap_or(0..0);
        let duplicate = error.message() == "duplicate key";
        if duplicate && let Some(id) = box_header(text, &at) {
            let span = Span::new(at.start, at.end);
            let path = format!("box.{id}");
            sink.error(Code::S006, Some(id), Some(&path), span, || {
                format!(
                    "Box {} is declared twice; give this box another id or merge the two tables.",
                    quote(id)
                )
            });
            let rest = text.get(at.end..).unwrap_or_default();
            let end = rest
                .find("\n[")
                .map_or(text.len(), |i| at.end.saturating_add(i));
            repeated.push(at.start..end);
            continue;
        }
        // Errors come in source order, so only the latest section can hold this one.
        if duplicate && repeated.last().is_some_and(|r| r.contains(&at.start)) {
            continue;
        }
        broken = true;
        let span = Span::new(at.start, at.end);
        sink.error(Code::S002, None, None, span, || {
            let what = text.get(at.clone()).filter(|_| duplicate).map(quote);
            match what {
                Some(key) => format!("TOML: the key {key} is set twice in one table."),
                None => format!("TOML syntax: {}.", error.message()),
            }
        });
    }
    (!broken).then_some(root)
}
