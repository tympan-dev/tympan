//! The `**bold**` and `*italic*` spans of a text, so that a break can close and reopen them.

/// One paired emphasis span within a single `\n`-separated line, outside math and code spans.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct EmphasisSpan {
    bold: bool,
    start: usize,
    end: usize,
}

pub(super) fn open_marks(spans: &[EmphasisSpan], at: usize) -> String {
    let mut out = String::new();
    for span in spans {
        if span.start < at && at < span.end {
            out.push_str(if span.bold { "**" } else { "*" });
        }
    }
    out
}

pub(super) fn close_marks(spans: &[EmphasisSpan], at: usize) -> String {
    let mut out = String::new();
    for span in spans.iter().rev() {
        if span.start < at && at < span.end {
            out.push_str(if span.bold { "**" } else { "*" });
        }
    }
    out
}

pub(super) fn emphasis_spans(text: &str, math: bool) -> Vec<EmphasisSpan> {
    if !text.contains('*') {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut offset = 0_usize;
    for line in text.split('\n') {
        collect_emphasis(line, offset, math, false, false, &mut out);
        offset = offset.saturating_add(line.len()).saturating_add(1);
    }
    out
}

fn skip_escaped(s: &str, i: usize, math: bool) -> Option<usize> {
    let rest = s.get(i..)?;
    if !rest.starts_with('\\') {
        return None;
    }
    let next = rest.get(1..)?.chars().next()?;
    if next == '`' || next == '*' || (math && next == '$') {
        Some(i.saturating_add(1).saturating_add(next.len_utf8()))
    } else {
        None
    }
}

fn skip_math(s: &str, i: usize) -> Option<usize> {
    let rest = s.get(i..)?;
    if !rest.starts_with('$') {
        return None;
    }
    let after = rest.get(1..)?;
    let mut escaped = false;
    for (rel, c) in after.char_indices() {
        if c == '$' && !escaped {
            return Some(i.saturating_add(1).saturating_add(rel).saturating_add(1));
        }
        escaped = c == '\\' && !escaped;
    }
    None
}

fn skip_code(s: &str, i: usize) -> Option<usize> {
    let rest = s.get(i..)?;
    if !rest.starts_with('`') {
        return None;
    }
    let close = rest.get(1..)?.find('`')?;
    Some(i.saturating_add(1).saturating_add(close).saturating_add(1))
}

fn non_space_before(s: &str, at: usize) -> bool {
    s.get(..at)
        .and_then(|head| head.chars().next_back())
        .is_some_and(|c| !c.is_whitespace())
}

fn non_space_after(s: &str, at: usize) -> bool {
    s.get(at..)
        .and_then(|tail| tail.chars().next())
        .is_some_and(|c| !c.is_whitespace())
}

fn find_close_bold(s: &str, from: usize, math: bool) -> Option<usize> {
    let mut pos = from;
    let mut inner_italic = false;
    while let Some(rest) = s.get(pos..) {
        let Some(c) = rest.chars().next() else {
            break;
        };
        if let Some(next) = skip_escaped(s, pos, math) {
            pos = next;
            continue;
        }
        if math && let Some(next) = skip_math(s, pos) {
            pos = next;
            continue;
        }
        if let Some(next) = skip_code(s, pos) {
            pos = next;
            continue;
        }
        if rest.starts_with("***") && pos > from && non_space_before(s, pos) {
            if inner_italic {
                return Some(pos.saturating_add(1));
            }
            return Some(pos);
        }
        if rest.starts_with("**") {
            if pos > from && non_space_before(s, pos) {
                return Some(pos);
            }
            pos = pos.saturating_add(2);
            continue;
        }
        if c == '*' {
            if inner_italic {
                if non_space_before(s, pos) {
                    inner_italic = false;
                }
            } else if non_space_after(s, pos.saturating_add(1)) {
                inner_italic = true;
            }
            pos = pos.saturating_add(1);
            continue;
        }
        pos = pos.saturating_add(c.len_utf8());
    }
    None
}

fn find_close_italic(s: &str, from: usize, math: bool, in_bold: bool) -> Option<usize> {
    let mut pos = from;
    let mut inner_bold = false;
    while let Some(rest) = s.get(pos..) {
        let Some(c) = rest.chars().next() else {
            break;
        };
        if let Some(next) = skip_escaped(s, pos, math) {
            pos = next;
            continue;
        }
        if math && let Some(next) = skip_math(s, pos) {
            pos = next;
            continue;
        }
        if let Some(next) = skip_code(s, pos) {
            pos = next;
            continue;
        }
        if !in_bold && rest.starts_with("***") && pos > from && non_space_before(s, pos) {
            if inner_bold {
                return Some(pos.saturating_add(2));
            }
            return Some(pos);
        }
        if !in_bold && rest.starts_with("**") {
            if inner_bold {
                if non_space_before(s, pos) {
                    inner_bold = false;
                }
                pos = pos.saturating_add(2);
                continue;
            }
            let after = pos.saturating_add(2);
            if non_space_after(s, after) && find_close_bold(s, after, math).is_some() {
                inner_bold = true;
                pos = after;
                continue;
            }
            if pos > from && non_space_before(s, pos) {
                return Some(pos);
            }
            pos = after;
            continue;
        }
        if c == '*' {
            if pos > from && non_space_before(s, pos) && !inner_bold {
                return Some(pos);
            }
            pos = pos.saturating_add(1);
            continue;
        }
        pos = pos.saturating_add(c.len_utf8());
    }
    None
}

fn collect_emphasis(
    s: &str,
    base: usize,
    math: bool,
    in_bold: bool,
    in_italic: bool,
    out: &mut Vec<EmphasisSpan>,
) {
    let mut i = 0_usize;
    while let Some(rest) = s.get(i..) {
        let Some(c) = rest.chars().next() else {
            break;
        };
        if let Some(next) = skip_escaped(s, i, math) {
            i = next;
            continue;
        }
        if math && let Some(next) = skip_math(s, i) {
            i = next;
            continue;
        }
        if let Some(next) = skip_code(s, i) {
            i = next;
            continue;
        }
        if !in_bold && rest.starts_with("**") {
            let content = i.saturating_add(2);
            if non_space_after(s, content)
                && let Some(close) = find_close_bold(s, content, math)
                && close > content
                && let Some(inner) = s.get(content..close)
            {
                out.push(EmphasisSpan {
                    bold: true,
                    start: base.saturating_add(content),
                    end: base.saturating_add(close),
                });
                collect_emphasis(
                    inner,
                    base.saturating_add(content),
                    math,
                    true,
                    in_italic,
                    out,
                );
                i = close.saturating_add(2);
                continue;
            }
            i = content;
            continue;
        }
        if !in_italic && c == '*' && !rest.starts_with("**") {
            let content = i.saturating_add(1);
            if non_space_after(s, content)
                && let Some(close) = find_close_italic(s, content, math, in_bold)
                && close > content
                && let Some(inner) = s.get(content..close)
            {
                out.push(EmphasisSpan {
                    bold: false,
                    start: base.saturating_add(content),
                    end: base.saturating_add(close),
                });
                collect_emphasis(
                    inner,
                    base.saturating_add(content),
                    math,
                    in_bold,
                    true,
                    out,
                );
                i = close.saturating_add(1);
                continue;
            }
            i = content;
            continue;
        }
        i = i.saturating_add(c.len_utf8());
    }
}
