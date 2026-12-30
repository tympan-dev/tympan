//! W030 (`turns-away`): "Turns away" ([reading rules RFC]).
//!
//! An edge leaves a side of its source box that faces strictly away from its target box, or
//! enters a side of its target box that faces strictly away from its source box.
//!
//! In pure integer box-rectangle coordinates (skipping self-loops and overlapping/nested boxes):
//! - `E` faces away from `other` iff `other.x1 <= box_rect.x0` (`other` is wholly to the left);
//! - `W` faces away from `other` iff `other.x0 >= box_rect.x1` (`other` is wholly to the right);
//! - `S` faces away from `other` iff `other.y1 <= box_rect.y0` (`other` is wholly above);
//! - `N` faces away from `other` iff `other.y0 >= box_rect.y1` (`other` is wholly below).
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

/// Whether `side` of `rect` faces strictly away from `other`.
fn side_faces_away(rect: Rect, other: Rect, side: CompassSide) -> bool {
    match side {
        CompassSide::E => other.x1 <= rect.x0,
        CompassSide::W => other.x0 >= rect.x1,
        CompassSide::S => other.y1 <= rect.y0,
        CompassSide::N => other.y0 >= rect.y1,
    }
}

/// Pure integer evaluation for one edge: returns `(leaves_away, enters_away, total_faults)`.
fn evaluate_turns_away(
    from_rect: Rect,
    to_rect: Rect,
    leaves: CompassSide,
    enters: CompassSide,
) -> (bool, bool, usize) {
    let leaves_away = side_faces_away(from_rect, to_rect, leaves);
    let enters_away = side_faces_away(to_rect, from_rect, enters);
    let faults = usize::from(leaves_away).saturating_add(usize::from(enters_away));
    (leaves_away, enters_away, faults)
}

fn side_word(side: CompassSide) -> &'static str {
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

/// W030: every non-self-loop edge that leaves or enters a side facing away from its partner box.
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
        let (leaves_away, enters_away, faults) =
            evaluate_turns_away(from_rect, to_rect, leaves, enters);
        if faults == 0 {
            continue;
        }

        let item = ItemRef::Edge(edge_idx);
        let edge_id = figure.report_id(&item);
        let from_id = decl.from.value.as_str();
        let to_id = decl.to.value.as_str();
        let legs = corners.len().saturating_sub(1);
        let detail = match (leaves_away, enters_away) {
            (true, true) => format!(
                "leaves '{from_id}' on the {} (away from '{to_id}') and enters '{to_id}' on the \
                 {} (away from '{from_id}')",
                side_word(leaves),
                side_word(enters),
            ),
            (true, false) => format!(
                "leaves '{from_id}' on the {}, away from '{to_id}'",
                side_word(leaves),
            ),
            (false, true) => format!(
                "enters '{to_id}' on the {}, away from '{from_id}'",
                side_word(enters),
            ),
            (false, false) => continue,
        };
        let end_word = if faults == 1 { "end" } else { "ends" };
        let mut diagnostic = Diagnostic::new(
            Code::W030,
            format!(
                "'{edge_id}' {detail} ({faults} {end_word} turning away, limit 0). No cure was \
                 found."
            ),
        );
        diagnostic.subjects.push(figure.subject(
            Some(&item),
            &figure.edge_path(edge_idx),
            decl.span,
        ));
        diagnostic.measurements.set("ends", to_units(faults));
        diagnostic.measurements.set("limit", Units(0));
        diagnostic.measurements.set("legs", to_units(legs));
        found.push(diagnostic);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Independent oracle checking whether every point of `other` has strictly non-positive
    /// projection onto the outward normal from the opposite face of `rect`.
    fn oracle(
        from_rect: Rect,
        to_rect: Rect,
        leaves: CompassSide,
        enters: CompassSide,
    ) -> (bool, bool, usize) {
        let away = |a: Rect, b: Rect, side: CompassSide| -> bool {
            let (nx, ny) = match side {
                CompassSide::E => (1_i64, 0_i64),
                CompassSide::W => (-1, 0),
                CompassSide::S => (0, 1),
                CompassSide::N => (0, -1),
            };
            // The back face of `a` along `n` is the point of `a` with minimum projection onto `n`.
            let back_proj = [
                i64::from(a.x0) * nx + i64::from(a.y0) * ny,
                i64::from(a.x1) * nx + i64::from(a.y1) * ny,
            ]
            .into_iter()
            .min()
            .unwrap();
            // The frontmost point of `b` along `n` has maximum projection onto `n`.
            let other_max = [
                i64::from(b.x0) * nx + i64::from(b.y0) * ny,
                i64::from(b.x1) * nx + i64::from(b.y1) * ny,
            ]
            .into_iter()
            .max()
            .unwrap();
            other_max <= back_proj
        };
        let l = away(from_rect, to_rect, leaves);
        let e = away(to_rect, from_rect, enters);
        (l, e, usize::from(l) + usize::from(e))
    }

    #[test]
    fn agrees_with_independent_oracle_on_2000_generated_scenes() {
        let sides = [
            CompassSide::N,
            CompassSide::E,
            CompassSide::S,
            CompassSide::W,
        ];
        let mut seed: u64 = 0x7024_0030_face_b00c;
        let mut next = || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            i32::try_from((seed >> 33) % 20).unwrap_or(0)
        };
        let make_rect = |next: &mut dyn FnMut() -> i32| {
            let x0 = next() * 1024;
            let y0 = next() * 1024;
            let w = (1 + (next() % 6)) * 1024;
            let h = (1 + (next() % 6)) * 1024;
            Rect {
                x0,
                y0,
                x1: x0 + w,
                y1: y0 + h,
            }
        };
        for _ in 0..2000 {
            let from_rect = make_rect(&mut next);
            let to_rect = make_rect(&mut next);
            let leaves = sides[usize::try_from(next() % 4).unwrap_or(0)];
            let enters = sides[usize::try_from(next() % 4).unwrap_or(0)];
            assert_eq!(
                evaluate_turns_away(from_rect, to_rect, leaves, enters),
                oracle(from_rect, to_rect, leaves, enters),
                "{from_rect:?} -> {to_rect:?} ({leaves:?}, {enters:?})"
            );
        }
    }
}
