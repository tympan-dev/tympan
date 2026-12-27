//! Balanced lines: at which of its spaces a text is broken, so that its lines are even. Widths are
//! the caller's to measure, so that a line is judged by what it takes and not by its letters. No
//! word is cut and nothing but a space becomes a break.

/// The most places to break at, and the most bytes, that [`balanced`] looks at. Every line
/// between two places is measured once, so these bound the work on one text: at most 1225 lines
/// of at most 400 bytes. A longer one is not broken.
pub const MAX_SPACES: usize = 48;
/// See [`MAX_SPACES`].
pub const MAX_BYTES: usize = 400;

/// The most breaks [`wrap_to`] tries before picking the narrowest of them.
const MAX_WRAP_BREAKS: usize = 4;

/// The byte offsets of the spaces of `text` where a line may be broken: a single space with a
/// word on each side, not inside paired `` `...` `` code spans on one line, and, with `math`,
/// not between dollar signs.
#[must_use]
pub fn spaces(text: &str, math: bool) -> Vec<usize> {
    let mut out = Vec::new();
    let (mut in_math, mut in_code, mut escaped, mut before) = (false, false, false, None);
    let mut rest = text.chars();
    let mut at = 0usize;
    while let Some(c) = rest.next() {
        if in_code {
            if c == '`' {
                in_code = false;
            }
            escaped = false;
        } else if !in_math
            && c == '`'
            && !escaped
            && rest
                .as_str()
                .split('\n')
                .next()
                .is_some_and(|line| line.contains('`'))
        {
            in_code = true;
            escaped = false;
        } else {
            if math && c == '$' && !escaped {
                in_math = !in_math;
            }
            escaped = c == '\\' && !escaped;
        }
        let word = |c: Option<char>| c.is_some_and(|c| c != ' ' && c != '\n');
        if c == ' ' && !in_math && !in_code && word(before) && word(rest.clone().next()) {
            out.push(at);
        }
        before = Some(c);
        // Within the text, so this cannot reach the limit.
        at = at.saturating_add(c.len_utf8());
    }
    out
}

/// The least cost so far, and the offsets of the breaks it takes.
type Taken = Option<(i64, Vec<usize>)>;

/// Widths of lines, as [`measured`] gives them.
type Lines = Vec<Vec<Option<i64>>>;

/// A place where a line ends: an offset, and whether the text already breaks there.
#[derive(Clone, Copy)]
struct End {
    at: usize,
    kept: bool,
}

/// For one more line than `text` has, then two more, up to `most`: the spaces to turn into
/// breaks so that its widest line is as narrow as can be and, among those, its lines as even as
/// can be. The breaks it has are kept. `width` measures one line, and is asked once for each.
///
/// The list is shorter than `most` where there are not places enough, and empty where there are
/// more than [`MAX_SPACES`] places or [`MAX_BYTES`] bytes, or a line cannot be measured.
pub fn balanced(
    text: &str,
    math: bool,
    most: usize,
    width: &mut dyn FnMut(&str) -> Option<i32>,
) -> Vec<Vec<usize>> {
    let spaces = spaces(text, math);
    if spaces.is_empty() || spaces.len() > MAX_SPACES || text.len() > MAX_BYTES {
        return Vec::new();
    }
    let emphasis = emphasis_spans(text, math);
    let Some((ends, lines)) = measured(text, &spaces, &emphasis, width) else {
        return Vec::new();
    };
    (1..=most.min(spaces.len()))
        .map_while(|more| even(&ends, &lines, more))
        .collect()
}

