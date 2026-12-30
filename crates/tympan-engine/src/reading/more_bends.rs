//! W028 (`more-bends-than-needed`): "More bends than needed" ([reading rules RFC]).
//!
//! Measures bends beyond the minimum possible for the two sides joined (`leaves`, `enters`):
//! - opposite sides (`N`↔`S`, `E`↔`W`): 0 bends;
//! - perpendicular sides (`N`/`S` ↔ `E`/`W`): 1 bend;
//! - same side (`leaves == enters`): 2 bends.
//!
//! Branches of a shared bus stem (tree fork) require 2 bends by design (stem, distributor bar,
//! drop), so a shared stem has minimum 2 bends. Self-loops are skipped.
//!
//! When aligning one of the edge's boxes with `align_with` removes a Z-step, that tried fix
//! (formerly `W006`) is attached; otherwise the message says "No cure was found."
//!
//! Pure integer function of [`Figure`] and [`Placed`], without float or clock.
//!
//! [reading rules RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-reading-rules.md

use std::collections::BTreeMap;

use tympan_kernel::{Rect, Role, SUBUNITS_PER_UNIT};
use tympan_model::diag::{Code, CompassSide, Diagnostic, Fix, Units};
use tympan_model::figure::Figure;
use tympan_model::id::{ItemRef, Name};
use tympan_model::placed::Placed;

use crate::pipeline::{routes, stems};
use crate::route_facts;
use crate::taste::{Tries, align_with_cure};

/// Minimum possible orthogonal bends for the two sides joined.
fn min_bends_for_sides(leaves: CompassSide, enters: CompassSide, is_shared_stem: bool) -> usize {
    let base = match (leaves, enters) {
        (CompassSide::N, CompassSide::S)
        | (CompassSide::S, CompassSide::N)
        | (CompassSide::E, CompassSide::W)
        | (CompassSide::W, CompassSide::E) => 0,
        (a, b) if a == b => 2,
        _ => 1,
    };
    if is_shared_stem { base.max(2) } else { base }
}

/// Pure integer evaluation: returns `(excess_bends, min_bends)`.
fn evaluate_bends(
    leaves: CompassSide,
    enters: CompassSide,
    bends: usize,
    is_shared_stem: bool,
) -> (usize, usize) {
    let min_bends = min_bends_for_sides(leaves, enters, is_shared_stem);
    (bends.saturating_sub(min_bends), min_bends)
}

fn side_name(side: CompassSide) -> &'static str {
    match side {
        CompassSide::N => "top",
        CompassSide::E => "right",
        CompassSide::S => "bottom",
        CompassSide::W => "left",
    }
}

fn to_units(count: usize) -> Units {
    Units(
        i32::try_from(count)
            .unwrap_or(i32::MAX)
            .saturating_mul(SUBUNITS_PER_UNIT),
    )
}

/// W028: every non-self-loop edge with bends beyond the least for the two sides it joins.
pub(crate) fn findings(figure: &Figure, placed: &Placed, tries: &mut Tries<'_>) -> Vec<Diagnostic> {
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
    let stem_map = stems(placed);
    let mut found = Vec::new();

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
        let bends = corners.len().saturating_sub(2);
        let is_shared_stem = stem_map.contains_key(&edge_idx);
        let (excess, min_bends) = evaluate_bends(leaves, enters, bends, is_shared_stem);
        if excess == 0 {
            continue;
        }

        let item = ItemRef::Edge(edge_idx);
        let edge_id = figure.report_id(&item);
        let bend_word = if bends == 1 { "bend" } else { "bends" };
        let cure = align_with_cure(figure, placed, edge_idx, &points, tries);
        let message = match &cure {
            Some((name, what, _, _)) => format!(
                "'{edge_id}' has {bends} {bend_word} ({excess} beyond the least of {min_bends} \
                 for {} to {}): {what} on box '{}' removes the step.",
                side_name(leaves),
                side_name(enters),
                name.as_str()
            ),
            None => format!(
                "'{edge_id}' has {bends} {bend_word} ({excess} beyond the least of {min_bends} \
                 for {} to {}, limit 0). No cure was found.",
                side_name(leaves),
                side_name(enters),
            ),
        };
        let mut diagnostic = Diagnostic::new(Code::W028, message);
        diagnostic.subjects.push(figure.subject(
            Some(&item),
            &figure.edge_path(edge_idx),
            decl.span,
        ));
        diagnostic
            .measurements
            .set("excess_bends", to_units(excess));
        diagnostic.measurements.set("limit", Units(0));
        diagnostic.measurements.set("bends", to_units(bends));
        diagnostic
            .measurements
            .set("min_bends", to_units(min_bends));
        if let Some((name, what, edits, canvas)) = cure {
            diagnostic.fixes.push(Fix::tried(
                format!("Set {what} on box '{}'", name.as_str()),
                edits,
                0,
                Some(canvas),
            ));
        }
        found.push(diagnostic);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Independent oracle using outward normal dot products to classify side pairs.
    fn oracle(
        leaves: CompassSide,
        enters: CompassSide,
        bends: usize,
        is_shared_stem: bool,
    ) -> (usize, usize) {
        let normal = |s: CompassSide| -> (i32, i32) {
            match s {
                CompassSide::N => (0, -1),
                CompassSide::S => (0, 1),
                CompassSide::E => (1, 0),
                CompassSide::W => (-1, 0),
            }
        };
        let (lx, ly) = normal(leaves);
        let (ex, ey) = normal(enters);
        let dot = lx * ex + ly * ey;
        let base = if dot == -1 {
            0
        } else if dot == 0 {
            1
        } else {
            2
        };
        let min = if is_shared_stem && base < 2 { 2 } else { base };
        (bends.saturating_sub(min), min)
    }

    #[test]
    fn agrees_with_independent_oracle_on_2000_generated_routes() {
        let sides = [
            CompassSide::N,
            CompassSide::E,
            CompassSide::S,
            CompassSide::W,
        ];
        let mut seed: u64 = 0xbe4d_0028_a1b2_c3d4;
        let mut next = || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            usize::try_from(seed >> 33).unwrap_or(0)
        };
        for _ in 0..2000 {
            let leaves = sides[next() % 4];
            let enters = sides[next() % 4];
            let bends = next() % 8;
            let stem = next() % 3 == 0;
            assert_eq!(
                evaluate_bends(leaves, enters, bends, stem),
                oracle(leaves, enters, bends, stem),
                "{leaves:?} -> {enters:?}, bends={bends}, stem={stem}"
            );
        }
    }
}
