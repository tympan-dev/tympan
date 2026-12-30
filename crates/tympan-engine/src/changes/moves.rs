//! How things moved and how a route turned from what it was.

use super::*;

/// The displacement from `a` to `b`, if `b` is `a` elsewhere.
pub(super) fn displaced(a: Rect, b: Rect) -> Option<(i32, i32)> {
    let size = |r: Rect| (r.x1.saturating_sub(r.x0), r.y1.saturating_sub(r.y0));
    (size(a) == size(b)).then(|| (b.x0.saturating_sub(a.x0), b.y0.saturating_sub(a.y0)))
}

/// The displacement of a route whose every corner moved alike.
pub(super) fn translated(a: &[[Units; 2]], b: &[[Units; 2]]) -> Option<(i32, i32)> {
    let delta = |(p, q): (&[Units; 2], &[Units; 2])| {
        (q[0].0.saturating_sub(p[0].0), q[1].0.saturating_sub(p[1].0))
    };
    let first = a.iter().zip(b).next().map(delta)?;
    (a.len() == b.len() && a.iter().zip(b).map(delta).all(|d| d == first)).then_some(first)
}

/// The things that moved, gathered by displacement.
#[derive(Default)]
pub(super) struct Groups(BTreeMap<(bool, i32, i32), Vec<String>>);

impl Groups {
    pub(super) fn add(&mut self, named: bool, by: (i32, i32), id: String) {
        // `false < true`: what the edit names is listed first.
        self.0.entry((!named, by.0, by.1)).or_default().push(id);
    }

    pub(super) fn listed(self) -> Vec<Moved> {
        let mut all: Vec<Moved> = self
            .0
            .into_iter()
            .map(|((unnamed, dx, dy), ids)| Moved {
                dx: Units(dx),
                dy: Units(dy),
                named: !unnamed,
                ids,
            })
            .collect();
        // The larger groups first; the order of the keys settles the rest.
        all.sort_by_key(|g| (!g.named, std::cmp::Reverse(g.ids.len())));
        all
    }
}

/// A side of a box, as a reader says it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

impl Side {
    pub(super) fn word(self) -> &'static str {
        match self {
            Side::Left => "on the left",
            Side::Right => "on the right",
            Side::Top => "at the top",
            Side::Bottom => "at the bottom",
        }
    }

    /// The side of `r` nearest to an end of a route.
    pub(super) fn of(end: [Units; 2], r: Rect) -> Side {
        let far = |a: i32, b: i32| a.saturating_sub(b).saturating_abs();
        let [Units(x), Units(y)] = end;
        [
            (far(x, r.x0), Side::Left),
            (far(x, r.x1), Side::Right),
            (far(y, r.y0), Side::Top),
            (far(y, r.y1), Side::Bottom),
        ]
        .into_iter()
        .min_by_key(|&(d, _)| d)
        .map_or(Side::Left, |(_, side)| side)
    }
}

/// The way each leg runs.
pub(super) fn headings(points: &[[Units; 2]]) -> Vec<(i32, i32)> {
    points
        .iter()
        .zip(points.iter().skip(1))
        .map(|(p, q)| {
            (
                q[0].0.saturating_sub(p[0].0).signum(),
                q[1].0.saturating_sub(p[1].0).signum(),
            )
        })
        .collect()
}

/// On which side of `r` a leg runs past it: -1 before (left or above), 1 after, `None` when it
/// does not run past it.
pub(super) fn passes(p: [Units; 2], q: [Units; 2], r: Rect) -> Option<(bool, i32)> {
    let vertical = p[0] == q[0];
    let (across, a, b, low, high, from, to) = if vertical {
        (p[0].0, p[1].0, q[1].0, r.x0, r.x1, r.y0, r.y1)
    } else {
        (p[1].0, p[0].0, q[0].0, r.y0, r.y1, r.x0, r.x1)
    };
    if a.min(b) >= to || a.max(b) <= from {
        return None;
    }
    if across <= low {
        Some((vertical, -1))
    } else if across >= high {
        Some((vertical, 1))
    } else {
        None
    }
}

/// The boxes or timeline items of both versions by name, earlier and later.
pub(super) type Both = Vec<(String, Rect, Rect)>;

/// The inner legs that now run past the other side of a box.
pub(super) fn flips(before: &[[Units; 2]], after: &[[Units; 2]], boxes: &Both) -> Vec<String> {
    let legs = |points: &[[Units; 2]]| -> Vec<([Units; 2], [Units; 2])> {
        points
            .iter()
            .copied()
            .zip(points.iter().copied().skip(1))
            .collect()
    };
    let count = before.len().saturating_sub(1);
    let mut notes = Vec::new();
    for (i, ((a, b), (c, d))) in legs(before).into_iter().zip(legs(after)).enumerate() {
        // The first and last legs go where their ends are.
        if i == 0 || i.saturating_add(1) >= count {
            continue;
        }
        let mut now: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for (name, old, new) in boxes {
            let (Some((vertical, was)), Some((_, is))) = (passes(a, b, *old), passes(c, d, *new))
            else {
                continue;
            };
            let word = match (was == is, vertical, is) {
                (true, _, _) => continue,
                (false, true, 1) => "to the right of",
                (false, true, _) => "to the left of",
                (false, false, 1) => "below",
                (false, false, _) => "above",
            };
            now.entry(word).or_default().push(format!("'{name}'"));
        }
        for (word, names) in now {
            let leg = i.saturating_add(1);
            notes.push(format!("leg {leg} now passes {word} {}", names.join(", ")));
        }
    }
    notes
}

/// How a route changed, and in what words.
pub(super) fn route_change(
    before: &[[Units; 2]],
    after: &[[Units; 2]],
    ends: [(&str, Rect, Rect); 2],
    boxes: &Both,
) -> (RouteChange, Vec<String>) {
    let mut notes = Vec::new();
    let tips = [
        (before.first(), after.first(), "leaves"),
        (before.last(), after.last(), "enters"),
    ];
    for ((was, is, verb), (name, old, new)) in tips.into_iter().zip(ends) {
        if let (Some(&was), Some(&is)) = (was, is) {
            let (was, is) = (Side::of(was, old), Side::of(is, new));
            if was != is {
                notes.push(format!(
                    "{verb} '{name}' {} (was {})",
                    is.word(),
                    was.word()
                ));
            }
        }
    }
    let (was, is) = (headings(before), headings(after));
    if was != is {
        if notes.is_empty() {
            let (was, is) = (was.len(), is.len());
            notes.push(format!("takes another path: {is} leg(s), before {was}"));
        }
        return (RouteChange::Rerouted, notes);
    }
    notes.extend(flips(before, after, boxes));
    let change = if notes.is_empty() {
        RouteChange::Reshaped
    } else {
        RouteChange::Rerouted
    };
    (change, notes)
}
