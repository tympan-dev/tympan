//! Nine-slice adaptive scallop cloud envelope for `cloud-backdrop` zones (`#435`).
//!
//! Replaces uniform-scaled fixed-slot cloud backdrops (`1.61x x 1.85x` distortion) with a
//! constant-margin scallop perimeter whose lobe margin `m` lies in `[22u, 28u]` and whose
//! outer hull is certified by the Lean-proved predicate
//! [`tympan_kernel::zone::adaptive_scallop_hull_ok`].

use tympan_kernel::Rect;
use tympan_kernel::zone::{SCALLOP_MAX_MARGIN, SCALLOP_MIN_MARGIN, adaptive_scallop_hull_ok};
use tympan_model::drawing::{Op, OpKind};
use tympan_model::geom::{PathCommand, Point};
use tympan_model::kit::{BoxStyle, ColorRole, Paint, Shape, Stroke};

use crate::block::{add, half, rect, sub, to_i32, up_whole};
use crate::draw;
use crate::place::{Measured, MeasuredZone};

const U: i64 = 1024;
/// Default constant scallop lobe margin: `24u` (`24 * 1024 = 24,576`), cleanly inside `[22u, 28u]`.
pub(crate) const DEFAULT_MARGIN: i32 = 24 * 1024;

/// Expands a zone's inner union+label rectangle into its outer backdrop hull:
/// nine-slice adaptive scallop (`22u..28u` constant margin) for `cloud-backdrop`, or
/// proportional `slot_permille` expansion for other proportional pack shapes (`#435`).
#[must_use]
pub(crate) fn zone_outer_rect(
    measured: &Measured<'_>,
    zone: &MeasuredZone<'_>,
    inner: Rect,
) -> Rect {
    let Some(sh_name) = &zone.decl.shape else {
        return inner;
    };
    if sh_name.value.as_str() == "cloud-backdrop" {
        return outer_hull(inner).0;
    }
    let Some(tmpl) = measured.figure.shapes.get(&sh_name.value) else {
        return inner;
    };
    let tympan_model::pack::ShapeSizing::Proportional { slot_permille, .. } = tmpl.sizing else {
        return inner;
    };
    let sw = i64::from(slot_permille[2].saturating_sub(slot_permille[0]).max(200));
    let sh = i64::from(slot_permille[3].saturating_sub(slot_permille[1]).max(200));
    let inner_w = sub(i64::from(inner.x1), i64::from(inner.x0));
    let inner_h = sub(i64::from(inner.y1), i64::from(inner.y0));
    let raw_w = up_whole(inner_w.saturating_mul(1000).div_euclid(sw));
    let full_h = up_whole(inner_h.saturating_mul(1000).div_euclid(sh));
    let full_w = raw_w.max(up_whole(full_h.saturating_mul(70).div_euclid(100)));
    let cx = half(add(i64::from(inner.x0), i64::from(inner.x1)));
    let ox0 = sub(cx, half(full_w));
    let oy0 = sub(
        i64::from(inner.y0),
        full_h
            .saturating_mul(i64::from(slot_permille[1]))
            .div_euclid(1000),
    );
    rect(ox0, oy0, add(ox0, full_w), add(oy0, full_h))
}

