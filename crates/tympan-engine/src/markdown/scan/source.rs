//! The lines of a Markdown file as the scanner sees them: quotes, lists, fences and code.

/// One line of the file.
pub(super) struct Line<'a> {
    pub(super) number: usize,
    pub(super) start: usize,
    /// Without its ending, and without a byte order mark.
    pub(super) text: &'a str,
    pub(super) ending: &'static str,
    pub(super) next: usize,
}

pub(super) fn lines(file: &str) -> Vec<Line<'_>> {
    let mut start: usize = 0;
    let mut out = Vec::new();
    for (index, whole) in file.split_inclusive('\n').enumerate() {
        let (text, ending) = match whole.strip_suffix('\n') {
            Some(text) => match text.strip_suffix('\r') {
                Some(text) => (text, "\r\n"),
                None => (text, "\n"),
            },
            None => (whole, ""),
        };
        let next = start.saturating_add(whole.len());
        let bare = text.strip_prefix('\u{feff}').filter(|_| index == 0);
        out.push(Line {
            number: index.saturating_add(1),
            start: start.saturating_add(text.len().saturating_sub(bare.unwrap_or(text).len())),
            text: bare.unwrap_or(text),
            ending,
            next,
        });
        start = next;
    }
    out
}

/// A line without its block quote and list marks, and how deep it was in each.
pub(super) struct Stripped<'a> {
    pub(super) quotes: usize,
    pub(super) listed: bool,
    /// The column the text starts in, a tab counting four.
    pub(super) indent: usize,
    pub(super) rest: &'a str,
}

pub(super) fn strip(line: &str) -> Stripped<'_> {
    let mut rest = line;
    let mut quotes: usize = 0;
    loop {
        let trimmed = rest.trim_start_matches(' ');
        match trimmed.strip_prefix('>') {
            Some(after) if rest.len().saturating_sub(trimmed.len()) <= 3 => {
                quotes = quotes.saturating_add(1);
                rest = after.strip_prefix(' ').unwrap_or(after);
            }
            _ => break,
        }
    }
    let trimmed = rest.trim_start_matches([' ', '\t']);
    let mut indent = columns(before(rest, trimmed));
    let after_digits = trimmed.trim_start_matches(|c: char| c.is_ascii_digit());
    let item = if after_digits.len() < trimmed.len() {
        after_digits.strip_prefix(['.', ')'])
    } else {
        trimmed.strip_prefix(['-', '*', '+'])
    };
    match item.filter(|after| after.is_empty() || after.starts_with([' ', '\t'])) {
        Some(after) => {
            let content = after.trim_start_matches([' ', '\t']);
            indent = indent.saturating_add(columns(before(trimmed, content)));
            Stripped {
                quotes,
                listed: true,
                indent,
                rest: content,
            }
        }
        None => Stripped {
            quotes,
            listed: false,
            indent,
            rest: trimmed,
        },
    }
}

/// What of `whole` comes before its end `tail`.
pub(super) fn before<'a>(whole: &'a str, tail: &str) -> &'a str {
    whole
        .get(..whole.len().saturating_sub(tail.len()))
        .unwrap_or_default()
}

/// The columns a text takes, a tab counting four.
pub(super) fn columns(text: &str) -> usize {
    text.chars().fold(0, |sum, c| {
        sum.saturating_add(if c == '\t' { 4 } else { 1 })
    })
}

/// An open code fence.
pub(super) struct Fence {
    pub(super) mark: char,
    pub(super) length: usize,
    pub(super) quotes: usize,
    /// A line with text indented less than this has left the fence's container.
    pub(super) floor: usize,
}

pub(super) fn fence_of(rest: &str) -> Option<(char, usize, &str)> {
    let mark = rest.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let after = rest.trim_start_matches(mark);
    let length = rest.len().saturating_sub(after.len());
    (length >= 3 && !(mark == '`' && after.contains('`'))).then_some((mark, length, after))
}

/// The line with inline code blanked, byte for byte, carrying a span left open to the next
/// line.
pub(super) fn without_code(line: &str, open: &mut Option<usize>, later: &[Line<'_>]) -> String {
    // The byte ranges to blank.
    let mut code: Vec<(usize, usize)> = Vec::new();
    let mut from = open.map(|_| 0);
    let mut rest = line;
    while let Some(found) = rest.find('`') {
        let run = rest.get(found..).unwrap_or_default();
        let after = run.trim_start_matches('`');
        let length = run.len().saturating_sub(after.len());
        let at = line.len().saturating_sub(run.len());
        let end = line.len().saturating_sub(after.len());
        match *open {
            Some(opened) if opened == length => {
                code.push((from.unwrap_or(0), end));
                *open = None;
                from = None;
            }
            Some(_) => {}
            None => {
                let closes = runs(after).any(|run| run == length)
                    || later
                        .iter()
                        .take_while(|l| !l.text.trim().is_empty())
                        .any(|l| runs(l.text).any(|run| run == length));
                if closes {
                    *open = Some(length);
                    from = Some(at);
                }
            }
        }
        rest = after;
    }
    if let Some(from) = from {
        code.push((from, line.len()));
    }
    let mut out = String::with_capacity(line.len());
    for (at, c) in line.char_indices() {
        if code.iter().any(|&(from, to)| from <= at && at < to) {
            out.extend(std::iter::repeat_n(' ', c.len_utf8()));
        } else {
            out.push(c);
        }
    }
    out
}

/// The lengths of the runs of backticks in a text.
pub(super) fn runs(text: &str) -> impl Iterator<Item = usize> + '_ {
    text.split(|c| c != '`')
        .map(str::len)
        .filter(|&length| length > 0)
}
