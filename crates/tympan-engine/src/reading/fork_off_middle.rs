//! W035 (`fork-off-middle`): "Fork off its middle" ([reading rules RFC]).
//!
//! A parent box with two or more children in one row (strictly above or below it) or one column
//! (strictly left or right of it), via fan-out or fan-in edges, sits off the middle of its
//! children so that the two arms exceed 2 to 1 (`arm_short <= 0 || arm_long > 2 * arm_short`).
//!
//! Pure integer function of [`Figure`] and [`Placed`], without float or clock.
//!
//! [reading rules RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-reading-rules.md

use std::collections::{BTreeMap, BTreeSet};

use tympan_kernel::{Rect, Role, SUBUNITS_PER_UNIT};
use tympan_model::diag::{Code, Diagnostic, Units};
use tympan_model::figure::Figure;
use tympan_model::id::{ItemRef, Name};
use tympan_model::placed::Placed;

use crate::findings::number;

/// Measured off-middle fork geometry.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct ForkEval {
    /// Distance from children's midpoint rounded up to whole units (primary measure).
    off_middle: Units,
    /// Allowed distance (`floor(span / 6)`) in whole units.
    limit: Units,
    /// Longer arm in sub-units.
    arm_long: i64,
    /// Shorter arm in sub-units (clamped at 0 when parent is outside the children's span).
    arm_short: i64,
    /// How far beyond the 2:1 boundary (for picking the worst fork on a box).
    excess_quad: i64,
}

/// Pure integer evaluation of a fork given `parent_mid2 = p0 + p1` and `child_mids2` (`c0 + c1`
/// for each child in one row/column).
fn evaluate_fork(parent_mid2: i64, child_mids2: &[i64]) -> Option<ForkEval> {
    if child_mids2.len() < 2 {
        return None;
    }
    let left2 = child_mids2.iter().copied().min()?;
    let right2 = child_mids2.iter().copied().max()?;
    let span2 = right2.saturating_sub(left2);
    if span2 <= 0 {
        return None;
    }
    let arm_left2 = parent_mid2.saturating_sub(left2);
    let arm_right2 = right2.saturating_sub(parent_mid2);
    let arm_short2 = arm_left2.min(arm_right2);
    let arm_long2 = arm_left2.max(arm_right2);
    if arm_short2 > 0 && arm_long2 <= arm_short2.saturating_mul(2) {
        return None;
    }
    // `d4 = 4 * |parent_mid - children_mid|`. Condition `arm_long > 2 * arm_short` is exact
    // `3 * d4 > span2` (and also holds whenever `arm_short <= 0`).
    let d4 = parent_mid2
        .saturating_mul(2)
        .saturating_sub(left2.saturating_add(right2))
        .saturating_abs();
    let unit4 = 4 * i64::from(SUBUNITS_PER_UNIT);
    let off_whole = d4
        .saturating_add(unit4.saturating_sub(1))
        .checked_div(unit4)
        .unwrap_or_default();
    let limit_whole = span2
        .checked_div(12 * i64::from(SUBUNITS_PER_UNIT))
        .unwrap_or_default();
    let off_middle = Units(
        i32::try_from(off_whole)
            .unwrap_or(i32::MAX)
            .saturating_mul(SUBUNITS_PER_UNIT),
    );
    let limit = Units(
        i32::try_from(limit_whole)
            .unwrap_or(i32::MAX)
            .saturating_mul(SUBUNITS_PER_UNIT),
    );
    let excess_quad = d4.saturating_mul(3).saturating_sub(span2);
    Some(ForkEval {
        off_middle,
        limit,
        arm_long: arm_long2 / 2,
        arm_short: arm_short2.max(0) / 2,
        excess_quad,
    })
}

fn mid_x2(r: Rect) -> i64 {
    i64::from(r.x0).saturating_add(i64::from(r.x1))
}

fn mid_y2(r: Rect) -> i64 {
    i64::from(r.y0).saturating_add(i64::from(r.y1))
}

/// Whether all rectangles in `rects` share one horizontal row band (`max(y0) < min(y1)`).
fn one_row(rects: &[Rect]) -> bool {
    let max_y0 = rects.iter().map(|r| r.y0).max().unwrap_or(0);
    let min_y1 = rects.iter().map(|r| r.y1).min().unwrap_or(0);
    max_y0 < min_y1
}

