//! Certified curved (`route = "curve"` / `~>`), straight angled (`route = "direct"`), and
//! tangential tributary (`join = "whisker"`) route builders (`#428`).
//!
//! Every curve is constructed in exact `i32` sub-units (`1024` per scene unit) as a chain of
//! [`tympan_kernel::CurvePiece`]s subdivided by exact integer de Casteljau so that:
//! - endpoints meet exactly (`pieces_meet` / `RouteBroken`),
//! - `control_hull_ink(piece)` hugs the smooth curve tightly (Bernstein convex hull), and
//! - the drawn SVG `<path>` / PNG raster uses the exact same `CurvePiece` coordinates verified by
//!   [`tympan_kernel::curve`].

use tympan_kernel::Point;
use tympan_kernel::curve::{CurveKind, CurvePiece};
use tympan_kernel::geom::Rect;
use tympan_kernel::zone::{curve_box_clear, direct_incidence_cone_ok};
use tympan_model::figure::Side;

const U: i64 = 1024;

/// Outward unit normal `(nx, ny)` for a box side.
fn normal(side: Side) -> (i64, i64) {
    match side {
        Side::N => (0, -1),
        Side::E => (1, 0),
        Side::S => (0, 1),
        Side::W => (-1, 0),
    }
}

/// Builds a smooth normal-departing cubic Bézier from `p0` (leaving `leave`) to `p3_draw`
/// (entering `enter`, already inset for any arrowhead), subdivided via exact integer de Casteljau
/// into tight [`CurvePiece`]s ([`pieces_for`]).
///
/// When `whisker` is true, uses a tighter tangential S-curve suitable for multi-source fan-in
/// or fan-out tributaries sharing one port side.
#[must_use]
pub(super) fn build_cubic(
    p0: Point,
    p3_draw: Point,
    leave: Side,
    enter: Side,
    width: i32,
    whisker: bool,
    min_arch: i64,
) -> Vec<CurvePiece> {
    let half = width.saturating_add(1) >> 1;
    let dx = i64::from(p3_draw.x).saturating_sub(i64::from(p0.x));
    let dy = i64::from(p3_draw.y).saturating_sub(i64::from(p0.y));
    let dist = dx.abs().saturating_add(dy.abs());

    let (nx0, ny0) = normal(leave);
    let (nx1, ny1) = normal(enter);

    let (c1, c2) = if leave == enter {
        // Same-side bow excursion (e.g. `bow = "n"` arching cleanly over intervening boxes).
        let arch = (dist / 3).clamp(28 * U, 84 * U).max(min_arch);
        let c1 = Point {
            x: narrow(i64::from(p0.x).saturating_add(nx0.saturating_mul(arch))),
            y: narrow(i64::from(p0.y).saturating_add(ny0.saturating_mul(arch))),
        };
        let c2 = Point {
            x: narrow(i64::from(p3_draw.x).saturating_add(nx1.saturating_mul(arch))),
            y: narrow(i64::from(p3_draw.y).saturating_add(ny1.saturating_mul(arch))),
        };
        (c1, c2)
    } else if nx0 == -nx1 && ny0 == -ny1 {
        // Opposite sides (`E <-> W` or `N <-> S`): aspect-aware Hobby/Hermite S-curve (#431).
        let d_par = if nx0 != 0 { dx.abs() } else { dy.abs() };
        let d_perp = if nx0 != 0 { dy.abs() } else { dx.abs() };
        let ratio = if whisker { 50 } else { 44 };
        let base = d_par
            .saturating_mul(ratio)
            .saturating_add(d_perp.saturating_mul(22))
            / 100;
        let min_h = (14 * U).min(d_par / 2).max(6 * U);
        let max_h = (d_par.saturating_mul(62) / 100).max(min_h);
        let h = base.clamp(min_h, max_h);
        let c1 = Point {
            x: narrow(i64::from(p0.x).saturating_add(nx0.saturating_mul(h))),
            y: narrow(i64::from(p0.y).saturating_add(ny0.saturating_mul(h))),
        };
        let c2 = Point {
            x: narrow(i64::from(p3_draw.x).saturating_add(nx1.saturating_mul(h))),
            y: narrow(i64::from(p3_draw.y).saturating_add(ny1.saturating_mul(h))),
        };
        (c1, c2)
    } else {
        // Orthogonal sides (`E -> N`, `S -> W`, etc.): each handle stays within its axis span.
        let hx = (dx.abs().saturating_mul(55) / 100).max(6 * U).min(dx.abs());
        let hy = (dy.abs().saturating_mul(55) / 100).max(6 * U).min(dy.abs());
        let h0 = if nx0 != 0 { hx } else { hy };
        let h1 = if nx1 != 0 { hx } else { hy };
        let c1 = Point {
            x: narrow(i64::from(p0.x).saturating_add(nx0.saturating_mul(h0))),
            y: narrow(i64::from(p0.y).saturating_add(ny0.saturating_mul(h0))),
        };
        let c2 = Point {
            x: narrow(i64::from(p3_draw.x).saturating_add(nx1.saturating_mul(h1))),
            y: narrow(i64::from(p3_draw.y).saturating_add(ny1.saturating_mul(h1))),
        };
        (c1, c2)
    };

    let root = CurvePiece {
        p0,
        p3: p3_draw,
        kind: CurveKind::Cubic { c1, c2 },
        half,
    };
    subdivided(root)
}

