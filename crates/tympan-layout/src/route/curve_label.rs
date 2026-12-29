//! Exact de Casteljau curve-tangent and normal-offset label placement (`#430`).
//!
//! Samples `P(t)` and tangent `T(t)` directly along the curve pieces at
//! `t ∈ {0.50, 0.42, 0.58, 0.34, 0.66, 0.25, 0.75}`, offsets along both unit normals `±n(t)`
//! with exact integer arithmetic, and certifies every candidate against the proved kernel
//! predicate [`tympan_kernel::zone::curve_label_clear`] plus box/label separation.

use tympan_kernel::curve::{CurveKind, CurvePiece};
use tympan_kernel::geom::{self, Rect};
use tympan_kernel::scene::{Item, Role};
use tympan_kernel::zone::curve_label_clear;
use tympan_model::drawing::{Op, OpKind};

use crate::block::{add, half, rect, sub};

const U: i64 = 1024;
/// Deterministic parameter samples (permille in `[0..1000]`) centered around the arc midpoint.
const SAMPLES_PERMILLE: [i64; 7] = [500, 420, 580, 340, 660, 250, 750];

/// Collects foreign `Role::Box` rectangles (excluding `from`, `to`, and their enclosing ancestors).
#[must_use]
pub(super) fn foreign_obstacles(items: &[Item], from: usize, to: usize) -> Vec<Rect> {
    let from_r = items.get(from).map(|it| it.rect);
    let to_r = items.get(to).map(|it| it.rect);
    items
        .iter()
        .enumerate()
        .filter(|&(idx, it)| it.role == Role::Box && idx != from && idx != to)
        .filter(|&(_, it)| {
            !from_r.is_some_and(|r| geom::contains(it.rect, r))
                && !to_r.is_some_and(|r| geom::contains(it.rect, r))
        })
        .map(|(_, it)| it.rect)
        .collect()
}

/// Finds the curved/direct edge's pieces matching `(p_start, p_end)` and places a label of size
/// `(lw, lh)` using exact de Casteljau arc normals verified by [`curve_label_clear`].
#[must_use]
pub(super) fn place_for_curve_ops(
    ops: &[Op],
    items: &[Item],
    p_start: (i64, i64),
    p_end: (i64, i64),
    lw: i64,
    lh: i64,
    gap: i64,
) -> (i64, i64) {
    let all_curves: Vec<CurvePiece> = ops
        .iter()
        .filter_map(|op| match &op.kind {
            OpKind::Curve { pieces, .. } => Some(pieces.as_slice()),
            _ => None,
        })
        .flatten()
        .copied()
        .collect();
    let own_pieces = ops
        .iter()
        .find_map(|op| match &op.kind {
            OpKind::Curve { pieces, .. }
                if pieces.first().is_some_and(|p| {
                    (i64::from(p.p0.x) - p_start.0).abs() <= 24 * U
                        && (i64::from(p.p0.y) - p_start.1).abs() <= 24 * U
                }) && pieces.last().is_some_and(|p| {
                    (i64::from(p.p3.x) - p_end.0).abs() <= 24 * U
                        && (i64::from(p.p3.y) - p_end.1).abs() <= 24 * U
                }) =>
            {
                Some(pieces.as_slice())
            }
            _ => None,
        })
        .unwrap_or(&[]);
    let fallback = (
        sub(half(add(p_start.0, p_end.0)), half(lw)),
        sub(sub(half(add(p_start.1, p_end.1)), gap), lh),
    );
    place_curve_label(own_pieces, &all_curves, items, lw, lh, gap).unwrap_or(fallback)
}

/// Places a label of size `(lw, lh)` cleanly beside `own_pieces`, avoiding every curve piece
/// in `all_curves` (via proved `curve_label_clear`) and every box/label item in `items`.
///
/// Returns `Some((x, y))` for the first kernel-certified clear slot, or `None` if every
/// candidate collides (allowing the caller to fall back cleanly to the best-clearance slot
/// so `check_curves` can diagnose `G007` honestly rather than hiding an overlap).
#[must_use]
pub(super) fn place_curve_label(
    own_pieces: &[CurvePiece],
    all_curves: &[CurvePiece],
    items: &[Item],
    lw: i64,
    lh: i64,
    gap: i64,
) -> Option<(i64, i64)> {
    if own_pieces.is_empty() {
        return None;
    }
    let offsets = [gap, add(gap, 6 * U), add(gap, 14 * U), add(gap, 24 * U)];
    for &extra in &offsets {
        for &permille in &SAMPLES_PERMILLE {
            let sample = sample_chain(own_pieces, permille);
            if let Some(pos) = try_sample(sample, extra, lw, lh, all_curves, items) {
                return Some(pos);
            }
        }
    }
    None
}

