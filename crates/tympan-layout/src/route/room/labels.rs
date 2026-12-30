//! Where on its route an edge's label goes, and the length of leg it needs there.

use std::collections::BTreeMap;

use tympan_model::id::Name;

use crate::block::{add, sub};
use crate::labels;
use crate::place::{Arrangement, Measured};
use crate::ports::sideways;
use crate::route::plans::chain;
use crate::route::types::{Home, Pen, Plan, Shape, Way, fixed_gap, frame};

/// A plan, the clear stretch of its leg, and its label's width.
type Stretch = (usize, i64, i64, i64);

/// Which end of a route its label is by: `None` for a straight line, which has one leg for
/// both. An elbow's label is on its level leg. A Z's is at the end whose box has fewer ports,
/// so that the labels of a fork or a join stand where the lines are apart.
pub(in crate::route) fn label_end(way: Way, [from, to]: [usize; 2]) -> Option<bool> {
    match way.shape {
        Shape::Straight => None,
        Shape::Lane(_) | Shape::Loop | Shape::Detour | Shape::Via => Some(from > to),
        Shape::Elbow => Some(!sideways(way.leave)),
        Shape::Channel(_) => Some(from > to),
    }
}

/// The length a label needs of the leg it is beside.
pub(in crate::route) fn label_need(pen: Pen, text: &labels::Text, level: bool, head: bool) -> i64 {
    // A head at `from` is allowed for on whatever leg: the room asked is then never too small.
    let body = if level {
        add(text.width, add(pen.label_margin, pen.label_margin))
    } else {
        add(text.height(), add(pen.label_gap, pen.label_gap))
    };
    add(
        add(body, if head { pen.head_length } else { 0 }),
        pen.tail_length,
    )
}

/// What a row gap has for a label beside an upright leg over what keeps it clear: as much
/// line above and below the label as a level line has before and after its own. Nothing in a
/// gap the author pinned.
pub(in crate::route) fn air(measured: &Measured<'_>, plan: &Plan<'_>, gap: usize) -> i64 {
    if fixed_gap(measured, plan.grid, false, gap).is_some() {
        return 0;
    }
    if plan.tight {
        return 0;
    }
    let pen = plan.pen;
    let more = sub(pen.label_margin, pen.label_gap).max(0);
    add(more, more)
}

/// Level legs that leave one box, or enter one, carry their labels in one column: each is
/// centred on the stretch all of them have. This is for labels no gap has given a place.
pub(in crate::route) fn align_homes<'a>(
    measured: &Measured<'_>,
    plans: &[Plan<'a>],
    points: &[Option<Vec<(i64, i64)>>],
    homes: &mut BTreeMap<usize, Home>,
) {
    let mut groups: BTreeMap<(&'a Name, bool), Vec<Stretch>> = BTreeMap::new();
    for (&p, &(leg, home)) in homes.iter() {
        let (Some(plan), Some(Some(corners))) = (plans.get(p), points.get(p)) else {
            continue;
        };
        let (Some(&[a, b]), Some(text)) = (
            corners.windows(2).nth(leg),
            measured.labels.get(&plan.number),
        ) else {
            continue;
        };
        if home.is_some() || a.1 != b.1 {
            continue;
        }
        // The end it shares with more of the other labelled edges.
        let shared = |name: &Name, source: bool| {
            plans
                .iter()
                .filter(|other| measured.labels.contains_key(&other.number))
                .filter(|other| {
                    let end = if source {
                        &other.decl.from
                    } else {
                        &other.decl.to
                    };
                    &end.value == name
                })
                .count()
        };
        let (from, to) = (&plan.decl.from.value, &plan.decl.to.value);
        let target = shared(to, false) > shared(from, true);
        let name = if target { to } else { from };
        // What the leg has clear of its ends and its head.
        let pen = plan.pen;
        let head = if leg.saturating_add(2) == corners.len() {
            pen.head_length
        } else {
            0
        };
        let tail = if leg == 0 { pen.tail_length } else { 0 };
        let (low, high) = if a.0 <= b.0 {
            (
                add(a.0, add(pen.label_margin, tail)),
                sub(b.0, add(pen.label_margin, head)),
            )
        } else {
            (
                add(b.0, add(pen.label_margin, head)),
                sub(a.0, add(pen.label_margin, tail)),
            )
        };
        groups
            .entry((name, target))
            .or_default()
            .push((p, low, high, text.width));
    }
    for group in groups.into_values() {
        let low = group.iter().map(|g| g.1).max().unwrap_or(0);
        let high = group.iter().map(|g| g.2).min().unwrap_or(0);
        let width = group.iter().map(|g| g.3).max().unwrap_or(0);
        if group.len() > 1 && sub(high, low) >= width {
            for (p, ..) in group {
                if let Some((_, home)) = homes.get_mut(&p) {
                    *home = Some((low, high));
                }
            }
        }
    }
}

/// A leg is cut by the borders of the containers its ends are in. Returns the longest piece,
/// and the piece outside all of them, which is what a wider gap lengthens.
pub(in crate::route) fn stretches(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    plan: &Plan<'_>,
    a: (i64, i64),
    b: (i64, i64),
) -> (i64, i64) {
    let level = a.1 == b.1;
    let (from, to) = if level { (a.0, b.0) } else { (a.1, b.1) };
    let (low, high) = (from.min(to), from.max(to));
    let mut cuts = vec![low, high];
    let mut outside = (low, high);
    for end in [&plan.decl.from.value, &plan.decl.to.value] {
        let holders = chain(measured, end)
            .into_iter()
            .skip(1)
            .take_while(|&name| Some(name) != plan.grid);
        for holder in holders {
            let r = frame(arrangement, holder);
            let (near, far) = if level {
                (i64::from(r.x0), i64::from(r.x1))
            } else {
                (i64::from(r.y0), i64::from(r.y1))
            };
            for cut in [near, far] {
                if low < cut && cut < high {
                    cuts.push(cut);
                }
            }
            // The container holds one end of the leg: the outside starts past it.
            if near <= low && far < high {
                outside.0 = outside.0.max(far);
            }
            if far >= high && near > low {
                outside.1 = outside.1.min(near);
            }
        }
    }
    cuts.sort_unstable();
    let longest = cuts
        .windows(2)
        .filter_map(|w| match w {
            [a, b] => Some(sub(*b, *a)),
            _ => None,
        })
        .max()
        .unwrap_or(0);
    (longest, sub(outside.1, outside.0).max(0))
}