/// Builds the backdrop [`Op`] for a zone (`cloud-backdrop` nine-slice scallop, custom pack shape,
/// or rounded rectangle) and returns `(Option<Op>, (inner_x0, inner_y0, inner_x1, inner_y1))`.
#[must_use]
pub(crate) fn zone_backdrop(
    measured: &Measured<'_>,
    zone: &MeasuredZone<'_>,
    zr: Rect,
    zstyle: &BoxStyle,
) -> (Option<Op>, (i64, i64, i64, i64)) {
    let is_scallop = zone
        .decl
        .shape
        .as_ref()
        .is_some_and(|s| s.value.as_str() == "cloud-backdrop");
    let op = if is_scallop {
        scallop_op(0, zr, DEFAULT_MARGIN, zstyle, zone.color, zone.filled)
    } else if let Some(sh_name) = &zone.decl.shape
        && let Some(tmpl) = measured.figure.shapes.get(&sh_name.value)
    {
        draw::custom_shape(0, zr, tmpl, zstyle, zone.color, zone.filled)
    } else if zone.filled || zstyle.stroke > 0 {
        Some(Op {
            item: 0,
            parts: false,
            kind: OpKind::Rect {
                rect: zr,
                radius: zstyle.radius.max(8 * 1024),
                fill: zone.filled.then_some(zone.color.fill),
                stroke: (zstyle.stroke > 0).then_some(Stroke {
                    color: zone.color.border,
                    width: zstyle.stroke,
                }),
                dash: tympan_model::border::Broken::of(zstyle.dash),
                gaps: Vec::new(),
            },
        })
    } else {
        None
    };

    let mut bounds = (
        add(i64::from(zr.x0), 14 * U),
        add(i64::from(zr.y0), 10 * U),
        sub(i64::from(zr.x1), 14 * U),
        sub(i64::from(zr.y1), 10 * U),
    );
    if is_scallop {
        let m = i64::from(DEFAULT_MARGIN);
        bounds = (
            add(i64::from(zr.x0), m),
            add(i64::from(zr.y0), add(m, 4 * U)),
            sub(i64::from(zr.x1), m),
            sub(i64::from(zr.y1), add(m, 4 * U)),
        );
    } else if let Some(sh_name) = &zone.decl.shape
        && let Some(tmpl) = measured.figure.shapes.get(&sh_name.value)
        && let Some(compiled) = tympan_model::shape_pack::compile(tmpl, zr)
    {
        bounds = (
            i64::from(compiled.slot.x0),
            i64::from(compiled.slot.y0),
            i64::from(compiled.slot.x1),
            i64::from(compiled.slot.y1),
        );
    }
    (op, bounds)
}

/// Computes the certified outer hull for a nine-slice adaptive scallop cloud around `inner`,
/// choosing a deterministic lobe margin in `[SCALLOP_MIN_MARGIN, SCALLOP_MAX_MARGIN]`.
#[must_use]
pub(crate) fn outer_hull(inner: Rect) -> (Rect, i32) {
    let w = i64::from(inner.x1).saturating_sub(i64::from(inner.x0));
    let h = i64::from(inner.y1).saturating_sub(i64::from(inner.y0));
    let perim = w.saturating_add(h);
    let m = if perim > 600 * U {
        26 * 1024
    } else if perim < 220 * U {
        22 * 1024
    } else {
        DEFAULT_MARGIN
    }
    .clamp(SCALLOP_MIN_MARGIN, SCALLOP_MAX_MARGIN);
    let outer = Rect {
        x0: inner.x0.saturating_sub(m),
        y0: inner.y0.saturating_sub(m),
        x1: inner.x1.saturating_add(m),
        y1: inner.y1.saturating_add(m),
    };
    debug_assert!(adaptive_scallop_hull_ok(inner, outer, m));
    (outer, m)
}

