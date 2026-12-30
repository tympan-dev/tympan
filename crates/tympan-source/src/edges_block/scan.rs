//! The pieces of an edge line: comment, attributes, label, operators and endpoints. A quoted
//! string hides what it holds from each.

use tympan_model::diag::Code;
use tympan_model::id::Name;
use tympan_model::span::Located;

use crate::inside::Text;
use crate::sink::{Sink, quote};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Op {
    Arrow,
    Tie,
    Bidi,
    CurveDashed,
}

pub(super) struct Endpoint {
    pub(super) box_name: Located<Name>,
    pub(super) row: Option<Located<String>>,
}

pub(super) fn strip_comment(line: &str) -> &str {
    let mut in_quotes = false;
    let mut escaped = false;
    for (i, ch) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' && in_quotes {
            escaped = true;
            continue;
        }
        if ch == '"' {
            in_quotes = !in_quotes;
        } else if ch == '#' && !in_quotes {
            return &line[..i];
        }
    }
    line
}

pub(super) fn split_attrs(stmt: &str, base: usize) -> (&str, Option<(&str, usize)>) {
    let trimmed = stmt.trim_end();
    if !trimmed.ends_with(']') {
        return (trimmed, None);
    }
    let mut in_quotes = false;
    let mut escaped = false;
    let mut open_pos = None;
    for (i, ch) in trimmed.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' && in_quotes {
            escaped = true;
            continue;
        }
        if ch == '"' {
            in_quotes = !in_quotes;
        } else if ch == '[' && !in_quotes {
            open_pos = Some(i);
        }
    }
    let Some(open) = open_pos else {
        return (trimmed, None);
    };
    let inner = &trimmed[open + 1..trimmed.len() - 1];
    // Distinguish trailing `[key = val, ...]` attributes from `[box_a, box_b]` endpoint lists.
    if !inner.contains('=') {
        return (trimmed, None);
    }
    let before = trimmed[..open].trim_end();
    (before, Some((inner, base.saturating_add(open + 1))))
}

pub(super) fn split_label<'a>(
    sink: &mut Sink,
    text: &Text,
    path: &str,
    stmt: &'a str,
    base: usize,
) -> (&'a str, Option<Located<String>>) {
    let mut in_quotes = false;
    let mut escaped = false;
    let mut colon = None;
    for (i, ch) in stmt.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' && in_quotes {
            escaped = true;
            continue;
        }
        if ch == '"' {
            in_quotes = !in_quotes;
        } else if ch == ':' && !in_quotes {
            colon = Some(i);
            break;
        }
    }
    let Some(pos) = colon else {
        return (stmt, None);
    };
    let before = stmt[..pos].trim_end();
    let raw_after = &stmt[pos + 1..];
    let lead = raw_after.len().saturating_sub(raw_after.trim_start().len());
    let after = raw_after.trim();
    let l_start = base.saturating_add(pos + 1).saturating_add(lead);
    let l_span = text.span(l_start, l_start.saturating_add(after.len()));
    let value = if let Some(inner) = unquote(after) {
        inner
    } else if after.starts_with('"') {
        sink.error(Code::S013, None, Some(path), l_span, || {
            "Unterminated quoted edge label.".to_owned()
        });
        return (before, None);
    } else {
        after.to_owned()
    };
    (before, Some(Located::new(value, l_span, path.to_owned())))
}

pub(super) fn unquote(s: &str) -> Option<String> {
    let inner = s.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => return None,
            }
        } else {
            out.push(ch);
        }
    }
    Some(out)
}

pub(super) fn split_chain(expr: &str, base: usize) -> Vec<(&str, usize, Option<Op>)> {
    let mut out = Vec::new();
    let bytes = expr.as_bytes();
    let mut start = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        let rest = &expr[i..];
        let matched = if rest.starts_with("<->") {
            Some((Op::Bidi, 3))
        } else if rest.starts_with("->") {
            Some((Op::Arrow, 2))
        } else if rest.starts_with("~>") {
            Some((Op::CurveDashed, 2))
        } else if rest.starts_with("--")
            && (i == 0 || bytes[i - 1].is_ascii_whitespace())
            && bytes.get(i + 2).is_none_or(u8::is_ascii_whitespace)
        {
            Some((Op::Tie, 2))
        } else {
            None
        };
        if let Some((op, len)) = matched {
            out.push((&expr[start..i], base.saturating_add(start), Some(op)));
            i = i.saturating_add(len);
            start = i;
        } else {
            i = i.saturating_add(1);
        }
    }
    if start < expr.len() || !out.is_empty() {
        out.push((&expr[start..], base.saturating_add(start), None));
    }
    out
}

pub(super) fn endpoints(
    sink: &mut Sink,
    text: &Text,
    path: &str,
    raw: &str,
    base: usize,
) -> Vec<Endpoint> {
    let lead_ws = raw.len().saturating_sub(raw.trim_start().len());
    let trimmed_raw = raw.trim();
    let (inner, inner_base) = if let Some(s) = trimmed_raw
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
    {
        (s, base.saturating_add(lead_ws).saturating_add(1))
    } else {
        (trimmed_raw, base.saturating_add(lead_ws))
    };
    let mut out = Vec::new();
    let mut pos = 0usize;
    for part in inner.split(',') {
        let part_len = part.len();
        let lead = part.len().saturating_sub(part.trim_start().len());
        let trimmed = part.trim();
        let start = inner_base.saturating_add(pos).saturating_add(lead);
        let span = text.span(start, start.saturating_add(trimmed.len()));
        pos = pos.saturating_add(part_len).saturating_add(1);
        if trimmed.is_empty() {
            continue;
        }
        let (box_str, row_str) = match trimmed.split_once('.') {
            Some((b, r)) => (b, Some(r)),
            None => (trimmed, None),
        };
        let Some(box_name) = Name::new(box_str) else {
            sink.error(Code::S005, Some(box_str), Some(path), span, || {
                format!("Invalid box id {} in edge line.", quote(box_str))
            });
            continue;
        };
        let box_span = text.span(start, start.saturating_add(box_str.len()));
        let row = row_str.map(|r| {
            let r_start = start.saturating_add(box_str.len()).saturating_add(1);
            let r_span = text.span(r_start, r_start.saturating_add(r.len()));
            Located::new(r.to_owned(), r_span, path.to_owned())
        });
        out.push(Endpoint {
            box_name: Located::new(box_name, box_span, path.to_owned()),
            row,
        });
    }
    out
}
