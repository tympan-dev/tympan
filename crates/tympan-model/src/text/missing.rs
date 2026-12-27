//! Missing-glyph details, T001 message formatting and source span narrowing.

use crate::span::Span;
use crate::text::script::script_name;

/// The most distinct missing characters named in one T001 message.
const SHOWN: usize = 8;

/// One distinct character that the font lacks, at its first appearance in the text.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MissingChar {
    /// The byte offset in the text given where this character first appears.
    pub cluster: usize,
    /// The character itself.
    pub ch: char,
    /// Its Unicode script name, or `None` for Common, Inherited and Unknown characters.
    pub script: Option<&'static str>,
}

impl MissingChar {
    /// A missing character at `cluster`, with its Unicode script name when it has one.
    #[must_use]
    pub fn new(cluster: usize, ch: char) -> MissingChar {
        MissingChar {
            cluster,
            ch,
            script: script_name(ch),
        }
    }
}

/// Appends every character in `found` not yet in `into`, shifting each byte offset by `offset`.
pub fn merge_missing(into: &mut Vec<MissingChar>, found: Vec<MissingChar>, offset: usize) {
    for mut item in found {
        item.cluster = item.cluster.saturating_add(offset);
        if !into.iter().any(|existing| existing.ch == item.ch) {
            into.push(item);
        }
    }
}

/// Formats one character as `'Ω' (U+03A9, Greek)` or `'✓' (U+2713)`.
fn describe_missing(item: MissingChar) -> String {
    let code = u32::from(item.ch);
    let suffix = match item.script {
        Some(script) => format!(", {script}"),
        None => String::new(),
    };
    if item.ch.is_control() {
        format!("U+{code:04X}{suffix}")
    } else {
        format!("'{}' (U+{code:04X}{suffix})", item.ch)
    }
}

/// Joins formatted character descriptions with commas and a final `and`.
fn join_missing(items: &[MissingChar]) -> String {
    let described: Vec<String> = items.iter().copied().map(describe_missing).collect();
    match described.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [head @ .., last] => format!("{} and {last}", head.join(", ")),
    }
}

/// Formats the T001 diagnostic message for `path` naming every distinct character the kit's fonts
/// lack (up to 8 shown, with a count of the rest when more than 8).
#[must_use]
pub fn missing_glyph_message(path: &str, missing: &[MissingChar]) -> String {
    match missing {
        [] => format!(
            "{path} has a character the kit's fonts lack. \
             Write it in words, or use a kit with a font that has it."
        ),
        [one] => format!(
            "{path} has 1 character the kit's fonts lack: {}. \
             Write it in words, or use a kit with a font that has it.",
            describe_missing(*one)
        ),
        many => {
            let total = many.len();
            let list = if total <= SHOWN {
                join_missing(many)
            } else {
                let shown: Vec<String> = many
                    .iter()
                    .take(SHOWN)
                    .copied()
                    .map(describe_missing)
                    .collect();
                let rest = total.saturating_sub(SHOWN);
                format!("{} and {rest} more", shown.join(", "))
            };
            format!(
                "{path} has {total} characters the kit's fonts lack: {list}. \
                 Write them in words, or use a kit with a font that has them."
            )
        }
    }
}

/// Narrows `whole` (a span in `source`) to the single source character (or escape sequence) that
/// produced `first` in `text`. Falls back to `whole` when the character cannot be located.
#[must_use]
pub fn narrow_span(source: &str, whole: Span, text: &str, first: MissingChar) -> Span {
    let Some(raw) = source.get(whole.start()..whole.end()) else {
        return whole;
    };
    if raw.is_empty() {
        return whole;
    }
    let valid = |span: Span| {
        span.start() >= whole.start() && span.end() <= whole.end() && span.start() < span.end()
    };
    if let Some((decoded, spans)) = decode_toml_string(raw, whole.start())
        && let Some(found) = pick_char_span(&decoded, &spans, text, first, true)
        && valid(found)
    {
        return found;
    }
    // Unquoted source slice (such as a line of `sequence.steps` or a `table` row).
    if let Some(found) = pick_raw_exact(raw, whole.start(), text, first)
        && valid(found)
    {
        return found;
    }
    let decoded_unquoted = decode_basic_body(raw, whole.start(), true);
    if let Some((decoded, spans)) = &decoded_unquoted
        && let Some(found) = pick_char_span(decoded, spans, text, first, false)
        && valid(found)
    {
        return found;
    }
    if let Some(pos) = raw.find(first.ch) {
        let start = whole.start().saturating_add(pos);
        let found = Span::new(start, start.saturating_add(first.ch.len_utf8()));
        if valid(found) {
            return found;
        }
    }
    if let Some((_, spans)) = &decoded_unquoted
        && let Some(found) = first_matching_char(spans, first.ch)
        && valid(found)
    {
        return found;
    }
    whole
}