/// Paints a smooth closed cubic scallop cloud inside `outer` (`[0..w] x [0..h]` local coordinates)
/// whose every cubic control point lies strictly inside `outer`, upholding Hard Rule 2.
#[must_use]
pub(crate) fn scallop_op(
    item: usize,
    outer: Rect,
    margin: i32,
    style: &BoxStyle,
    color: ColorRole,
    filled: bool,
) -> Option<Op> {
    let w = i64::from(outer.x1).saturating_sub(i64::from(outer.x0));
    let h = i64::from(outer.y1).saturating_sub(i64::from(outer.y0));
    let half_s = i64::from(style.stroke.saturating_add(1) / 2).max(0);
    let m = i64::from(margin.clamp(SCALLOP_MIN_MARGIN, SCALLOP_MAX_MARGIN));
    if w <= add(m, m) || h <= add(m, m) {
        return None;
    }

    // Inner valley rail inset by `m * 3 / 5`, outer crest reaches `half_s` from `outer` edge so
    // every control point stays strictly inside `[half_s..w-half_s] x [half_s..h-half_s]`.
    let inset = up_whole((m.saturating_mul(58) / 100).max(add(half_s, 4 * U)));
    let lx = inset;
    let rx = sub(w, inset);
    let ty = inset;
    let by = sub(h, inset);
    let bulge = sub(inset, half_s).max(6 * U);
    let pitch = 56 * U;

    let nx = (sub(rx, lx) / pitch).clamp(2, 12);
    let ny = (sub(by, ty) / pitch).clamp(2, 10);

    let mut path = Vec::with_capacity(usize::try_from((nx + ny) * 2 + 6).unwrap_or(32));
    path.push(PathCommand::MoveTo(pt(lx, ty)));

    // Top edge: left -> right, arching outward toward `y = half_s`.
    push_scallop_edge(&mut path, (lx, ty), (rx, ty), (0, -bulge), nx);
    // Top-right corner lobe.
    push_corner(&mut path, (rx, ty), (rx, ty), (bulge, -bulge));
    // Right edge: top -> bottom, arching outward toward `x = w - half_s`.
    push_scallop_edge(&mut path, (rx, ty), (rx, by), (bulge, 0), ny);
    // Bottom-right corner lobe.
    push_corner(&mut path, (rx, by), (rx, by), (bulge, bulge));
    // Bottom edge: right -> left, arching outward toward `y = h - half_s`.
    push_scallop_edge(&mut path, (rx, by), (lx, by), (0, bulge), nx);
    // Bottom-left corner lobe.
    push_corner(&mut path, (lx, by), (lx, by), (-bulge, bulge));
    // Left edge: bottom -> top, arching outward toward `x = half_s`.
    push_scallop_edge(&mut path, (lx, by), (lx, ty), (-bulge, 0), ny);
    path.push(PathCommand::Close);

    let fill = filled.then_some(Paint::Solid(color.fill));
    let stroke = (style.stroke > 0).then_some(Stroke {
        color: color.border,
        width: style.stroke,
    });
    Some(Op {
        item,
        parts: false,
        kind: OpKind::Symbol {
            origin: Point {
                x: outer.x0,
                y: outer.y0,
            },
            shapes: vec![Shape {
                path,
                fill,
                stroke,
                round_caps: false,
                round_joins: true,
            }],
        },
    })
}

fn push_scallop_edge(
    path: &mut Vec<PathCommand>,
    from: (i64, i64),
    to: (i64, i64),
    out_vec: (i64, i64),
    lobes: i64,
) {
    let dx = sub(to.0, from.0);
    let dy = sub(to.1, from.1);
    for i in 0..lobes {
        let sx = add(from.0, dx.saturating_mul(i) / lobes);
        let sy = add(from.1, dy.saturating_mul(i) / lobes);
        let ex = add(from.0, dx.saturating_mul(i + 1) / lobes);
        let ey = add(from.1, dy.saturating_mul(i + 1) / lobes);
        let seg_x = sub(ex, sx);
        let seg_y = sub(ey, sy);
        let c1 = pt(
            add(add(sx, seg_x / 5), out_vec.0),
            add(add(sy, seg_y / 5), out_vec.1),
        );
        let c2 = pt(
            add(sub(ex, seg_x / 5), out_vec.0),
            add(sub(ey, seg_y / 5), out_vec.1),
        );
        path.push(PathCommand::CubicTo(c1, c2, pt(ex, ey)));
    }
}

fn push_corner(_path: &mut Vec<PathCommand>, _a: (i64, i64), _b: (i64, i64), _out_vec: (i64, i64)) {
    // Corner continuity is already smoothly rounded by `round_joins: true` between meeting
    // perpendicular outward-bulging lobes; no degenerate zero-length cubic is emitted.
}

fn pt(x: i64, y: i64) -> Point {
    Point {
        x: to_i32(x),
        y: to_i32(y),
    }
}