/// Whether all rectangles in `rects` share one vertical column band (`max(x0) < min(x1)`).
fn one_column(rects: &[Rect]) -> bool {
    let max_x0 = rects.iter().map(|r| r.x0).max().unwrap_or(0);
    let min_x1 = rects.iter().map(|r| r.x1).min().unwrap_or(0);
    max_x0 < min_x1
}

fn check_neighbors<'a>(
    parent_rect: Rect,
    neighbors: &[(&'a Name, Rect)],
) -> Option<(ForkEval, Vec<&'a Name>)> {
    let mut below = Vec::new();
    let mut above = Vec::new();
    let mut right = Vec::new();
    let mut left = Vec::new();
    for &(name, r) in neighbors {
        if r.y0 >= parent_rect.y1 {
            below.push((name, r));
        } else if r.y1 <= parent_rect.y0 {
            above.push((name, r));
        } else if r.x0 >= parent_rect.x1 {
            right.push((name, r));
        } else if r.x1 <= parent_rect.x0 {
            left.push((name, r));
        }
    }

    let mut best: Option<(ForkEval, Vec<&'a Name>)> = None;
    let mut consider = |group: Vec<(&'a Name, Rect)>, horizontal: bool| {
        if group.len() < 2 {
            return;
        }
        let rects: Vec<Rect> = group.iter().map(|&(_, r)| r).collect();
        let aligned = if horizontal {
            one_row(&rects)
        } else {
            one_column(&rects)
        };
        if !aligned {
            return;
        }
        let p_mid2 = if horizontal {
            mid_x2(parent_rect)
        } else {
            mid_y2(parent_rect)
        };
        let c_mids2: Vec<i64> = rects
            .iter()
            .map(|&r| if horizontal { mid_x2(r) } else { mid_y2(r) })
            .collect();
        if let Some(eval) = evaluate_fork(p_mid2, &c_mids2) {
            let names: Vec<&'a Name> = group.into_iter().map(|(n, _)| n).collect();
            let replace = best
                .as_ref()
                .is_none_or(|(prev, _)| eval.excess_quad > prev.excess_quad);
            if replace {
                best = Some((eval, names));
            }
        }
    };

    consider(below, true);
    consider(above, true);
    consider(right, false);
    consider(left, false);
    best
}

/// W035: parent boxes whose fan-out or fan-in fork sits off the middle of its children.
pub(crate) fn findings(figure: &Figure, placed: &Placed) -> Vec<Diagnostic> {
    if figure.charts().standalone().is_some()
        || figure.sequence().is_some()
        || figure.timeline().is_some()
    {
        return Vec::new();
    }

    let mut box_rects: BTreeMap<&Name, Rect> = BTreeMap::new();
    for (item, what) in placed.scene().items.iter().zip(placed.items().iter()) {
        if item.role == Role::Box
            && let ItemRef::Box(name) = what
        {
            box_rects.insert(name, item.rect);
        }
    }

    let mut outgoing: BTreeMap<&Name, BTreeSet<&Name>> = BTreeMap::new();
    let mut incoming: BTreeMap<&Name, BTreeSet<&Name>> = BTreeMap::new();
    for edge in &figure.edges {
        if edge.from.value == edge.to.value {
            continue;
        }
        outgoing
            .entry(&edge.from.value)
            .or_default()
            .insert(&edge.to.value);
        incoming
            .entry(&edge.to.value)
            .or_default()
            .insert(&edge.from.value);
    }

    let mut found = Vec::new();
    for decl in &figure.boxes {
        let name = &decl.name.value;
        let Some(&parent_rect) = box_rects.get(name) else {
            continue;
        };
        let out_peers: Vec<(&Name, Rect)> = outgoing
            .get(name)
            .into_iter()
            .flatten()
            .filter_map(|&other| Some((other, *box_rects.get(other)?)))
            .collect();
        let in_peers: Vec<(&Name, Rect)> = incoming
            .get(name)
            .into_iter()
            .flatten()
            .filter_map(|&other| Some((other, *box_rects.get(other)?)))
            .collect();
        let out_best = check_neighbors(parent_rect, &out_peers);
        let in_best = check_neighbors(parent_rect, &in_peers);
        let chosen = match (out_best, in_best) {
            (Some(a), Some(b)) => {
                if a.0.excess_quad >= b.0.excess_quad {
                    Some((a, "children"))
                } else {
                    Some((b, "sources"))
                }
            }
            (Some(a), None) => Some((a, "children")),
            (None, Some(b)) => Some((b, "sources")),
            (None, None) => None,
        };
        let Some(((eval, peers), kind_word)) = chosen else {
            continue;
        };

        let peer_list: Vec<String> = peers.iter().map(|n| format!("'{}'", n.as_str())).collect();
        let fmt_u = |v: i64| number(i32::try_from(v).unwrap_or(i32::MAX));
        let mut diagnostic = Diagnostic::new(
            Code::W035,
            format!(
                "'{}' is {} units off the middle of its {} {kind_word} ({}) (limit {} units; arms \
                 {} and {}, over 2 to 1). No cure was found.",
                name.as_str(),
                number(eval.off_middle.0),
                peers.len(),
                peer_list.join(", "),
                number(eval.limit.0),
                fmt_u(eval.arm_long),
                fmt_u(eval.arm_short),
            ),
        );
        diagnostic.subjects.push(figure.subject(
            Some(&ItemRef::Box(name.clone())),
            &decl.name.path,
            decl.name.span,
        ));
        diagnostic.measurements.set("off_middle", eval.off_middle);
        diagnostic.measurements.set("limit", eval.limit);
        diagnostic.measurements.set(
            "arm_long",
            Units(i32::try_from(eval.arm_long).unwrap_or(i32::MAX)),
        );
        diagnostic.measurements.set(
            "arm_short",
            Units(i32::try_from(eval.arm_short).unwrap_or(i32::MAX)),
        );
        found.push(diagnostic);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Independent i128 oracle checking exact `6 * |p - mid| > span` and `off_middle > limit`.
    fn oracle(parent_mid2: i64, child_mids2: &[i64]) -> Option<(i32, i32)> {
        if child_mids2.len() < 2 {
            return None;
        }
        let l = i128::from(*child_mids2.iter().min()?);
        let r = i128::from(*child_mids2.iter().max()?);
        let s = r - l;
        if s <= 0 {
            return None;
        }
        let p = i128::from(parent_mid2);
        let d4 = (2 * p - (l + r)).abs();
        if 3 * d4 <= s {
            return None;
        }
        let off_units = (d4 + 4095) / 4096;
        let lim_units = s / 12288;
        assert!(off_units > lim_units);
        Some((
            i32::try_from(off_units * 1024).unwrap_or(i32::MAX),
            i32::try_from(lim_units * 1024).unwrap_or(i32::MAX),
        ))
    }

    #[test]
    fn agrees_with_independent_oracle_on_2000_generated_forks() {
        let mut seed: u64 = 0xf024_0035_abcd_ef01;
        let mut next = || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            i64::try_from((seed >> 33) % 400).unwrap_or(0)
        };
        for _ in 0..2000 {
            let count = usize::try_from(1 + (next() % 5)).unwrap_or(1);
            let p = next() * 512;
            let children: Vec<i64> = (0..count).map(|_| next() * 512).collect();
            let got = evaluate_fork(p, &children).map(|e| (e.off_middle.0, e.limit.0));
            assert_eq!(got, oracle(p, &children), "p={p}, children={children:?}");
        }
    }

    #[test]
    fn exact_two_to_one_boundary() {
        // Children at 0 and 120 units (doubled: 0 and 240*1024). Midpoint = 60.
        let children = [0, 240 * 1024];
        // Parent at 40 units (arms 40 and 80 = exact 2:1): clean.
        assert!(evaluate_fork(80 * 1024, &children).is_none());
        // Parent 1 sub-unit further left: fires with off_middle = 21 > limit = 20.
        let eval = evaluate_fork(80 * 1024 - 2, &children).expect("fires");
        assert_eq!(eval.off_middle, Units(21 * 1024));
        assert_eq!(eval.limit, Units(20 * 1024));
    }
}