type DecodedChar = (usize, char, Span);

/// Decodes a quoted TOML string token (`"..."`, `'...'`, `"""..."""` or `'''...'''`), recording
/// the exact source span of each decoded character.
fn decode_toml_string(raw: &str, base: usize) -> Option<(String, Vec<DecodedChar>)> {
    if raw.len() >= 6 && raw.starts_with("\"\"\"") && raw.ends_with("\"\"\"") {
        let inner = raw.get(3..raw.len().saturating_sub(3))?;
        let (body, skip) = strip_leading_newline(inner);
        return decode_basic_body(body, base.saturating_add(3).saturating_add(skip), true);
    }
    if raw.len() >= 6 && raw.starts_with("'''") && raw.ends_with("'''") {
        let inner = raw.get(3..raw.len().saturating_sub(3))?;
        let (body, skip) = strip_leading_newline(inner);
        return Some(decode_literal_body(
            body,
            base.saturating_add(3).saturating_add(skip),
            true,
        ));
    }
    if raw.len() >= 2 && raw.starts_with('"') && raw.ends_with('"') {
        let inner = raw.get(1..raw.len().saturating_sub(1))?;
        return decode_basic_body(inner, base.saturating_add(1), false);
    }
    if raw.len() >= 2 && raw.starts_with('\'') && raw.ends_with('\'') {
        let inner = raw.get(1..raw.len().saturating_sub(1))?;
        if inner.contains('\'') {
            return None;
        }
        return Some(decode_literal_body(inner, base.saturating_add(1), false));
    }
    None
}

fn strip_leading_newline(s: &str) -> (&str, usize) {
    if let Some(rest) = s.strip_prefix("\r\n") {
        (rest, 2)
    } else if let Some(rest) = s.strip_prefix('\n') {
        (rest, 1)
    } else {
        (s, 0)
    }
}

fn decode_literal_body(body: &str, base: usize, multiline: bool) -> (String, Vec<DecodedChar>) {
    let mut out = String::with_capacity(body.len());
    let mut spans = Vec::with_capacity(body.len());
    let mut chars = body.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        let at = base.saturating_add(i);
        if multiline && c == '\r' && chars.peek().is_some_and(|&(_, next)| next == '\n') {
            chars.next();
            spans.push((out.len(), '\n', Span::new(at, at.saturating_add(2))));
            out.push('\n');
        } else {
            let end = at.saturating_add(c.len_utf8());
            spans.push((out.len(), c, Span::new(at, end)));
            out.push(c);
        }
    }
    (out, spans)
}

fn decode_basic_body(
    body: &str,
    base: usize,
    multiline: bool,
) -> Option<(String, Vec<DecodedChar>)> {
    let mut out = String::with_capacity(body.len());
    let mut spans = Vec::with_capacity(body.len());
    let mut chars = body.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        let at = base.saturating_add(i);
        if multiline && c == '\r' && chars.peek().is_some_and(|&(_, next)| next == '\n') {
            chars.next();
            spans.push((out.len(), '\n', Span::new(at, at.saturating_add(2))));
            out.push('\n');
            continue;
        }
        if !multiline && c == '"' {
            return None;
        }
        if c != '\\' {
            let end = at.saturating_add(c.len_utf8());
            spans.push((out.len(), c, Span::new(at, end)));
            out.push(c);
            continue;
        }
        let Some((esc_i, escaped)) = chars.next() else {
            break;
        };
        let esc_end = base
            .saturating_add(esc_i)
            .saturating_add(escaped.len_utf8());
        let decoded = match escaped {
            'b' => Some(('\u{0008}', esc_end)),
            't' => Some(('\t', esc_end)),
            'n' => Some(('\n', esc_end)),
            'f' => Some(('\u{000C}', esc_end)),
            'r' => Some(('\r', esc_end)),
            'e' => Some(('\u{001B}', esc_end)),
            '"' => Some(('"', esc_end)),
            '\\' => Some(('\\', esc_end)),
            'x' | 'u' | 'U' => {
                let digits = match escaped {
                    'x' => 2,
                    'u' => 4,
                    _ => 8,
                };
                let mut hex = String::with_capacity(digits);
                let mut last_end = esc_end;
                for _ in 0..digits {
                    let Some((hi, hc)) = chars.next() else {
                        break;
                    };
                    hex.push(hc);
                    last_end = base.saturating_add(hi).saturating_add(hc.len_utf8());
                }
                if hex.len() == digits {
                    u32::from_str_radix(&hex, 16)
                        .ok()
                        .and_then(char::from_u32)
                        .map(|ch| (ch, last_end))
                } else {
                    None
                }
            }
            ' ' | '\t' | '\r' | '\n' if multiline => {
                while chars.next_if(|&(_, next)| next.is_whitespace()).is_some() {}
                None
            }
            _ => None,
        };
        if let Some((ch, end)) = decoded {
            spans.push((out.len(), ch, Span::new(at, end)));
            out.push(ch);
        }
    }
    Some((out, spans))
}

