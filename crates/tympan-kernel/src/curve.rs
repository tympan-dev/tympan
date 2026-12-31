//! Certified straight, angled, quadratic and cubic Bézier curve geometry.
//!
//! Every function here uses exact integer arithmetic (`i32`/`i64`/`i128`) over admitted
//! coordinates (`|x|, |y| <= COORD_LIMIT = 2^27`). Soundness rests on two classical identities
//! proved over the rationals in `proofs/Proofs/CurveGeom.lean`:
//!
//! 1. **Bernstein Convex Hull:** every point of `BezierSweeps(piece, t)` for `t in [0, 1]` lies
//!    inside `control_hull_ink(piece)`, giving zero outward port-normal protrusion.
//! 2. **Wang-Trisection `L_inf` Flatness:**
//!    - Quadratic: `|Q(t) - L(t)| <= |2*ctrl - p0 - p3| / 4`
//!    - Cubic: `|C(t) - L(t)| <= max(|3*c1 - 2*p0 - p3|, |3*c2 - p0 - 2*p3|) / 4`
//!
//!    Each bound is rounded outward (`(d + 3) / 4`), so every point of `BezierSweeps(piece, t)`
//!    lies inside the anisotropic swept chord of half-extents `(half + err.x, half + err.y)`.
//! 3. **4-Axis Minkowski/Helly SAT:** two anisotropically swept chords meet within `INK_GAP` iff
//!    they overlap along `{e_x, e_y, n_1, n_2}`.

use crate::INK_GAP;
use crate::geom::{self, Point, Rect};
use crate::snap::{floor_div, narrow, times};

/// The geometric kind of a [`CurvePiece`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CurveKind {
    /// Straight segment from `p0` to `p3` (axis-aligned or angled): `wang_err = (0, 0)`.
    Line,
    /// Quadratic Bézier `p0 -> ctrl -> p3`.
    Quad {
        /// The single control point.
        ctrl: Point,
    },
    /// Cubic Bézier `p0 -> c1 -> c2 -> p3`.
    Cubic {
        /// First interior control point.
        c1: Point,
        /// Second interior control point.
        c2: Point,
    },
}

/// One curve piece with its stroke half-width (rounded up).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CurvePiece {
    /// Start point.
    pub p0: Point,
    /// End point.
    pub p3: Point,
    /// Curve shape between `p0` and `p3`.
    pub kind: CurveKind,
    /// Half stroke width, in sub-units (`0 <= half <= HALF_LIMIT`).
    pub half: i32,
}

/// Outward-rounded integer `L_inf` deviation `(err_x, err_y)` of a curve from its chord `p0..p3`.
///
/// Exact on admitted coordinates (`|coord| <= 2^27`): `v1, v2 <= 3 * 2^28`, so
/// `(max + 3) / 4 <= 3 * 2^26`, which fits in `i32` without clamping or overflow.
#[must_use]
pub fn wang_err(piece: CurvePiece) -> Point {
    match piece.kind {
        CurveKind::Line => Point { x: 0, y: 0 },
        CurveKind::Quad { ctrl } => Point {
            x: quad_err_1d(piece.p0.x, ctrl.x, piece.p3.x),
            y: quad_err_1d(piece.p0.y, ctrl.y, piece.p3.y),
        },
        CurveKind::Cubic { c1, c2 } => Point {
            x: cubic_err_1d(piece.p0.x, c1.x, c2.x, piece.p3.x),
            y: cubic_err_1d(piece.p0.y, c1.y, c2.y, piece.p3.y),
        },
    }
}

/// Quadratic 1D flatness bound: `ceil(|2 * ctrl - p0 - p3| / 4)`.
#[must_use]
pub fn quad_err_1d(a: i32, ctrl: i32, b: i32) -> i32 {
    let twice = times(i64::from(ctrl), 2);
    let diff = twice
        .saturating_sub(i64::from(a))
        .saturating_sub(i64::from(b));
    ceil_div4(abs_i64(diff))
}

