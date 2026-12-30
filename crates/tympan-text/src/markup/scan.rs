//! Where delimiters open and close in a line.

pub(super) fn non_space_before(s: &str, at: usize) -> bool {
    s.get(..at)
        .and_then(|head| head.chars().next_back())
        .is_some_and(|c| !c.is_whitespace())
}

pub(super) fn non_space_after(s: &str, at: usize) -> bool {
    s.get(at..)
        .and_then(|tail| tail.chars().next())
        .is_some_and(|c| !c.is_whitespace())
}

pub(super) fn skip_escape(s: &str, i: usize) -> Option<(char, usize)> {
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

pub(super) fn skip_code(s: &str, i: usize) -> Option<usize> {
    let rest = s.get(i..)?;
    if !rest.starts_with('`') {
        return None;
    }
    let close = rest.get(1..)?.find('`')?;
    Some(i.saturating_add(1).saturating_add(close).saturating_add(1))
}

pub(super) fn find_close_bold(s: &str, from: usize) -> Option<usize> {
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

pub(super) fn find_close_italic(s: &str, from: usize, in_bold: bool) -> Option<usize> {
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