fn pick_char_span(
    decoded: &str,
    spans: &[DecodedChar],
    text: &str,
    first: MissingChar,
    allow_fallback: bool,
) -> Option<Span> {
    if decoded == text {
        if let Some(span) = span_at_offset(spans, first.cluster, first.ch) {
            return Some(span);
        }
    } else if let Some(base) = decoded.find(text) {
        let target = base.saturating_add(first.cluster);
        if let Some(span) = span_at_offset(spans, target, first.ch) {
            return Some(span);
        }
    }
    if allow_fallback {
        return first_matching_char(spans, first.ch);
    }
    None
}

fn span_at_offset(spans: &[DecodedChar], offset: usize, wanted: char) -> Option<Span> {
    if let Some(&(_, _, span)) = spans
        .iter()
        .find(|&&(at, ch, _)| at == offset && ch == wanted)
    {
        return Some(span);
    }
    // Uppercased roles can fail on the uppercased form of a lowercase source letter.
    spans
        .iter()
        .find(|&&(at, ch, _)| at == offset && ch.to_uppercase().any(|u| u == wanted))
        .map(|&(_, _, span)| span)
}

fn first_matching_char(spans: &[DecodedChar], wanted: char) -> Option<Span> {
    spans
        .iter()
        .find(|&&(_, ch, _)| ch == wanted)
        .map(|&(_, _, span)| span)
}