/// Cubic 1D Wang-Trisection flatness bound:
/// `ceil(max(|3 * c1 - 2 * p0 - p3|, |3 * c2 - p0 - 2 * p3|) / 4)`.
#[must_use]
pub fn cubic_err_1d(a: i32, c1: i32, c2: i32, b: i32) -> i32 {
    let a64 = i64::from(a);
    let b64 = i64::from(b);
    let v1 = abs_i64(
        times(i64::from(c1), 3)
            .saturating_sub(times(a64, 2))
            .saturating_sub(b64),
    );
    let v2 = abs_i64(
        times(i64::from(c2), 3)
            .saturating_sub(a64)
            .saturating_sub(times(b64, 2)),
    );
    ceil_div4(greater_i64(v1, v2))
}

fn abs_i64(v: i64) -> i64 {
    if v < 0 { 0_i64.saturating_sub(v) } else { v }
}

fn ceil_div4(v: i64) -> i32 {
    if v <= 0 {
        0
    } else {
        narrow(floor_div(v.saturating_add(3), 4))
    }
}

fn lesser_i32(a: i32, b: i32) -> i32 {
    if a <= b { a } else { b }
}

fn greater_i32(a: i32, b: i32) -> i32 {
    if a >= b { a } else { b }
}

fn lesser_i64(a: i64, b: i64) -> i64 {
    if a <= b { a } else { b }
}

fn greater_i64(a: i64, b: i64) -> i64 {
    if a >= b { a } else { b }
}

/// The axis-aligned bounding box of all control points of `piece`, grown outward by `piece.half`.
/// By the Bernstein convex-hull property, every point of the swept curve lies inside this rect.
#[must_use]
pub fn control_hull_ink(piece: CurvePiece) -> Rect {
    let (lo_x, hi_x, lo_y, hi_y) = match piece.kind {
        CurveKind::Line => (
            lesser_i32(piece.p0.x, piece.p3.x),
            greater_i32(piece.p0.x, piece.p3.x),
            lesser_i32(piece.p0.y, piece.p3.y),
            greater_i32(piece.p0.y, piece.p3.y),
        ),
        CurveKind::Quad { ctrl } => (
            lesser_i32(lesser_i32(piece.p0.x, piece.p3.x), ctrl.x),
            greater_i32(greater_i32(piece.p0.x, piece.p3.x), ctrl.x),
            lesser_i32(lesser_i32(piece.p0.y, piece.p3.y), ctrl.y),
            greater_i32(greater_i32(piece.p0.y, piece.p3.y), ctrl.y),
        ),
        CurveKind::Cubic { c1, c2 } => (
            lesser_i32(lesser_i32(piece.p0.x, piece.p3.x), lesser_i32(c1.x, c2.x)),
            greater_i32(greater_i32(piece.p0.x, piece.p3.x), greater_i32(c1.x, c2.x)),
            lesser_i32(lesser_i32(piece.p0.y, piece.p3.y), lesser_i32(c1.y, c2.y)),
            greater_i32(greater_i32(piece.p0.y, piece.p3.y), greater_i32(c1.y, c2.y)),
        ),
    };
    Rect {
        x0: lo_x.saturating_sub(piece.half),
        y0: lo_y.saturating_sub(piece.half),
        x1: hi_x.saturating_add(piece.half),
        y1: hi_y.saturating_add(piece.half),
    }
}

/// Whether the conservative Bernstein control-hull ink of `piece` stays inside `outer` (G001/G002).
#[must_use]
pub fn curve_in_rect(piece: CurvePiece, outer: Rect) -> bool {
    geom::contains(outer, control_hull_ink(piece))
}

#[derive(Clone, Copy)]
struct Wide {
    x0: i64,
    y0: i64,
    x1: i64,
    y1: i64,
}

