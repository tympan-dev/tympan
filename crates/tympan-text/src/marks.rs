//! What is shaped for what is written. An author types what a keyboard has; a line is set with
//! the marks a compositor would choose:
//!
//! - `'` is an apostrophe or a single quotation mark, and `"` a double one, opening or closing
//!   by what stands beside it. After a digit both stay as typed, since there they are feet and
//!   inches or minutes and seconds, unless they close a mark that was opened.
//! - three full stops, and no more, are an ellipsis.
//! - hyphens are left alone: whether `5-7` is a range and `--` a dash is the author's to say,
//!   by writing that character.
//!
//! A mark the font lacks stays as typed, so that no line is refused for a character its author
//! did not write. A role that asks for capitals gets them here too. Byte offsets in the
//! result map back to the line as it was written.

/// The line as it is shaped, and where each of its characters was in the line given.
pub(crate) struct Set {
    pub(crate) text: String,
    /// `(byte in text, byte in the line given)` for each character set; empty when the two
    /// lines are the same.
    starts: Vec<(usize, usize)>,
}

/// The opening and closing single marks, then the double ones.
const QUOTES: [char; 4] = ['\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}'];

const ELLIPSIS: char = '\u{2026}';

/// The quotation marks that are open, and the character last set.
struct Marks {
    last: Option<char>,
    single: bool,
    double: bool,
}

impl Set {
    /// Leaves `line` untouched (no smart quotes, ellipsis, or uppercasing), as inside code spans.
    pub(crate) fn plain(line: &str) -> Set {
        Set {
            text: line.to_owned(),
            starts: Vec::new(),
        }
    }

    /// `before` is the character these words follow on their line, when they do not start it.
    /// `has` says whether the font has a character.
    pub(crate) fn new(
        line: &str,
        before: Option<char>,
        uppercase: bool,
        has: impl Fn(char) -> bool,
    ) -> Set {
        let written: Vec<(usize, char)> = line.char_indices().collect();
        let mut text = String::with_capacity(line.len());
        let mut starts = Vec::with_capacity(written.len());
        let mut marks = Marks {
            last: before,
            single: false,
            double: false,
        };
        // A font that lacks one of the four quotation marks sets none of them, so that a
        // pair is never half typed and half set.
        let quotes = QUOTES.iter().all(|mark| has(*mark));
        let dots = has(ELLIPSIS);
        let mut rest = written.as_slice();
        let mut earlier = None;
        while let [(byte, c), after @ ..] = rest {
            let (set, taken) = match c {
                '\'' if quotes => (marks.single_mark(after), 1),
                '"' if quotes => (marks.double_mark(after), 1),
                '.' if dots && earlier != Some('.') && is_ellipsis(after) => (ELLIPSIS, 3),
                _ => (*c, 1),
            };
            starts.push((text.len(), *byte));
            if uppercase {
                text.extend(set.to_uppercase());
            } else {
                text.push(set);
            }
            marks.last = Some(set);
            earlier = Some(*c);
            rest = rest.get(taken..).unwrap_or_default();
        }
        if text == line {
            starts.clear();
        }
        Set { text, starts }
    }

    /// The byte of the line given that this byte of [`Set::text`] comes from.
    pub(crate) fn source(&self, byte: usize) -> usize {
        self.starts
            .iter()
            .take_while(|(at, _)| *at <= byte)
            .last()
            .map_or(byte, |(_, source)| *source)
    }
}

/// Whether a full stop is followed by two more and then by something else.
fn is_ellipsis(after: &[(usize, char)]) -> bool {
    matches!(after, [(_, '.'), (_, '.'), rest @ ..] if !matches!(rest, [(_, '.'), ..]))
}

/// Whether a mark that follows `last` could open a quotation: at the start of a line, after a
/// space, a bracket, a dash or another opening mark.
fn opens(last: Option<char>) -> bool {
    last.is_none_or(|c| {
        c.is_whitespace()
            || matches!(
                c,
                '(' | '[' | '{' | '-' | '/' | '\u{2013}' | '\u{2014}' | '\u{2018}' | '\u{201C}'
            )
    })
}

/// Whether a `'` further along could close a quotation: one that follows a character other
/// than a space and stands before a space, a closing mark or the end of the line.
fn closes_later(after: &[(usize, char)]) -> bool {
    let mut before = None;
    let mut rest = after;
    while let [(_, c), following @ ..] = rest {
        let ends = following.first().is_none_or(|(_, next)| {
            next.is_whitespace()
                || matches!(
                    next,
                    '.' | ',' | ';' | ':' | '!' | '?' | ')' | ']' | '}' | '"'
                )
        });
        if *c == '\'' && ends && before.is_some_and(|b: char| !b.is_whitespace()) {
            return true;
        }
        before = Some(*c);
        rest = following;
    }
    false
}

impl Marks {
    fn after_digit(&self) -> bool {
        self.last.is_some_and(|c| c.is_ascii_digit())
    }