/// Builds an aspect-aware cubic that clears every foreign `obstacle` box via the proved kernel
/// predicate [`curve_box_clear`], searching a bounded `12 x 12` handle-scale lattice pruned
/// immediately by the kernel when the default handle collides (`#431`).
#[must_use]
#[expect(clippy::too_many_arguments, reason = "cubic builder inputs")]
pub(super) fn build_cubic_clear(
    p0: Point,
    p3_draw: Point,
    leave: Side,
    enter: Side,
    width: i32,
    whisker: bool,
    min_arch: i64,
    obstacles: &[Rect],
) -> Vec<CurvePiece> {
    let default = build_cubic(p0, p3_draw, leave, enter, width, whisker, min_arch);
    if obstacles.is_empty() || pieces_clear_boxes(&default, obstacles) {
        return default;
    }
    let half = width.saturating_add(1) >> 1;
    let dx = i64::from(p3_draw.x).saturating_sub(i64::from(p0.x));
    let dy = i64::from(p3_draw.y).saturating_sub(i64::from(p0.y));
    let (nx0, ny0) = normal(leave);
    let (nx1, ny1) = normal(enter);
    let base_h = (dx.abs().max(dy.abs()).saturating_mul(44) / 100).max(14 * U);
    // Bounded 12x12 handle-scale multipliers ordered outward from 100% (lowest curvature first).
    const SCALES: [i64; 12] = [100, 90, 110, 80, 120, 70, 130, 60, 145, 160, 180, 200];
    let mut best: Option<(i64, Vec<CurvePiece>)> = None;
    for &s0 in &SCALES {
        for &s1 in &SCALES {
            let cost = (s0 - 100).abs().saturating_add((s1 - 100).abs());
            if best.as_ref().is_some_and(|(bc, _)| cost >= *bc) {
                continue;
            }
            let h0 = base_h.saturating_mul(s0) / 100;
            let h1 = base_h.saturating_mul(s1) / 100;
            let root = CurvePiece {
                p0,
                p3: p3_draw,
                kind: CurveKind::Cubic {
                    c1: Point {
                        x: narrow(i64::from(p0.x).saturating_add(nx0.saturating_mul(h0))),
                        y: narrow(i64::from(p0.y).saturating_add(ny0.saturating_mul(h0))),
                    },
                    c2: Point {
                        x: narrow(i64::from(p3_draw.x).saturating_add(nx1.saturating_mul(h1))),
                        y: narrow(i64::from(p3_draw.y).saturating_add(ny1.saturating_mul(h1))),
                    },
                },
                half,
            };
            let cand = subdivided(root);
            if pieces_clear_boxes(&cand, obstacles) {
                best = Some((cost, cand));
            }
        }
    }
    best.map_or(default, |(_, pieces)| pieces)
}

/// Returns true iff a direct ray from `p0` to `p3` entering `enter` satisfies the proved
/// `|theta_n| <= 31.98 deg < 32 deg` incidence cone (`direct_incidence_cone_ok`, `#431`).
#[must_use]
#[allow(dead_code)]
pub(super) fn direct_incidence_ok(p0: Point, p3: Point, enter: Side) -> bool {
    let dx = i64::from(p0.x).saturating_sub(i64::from(p3.x));
    let dy = i64::from(p0.y).saturating_sub(i64::from(p3.y));
    let (nx, ny) = normal(enter);
    let d_norm = dx.saturating_mul(nx).saturating_add(dy.saturating_mul(ny));
    let d_tan = dx.saturating_mul(-ny).saturating_add(dy.saturating_mul(nx));
    direct_incidence_cone_ok(narrow(d_tan), narrow(d_norm))
}

fn pieces_clear_boxes(pieces: &[CurvePiece], obstacles: &[Rect]) -> bool {
    pieces
        .iter()
        .all(|p| obstacles.iter().all(|b| curve_box_clear(*p, *b)))
}

/// How many pieces a line from `a` to `b` is cut into: 8, and twice as many until each spans at
/// most 16 units, 64 at the most. What the checker excuses near a shared port and what it asks
/// of a crossing it asks piece by piece, so a piece has to stay short on a long line.
fn pieces_for(a: Point, b: Point) -> u32 {
    let far = i64::from(a.x)
        .abs_diff(i64::from(b.x))
        .max(i64::from(a.y).abs_diff(i64::from(b.y)));
    let mut pieces = 8_u32;
    while pieces < 64 && far > u64::from(pieces).saturating_mul(16 * 1024) {
        pieces = pieces.saturating_mul(2);
    }
    pieces
}

