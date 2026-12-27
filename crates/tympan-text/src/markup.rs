//! Inline markup in labels ([code and bold RFC]): `` `code` ``, `**bold**`, `*italic*`, and
//! `\` escapes for literal `` ` `` and `*`.
//!
//! [code and bold RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-code-and-bold.md

/// How an inline span is styled.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style {
    /// Surrounding role cut.
    Plain,
    /// Raised weight (`**...**`).
    Bold,
    /// Role's `italic` face (`*...*`).
    Italic,
    /// Role's `italic` face with raised weight (`***...***` or nested).
    BoldItalic,
    /// Role's `mono` face (or primary when absent) at `15/16` size, without smart marks or
    /// uppercase (`` `...` ``).
    Code,
}

impl Style {
    /// Whether this span requires the role's `italic` face.
    #[must_use]
    pub const fn is_italic(self) -> bool {
        matches!(self, Style::Italic | Style::BoldItalic)
    }

    const fn emphasis(bold: bool, italic: bool) -> Style {
        match (bold, italic) {
            (false, false) => Style::Plain,
            (true, false) => Style::Bold,
            (false, true) => Style::Italic,
            (true, true) => Style::BoldItalic,
        }
    }
}

/// One inline span on a single line (outside `$...$` when `math` is true).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Span {
    /// Byte offset in the input line where this span's content begins.
    pub at: usize,
    /// Byte offset in the input line of the opening delimiter (or `at` for plain text).
    pub opener: usize,
    /// The unescaped characters of this span.
    pub text: String,
    /// How it is styled.
    pub style: Style,
    /// `(byte in text, byte in input line)` when escapes moved offsets; empty otherwise.
    starts: Vec<(usize, usize)>,
}

impl Span {
    /// Maps a byte offset in [`Span::text`] back to the input line.
    #[must_use]
    pub fn source(&self, byte: usize) -> usize {
        if self.starts.is_empty() {
            return self.at.saturating_add(byte);
        }
        self.starts
            .iter()
            .take_while(|(at, _)| *at <= byte)
            .last()
            .map_or_else(|| self.at.saturating_add(byte), |(_, source)| *source)
    }
}

/// Why inline markup in a label is refused before layout.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fault {
    /// An unpaired backtick on a line (T007), at its byte offset in the label.
    UnpairedBacktick {
        /// Byte offset of `` ` `` in the label.
        at: usize,
    },
    /// Paired `*...*` italic markup in a role whose kit style names no `italic` font (T008).
    NoItalicFont {
        /// Byte offset of the opening `*` in the label.
        start: usize,
        /// Byte offset just past the closing `*` in the label.
        end: usize,
        /// Whether this italic span sits inside `**...**`.
        inside_bold: bool,
    },
}

/// The bold weight for a role whose own weight is `weight` (before clamping to the face's
/// `wght` axis): `<= 500` -> `700`; `600` -> `750`; `700` -> `800`.
#[must_use]
pub const fn bold_weight(weight: u16) -> u16 {
    if weight <= 500 {
        700
    } else if weight <= 650 {
        750
    } else if weight <= 750 {
        800
    } else {
        let raised = weight.saturating_add(100);
        if raised > 1000 { 1000 } else { raised }
    }
}