/// The places where a line can end, and the width of the line from after end `i - 1` (0: the
/// start) to end `j`, as `lines[j][i]`, where no break that is kept stands between.
fn measured(
    text: &str,
    spaces: &[usize],
    emphasis: &[EmphasisSpan],
    width: &mut dyn FnMut(&str) -> Option<i32>,
) -> Option<(Vec<End>, Lines)> {
    let mut ends: Vec<End> = spaces.iter().map(|&at| End { at, kept: false }).collect();
    ends.extend(
        text.match_indices('\n')
            .map(|(at, _)| End { at, kept: true }),
    );
    ends.sort_by_key(|end| end.at);
    ends.push(End {
        at: text.len(),
        kept: true,
    });

    let mut lines = Vec::with_capacity(ends.len());
    for (j, to) in ends.iter().enumerate() {
        // Offsets and counts within the text: none can reach the limit.
        let mut from_each = vec![None; j.saturating_add(1)];
        for (i, slot) in from_each.iter_mut().enumerate().rev() {
            let after = i.checked_sub(1).and_then(|i| ends.get(i));
            let start = after.map_or(0, |end| end.at.saturating_add(1));
            let slice = text.get(start..to.at)?;
            let prefix = match after {
                Some(end) if !end.kept => open_marks(emphasis, end.at),
                _ => String::new(),
            };
            let suffix = if !to.kept {
                close_marks(emphasis, to.at)
            } else {
                String::new()
            };
            let measured_width = if prefix.is_empty() && suffix.is_empty() {
                width(slice)?
            } else {
                let mut closed = String::with_capacity(
                    prefix
                        .len()
                        .saturating_add(slice.len())
                        .saturating_add(suffix.len()),
                );
                closed.push_str(&prefix);
                closed.push_str(slice);
                closed.push_str(&suffix);
                width(&closed)?
            };
            *slot = Some(i64::from(measured_width));
            if after.is_some_and(|end| end.kept) {
                break;
            }
        }
        lines.push(from_each);
    }
    Some((ends, lines))
}

/// Breaks `text` at ASCII spaces into the fewest balanced lines (up to 4 breaks) whose widest
/// line is at most `limit`, or the narrowest of 1 to 4 breaks when none fits.
///
/// Leaves `text` unchanged when it is empty, already contains `\n`, has no breakable space,
/// exceeds [`MAX_SPACES`] or [`MAX_BYTES`], fits `limit` on a single line, or cannot be measured.
/// Spaces inside `$...$` (when `math` is true) and inside paired `` `...` `` code spans are never
/// broken. Paired `**bold**` and `*italic*` spans that cross a soft break are closed before `\n`
/// and reopened after it so the emphasis continues on the next line.
pub fn wrap_to(
    text: &str,
    math: bool,
    limit: i32,
    width: &mut dyn FnMut(&str) -> Option<i32>,
) -> String {
    if text.is_empty() || text.contains('\n') || limit <= 0 {
        return text.to_owned();
    }
    let spaces = spaces(text, math);
    if spaces.is_empty() || spaces.len() > MAX_SPACES || text.len() > MAX_BYTES {
        return text.to_owned();
    }
    let Some(single) = width(text) else {
        return text.to_owned();
    };
    if single <= limit {
        return text.to_owned();
    }
    let emphasis = emphasis_spans(text, math);
    let mut cached = |part: &str| {
        if part.len() == text.len() && part == text {
            Some(single)
        } else {
            width(part)
        }
    };
    let Some((ends, lines)) = measured(text, &spaces, &emphasis, &mut cached) else {
        return text.to_owned();
    };
    let max_breaks = MAX_WRAP_BREAKS.min(spaces.len());
    let limit = i64::from(limit);
    let mut narrowest: Option<(i64, Vec<usize>)> = None;
    for more in 1..=max_breaks {
        let Some((widest, at)) = even_widest(&ends, &lines, more) else {
            break;
        };
        if widest <= limit {
            return apply_breaks_with(text, &emphasis, &at);
        }
        if narrowest.as_ref().is_none_or(|(best, _)| widest < *best) {
            narrowest = Some((widest, at));
        }
    }
    match narrowest {
        Some((_, at)) => apply_breaks_with(text, &emphasis, &at),
        None => text.to_owned(),
    }
}

/// Replaces each ASCII space at the byte offsets in `breaks` with `\n`, closing and reopening any
/// enclosing `**bold**` or `*italic*` span across the break.
#[must_use]
pub fn apply_breaks(text: &str, math: bool, breaks: &[usize]) -> String {
    let emphasis = emphasis_spans(text, math);
    apply_breaks_with(text, &emphasis, breaks)
}

