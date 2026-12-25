//! Balanced lines: at which of its spaces a text is broken, so that its lines are even. Widths are
//! the caller's to measure, so that a line is judged by what it takes and not by its letters. No
//! word is cut and nothing but a space becomes a break.

/// The most places to break at, and the most bytes, that [`balanced`] looks at. Every line
/// between two places is measured once, so these bound the work on one text: at most 1225 lines
/// of at most 400 bytes. A longer one is not broken.
pub const MAX_SPACES: usize = 48;
/// See [`MAX_SPACES`].
pub const MAX_BYTES: usize = 400;

/// The byte offsets of the spaces of `text` where a line may be broken: a single space with a
/// word on each side and, with `math`, not between dollar signs.
#[must_use]
pub fn spaces(text: &str, math: bool) -> Vec<usize> {
    let mut out = Vec::new();
    let (mut inside, mut escaped, mut before) = (false, false, None);
    let mut rest = text.chars();
    let mut at = 0usize;
    while let Some(c) = rest.next() {
        if math && c == '$' && !escaped {
            inside = !inside;
        }
        escaped = c == '\\' && !escaped;
        let word = |c: Option<char>| c.is_some_and(|c| c != ' ' && c != '\n');
        if c == ' ' && !inside && word(before) && word(rest.clone().next()) {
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
    let Some((ends, lines)) = measured(text, &spaces, width) else {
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
            *slot = Some(i64::from(width(text.get(start..to.at)?)?));
            if after.is_some_and(|end| end.kept) {
                break;
            }
        }
        lines.push(from_each);
    }
    Some((ends, lines))
}

/// The spaces for `more` breaks, as [`balanced`] says.
fn even(ends: &[End], lines: &[Vec<Option<i64>>], more: usize) -> Option<Vec<usize>> {
    let widest = best(ends, lines, more, &|so_far: i64, line| {
        Some(so_far.max(line))
    })?
    .0;
    let even = best(ends, lines, more, &|so_far: i64, line| {
        let short = widest.checked_sub(line).filter(|&short| short >= 0)?;
        Some(so_far.saturating_add(short.saturating_mul(short)))
    })?;
    Some(even.1)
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
}