/// Whether `piece`'s conservative envelope (`ControlHullInk ∩ WangChordInk`) comes within `gap`
/// of `target` on both axes.
///
/// Pass `gap = INK_GAP` for connector-vs-box/label clearance (G006/G008), or `gap = 0` for
/// strict non-overlap against a shape's interior `slot` (K009/G004).
#[must_use]
pub fn curve_meets_rect_gap(piece: CurvePiece, target: Rect, gap: i32) -> bool {
    if target.x0 >= target.x1 || target.y0 >= target.y1 {
        return false;
    }
    let hull = control_hull_ink(piece);
    let gap64 = i64::from(gap);
    if !hull_near_rect(hull, target, gap64) {
        return false;
    }
    let err = wang_err(piece);
    let grow_x = i64::from(piece.half)
        .saturating_add(i64::from(err.x))
        .saturating_add(gap64);
    let grow_y = i64::from(piece.half)
        .saturating_add(i64::from(err.y))
        .saturating_add(gap64);
    let grown = Wide {
        x0: i64::from(target.x0).saturating_sub(grow_x),
        y0: i64::from(target.y0).saturating_sub(grow_y),
        x1: i64::from(target.x1).saturating_add(grow_x),
        y1: i64::from(target.y1).saturating_add(grow_y),
    };
    spans(piece.p0.x, piece.p3.x, grown.x0, grown.x1)
        && spans(piece.p0.y, piece.p3.y, grown.y0, grown.y1)
        && (is_chord_point(piece) || straddles(piece.p0, piece.p3, grown))
}

/// Whether `piece`'s conservative envelope comes within [`INK_GAP`] of `target` on both axes.
#[must_use]
pub fn curve_meets_rect(piece: CurvePiece, target: Rect) -> bool {
    curve_meets_rect_gap(piece, target, INK_GAP)
}

fn hull_near_rect(hull: Rect, target: Rect, gap: i64) -> bool {
    i64::from(hull.x1).saturating_add(gap) > i64::from(target.x0)
        && i64::from(hull.x0).saturating_sub(gap) < i64::from(target.x1)
        && i64::from(hull.y1).saturating_add(gap) > i64::from(target.y0)
        && i64::from(hull.y0).saturating_sub(gap) < i64::from(target.y1)
}

fn spans(a: i32, b: i32, low: i64, high: i64) -> bool {
    i64::from(greater_i32(a, b)) > low && i64::from(lesser_i32(a, b)) < high
}

fn is_chord_point(piece: CurvePiece) -> bool {
    piece.p0.x == piece.p3.x && piece.p0.y == piece.p3.y
}

fn straddles(a: Point, b: Point, r: Wide) -> bool {
    let s0 = side_i64(a, b, r.x0, r.y0);
    let s1 = side_i64(a, b, r.x1, r.y0);
    let s2 = side_i64(a, b, r.x1, r.y1);
    let s3 = side_i64(a, b, r.x0, r.y1);
    any_pos(s0, s1, s2, s3) && any_neg(s0, s1, s2, s3)
}

fn any_pos(a: i64, b: i64, c: i64, d: i64) -> bool {
    if a > 0 {
        return true;
    }
    if b > 0 {
        return true;
    }
    if c > 0 {
        return true;
    }
    d > 0
}

fn any_neg(a: i64, b: i64, c: i64, d: i64) -> bool {
    if a < 0 {
        return true;
    }
    if b < 0 {
        return true;
    }
    if c < 0 {
        return true;
    }
    d < 0
}

fn side_i64(a: Point, b: Point, x: i64, y: i64) -> i64 {
    let ax = i64::from(a.x);
    let ay = i64::from(a.y);
    let dx = i64::from(b.x).saturating_sub(ax);
    let dy = i64::from(b.y).saturating_sub(ay);
    times(dx, y.saturating_sub(ay)).saturating_sub(times(dy, x.saturating_sub(ax)))
}