/// A cubic cut in halves by exact integer de Casteljau into [`pieces_for`] pieces.
fn subdivided(root: CurvePiece) -> Vec<CurvePiece> {
    let wanted = pieces_for(root.p0, root.p3);
    let mut pieces = vec![root];
    let mut count = 1_u32;
    while count < wanted {
        pieces = (pieces.into_iter())
            .flat_map(|piece| <[CurvePiece; 2]>::from(split_cubic(piece)))
            .collect();
        count = count.saturating_mul(2);
    }
    pieces
}

/// Builds a direct straight angled segment from `p0` to `p3_tip`, shortened at `p3` by
/// `head_inset` (and at `p0` by `tail_inset`), returning `(pieces, head_triangle_points)` where
/// the triangle points cleanly along the exact chord vector.
#[must_use]
pub(super) fn build_direct(
    p0: Point,
    p3_tip: Point,
    width: i32,
    head_inset: i64,
    tail_inset: i64,
    head_len: i64,
    head_half_w: i64,
) -> (Vec<CurvePiece>, Option<[Point; 3]>) {
    let half = width.saturating_add(1) >> 1;
    let dx = i64::from(p3_tip.x).saturating_sub(i64::from(p0.x));
    let dy = i64::from(p3_tip.y).saturating_sub(i64::from(p0.y));
    let len = isqrt_u128(
        u128::from(dx.unsigned_abs())
            .saturating_mul(u128::from(dx.unsigned_abs()))
            .saturating_add(
                u128::from(dy.unsigned_abs()).saturating_mul(u128::from(dy.unsigned_abs())),
            ),
    )
    .max(1);

    let step = |base: Point, dist: i64| Point {
        x: narrow(i64::from(base.x).saturating_add(dx.saturating_mul(dist) / len)),
        y: narrow(i64::from(base.y).saturating_add(dy.saturating_mul(dist) / len)),
    };
    let start = if tail_inset > 0 && len > tail_inset {
        step(p0, tail_inset)
    } else {
        p0
    };
    let end = if head_inset > 0 && len > head_inset {
        step(p3_tip, -head_inset)
    } else {
        p3_tip
    };

    let head = (head_len > 0).then(|| {
        let base = step(p3_tip, -head_len);
        // Perpendicular unit vector `(-dy, dx) / len`.
        let px = (-dy).saturating_mul(head_half_w) / len;
        let py = dx.saturating_mul(head_half_w) / len;
        let one = Point {
            x: narrow(i64::from(base.x).saturating_add(px)),
            y: narrow(i64::from(base.y).saturating_add(py)),
        };
        let two = Point {
            x: narrow(i64::from(base.x).saturating_sub(px)),
            y: narrow(i64::from(base.y).saturating_sub(py)),
        };
        [p3_tip, one, two]
    });

    // Cut into tight collinear pieces so axis-aligned
    // `control_hull_ink` rectangles hug the diagonal closely.
    let cuts = i64::from(pieces_for(start, end));
    let mut pieces = Vec::new();
    let sdx = i64::from(end.x).saturating_sub(i64::from(start.x));
    let sdy = i64::from(end.y).saturating_sub(i64::from(start.y));
    let mut prev = start;
    for k in 1..=cuts {
        let next = if k == cuts {
            end
        } else {
            Point {
                x: narrow(i64::from(start.x).saturating_add(sdx.saturating_mul(k) / cuts)),
                y: narrow(i64::from(start.y).saturating_add(sdy.saturating_mul(k) / cuts)),
            }
        };
        pieces.push(CurvePiece {
            p0: prev,
            p3: next,
            kind: CurveKind::Line,
            half,
        });
        prev = next;
    }
    (pieces, head)
}

/// Exact integer de Casteljau midpoint split of a cubic [`CurvePiece`].
fn split_cubic(piece: CurvePiece) -> (CurvePiece, CurvePiece) {
    let CurveKind::Cubic { c1, c2 } = piece.kind else {
        return (piece, piece);
    };
    let mid = |a: Point, b: Point| Point {
        x: narrow((i64::from(a.x).saturating_add(i64::from(b.x))) >> 1),
        y: narrow((i64::from(a.y).saturating_add(i64::from(b.y))) >> 1),
    };
    let p01 = mid(piece.p0, c1);
    let p12 = mid(c1, c2);
    let p23 = mid(c2, piece.p3);
    let p012 = mid(p01, p12);
    let p123 = mid(p12, p23);
    let m = mid(p012, p123);
    (
        CurvePiece {
            p0: piece.p0,
            p3: m,
            kind: CurveKind::Cubic { c1: p01, c2: p012 },
            half: piece.half,
        },
        CurvePiece {
            p0: m,
            p3: piece.p3,
            kind: CurveKind::Cubic { c1: p123, c2: p23 },
            half: piece.half,
        },
    )
}

fn isqrt_u128(v: u128) -> i64 {
    i64::try_from(v.isqrt()).unwrap_or(i64::MAX)
}

fn narrow(v: i64) -> i32 {
    i32::try_from(v).unwrap_or(if v < 0 { i32::MIN } else { i32::MAX })
}
