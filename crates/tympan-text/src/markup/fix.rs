//! The repairs of the faults.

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
