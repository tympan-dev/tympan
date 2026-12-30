//! One line cut into spans.

use super::scan::{find_close_bold, find_close_italic, non_space_after, skip_escape};
use super::{Span, Style};

/// Accumulates characters of one non-code span, tracking source byte offsets when escapes occur.
struct TextBuf {
    style: Style,
    at: Option<usize>,
    opener: usize,
    text: String,
    starts: Vec<(usize, usize)>,
    shifted: bool,
}

impl TextBuf {
    fn new(style: Style, opener: usize) -> TextBuf {
        TextBuf {
            style,
            at: None,
            opener,
            text: String::new(),
            starts: Vec::new(),
            shifted: false,
        }
    }

    fn push(&mut self, source_at: usize, c: char, escaped: bool) {
        if self.at.is_none() {
            self.at = Some(source_at);
        }
        if escaped {
            self.shifted = true;
        }
        self.starts.push((self.text.len(), source_at));
        self.text.push(c);
    }

    fn flush(&mut self, out: &mut Vec<Span>) {
        let Some(at) = self.at.take() else {
            return;
        };
        let starts = if self.shifted {
            std::mem::take(&mut self.starts)
        } else {
            self.starts.clear();
            Vec::new()
        };
        self.shifted = false;
        out.push(Span {
            at,
            opener: self.opener,
            text: std::mem::take(&mut self.text),
            style: self.style,
            starts,
        });
    }
}

/// Parses one line (holding no `\n`, already outside `$...$` when `math` is true) into inline
/// spans.
///
/// # Errors
///
/// Returns the byte offset of the first unpaired backtick on `line`.
pub fn parse_line(line: &str) -> Result<Vec<Span>, usize> {
    if line.is_empty() {
        return Ok(Vec::new());
    }
    if !line.contains(['`', '*', '\\']) {
        return Ok(vec![Span {
            at: 0,
            opener: 0,
            text: line.to_owned(),
            style: Style::Plain,
            starts: Vec::new(),
        }]);
    }
    let mut out = Vec::new();
    parse_segment(line, 0, false, false, 0, &mut out)?;
    Ok(out)
}

fn parse_segment(
    s: &str,
    base: usize,
    in_bold: bool,
    in_italic: bool,
    opener: usize,
    out: &mut Vec<Span>,
) -> Result<(), usize> {
    let style = Style::emphasis(in_bold, in_italic);
    let mut buf = TextBuf::new(style, opener);
    let mut i = 0_usize;
    while let Some(rest) = s.get(i..) {
        let Some(c) = rest.chars().next() else {
            break;
        };
        if let Some((escaped_ch, next)) = skip_escape(s, i) {
            buf.push(base.saturating_add(i), escaped_ch, true);
            i = next;
            continue;
        }
        if c == '`' {
            let content = i.saturating_add(1);
            let Some(rel_close) = rest.get(1..).and_then(|after| after.find('`')) else {
                return Err(base.saturating_add(i));
            };
            buf.flush(out);
            let close = content.saturating_add(rel_close);
            if let Some(code) = s.get(content..close)
                && !code.is_empty()
            {
                out.push(Span {
                    at: base.saturating_add(content),
                    opener: base.saturating_add(i),
                    text: code.to_owned(),
                    style: Style::Code,
                    starts: Vec::new(),
                });
            }
            i = close.saturating_add(1);
            continue;
        }
        if !in_bold && rest.starts_with("**") {
            let content = i.saturating_add(2);
            if non_space_after(s, content)
                && let Some(close) = find_close_bold(s, content)
                && close > content
                && let Some(inner) = s.get(content..close)
            {
                buf.flush(out);
                let next_opener = if in_italic {
                    opener
                } else {
                    base.saturating_add(i)
                };
                parse_segment(
                    inner,
                    base.saturating_add(content),
                    true,
                    in_italic,
                    next_opener,
                    out,
                )?;
                i = close.saturating_add(2);
                continue;
            }
            buf.push(base.saturating_add(i), '*', false);
            buf.push(base.saturating_add(i.saturating_add(1)), '*', false);
            i = content;
            continue;
        }
        if !in_italic && c == '*' && !rest.starts_with("**") {
            let content = i.saturating_add(1);
            if non_space_after(s, content)
                && let Some(close) = find_close_italic(s, content, in_bold)
                && close > content
                && let Some(inner) = s.get(content..close)
            {
                buf.flush(out);
                parse_segment(
                    inner,
                    base.saturating_add(content),
                    in_bold,
                    true,
                    base.saturating_add(i),
                    out,
                )?;
                i = close.saturating_add(1);
                continue;
            }
            buf.push(base.saturating_add(i), '*', false);
            i = content;
            continue;
        }
        buf.push(base.saturating_add(i), c, false);
        i = i.saturating_add(c.len_utf8());
    }
    buf.flush(out);
    Ok(())
}
