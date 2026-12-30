//! Inline markup in labels ([code and bold RFC]): `` `code` ``, `**bold**`, `*italic*`, and
//! `\` escapes for literal `` ` `` and `*`.
//!
//! [code and bold RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-code-and-bold.md

mod check;
mod fix;
mod parse;
mod scan;

pub use check::check_label;
pub use fix::{fix_no_italic, fix_unpaired_backticks};
pub use parse::parse_line;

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

    pub(crate) const fn emphasis(bold: bool, italic: bool) -> Style {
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
    pub(super) starts: Vec<(usize, usize)>,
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
