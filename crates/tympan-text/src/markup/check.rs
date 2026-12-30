//! What a label's markup is refused for.

use super::Fault;
use super::scan::{find_close_bold, find_close_italic, non_space_after, skip_escape};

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