fn try_sample(
    (px, py, tx, ty): (i64, i64, i64, i64),
    extra: i64,
    lw: i64,
    lh: i64,
    all_curves: &[CurvePiece],
    items: &[Item],
) -> Option<(i64, i64)> {
    let slides = [0_i64, -12 * U, 12 * U];
    let (nx, ny) = unit_normal_milli(tx, ty);
    let dirs = if ny <= 0 {
        [(nx, ny), (-nx, -ny)]
    } else {
        [(-nx, -ny), (nx, ny)]
    };
    for &(dnx, dny) in &dirs {
        let reach = add(
            extra,
            (dnx.abs()
                .saturating_mul(half(lw))
                .saturating_add(dny.abs().saturating_mul(half(lh))))
                / 1000,
        );
        let cx0 = add(px, dnx.saturating_mul(reach) / 1000);
        let cy0 = add(py, dny.saturating_mul(reach) / 1000);
        let (utx, uty) = unit_normal_milli(dny, -dnx);
        for &slide in &slides {
            let lx = sub(add(cx0, utx.saturating_mul(slide) / 1000), half(lw));
            let ly = sub(add(cy0, uty.saturating_mul(slide) / 1000), half(lh));
            if candidate_clear(lx, ly, lw, lh, all_curves, items) {
                return Some((lx, ly));
            }
        }
    }
    None
}

/// Evaluates `(x, y, tx, ty)` along a chain of equal-parameter pieces at `permille ∈ [0..1000]`.
#[must_use]
pub(super) fn sample_chain(pieces: &[CurvePiece], permille: i64) -> (i64, i64, i64, i64) {
    let n = i64::try_from(pieces.len()).unwrap_or(1).max(1);
    let scaled = permille.clamp(0, 1000).saturating_mul(n);
    let idx = usize::try_from((scaled / 1000).min(n.saturating_sub(1))).unwrap_or(0);
    let local_t = scaled.saturating_sub(i64::try_from(idx).unwrap_or(0).saturating_mul(1000));
    let Some(&pc) = pieces.get(idx) else {
        return (0, 0, 1000, 0);
    };
    eval_piece(pc, local_t.clamp(0, 1000))
}

/// Exact integer de Casteljau evaluation of position `(x, y)` and tangent `(tx, ty)` at
/// `t = permille / 1000`.
fn eval_piece(pc: CurvePiece, t: i64) -> (i64, i64, i64, i64) {
    let lerp = |a: i64, b: i64| add(a, sub(b, a).saturating_mul(t) / 1000);
    let (x0, y0) = (i64::from(pc.p0.x), i64::from(pc.p0.y));
    let (x3, y3) = (i64::from(pc.p3.x), i64::from(pc.p3.y));
    match pc.kind {
        CurveKind::Line => (lerp(x0, x3), lerp(y0, y3), sub(x3, x0), sub(y3, y0)),
        CurveKind::Quad { ctrl } => {
            let (cx, cy) = (i64::from(ctrl.x), i64::from(ctrl.y));
            let (ax, ay) = (lerp(x0, cx), lerp(y0, cy));
            let (bx, by) = (lerp(cx, x3), lerp(cy, y3));
            (lerp(ax, bx), lerp(ay, by), sub(bx, ax), sub(by, ay))
        }
        CurveKind::Cubic { c1, c2 } => {
            let (x1, y1) = (i64::from(c1.x), i64::from(c1.y));
            let (x2, y2) = (i64::from(c2.x), i64::from(c2.y));
            let (a0x, a0y) = (lerp(x0, x1), lerp(y0, y1));
            let (a1x, a1y) = (lerp(x1, x2), lerp(y1, y2));
            let (a2x, a2y) = (lerp(x2, x3), lerp(y2, y3));
            let (b0x, b0y) = (lerp(a0x, a1x), lerp(a0y, a1y));
            let (b1x, b1y) = (lerp(a1x, a2x), lerp(a1y, a2y));
            (lerp(b0x, b1x), lerp(b0y, b1y), sub(b1x, b0x), sub(b1y, b0y))
        }
    }
}

/// Returns an integer unit normal scaled by `1000` perpendicular to `(tx, ty)`.
fn unit_normal_milli(tx: i64, ty: i64) -> (i64, i64) {
    let nx = -ty;
    let ny = tx;
    let sq = u128::from(nx.unsigned_abs())
        .saturating_mul(u128::from(nx.unsigned_abs()))
        .saturating_add(
            u128::from(ny.unsigned_abs()).saturating_mul(u128::from(ny.unsigned_abs())),
        );
    let len = i64::try_from(sq.isqrt()).unwrap_or(1).max(1);
    (nx.saturating_mul(1000) / len, ny.saturating_mul(1000) / len)
}

fn candidate_clear(
    lx: i64,
    ly: i64,
    lw: i64,
    lh: i64,
    all_curves: &[CurvePiece],
    items: &[Item],
) -> bool {
    let cand = rect(lx, ly, add(lx, lw), add(ly, lh));
    if all_curves.iter().any(|pc| !curve_label_clear(*pc, cand)) {
        return false;
    }
    !items.iter().any(|it| {
        matches!(it.role, Role::Box | Role::Label)
            && geom::gap_x(cand, it.rect) < 2 * 1024
            && geom::gap_y(cand, it.rect) < 2 * 1024
    })
}
