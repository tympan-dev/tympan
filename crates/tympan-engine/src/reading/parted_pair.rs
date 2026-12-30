//! W032 (`parted-pair`): "Parted pair" ([reading rules RFC]).
//!
//! A reciprocal pair of edges (`a>b` and `b>a`) meets its boxes on different sides instead of
//! sharing facing sides.
//!
//! Pure integer function of [`Figure`] and [`Placed`], without float or clock.
//!
//! [reading rules RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-reading-rules.md

use std::collections::BTreeMap;

use tympan_kernel::{Rect, Role, SUBUNITS_PER_UNIT};
use tympan_model::diag::{Code, CompassSide, Diagnostic, Units};
use tympan_model::figure::Figure;
use tympan_model::id::{ItemRef, Name};
use tympan_model::placed::Placed;

use crate::pipeline::routes;
use crate::route_facts;

/// An edge end summary for pairing between two boxes `lo < hi`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct EdgeSides {
    edge: usize,
    /// Side touched on `lo`.
    on_lo: CompassSide,
    /// Side touched on `hi`.
    on_hi: CompassSide,
}

/// One parted reciprocal pair `(fwd_edge, rev_edge, parted_ends)`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Parted {
    fwd: EdgeSides,
    rev: EdgeSides,
    mismatches: usize,
}

/// Pure integer evaluation of one unordered box pair `{lo, hi}`: matches exact same-side
/// reciprocal pairs first, then pairs any remaining opposite-direction edges in index order and
/// reports their side mismatches (1 or 2).
fn evaluate_group(fwd: &[EdgeSides], rev: &[EdgeSides]) -> Vec<Parted> {
    let mut rev_used = vec![false; rev.len()];
    let mut fwd_unmatched = Vec::new();
    for &f in fwd {
        let matched = rev.iter().enumerate().find(|&(j, r)| {
            !rev_used.get(j).copied().unwrap_or(true) && r.on_lo == f.on_lo && r.on_hi == f.on_hi
        });
        if let Some((j, _)) = matched {
            if let Some(slot) = rev_used.get_mut(j) {
                *slot = true;
            }
        } else {
            fwd_unmatched.push(f);
        }
    }
    let rev_unmatched: Vec<EdgeSides> = rev
        .iter()
        .enumerate()
        .filter(|&(j, _)| !rev_used.get(j).copied().unwrap_or(true))
        .map(|(_, &r)| r)
        .collect();

    fwd_unmatched
        .into_iter()
        .zip(rev_unmatched)
        .filter_map(|(f, r)| {
            let mismatches =
                usize::from(f.on_lo != r.on_lo).saturating_add(usize::from(f.on_hi != r.on_hi));
            (mismatches > 0).then_some(Parted {
                fwd: f,
                rev: r,
                mismatches,
            })
        })
        .collect()
}

fn side_letter(side: CompassSide) -> &'static str {
    match side {
        CompassSide::N => "n",
        CompassSide::E => "e",
        CompassSide::S => "s",
        CompassSide::W => "w",
    }
}

fn to_units(count: usize) -> Units {
    Units(
        i32::try_from(count)
            .unwrap_or(i32::MAX)
            .saturating_mul(SUBUNITS_PER_UNIT),
    )
}