/// Whether two curve pieces' conservative envelopes (`ControlHullInk ∩ WangChordInk`) come within
/// `gap` on both axes, decided by exact 4-axis Minkowski/Helly SAT over `{e_x, e_y, n_1, n_2}`.
#[must_use]
pub fn pieces_meet_gap(first: CurvePiece, second: CurvePiece, gap: i32) -> bool {
    let h1 = control_hull_ink(first);
    let h2 = control_hull_ink(second);
    let gap64 = i64::from(gap);
    if !hull_near_rect(h1, h2, gap64) {
        return false;
    }
    let e1 = wang_err(first);
    let e2 = wang_err(second);
    let hx = i64::from(first.half)
        .saturating_add(i64::from(e1.x))
        .saturating_add(i64::from(second.half))
        .saturating_add(i64::from(e2.x))
        .saturating_add(gap64);
    let hy = i64::from(first.half)
        .saturating_add(i64::from(e1.y))
        .saturating_add(i64::from(second.half))
        .saturating_add(i64::from(e2.y))
        .saturating_add(gap64);
    axis_overlap(first.p0.x, first.p3.x, second.p0.x, second.p3.x, hx)
        && axis_overlap(first.p0.y, first.p3.y, second.p0.y, second.p3.y, hy)
        && normal_overlap(first.p0, first.p3, second.p0, second.p3, hx, hy)
        && normal_overlap(second.p0, second.p3, first.p0, first.p3, hx, hy)
}

/// Whether two curve pieces' conservative envelopes come within [`INK_GAP`] on both axes.
#[must_use]
pub fn pieces_meet(first: CurvePiece, second: CurvePiece) -> bool {
    pieces_meet_gap(first, second, INK_GAP)
}

fn axis_overlap(a0: i32, a1: i32, b0: i32, b1: i32, h: i64) -> bool {
    let a_lo = i64::from(lesser_i32(a0, a1));
    let a_hi = i64::from(greater_i32(a0, a1));
    let b_lo = i64::from(lesser_i32(b0, b1));
    let b_hi = i64::from(greater_i32(b0, b1));
    a_hi.saturating_add(h) > b_lo && b_hi.saturating_add(h) > a_lo
}

/// Separation test along the normal `(-dy, dx)` of segment `a0..a1`:
/// `b0..b1` meets the open strip `|n · (p - a0)| < |dx|*hy + |dy|*hx`.
fn normal_overlap(a0: Point, a1: Point, b0: Point, b1: Point, hx: i64, hy: i64) -> bool {
    let dx = i64::from(a1.x).saturating_sub(i64::from(a0.x));
    let dy = i64::from(a1.y).saturating_sub(i64::from(a0.y));
    if dx == 0 && dy == 0 {
        return true;
    }
    let rad = times(abs_i64(dx), hy).saturating_add(times(abs_i64(dy), hx));
    let s0 = side_i64(a0, a1, i64::from(b0.x), i64::from(b0.y));
    let s1 = side_i64(a0, a1, i64::from(b1.x), i64::from(b1.y));
    let lo = lesser_i64(s0, s1);
    let hi = greater_i64(s0, s1);
    lo < rad && hi > 0_i64.saturating_sub(rad)
}

/// Whether two pieces cross cleanly: at every point of the one and every point of the other,
/// their directions are 30 degrees or more apart, and always to the same side.
///
/// The direction of a Bézier piece at any point is a sum of the legs of its control polygon with
/// weights that are not negative, and the directions at 30 to 150 degrees to one side of a given
/// one are a convex cone. So it is enough to ask it of every leg of the one and every leg of the
/// other. The chords, which are sums of the legs too, say nothing by themselves: a curve can go
/// out along a line and come back. A piece that ends where it starts crosses nothing cleanly.
#[must_use]
pub fn transverse_crossing(first: CurvePiece, second: CurvePiece) -> bool {
    if is_still(step(first.p0, first.p3)) {
        return false;
    }
    if is_still(step(second.p0, second.p3)) {
        return false;
    }
    if legs_apart(first, second, false) {
        return true;
    }
    legs_apart(first, second, true)
}

