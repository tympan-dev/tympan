//! Certified 0.10.0 connector incidence, scene-curve clearance, and first-class SoftBackdrop
//! zone / adaptive scallop envelope predicates (`#430`, `#431`, `#435`).
//!
//! Every predicate uses exact integer arithmetic (`i32`/`i64`) over admitted coordinates
//! (`|x|, |y| <= COORD_LIMIT`), zero floats, zero `as` casts, and translates axiom-free under
//! Charon + Aeneas for Lean 4 proof & calibration (`proofs/Proofs/Zone.lean`).

use crate::COORD_LIMIT;
use crate::curve::{CurvePiece, curve_meets_rect, pieces_meet, transverse_crossing};
use crate::geom::{self, Rect};

/// Minimum adaptive nine-slice scallop lobe margin: `22` scene units (`22 * 1024 = 22,528`).
pub const SCALLOP_MIN_MARGIN: i32 = 22_528;

/// Maximum adaptive nine-slice scallop lobe margin: `28` scene units (`28 * 1024 = 28,672`).
pub const SCALLOP_MAX_MARGIN: i32 = 28_672;

/// Exact integer gate for direct-ray boundary incidence angle `|theta_n| <= 31.98 deg < 32 deg`
/// (`#430`, `#431`):
/// `d_norm > 0` and `100 * d_tan^2 <= 39 * d_norm^2` over admitted coordinates.
#[must_use]
pub fn direct_incidence_cone_ok(d_tan: i32, d_norm: i32) -> bool {
    if d_norm <= 0 {
        return false;
    }
    if d_norm > COORD_LIMIT {
        return false;
    }
    if d_tan < -COORD_LIMIT {
        return false;
    }
    if d_tan > COORD_LIMIT {
        return false;
    }
    let dt = i64::from(d_tan);
    let dn = i64::from(d_norm);
    let lhs = 100 * (dt * dt);
    let rhs = 39 * (dn * dn);
    lhs <= rhs
}

/// True iff a curve piece keeps at least `INK_GAP` clearance from a foreign box (`G006`, `#430`).
#[must_use]
pub fn curve_box_clear(piece: CurvePiece, box_rect: Rect) -> bool {
    !curve_meets_rect(piece, box_rect)
}

/// True iff a curve piece keeps at least `INK_GAP` clearance from a label rectangle (`G007`, `#430`).
#[must_use]
pub fn curve_label_clear(piece: CurvePiece, label_rect: Rect) -> bool {
    !curve_meets_rect(piece, label_rect)
}

/// True iff two non-shared curve pieces either keep at least `INK_GAP` separation or intersect
/// strictly inside the proved `>= 30 deg` transverse crossing cone (`G008`, `#430`).
#[must_use]
pub fn curve_pair_clear(first: CurvePiece, second: CurvePiece) -> bool {
    if !pieces_meet(first, second) {
        return true;
    }
    transverse_crossing(first, second)
}

/// True iff a member box of a `BoxKind::SoftBackdrop` zone lies strictly inside its inner safe
/// envelope (`#435`).
#[must_use]
pub fn soft_backdrop_member_contained(member: Rect, inner: Rect) -> bool {
    if !geom::ordered(member) {
        return false;
    }
    if !geom::ordered(inner) {
        return false;
    }
    geom::contains(inner, member)
}

/// True iff a foreign solid box, framed `[key]` card, or foreign label keeps at least `gap`
/// clearance from a `BoxKind::SoftBackdrop` outer envelope (`#435`).
#[must_use]
pub fn soft_backdrop_foreign_disjoint(foreign: Rect, outer: Rect, gap: i32) -> bool {
    if !geom::ordered(foreign) {
        return false;
    }
    if !geom::ordered(outer) {
        return false;
    }
    if gap < 0 {
        return false;
    }
    if gap > COORD_LIMIT {
        return false;
    }
    if geom::gap_x(foreign, outer) >= gap {
        return true;
    }
    geom::gap_y(foreign, outer) >= gap
}

/// True iff a nine-slice adaptive scallop envelope `outer` strictly encloses `inner` with constant
/// lobe margin `margin` in `[22u, 28u]` (`#435`).
#[must_use]
pub fn adaptive_scallop_hull_ok(inner: Rect, outer: Rect, margin: i32) -> bool {
    if !geom::ordered(inner) {
        return false;
    }
    if !geom::ordered(outer) {
        return false;
    }
    if margin < SCALLOP_MIN_MARGIN {
        return false;
    }
    if margin > SCALLOP_MAX_MARGIN {
        return false;
    }
    if outer.x0 > inner.x0 - margin {
        return false;
    }
    if outer.y0 > inner.y0 - margin {
        return false;
    }
    if inner.x1 + margin > outer.x1 {
        return false;
    }
    inner.y1 + margin <= outer.y1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Point;

    #[test]
    fn direct_cone_and_zone_predicates_work() {
        // tan(31.98 deg)^2 ~= 0.39 -> d_tan = 62, d_norm = 100 => 100*3844 <= 39*10000 (384400 <= 390000).
        assert!(direct_incidence_cone_ok(62, 100));
        // d_tan = 63, d_norm = 100 => 396900 > 390000 -> rejected (> 32 deg).
        assert!(!direct_incidence_cone_ok(63, 100));
        assert!(!direct_incidence_cone_ok(0, 0));

        let inner = Rect {
            x0: 100 * 1024,
            y0: 100 * 1024,
            x1: 300 * 1024,
            y1: 200 * 1024,
        };
        let member = Rect {
            x0: 110 * 1024,
            y0: 110 * 1024,
            x1: 200 * 1024,
            y1: 180 * 1024,
        };
        let outer = Rect {
            x0: 76 * 1024,
            y0: 76 * 1024,
            x1: 324 * 1024,
            y1: 224 * 1024,
        };
        let foreign = Rect {
            x0: 340 * 1024,
            y0: 100 * 1024,
            x1: 420 * 1024,
            y1: 180 * 1024,
        };
        assert!(soft_backdrop_member_contained(member, inner));
        assert!(adaptive_scallop_hull_ok(inner, outer, 24 * 1024));
        assert!(!adaptive_scallop_hull_ok(inner, outer, 25 * 1024));
        assert!(soft_backdrop_foreign_disjoint(foreign, outer, 1024));

        let line = CurvePiece {
            p0: Point { x: 0, y: 0 },
            p3: Point { x: 50 * 1024, y: 0 },
            kind: crate::CurveKind::Line,
            half: 512,
        };
        assert!(curve_box_clear(line, foreign));
        assert!(curve_label_clear(line, foreign));
    }
}