/// The em size for a `` `code` `` span in a style whose em size is `size`: `15/16` of `size`,
/// at least 1 sub-unit.
#[must_use]
pub fn code_size(size: i32) -> i32 {
    let scaled = i64::from(size).saturating_mul(15).div_euclid(16);
    i32::try_from(scaled).unwrap_or(size).max(1)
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

/// Checks a whole label (which may contain `\n` and, with `math`, `$...$` formulas) for
/// unpaired backticks (T007) and, when `!has_italic`, italic spans (T008).
///
/// Returned byte offsets point into `label`.
#[must_use]
pub fn check_label(label: &str, math: bool, has_italic: bool) -> Vec<Fault> {
    if !label.contains(['`', '*']) {
        return Vec::new();
    }
    let mut faults = Vec::new();
    let mut line_start = 0_usize;
    for line in label.split('\n') {
        if math {
            check_line_with_math(line, line_start, has_italic, &mut faults);
        } else {
            check_segment(line, line_start, false, false, has_italic, &mut faults);
        }
        line_start = line_start.saturating_add(line.len()).saturating_add(1);
    }
    faults
}

/// Rewrites `label` by inserting `\` before each byte offset in `offsets` (for T007 fixes).
#[must_use]
pub fn fix_unpaired_backticks(label: &str, offsets: &[usize]) -> String {
    let mut sorted = offsets.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    let mut out = String::with_capacity(label.len().saturating_add(sorted.len()));
    let mut cursor = 0_usize;
    for at in sorted {
        let Some(before) = label.get(cursor..at) else {
            return label.to_owned();
        };
        out.push_str(before);
        out.push('\\');
        cursor = at;
    }
    if let Some(tail) = label.get(cursor..) {
        out.push_str(tail);
    }
    out
}

/// Rewrites each `(start, end, inside_bold)` italic span in `label` to bold (`*words*` ->
/// `**words**`, or removes the inner `*` when already inside `**...**`) for T008 fixes.
#[must_use]
pub fn fix_no_italic(label: &str, spans: &[(usize, usize, bool)]) -> String {
    let mut sorted = spans.to_vec();
    sorted.sort_unstable_by_key(|&(start, _, _)| start);
    let mut out = String::with_capacity(label.len().saturating_add(sorted.len().saturating_mul(2)));
    let mut cursor = 0_usize;
    for (start, end, inside_bold) in sorted {
        if start < cursor || end <= start.saturating_add(1) {
            continue;
        }
        let Some(before) = label.get(cursor..start) else {
            return label.to_owned();
        };
        let Some(inner) = label.get(start.saturating_add(1)..end.saturating_sub(1)) else {
            return label.to_owned();
        };
        out.push_str(before);
        if inside_bold {
            out.push_str(inner);
        } else {
            out.push_str("**");
            out.push_str(inner);
            out.push_str("**");
        }
        cursor = end;
    }
    if let Some(tail) = label.get(cursor..) {
        out.push_str(tail);
    }
    out
}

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

fn skip_escape(s: &str, i: usize) -> Option<(char, usize)> {
    let rest = s.get(i..)?;
    if !rest.starts_with('\\') {
        return None;
    }
    let next = rest.get(1..)?.chars().next()?;
    if next == '`' || next == '*' {
        Some((next, i.saturating_add(1).saturating_add(next.len_utf8())))
    } else {
        None
    }
}

fn skip_code(s: &str, i: usize) -> Option<usize> {
    let rest = s.get(i..)?;
    if !rest.starts_with('`') {
        return None;
    }
    let close = rest.get(1..)?.find('`')?;
    Some(i.saturating_add(1).saturating_add(close).saturating_add(1))
}

fn find_close_bold(s: &str, from: usize) -> Option<usize> {
    let mut pos = from;
    let mut inner_italic = false;
    while let Some(rest) = s.get(pos..) {
        let Some(c) = rest.chars().next() else {
            break;
        };
        if let Some((_, next)) = skip_escape(s, pos) {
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

fn find_close_italic(s: &str, from: usize, in_bold: bool) -> Option<usize> {
    let mut pos = from;
    let mut inner_bold = false;
    while let Some(rest) = s.get(pos..) {
        let Some(c) = rest.chars().next() else {
            break;
        };
        if let Some((_, next)) = skip_escape(s, pos) {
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
            if non_space_after(s, after) && find_close_bold(s, after).is_some() {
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

/// Checks a single line of a `math = true` label by skipping paired `$...$` formulas while
/// keeping paired `` `...` `` code spans intact outside math.
fn check_line_with_math(line: &str, base: usize, has_italic: bool, faults: &mut Vec<Fault>) {
    let mut seg_start = 0_usize;
    let mut i = 0_usize;
    let mut escaped = false;
    let mut in_code = false;
    while let Some(rest) = line.get(i..) {
        let Some(c) = rest.chars().next() else {
            break;
        };
        let next = i.saturating_add(c.len_utf8());
        if in_code {
            if c == '`' {
                in_code = false;
            }
            escaped = false;
            i = next;
            continue;
        }
        if c == '`' && !escaped && rest.get(1..).is_some_and(|after| after.contains('`')) {
            in_code = true;
            escaped = false;
            i = next;
            continue;
        }
        if c == '$'
            && !escaped
            && let Some(after_math) = skip_math_on_line(line, i)
        {
            if let Some(before) = line.get(seg_start..i)
                && !before.is_empty()
            {
                check_segment(
                    before,
                    base.saturating_add(seg_start),
                    false,
                    false,
                    has_italic,
                    faults,
                );
            }
            seg_start = after_math;
            i = after_math;
            escaped = false;
            continue;
        }
        escaped = c == '\\' && !escaped;
        i = next;
    }
    if let Some(tail) = line.get(seg_start..)
        && !tail.is_empty()
    {
        check_segment(
            tail,
            base.saturating_add(seg_start),
            false,
            false,
            has_italic,
            faults,
        );
    }
}

/// If `line[start..]` starts a paired `$...$` formula on this line, returns the byte offset just
/// after the closing `$`.
fn skip_math_on_line(line: &str, start: usize) -> Option<usize> {
    let after = line.get(start.saturating_add(1)..)?;
    let mut escaped = false;
    for (rel, c) in after.char_indices() {
        if c == '$' && !escaped {
            return (rel > 0).then(|| {
                start
                    .saturating_add(1)
                    .saturating_add(rel)
                    .saturating_add(1)
            });
        }
        escaped = c == '\\' && !escaped;
    }
    None
}

fn check_segment(
    s: &str,
    base: usize,
    in_bold: bool,
    in_italic: bool,
    has_italic: bool,
    faults: &mut Vec<Fault>,
) {
    let mut i = 0_usize;
    while let Some(rest) = s.get(i..) {
        let Some(c) = rest.chars().next() else {
            break;
        };
        if let Some((_, next)) = skip_escape(s, i) {
            i = next;
            continue;
        }
        if c == '`' {
            let content = i.saturating_add(1);
            if let Some(rel_close) = rest.get(1..).and_then(|after| after.find('`')) {
                i = content.saturating_add(rel_close).saturating_add(1);
            } else {
                faults.push(Fault::UnpairedBacktick {
                    at: base.saturating_add(i),
                });
                i = content;
            }
            continue;
        }
        if !in_bold && rest.starts_with("**") {
            let content = i.saturating_add(2);
            if non_space_after(s, content)
                && let Some(close) = find_close_bold(s, content)
                && close > content
                && let Some(inner) = s.get(content..close)
            {
                check_segment(
                    inner,
                    base.saturating_add(content),
                    true,
                    in_italic,
                    has_italic,
                    faults,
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
                && let Some(close) = find_close_italic(s, content, in_bold)
                && close > content
                && let Some(inner) = s.get(content..close)
            {
                if !has_italic {
                    faults.push(Fault::NoItalicFont {
                        start: base.saturating_add(i),
                        end: base.saturating_add(close).saturating_add(1),
                        inside_bold: in_bold,
                    });
                }
                check_segment(
                    inner,
                    base.saturating_add(content),
                    in_bold,
                    true,
                    has_italic,
                    faults,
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

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(line: &str) -> Vec<(Style, String)> {
        parse_line(line)
            .expect("parsed")
            .into_iter()
            .map(|s| (s.style, s.text))
            .collect()
    }

    #[test]
    fn parses_code_bold_italic_and_escapes() {
        assert_eq!(
            kinds("accepts `POST /v1/orders`"),
            vec![
                (Style::Plain, "accepts ".into()),
                (Style::Code, "POST /v1/orders".into()),
            ]
        );
        assert_eq!(
            kinds("**Primary** worker"),
            vec![
                (Style::Bold, "Primary".into()),
                (Style::Plain, " worker".into()),
            ]
        );
        assert_eq!(
            kinds("see *important* note"),
            vec![
                (Style::Plain, "see ".into()),
                (Style::Italic, "important".into()),
                (Style::Plain, " note".into()),
            ]
        );
        assert_eq!(
            kinds("***both*** and **a *b* c** and *x **y** z*"),
            vec![
                (Style::BoldItalic, "both".into()),
                (Style::Plain, " and ".into()),
                (Style::Bold, "a ".into()),
                (Style::BoldItalic, "b".into()),
                (Style::Bold, " c".into()),
                (Style::Plain, " and ".into()),
                (Style::Italic, "x ".into()),
                (Style::BoldItalic, "y".into()),
                (Style::Italic, " z".into()),
            ]
        );
        assert_eq!(
            kinds(r"\`literal\` and \*not italic\* and `\*kept\*`"),
            vec![
                (Style::Plain, "`literal` and *not italic* and ".into()),
                (Style::Code, r"\*kept\*".into()),
            ]
        );
    }

    #[test]
    fn non_flanking_and_unpaired_asterisks_stay_literal() {
        for literal in [
            "0..*",
            "1..*",
            "0..* and 1..*",
            "2 * 3",
            "2 * 3 * 4",
            "** **",
            "****",
            "**unpaired",
            "*unpaired",
            "foo**",
            "**a **",
            "a * b*",
            "*a * b",
        ] {
            assert_eq!(
                kinds(literal),
                vec![(Style::Plain, literal.into())],
                "{literal}"
            );
            assert!(check_label(literal, false, false).is_empty(), "{literal}");
        }
    }

    #[test]
    fn unpaired_backtick_and_missing_italic_faults_and_fixes() {
        assert_eq!(parse_line("run `foo"), Err(4));
        assert_eq!(parse_line("`ok` and `bad"), Err(9));
        let faults = check_label("first `a\nsecond `b", false, true);
        assert_eq!(
            faults,
            vec![
                Fault::UnpairedBacktick { at: 6 },
                Fault::UnpairedBacktick { at: 16 },
            ]
        );
        assert_eq!(
            fix_unpaired_backticks("first `a\nsecond `b", &[6, 16]),
            "first \\`a\nsecond \\`b"
        );

        let italic = "see *one* and *two*";
        let faults = check_label(italic, false, false);
        assert_eq!(
            faults,
            vec![
                Fault::NoItalicFont {
                    start: 4,
                    end: 9,
                    inside_bold: false,
                },
                Fault::NoItalicFont {
                    start: 14,
                    end: 19,
                    inside_bold: false,
                },
            ]
        );
        assert_eq!(
            fix_no_italic(italic, &[(4, 9, false), (14, 19, false)]),
            "see **one** and **two**"
        );
        // Nested italic inside bold removes the inner `*` instead of emitting `****`.
        assert_eq!(fix_no_italic("***both***", &[(2, 8, true)]), "**both**");
    }

    #[test]
    fn math_and_code_do_not_interfere() {
        // `$` inside paired code is ignored; `` ` `` and `*` inside `$...$` are ignored.
        assert!(check_label("run `echo $a` and $x * y * z$", true, false).is_empty());
        assert!(check_label("formula $a `b$ here", true, false).is_empty());
        assert_eq!(
            check_label("formula $x$ and *word*", true, false),
            vec![Fault::NoItalicFont {
                start: 16,
                end: 22,
                inside_bold: false,
            }]
        );
    }

    #[test]
    fn bold_weight_and_code_size_follow_spec() {
        assert_eq!(bold_weight(400), 700);
        assert_eq!(bold_weight(500), 700);
        assert_eq!(bold_weight(600), 750);
        assert_eq!(bold_weight(700), 800);
        assert_eq!(code_size(16 * 1024), 15 * 1024);
    }
}