/// Whether every leg of `second` is 30 to 150 degrees from every leg of `first`: anticlockwise of
/// it in a plane with `y` upward, or clockwise when `turned`.
fn legs_apart(first: CurvePiece, second: CurvePiece, turned: bool) -> bool {
    if !leg_apart(first, leg(second, 0), turned) {
        return false;
    }
    if !leg_apart(first, leg(second, 1), turned) {
        return false;
    }
    leg_apart(first, leg(second, 2), turned)
}

fn leg_apart(first: CurvePiece, v: Point, turned: bool) -> bool {
    if !is_apart(leg(first, 0), v, turned) {
        return false;
    }
    if !is_apart(leg(first, 1), v, turned) {
        return false;
    }
    is_apart(leg(first, 2), v, turned)
}

/// Leg `i` of the control polygon, from its start to its end; nothing where it has fewer.
fn leg(piece: CurvePiece, i: usize) -> Point {
    match piece.kind {
        CurveKind::Line => match i {
            0 => step(piece.p0, piece.p3),
            _ => Point { x: 0, y: 0 },
        },
        CurveKind::Quad { ctrl } => match i {
            0 => step(piece.p0, ctrl),
            1 => step(ctrl, piece.p3),
            _ => Point { x: 0, y: 0 },
        },
        CurveKind::Cubic { c1, c2 } => match i {
            0 => step(piece.p0, c1),
            1 => step(c1, c2),
            _ => step(c2, piece.p3),
        },
    }
}

fn step(a: Point, b: Point) -> Point {
    Point {
        x: b.x.saturating_sub(a.x),
        y: b.y.saturating_sub(a.y),
    }
}

fn is_still(v: Point) -> bool {
    v.x == 0 && v.y == 0
}

/// `2 (u × v) >= |u| |v|`, with the sign of the product turned round when `turned`.
///
/// Exact on admitted coordinates (`|u|, |v| <= 2^28` on each axis): `|u|^2 <= 2^57`, so
/// `|u|^2 |v|^2 <= 2^114 < i128::MAX` and `4 (u × v)^2 <= 2^116 < i128::MAX`.
fn is_apart(u: Point, v: Point, turned: bool) -> bool {
    let (ux, uy) = (i64::from(u.x), i64::from(u.y));
    let (vx, vy) = (i64::from(v.x), i64::from(v.y));
    let cross = times(ux, vy).saturating_sub(times(uy, vx));
    if turned {
        if cross > 0 {
            return false;
        }
    } else if cross < 0 {
        return false;
    }
    let cross = i128::from(cross);
    let n1 = i128::from(times(ux, ux).saturating_add(times(uy, uy)));
    let n2 = i128::from(times(vx, vx).saturating_add(times(vy, vy)));
    let lhs = times_i128(times_i128(cross, cross), 4);
    let rhs = times_i128(n1, n2);
    lhs >= rhs
}

