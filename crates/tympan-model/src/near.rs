//! Which name a misspelt one stands for: of a key or an id in a source, or of a colour, a style,
//! a text role, a theme or a shape of a kit.

/// The candidate most likely meant: at most a third of the word's letters differ (at least one,
/// at most three), where a swap of neighbours counts once and case not at all. Of equally close
/// ones, the first.
pub fn closest<'a>(word: &str, candidates: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    within(word, candidates)
        .into_iter()
        .min_by_key(|&(d, _)| d)
        .map(|(_, candidate)| candidate)
}

/// The one candidate that is close to the word, by the rule of [`closest`]; `None` when there is
/// none or more than one.
pub fn only<'a>(word: &str, candidates: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    match within(word, candidates)[..] {
        [(_, candidate)] => Some(candidate),
        _ => None,
    }
}

/// `; did you mean `x`?` for the one close name, else a full stop.
pub fn ending<'a>(word: &str, candidates: impl IntoIterator<Item = &'a str>) -> String {
    only(word, candidates).map_or_else(|| ".".to_owned(), |c| format!("; did you mean `{c}`?"))
}

/// `; its word is `x`.`: what a kit or Tympan calls the thing another word names.
#[must_use]
pub fn its(word: &str, name: &str) -> String {
    format!("; its {word} is `{name}`.")
}

/// The candidates close to the word, each with its distance, a name listed twice taken once.
fn within<'a>(word: &str, candidates: impl IntoIterator<Item = &'a str>) -> Vec<(usize, &'a str)> {
    const LONGEST: usize = 64;
    let mut close: Vec<(usize, &'a str)> = Vec::new();
    if word.len() > LONGEST {
        return close;
    }
    let word: Vec<char> = word.to_lowercase().chars().collect();
    let limit = word.len().saturating_div(3).clamp(1, 3);
    for candidate in candidates {
        if candidate.len() > LONGEST || candidate.len().abs_diff(word.len()) > limit {
            continue;
        }
        let other: Vec<char> = candidate.to_lowercase().chars().collect();
        let d = distance(&word, &other);
        // A suggestion that keeps no letter of the word says nothing.
        if d <= limit && d < word.len() && close.iter().all(|&(_, had)| had != candidate) {
            close.push((d, candidate));
        }
    }
    close
}

/// Optimal string alignment distance.
fn distance(a: &[char], b: &[char]) -> usize {
    let mut before: Vec<usize> = Vec::new();
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    let mut last_x = None;
    for (i, &x) in a.iter().enumerate() {
        let mut row = vec![i.saturating_add(1)];
        let mut last_y = None;
        for (j, &y) in b.iter().enumerate() {
            let at = |v: &[usize], k: usize| v.get(k).copied().unwrap_or(usize::MAX);
            let mut d = at(&previous, j)
                .saturating_add(usize::from(x != y))
                .min(at(&previous, j.saturating_add(1)).saturating_add(1))
                .min(at(&row, j).saturating_add(1));
            if last_x == Some(y) && last_y == Some(x) {
                d = d.min(at(&before, j.saturating_sub(1)).saturating_add(1));
            }
            row.push(d);
            last_y = Some(y);
        }
        before = std::mem::replace(&mut previous, row);
        last_x = Some(x);
    }
    previous.last().copied().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::{closest, only};

    #[test]
    fn only_one_close_name_is_meant() {
        assert_eq!(only("oragne", ["orange", "green"]), Some("orange"));
        assert_eq!(only("Red", ["red", "jade"]), Some("red"));
        assert_eq!(only("bat", ["cat", "bar"]), None);
        assert_eq!(only("puce", ["orange", "green"]), None);
        assert_eq!(only("boxes", ["box", "box"]), None);
        assert_eq!(only("boxs", ["box", "box"]), Some("box"));
        assert_eq!(closest("bat", ["cat", "bar"]), Some("cat"));
    }
}