fn apply_breaks_with(text: &str, emphasis: &[EmphasisSpan], breaks: &[usize]) -> String {
    if breaks.is_empty() {
        return text.to_owned();
    }
    let mut sorted = breaks.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0_usize;
    for &at in &sorted {
        let Some(before) = text.get(cursor..at) else {
            return text.to_owned();
        };
        out.push_str(before);
        out.push_str(&close_marks(emphasis, at));
        out.push('\n');
        out.push_str(&open_marks(emphasis, at));
        cursor = at.saturating_add(1);
    }
    if let Some(tail) = text.get(cursor..) {
        out.push_str(tail);
    }
    out
}

/// One paired emphasis span within a single `\n`-separated line, outside math and code spans.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct EmphasisSpan {
    bold: bool,
    start: usize,
    end: usize,
}

fn open_marks(spans: &[EmphasisSpan], at: usize) -> String {
    let mut out = String::new();
    for span in spans {
        if span.start < at && at < span.end {
            out.push_str(if span.bold { "**" } else { "*" });
        }
    }
    out
}

fn close_marks(spans: &[EmphasisSpan], at: usize) -> String {
    let mut out = String::new();
    for span in spans.iter().rev() {
        if span.start < at && at < span.end {
            out.push_str(if span.bold { "**" } else { "*" });
        }
    }
    out
}