fn times_i128(a: i128, b: i128) -> i128 {
    if let Some(product) = a.checked_mul(b) {
        return product;
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: i32, y: i32) -> Point {
        Point { x, y }
    }

    fn r(x0: i32, y0: i32, x1: i32, y1: i32) -> Rect {
        Rect { x0, y0, x1, y1 }
    }

    #[test]
    fn wang_err_matches_exact_formulas() {
        let line = CurvePiece {
            p0: p(0, 0),
            p3: p(100, 50),
            kind: CurveKind::Line,
            half: 1,
        };
        assert_eq!(wang_err(line), p(0, 0));

        // Quadratic with ctrl=(50, 40) above chord (0,0)-(100,0):
        // |2*40 - 0 - 0| / 4 = 20 exactly.
        let quad = CurvePiece {
            p0: p(0, 0),
            p3: p(100, 0),
            kind: CurveKind::Quad { ctrl: p(50, 40) },
            half: 2,
        };
        assert_eq!(wang_err(quad), p(0, 20));

        // Cubic with p0=(0,0), c1=(0,40), c2=(100,40), p3=(100,0):
        // v1_x = |3*0 - 0 - 100| = 100 => ceil(100/4) = 25
        // v1_y = |3*40 - 0 - 0| = 120 => ceil(120/4) = 30
        let cubic = CurvePiece {
            p0: p(0, 0),
            p3: p(100, 0),
            kind: CurveKind::Cubic {
                c1: p(0, 40),
                c2: p(100, 40),
            },
            half: 2,
        };
        assert_eq!(wang_err(cubic), p(25, 30));

        // Ceiling rounding check: |2*1 - 0 - 0| = 2 => ceil(2/4) = 1.
        assert_eq!(quad_err_1d(0, 1, 0), 1);
    }

    #[test]
    fn control_hull_prevents_port_normal_protrusion() {
        // Curve leaves box [0, 10000] x [0, 10000] from right edge x = 10000 going right/down.
        let box_rect = r(0, 0, 10_000, 10_000);
        let piece = CurvePiece {
            p0: p(12_000, 5_000),
            p3: p(40_000, 30_000),
            kind: CurveKind::Cubic {
                c1: p(25_000, 5_000),
                c2: p(40_000, 18_000),
            },
            half: 512,
        };
        // Control hull x0 = 12000 - 512 = 11488 > 10000 + INK_GAP (11024), so zero false hit!
        assert!(!curve_meets_rect(piece, box_rect));
        // A box right in the path of the arc IS hit.
        assert!(curve_meets_rect(piece, r(24_000, 14_000, 28_000, 18_000)));
    }

    #[test]
    fn pieces_meet_and_transverse_crossing_angle_cone() {
        let horiz = CurvePiece {
            p0: p(0, 10_000),
            p3: p(20_000, 10_000),
            kind: CurveKind::Line,
            half: 512,
        };
        let vert = CurvePiece {
            p0: p(10_000, 0),
            p3: p(10_000, 20_000),
            kind: CurveKind::Line,
            half: 512,
        };
        let shallow = CurvePiece {
            p0: p(0, 9_500),
            p3: p(20_000, 10_500),
            kind: CurveKind::Line,
            half: 512,
        };
        let far_parallel = CurvePiece {
            p0: p(0, 13_000),
            p3: p(20_000, 13_000),
            kind: CurveKind::Line,
            half: 512,
        };
        assert!(pieces_meet(horiz, vert));
        assert!(transverse_crossing(horiz, vert));
        assert!(pieces_meet(horiz, shallow));
        // ~2.9 degrees: rejected as grazing!
        assert!(!transverse_crossing(horiz, shallow));

        // The chords stand at 90 degrees, but the curve goes 130 units along the line first (#523).
        let u = 1024;
        let out_and_back = CurvePiece {
            p0: p(0, 0),
            p3: p(100 * u, 0),
            kind: CurveKind::Cubic {
                c1: p(0, 300 * u),
                c2: p(0, 300 * u),
            },
            half: 512,
        };
        let beside = CurvePiece {
            p0: p(u / 2, 10 * u),
            p3: p(u / 2, 140 * u),
            kind: CurveKind::Line,
            half: 512,
        };
        assert!(pieces_meet(out_and_back, beside));
        assert!(!transverse_crossing(out_and_back, beside));
        assert!(!transverse_crossing(beside, out_and_back));

        // Every leg is steep, but to either side: the direction turns through the line's own.
        let round = CurvePiece {
            p0: p(0, 0),
            p3: p(0, 100),
            kind: CurveKind::Quad { ctrl: p(50, 50) },
            half: 1,
        };
        assert!(!transverse_crossing(round, vert));
        // A bend that stays on one side crosses.
        let bend = CurvePiece {
            p0: p(0, 0),
            p3: p(100, 40),
            kind: CurveKind::Quad { ctrl: p(50, 0) },
            half: 1,
        };
        assert!(transverse_crossing(bend, vert));
        assert!(transverse_crossing(vert, bend));
        // 3000 - 1024 > 1024 (INK_GAP): clear!
        assert!(!pieces_meet(horiz, far_parallel));
    }
}