    /// What a `'` is set as.
    fn single_mark(&mut self, after: &[(usize, char)]) -> char {
        if self.after_digit() && !self.single {
            return '\'';
        }
        // An apostrophe and a closing mark are the same character, so only a mark that opens
        // has to be told apart: `'tis` and `'90s` open nothing, `'yes'` does.
        let opening = opens(self.last) && !self.after_digit() && closes_later(after);
        self.single = opening;
        if opening { '\u{2018}' } else { '\u{2019}' }
    }

    /// What a `"` is set as.
    fn double_mark(&mut self, after: &[(usize, char)]) -> char {
        if self.after_digit() && !self.double {
            return '"';
        }
        let opening = opens(self.last)
            && !self.after_digit()
            && after.first().is_some_and(|(_, next)| !next.is_whitespace());
        self.double = opening;
        if opening { '\u{201C}' } else { '\u{201D}' }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(line: &str) -> String {
        Set::new(line, None, false, |_| true).text
    }

    #[test]
    fn typewriter_marks_become_the_marks_a_compositor_sets() {
        for (written, shaped) in [
            ("Ship's log", "Ship\u{2019}s log"),
            ("the dogs' bowls", "the dogs\u{2019} bowls"),
            ("\"quoted\"", "\u{201C}quoted\u{201D}"),
            ("say \"yes\", then", "say \u{201C}yes\u{201D}, then"),
            ("a 'small' one", "a \u{2018}small\u{2019} one"),
            ("(\"in brackets\")", "(\u{201C}in brackets\u{201D})"),
            ("\"'both'\"", "\u{201C}\u{2018}both\u{2019}\u{201D}"),
            ("'90s", "\u{2019}90s"),
            ("'tis so", "\u{2019}tis so"),
            ("rock-'n'-roll", "rock-\u{2019}n\u{2019}-roll"),
            ("wait...", "wait\u{2026}"),
            ("... and then", "\u{2026} and then"),
            ("so... \"well\"", "so\u{2026} \u{201C}well\u{201D}"),
        ] {
            assert_eq!(set(written), shaped, "{written}");
        }
    }

    #[test]
    fn what_is_not_a_quotation_stays_as_typed() {
        for written in [
            // Feet and inches, minutes and seconds.
            "5' 10\"",
            "12\" disc",
            "40' 30\" N",
            // Dashes are the author's to choose.
            "5-7",
            "a -- b",
            "---",
            // Two full stops, or four and more, are not an ellipsis.
            "..",
            "....",
            ".....",
            "v1.2.3",
            "",
            "plain words",
        ] {
            assert_eq!(set(written), written);
        }
        // After a digit a mark closes the quotation that was opened, and only then.
        assert_eq!(set("\"5\""), "\u{201C}5\u{201D}");
        assert_eq!(set("'5'"), "\u{2018}5\u{2019}");
        assert_eq!(set("the \"5' rule\""), "the \u{201C}5' rule\u{201D}");
    }

    #[test]
    fn words_that_follow_something_do_not_open_with_an_apostrophe() {
        let after = |line: &str, before: char| Set::new(line, Some(before), false, |_| true).text;
        // After a formula, as after a letter.
        assert_eq!(after("'s value", 'x'), "\u{2019}s value");
        assert_eq!(after("\" it said", 'x'), "\u{201D} it said");
        assert_eq!(after("\"so\"", ' '), "\u{201C}so\u{201D}");
    }

    #[test]
    fn a_mark_the_font_lacks_stays_as_typed() {
        let without =
            |lacking: char, line: &str| Set::new(line, None, false, |c| c != lacking).text;
        // Without one of the four quotation marks none is set: a pair stays a pair.
        assert_eq!(
            without('\u{201C}', "Ship's \"log\"..."),
            "Ship's \"log\"\u{2026}"
        );
        assert_eq!(without('\u{2019}', "\"so\""), "\"so\"");
        assert_eq!(without('\u{2026}', "'wait'..."), "\u{2018}wait\u{2019}...");
    }

    #[test]
    fn an_offset_maps_back_to_the_line_given() {
        // The sharp s grows into two letters and the dotless i shrinks to one byte.
        let cased = Set::new("a\u{df}\u{131}z", None, true, |_| true);
        assert_eq!(cased.text, "ASSIZ");
        assert_eq!(
            [0, 1, 2, 3, 4].map(|byte| cased.source(byte)),
            [0, 1, 1, 3, 5]
        );
        // A curly mark is three bytes for one, an ellipsis three for three.
        let marked = Set::new("it's... \u{3b1}", None, false, |_| true);
        assert_eq!(marked.text, "it\u{2019}s\u{2026} \u{3b1}");
        let alpha = marked.text.find('\u{3b1}').unwrap();
        assert_eq!((alpha, marked.source(alpha)), (10, 8));
        assert_eq!(marked.source(marked.text.find('s').unwrap()), 3);
        assert_eq!(marked.source(marked.text.find('\u{2026}').unwrap()), 4);
        // An unchanged line needs no map.
        let plain = Set::new("plain \u{3b1}", None, false, |_| true);
        assert_eq!(plain.source(6), 6);
    }

    #[test]
    fn capitals_keep_their_marks() {
        let capitals = Set::new("ship's \"log\"...", None, true, |_| true);
        assert_eq!(capitals.text, "SHIP\u{2019}S \u{201C}LOG\u{201D}\u{2026}");
    }
}