/// W032: every reciprocal edge pair whose two edges leave/enter on different sides of their boxes.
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
    let box_index: BTreeMap<&Name, usize> = figure
        .boxes
        .iter()
        .enumerate()
        .map(|(i, decl)| (&decl.name.value, i))
        .collect();

    let mut groups: BTreeMap<(usize, usize), (Vec<EdgeSides>, Vec<EdgeSides>)> = BTreeMap::new();
    for (edge_idx, points) in routes(placed) {
        let Some(decl) = figure.edges.get(edge_idx) else {
            continue;
        };
        if decl.from.value == decl.to.value {
            continue;
        }
        let (Some(&from_rect), Some(&to_rect)) = (
            box_rects.get(&decl.from.value),
            box_rects.get(&decl.to.value),
        ) else {
            continue;
        };
        let (Some(&from_idx), Some(&to_idx)) = (
            box_index.get(&decl.from.value),
            box_index.get(&decl.to.value),
        ) else {
            continue;
        };
        let corners = route_facts::collapse_legs(&points);
        let (Some(&start_pt), Some(&end_pt)) = (corners.first(), corners.last()) else {
            continue;
        };
        let leaves = match corners.get(1) {
            Some(&next) => route_facts::side_of(start_pt, next, from_rect),
            None => route_facts::nearest_side(start_pt, from_rect),
        };
        let enters = match corners.len().checked_sub(2).and_then(|i| corners.get(i)) {
            Some(&prev) => route_facts::side_of(end_pt, prev, to_rect),
            None => route_facts::nearest_side(end_pt, to_rect),
        };
        if from_idx < to_idx {
            groups
                .entry((from_idx, to_idx))
                .or_default()
                .0
                .push(EdgeSides {
                    edge: edge_idx,
                    on_lo: leaves,
                    on_hi: enters,
                });
        } else {
            groups
                .entry((to_idx, from_idx))
                .or_default()
                .1
                .push(EdgeSides {
                    edge: edge_idx,
                    on_lo: enters,
                    on_hi: leaves,
                });
        }
    }

    let mut parted_all = Vec::new();
    for (fwd, rev) in groups.values() {
        if fwd.is_empty() || rev.is_empty() {
            continue;
        }
        parted_all.extend(evaluate_group(fwd, rev));
    }
    parted_all.sort_by_key(|p| (p.fwd.edge.min(p.rev.edge), p.fwd.edge.max(p.rev.edge)));

    let mut found = Vec::with_capacity(parted_all.len());
    for parted in parted_all {
        let (first, second) = if parted.fwd.edge < parted.rev.edge {
            (parted.fwd, parted.rev)
        } else {
            (parted.rev, parted.fwd)
        };
        let (Some(decl_a), Some(decl_b)) =
            (figure.edges.get(first.edge), figure.edges.get(second.edge))
        else {
            continue;
        };
        let item_a = ItemRef::Edge(first.edge);
        let item_b = ItemRef::Edge(second.edge);
        let id_a = figure.report_id(&item_a);
        let id_b = figure.report_id(&item_b);
        let end_word = if parted.mismatches == 1 {
            "end"
        } else {
            "ends"
        };
        let mut diagnostic = Diagnostic::new(
            Code::W032,
            format!(
                "Reciprocal edges '{id_a}' ({}/{}) and '{id_b}' ({}/{}) meet their boxes on \
                 different sides ({} parted {end_word}, limit 0). No cure was found.",
                side_letter(first.on_lo),
                side_letter(first.on_hi),
                side_letter(second.on_lo),
                side_letter(second.on_hi),
                parted.mismatches,
            ),
        );
        diagnostic.subjects.push(figure.subject(
            Some(&item_a),
            &figure.edge_path(first.edge),
            decl_a.span,
        ));
        diagnostic.subjects.push(figure.subject(
            Some(&item_b),
            &figure.edge_path(second.edge),
            decl_b.span,
        ));
        diagnostic
            .measurements
            .set("parted_ends", to_units(parted.mismatches));
        diagnostic.measurements.set("limit", Units(0));
        found.push(diagnostic);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Independent oracle using explicit remaining vectors.
    fn oracle(fwd: &[EdgeSides], rev: &[EdgeSides]) -> Vec<Parted> {
        let mut rem_fwd: Vec<EdgeSides> = Vec::new();
        let mut rem_rev: Vec<EdgeSides> = rev.to_vec();
        for &f in fwd {
            if let Some(pos) = rem_rev
                .iter()
                .position(|r| r.on_lo == f.on_lo && r.on_hi == f.on_hi)
            {
                rem_rev.remove(pos);
            } else {
                rem_fwd.push(f);
            }
        }
        let pairs = rem_fwd.len().min(rem_rev.len());
        let mut out = Vec::new();
        for i in 0..pairs {
            let f = rem_fwd[i];
            let r = rem_rev[i];
            let m = usize::from(f.on_lo != r.on_lo) + usize::from(f.on_hi != r.on_hi);
            assert!(m > 0);
            out.push(Parted {
                fwd: f,
                rev: r,
                mismatches: m,
            });
        }
        out
    }

    #[test]
    fn agrees_with_independent_oracle_on_2000_generated_groups() {
        let sides = [
            CompassSide::N,
            CompassSide::E,
            CompassSide::S,
            CompassSide::W,
        ];
        let mut seed: u64 = 0xba12_0032_1122_3344;
        let mut next = || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            usize::try_from(seed >> 33).unwrap_or(0)
        };
        for _ in 0..2000 {
            let nf = next() % 5;
            let nr = next() % 5;
            let fwd: Vec<EdgeSides> = (0..nf)
                .map(|i| EdgeSides {
                    edge: i,
                    on_lo: sides[next() % 4],
                    on_hi: sides[next() % 4],
                })
                .collect();
            let rev: Vec<EdgeSides> = (0..nr)
                .map(|i| EdgeSides {
                    edge: nf + i,
                    on_lo: sides[next() % 4],
                    on_hi: sides[next() % 4],
                })
                .collect();
            assert_eq!(evaluate_group(&fwd, &rev), oracle(&fwd, &rev));
        }
    }
}