fn pick_raw_exact(raw: &str, base: usize, text: &str, first: MissingChar) -> Option<Span> {
    let offset = if raw == text { 0 } else { raw.find(text)? };
    let pos = offset.saturating_add(first.cluster);
    let ch = raw.get(pos..)?.chars().next()?;
    if ch != first.ch && !ch.to_uppercase().any(|u| u == first.ch) {
        return None;
    }
    let start = base.saturating_add(pos);
    Some(Span::new(start, start.saturating_add(ch.len_utf8())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn message_handles_singular_plural_and_over_eight() {
        assert_eq!(
            missing_glyph_message("box.a.label", &[MissingChar::new(8, '✓')]),
            "box.a.label has 1 character the kit's fonts lack: '✓' (U+2713). \
             Write it in words, or use a kit with a font that has it."
        );
        assert_eq!(
            missing_glyph_message(
                "box.a.label",
                &[MissingChar::new(8, '✓'), MissingChar::new(17, 'Ω')]
            ),
            "box.a.label has 2 characters the kit's fonts lack: '✓' (U+2713) and 'Ω' (U+03A9, Greek). \
             Write them in words, or use a kit with a font that has them."
        );
        let sklad: Vec<MissingChar> = "Склад"
            .char_indices()
            .map(|(i, c)| MissingChar::new(i, c))
            .collect();
        assert_eq!(
            missing_glyph_message("box.b.label", &sklad),
            "box.b.label has 5 characters the kit's fonts lack: \
             'С' (U+0421, Cyrillic), 'к' (U+043A, Cyrillic), 'л' (U+043B, Cyrillic), \
             'а' (U+0430, Cyrillic) and 'д' (U+0434, Cyrillic). \
             Write them in words, or use a kit with a font that has them."
        );
        let ten: Vec<MissingChar> = "αβγδεζηθικ"
            .char_indices()
            .map(|(i, c)| MissingChar::new(i, c))
            .collect();
        let message = missing_glyph_message("box.c.label", &ten);
        assert!(
            message.starts_with(
                "box.c.label has 10 characters the kit's fonts lack: 'α' (U+03B1, Greek), "
            ),
            "{message}"
        );
        assert!(
            message.ends_with(
                "'θ' (U+03B8, Greek) and 2 more. \
                 Write them in words, or use a kit with a font that has them."
            ),
            "{message}"
        );
        assert!(!message.contains("U+03B9"), "{message}");
    }

    #[test]
    fn narrow_span_locates_first_missing_character_in_toml_strings() {
        // Basic string.
        let src = "[box.a]\nlabel = \"Checked ✓ then Ω\"\n";
        let start = src.find('"').expect("quote");
        let whole = Span::new(start, src.len() - 1);
        let text = "Checked ✓ then Ω";
        let span = narrow_span(src, whole, text, MissingChar::new(8, '✓'));
        assert_eq!(&src[span.start()..span.end()], "✓");

        // Literal string.
        let src = "[box.a]\nlabel = 'Checked ✓ then Ω'\n";
        let start = src.find('\'').expect("quote");
        let whole = Span::new(start, src.len() - 1);
        let span = narrow_span(src, whole, text, MissingChar::new(8, '✓'));
        assert_eq!(&src[span.start()..span.end()], "✓");

        // Escaped unicode in basic string.
        let src = "[box.a]\nlabel = \"Checked \\u2713 then Ω\"\n";
        let start = src.find('"').expect("quote");
        let whole = Span::new(start, src.len() - 1);
        let span = narrow_span(src, whole, text, MissingChar::new(8, '✓'));
        assert_eq!(&src[span.start()..span.end()], "\\u2713");

        // Multiline basic string with escaped newline before the missing character.
        let src = "[box.a]\nlabel = \"Line 1\\nСклад\"\n";
        let start = src.find('"').expect("quote");
        let whole = Span::new(start, src.len() - 1);
        let span = narrow_span(src, whole, "Line 1\nСклад", MissingChar::new(7, 'С'));
        assert_eq!(&src[span.start()..span.end()], "С");

        // Triple-quoted multiline string.
        let src = "[box.a]\nlabel = \"\"\"\nLine 1\nСклад\"\"\"\n";
        let start = src.find("\"\"\"").expect("quotes");
        let whole = Span::new(start, src.len() - 1);
        let span = narrow_span(src, whole, "Line 1\nСклад", MissingChar::new(7, 'С'));
        assert_eq!(&src[span.start()..span.end()], "С");
    }

    #[test]
    fn narrow_span_locates_first_missing_character_in_steps_and_tables() {
        // Unquoted sequence step line.
        let src = "steps = '''\nalice -> bob: Checked ✓ then Ω\n'''\n";
        let start = src.find("alice").expect("step");
        let end = src.find("\n'''").expect("end");
        let whole = Span::new(start, end);
        let span = narrow_span(src, whole, "Checked ✓ then Ω", MissingChar::new(8, '✓'));
        assert_eq!(&src[span.start()..span.end()], "✓");

        // Unquoted sequence step with `\n` line break before missing char.
        let src = "steps = '''\nalice -> bob: First\\nSecond ✓\n'''\n";
        let start = src.find("alice").expect("step");
        let end = src.find("\n'''").expect("end");
        let whole = Span::new(start, end);
        let text = "First\nSecond ✓";
        let cluster = text.find('✓').expect("check");
        let span = narrow_span(src, whole, text, MissingChar::new(cluster, '✓'));
        assert_eq!(&src[span.start()..span.end()], "✓");

        // Unquoted table cell.
        let src = "table = '''\ndue: 日付\n'''\n";
        let start = src.find("日付").expect("cell");
        let whole = Span::new(start, start + "日付".len());
        let span = narrow_span(src, whole, "日付", MissingChar::new(0, '日'));
        assert_eq!(&src[span.start()..span.end()], "日");

        // External text absent from source falls back to whole span.
        let src = "[chart.c]\nfile = \"data.csv\"\n";
        let whole = Span::new(0, src.len());
        let span = narrow_span(src, whole, "Склад", MissingChar::new(0, 'С'));
        assert_eq!(span, whole);
    }
}