fn emphasis_spans(text: &str, math: bool) -> Vec<EmphasisSpan> {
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

/// The widest line and break offsets for `more` breaks, as [`balanced`] says.
fn even_widest(ends: &[End], lines: &[Vec<Option<i64>>], more: usize) -> Option<(i64, Vec<usize>)> {
    let widest = best(ends, lines, more, &|so_far: i64, line| {
        Some(so_far.max(line))
    })?
    .0;
    let even = best(ends, lines, more, &|so_far: i64, line| {
        let short = widest.checked_sub(line).filter(|&short| short >= 0)?;
        Some(so_far.saturating_add(short.saturating_mul(short)))
    })?;
    Some((widest, even.1))
}

/// The spaces for `more` breaks, as [`balanced`] says.
fn even(ends: &[End], lines: &[Vec<Option<i64>>], more: usize) -> Option<Vec<usize>> {
    even_widest(ends, lines, more).map(|(_, at)| at)
}

/// The least cost of ending lines so that `more` of the ends taken are not kept ones, and the
/// ends so taken. `add` gives the cost with one more line, or `None` for a line not allowed.
fn best(
    ends: &[End],
    lines: &[Vec<Option<i64>>],
    more: usize,
    add: &dyn Fn(i64, i64) -> Option<i64>,
) -> Option<(i64, Vec<usize>)> {
    // For each end, by the number of new breaks up to and with it.
    let mut found: Vec<Vec<Taken>> = Vec::with_capacity(ends.len());
    for (end, from_each) in ends.iter().zip(lines) {
        let mut here: Vec<Taken> = vec![None; more.saturating_add(1)];
        for (i, line) in from_each.iter().enumerate() {
            let Some(line) = *line else { continue };
            for used in 0..=more {
                let before = match i.checked_sub(1) {
                    Some(i) => found.get(i).and_then(|f| f.get(used)).cloned().flatten(),
                    None => (used == 0).then(|| (0, Vec::new())),
                };
                let Some((cost, mut taken)) = before else {
                    continue;
                };
                let used = used.saturating_add(usize::from(!end.kept));
                let (Some(slot), Some(cost)) = (here.get_mut(used), add(cost, line)) else {
                    continue;
                };
                if slot.as_ref().is_none_or(|(had, _)| cost < *had) {
                    if !end.kept {
                        taken.push(end.at);
                    }
                    *slot = Some((cost, taken));
                }
            }
        }
        found.push(here);
    }
    found.pop()?.pop()?
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A width by letters, an `m` as wide as four.
    fn wide(line: &str) -> Option<i32> {
        let each = |c| if c == 'm' { 4 } else { 1 };
        Some(line.chars().map(each).sum())
    }

    fn broken(text: &str, math: bool, more: usize) -> Option<String> {
        let at = balanced(text, math, more, &mut wide)
            .into_iter()
            .nth(more.checked_sub(1)?)?;
        let mut bytes = text.as_bytes().to_vec();
        for i in at {
            bytes[i] = b'\n';
        }
        String::from_utf8(bytes).ok()
    }

    #[test]
    fn lines_are_even_by_the_width_given_not_by_letters() {
        assert_eq!(
            broken("aaaa bbbb cccc dddd", false, 1).unwrap(),
            "aaaa bbbb\ncccc dddd"
        );
        assert_eq!(
            broken("mmm aaaa bbbb cccc", false, 1).unwrap(),
            "mmm\naaaa bbbb cccc"
        );
        assert_eq!(
            broken("aa bb cc dd ee ff", false, 2).unwrap(),
            "aa bb\ncc dd\nee ff"
        );
    }

    #[test]
    fn each_line_is_measured_once_and_a_text_past_the_bound_not_at_all() {
        let mut asked = Vec::new();
        let mut count = |line: &str| {
            asked.push(line.to_owned());
            wide(line)
        };
        assert_eq!(balanced("a bb ccc dddd", false, 3, &mut count).len(), 3);
        assert_eq!(asked.len(), 10);
        let words = "a ".repeat(MAX_SPACES) + "a";
        assert_eq!(balanced(&words, false, 3, &mut wide).len(), 3);
        let words = words + " a";
        assert!(balanced(&words, false, 3, &mut |_| panic!("measured")).is_empty());
        let long = "a".repeat(MAX_BYTES) + " a";
        assert!(balanced(&long, false, 3, &mut |_| panic!("measured")).is_empty());
    }

    #[test]
    fn a_break_that_is_there_is_kept() {
        assert_eq!(broken("aa\nbbbb cccc", false, 1).unwrap(), "aa\nbbbb\ncccc");
    }

    #[test]
    fn no_word_is_cut_and_only_a_single_space_between_words_breaks() {
        assert_eq!(broken("antidisestablishment", false, 1), None);
        assert_eq!(broken("a  b", false, 1), None);
        assert_eq!(broken(" a", false, 1), None);
        assert_eq!(broken("one two", false, 2), None);
        assert_eq!(spaces("so $a + b$ is \\$ 5", true), [2, 10, 13, 16]);
        assert_eq!(spaces("$a b$", false), [2]);
    }

    #[test]
    fn code_spans_are_never_broken_while_unpaired_or_escaped_backticks_do_not_lock_spaces() {
        assert_eq!(spaces("accepts `POST /v1/orders` now", false), [7, 25]);
        assert_eq!(spaces("run `echo $a b` here", true), [3, 15]);
        assert_eq!(spaces("an \\`escaped a b` span", false), [2, 12, 14, 17]);
        assert_eq!(spaces("an unpaired `a b c", false), [2, 11, 14, 16]);
        assert_eq!(spaces("math $a `b c$ d` e", true), [4, 13, 16]);
    }

    #[test]
    fn wrap_to_keeps_fitting_lines_and_explicit_breaks() {
        assert_eq!(wrap_to("short label", false, 11, &mut wide), "short label");
        assert_eq!(
            wrap_to("already\nbroken long line", false, 5, &mut |_| {
                panic!("should not measure text with explicit newline")
            }),
            "already\nbroken long line"
        );
        assert_eq!(
            wrap_to("singleword", false, 3, &mut |_| {
                panic!("should not measure text with no breakable spaces")
            }),
            "singleword"
        );
        assert_eq!(wrap_to("a b", false, 0, &mut wide), "a b");
    }

    #[test]
    fn wrap_to_picks_fewest_balanced_breaks_that_fit_and_falls_back_to_narrowest() {
        // Fits in 1 break (2 lines of 9 <= 10).
        assert_eq!(
            wrap_to("aaaa bbbb cccc dddd", false, 10, &mut wide),
            "aaaa bbbb\ncccc dddd"
        );
        // Needs 2 breaks (3 lines of 5 <= 6).
        assert_eq!(
            wrap_to("aa bb cc dd ee ff", false, 6, &mut wide),
            "aa bb\ncc dd\nee ff"
        );
        // Needs 4 breaks (5 lines of 2 <= 3).
        assert_eq!(
            wrap_to("aa bb cc dd ee", false, 3, &mut wide),
            "aa\nbb\ncc\ndd\nee"
        );
        // None of 1..=4 fits (long word of width 12 > limit 6): picks narrowest of 1..=4,
        // and ties keep fewer breaks rather than needlessly splitting the shorter tail.
        assert_eq!(
            wrap_to("longcompound a b", false, 6, &mut wide),
            "longcompound\na b"
        );
        // Five 4-letter words with limit 2: none of 1..=4 fits, and 4 breaks (widest 4) is
        // strictly narrower than 1..=3 breaks (widest 9..14).
        assert_eq!(
            wrap_to("aaaa bbbb cccc dddd eeee", false, 2, &mut wide),
            "aaaa\nbbbb\ncccc\ndddd\neeee"
        );
        // Six 2-letter words with limit 2: 2, 3, and 4 breaks all have widest 5, so 2 breaks wins.
        assert_eq!(
            wrap_to("aa bb cc dd ee ff", false, 2, &mut wide),
            "aa bb\ncc dd\nee ff"
        );
    }

    #[test]
    fn wrap_to_respects_math_code_spans_and_bounds() {
        assert_eq!(
            wrap_to("value $a + b$ here", true, 10, &mut wide),
            "value\n$a + b$\nhere"
        );
        assert_eq!(
            wrap_to("send `POST /v1/orders` now", false, 16, &mut wide),
            "send\n`POST /v1/orders`\nnow"
        );
        // Exceeding MAX_SPACES or MAX_BYTES returns unchanged without measuring.
        let too_many_spaces = "a ".repeat(MAX_SPACES + 1) + "a";
        assert_eq!(
            wrap_to(&too_many_spaces, false, 4, &mut |_| panic!("measured")),
            too_many_spaces
        );
        let too_long = "a".repeat(MAX_BYTES) + " a";
        assert_eq!(
            wrap_to(&too_long, false, 4, &mut |_| panic!("measured")),
            too_long
        );
        // If measurement fails, returns unchanged.
        assert_eq!(wrap_to("one two", false, 3, &mut |_| None), "one two");
    }

    #[test]
    fn wrap_to_continues_bold_and_italic_spans_across_soft_breaks() {
        // Measure without counting emphasis delimiters, matching rendered width.
        let mut rendered_width = |line: &str| {
            let plain = line.replace("**", "").replace('*', "");
            wide(&plain)
        };
        assert_eq!(
            wrap_to("**aaaa bbbb cccc dddd**", false, 10, &mut rendered_width),
            "**aaaa bbbb**\n**cccc dddd**"
        );
        assert_eq!(
            wrap_to("*aaaa bbbb cccc dddd*", false, 10, &mut rendered_width),
            "*aaaa bbbb*\n*cccc dddd*"
        );
        assert_eq!(
            wrap_to("**aaaa *bbbb cccc* dddd**", false, 10, &mut rendered_width),
            "**aaaa *bbbb***\n***cccc* dddd**"
        );
        // Author-written newline stops wrapping and does not close/reopen.
        assert_eq!(
            wrap_to("**aaaa\nbbbb**", false, 4, &mut rendered_width),
            "**aaaa\nbbbb**"
        );
        // Unpaired or non-flanking asterisks are left untouched.
        assert_eq!(
            wrap_to("0..* aaaa bbbb cccc", false, 10, &mut rendered_width),
            "0..* aaaa\nbbbb cccc"
        );
    }
}
