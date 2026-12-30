//! Clipped rounded-corner accent chrome shared between layout and pixel-snapped export (`#441`).

use tympan_kernel::Rect;

use crate::drawing::{Op, OpKind};
use crate::figure::Side;
use crate::geom::{PathCommand, Point};
use crate::kit::{Paint, Rgb8, Shape};

/// Sub-units per scene unit.
const U: i32 = 1024;
/// Standard accent stripe thickness (`4u`).
pub const ACCENT_THICK: i32 = 4 * U;
/// Slightly conservative cubic Bezier handle ratio (`0.55 < 4/3 * tan(theta/4)/tan(theta/2)` for
/// all `0 < theta <= pi/2`), so every curve point on a partial or full quarter-circle arc lies
/// strictly inside the inner radius.
const ARC_LAMBDA_NUM: i64 = 55;
const ARC_LAMBDA_DEN: i64 = 100;

/// Clamping conversion from `i64` to `i32`.
fn to_i32(v: i64) -> i32 {
    i32::try_from(v).unwrap_or(if v < 0 { i32::MIN } else { i32::MAX })
}

/// The rectangle strictly inside a box's border stroke.
#[must_use]
pub fn within_border(outer: Rect, border: i32) -> Rect {
    let b = border.max(0);
    let x0 = outer.x0.saturating_add(b);
    let y0 = outer.y0.saturating_add(b);
    let x1 = outer.x1.saturating_sub(b).max(x0);
    let y1 = outer.y1.saturating_sub(b).max(y0);
    Rect { x0, y0, x1, y1 }
}

/// Effective outer corner radius clamped to half the shorter side of `rect`.
#[must_use]
pub fn drawn_radius(rect: Rect, radius: i32) -> i32 {
    let w = rect.x1.saturating_sub(rect.x0).max(0);
    let h = rect.y1.saturating_sub(rect.y0).max(0);
    radius.max(0).min(w >> 1).min(h >> 1)
}

/// Inner corner radius of a box inside its border stroke.
#[must_use]
pub fn inner_radius(outer: Rect, outer_radius: i32, border: i32) -> i32 {
    let inner = within_border(outer, border);
    let iw = inner.x1.saturating_sub(inner.x0).max(0);
    let ih = inner.y1.saturating_sub(inner.y0).max(0);
    drawn_radius(outer, outer_radius)
        .saturating_sub(border.max(0))
        .max(0)
        .min(iw >> 1)
        .min(ih >> 1)
}

/// Clipped directional accent stripe painted cleanly inside `within_border(outer, border)`
/// without protruding past rounded corners (`#441`).
#[must_use]
pub fn clipped_accent_op(
    item: usize,
    outer: Rect,
    border: i32,
    outer_radius: i32,
    thick: i32,
    side: Side,
    color: Rgb8,
) -> Op {
    let inner = within_border(outer, border);
    let r = inner_radius(outer, outer_radius, border);
    if r <= 0 {
        return sharp_accent_op(item, inner, thick, side, color);
    }
    let w = inner.x1.saturating_sub(inner.x0);
    let h = inner.y1.saturating_sub(inner.y0);
    let span = match side {
        Side::N | Side::S => h,
        Side::W | Side::E => w,
    };
    let t = thick.min(span).max(0);
    if w <= 0 || h <= 0 || t <= 0 {
        return sharp_accent_op(item, inner, thick, side, color);
    }

    // Build the canonical North strip in local coordinates `[0..len] x [0..t]`, then rotate/flip
    // into `(inner.x0..inner.x1, inner.y0..inner.y1)` for all 4 sides symmetrically.
    let len = match side {
        Side::N | Side::S => w,
        Side::W | Side::E => h,
    };
    let local_cmds = north_strip_path(i64::from(len), i64::from(t), i64::from(r));
    let map_pt = |p: Point| -> Point {
        match side {
            Side::N => p,
            Side::S => Point {
                x: p.x,
                y: h.saturating_sub(p.y),
            },
            Side::W => Point { x: p.y, y: p.x },
            Side::E => Point {
                x: w.saturating_sub(p.y),
                y: p.x,
            },
        }
    };
    let path: Vec<PathCommand> = local_cmds
        .into_iter()
        .map(|cmd| match cmd {
            PathCommand::MoveTo(p) => PathCommand::MoveTo(map_pt(p)),
            PathCommand::LineTo(p) => PathCommand::LineTo(map_pt(p)),
            PathCommand::CubicTo(a, b, c) => PathCommand::CubicTo(map_pt(a), map_pt(b), map_pt(c)),
            PathCommand::QuadTo(a, b) => PathCommand::QuadTo(map_pt(a), map_pt(b)),
            PathCommand::Close => PathCommand::Close,
        })
        .collect();

    Op {
        item,
        parts: false,
        kind: OpKind::Symbol {
            origin: Point {
                x: inner.x0,
                y: inner.y0,
            },
            shapes: vec![Shape {
                path,
                fill: Some(Paint::Solid(color)),
                stroke: None,
                round_caps: false,
                round_joins: true,
            }],
        },
    }
}

/// Exact inward-rounded North strip path inside `[0..len] x [0..t]` clipped against a rounded
/// rectangle of width `len` and top corner radius `r`.
fn north_strip_path(len: i64, t: i64, r: i64) -> Vec<PathCommand> {
    let r = r.min(len / 2).max(1);
    let pt = |x: i64, y: i64| Point {
        x: to_i32(x),
        y: to_i32(y),
    };
    if t >= r {
        let k = (r * ARC_LAMBDA_NUM) / ARC_LAMBDA_DEN;
        return vec![
            PathCommand::MoveTo(pt(0, t)),
            PathCommand::LineTo(pt(0, r)),
            PathCommand::CubicTo(pt(0, r - k), pt(r - k, 0), pt(r, 0)),
            PathCommand::LineTo(pt(len - r, 0)),
            PathCommand::CubicTo(pt(len - r + k, 0), pt(len, r - k), pt(len, r)),
            PathCommand::LineTo(pt(len, t)),
            PathCommand::Close,
        ];
    }
    let dy = r - t;
    let dx = ((r * r) - (dy * dy))
        .max(0)
        .isqrt()
        .saturating_sub(1)
        .max(0);
    let x_left = r - dx;
    let x_right = len - r + dx;
    if dx == 0 {
        return vec![
            PathCommand::MoveTo(pt(x_left, t)),
            PathCommand::LineTo(pt(x_left, 0)),
            PathCommand::LineTo(pt(x_right, 0)),
            PathCommand::LineTo(pt(x_right, t)),
            PathCommand::Close,
        ];
    }
    let s = (r * t) / dx;
    let mx_l = (r - s).max(x_left);
    let mx_r = (len - r + s).min(x_right);
    let lerp = |a: i64, b: i64| a + ((b - a) * ARC_LAMBDA_NUM) / ARC_LAMBDA_DEN;
    let l_c1 = pt(lerp(x_left, mx_l), lerp(t, 0));
    let l_c2 = pt(lerp(r, mx_l), 0);
    let r_c1 = pt(lerp(len - r, mx_r), 0);
    let r_c2 = pt(lerp(x_right, mx_r), lerp(t, 0));
    vec![
        PathCommand::MoveTo(pt(x_left, t)),
        PathCommand::CubicTo(l_c1, l_c2, pt(r, 0)),
        PathCommand::LineTo(pt(len - r, 0)),
        PathCommand::CubicTo(r_c1, r_c2, pt(x_right, t)),
        PathCommand::Close,
    ]
}

fn sharp_accent_op(item: usize, inner: Rect, thick: i32, side: Side, color: Rgb8) -> Op {
    let t = thick.max(0);
    let bar = match side {
        Side::W => Rect {
            x1: inner.x0.saturating_add(t).min(inner.x1),
            ..inner
        },
        Side::E => Rect {
            x0: inner.x1.saturating_sub(t).max(inner.x0),
            ..inner
        },
        Side::N => Rect {
            y1: inner.y0.saturating_add(t).min(inner.y1),
            ..inner
        },
        Side::S => Rect {
            y0: inner.y1.saturating_sub(t).max(inner.y0),
            ..inner
        },
    };
    Op {
        item,
        parts: false,
        kind: OpKind::Rect {
            rect: bar,
            radius: 0,
            fill: Some(color),
            stroke: None,
            dash: None,
            gaps: Vec::new(),
        },
    }
}

/// Bounds of a symbol shape translated by `origin`, expanded by half its stroke width.
#[must_use]
pub fn shape_ink(origin: Point, shape: &Shape<Rgb8>) -> Option<Rect> {
    let reach = shape.stroke.map_or(0, |s| s.width.saturating_add(1) >> 1);
    shape
        .path
        .iter()
        .flat_map(|cmd| match *cmd {
            PathCommand::MoveTo(p) | PathCommand::LineTo(p) => [Some(p), None, None],
            PathCommand::QuadTo(c, p) => [Some(c), Some(p), None],
            PathCommand::CubicTo(a, b, p) => [Some(a), Some(b), Some(p)],
            PathCommand::Close => [None, None, None],
        })
        .flatten()
        .map(|p| {
            let x = origin.x.saturating_add(p.x);
            let y = origin.y.saturating_add(p.y);
            Rect {
                x0: x.saturating_sub(reach),
                y0: y.saturating_sub(reach),
                x1: x.saturating_add(reach),
                y1: y.saturating_add(reach),
            }
        })
        .reduce(|a, b| Rect {
            x0: a.x0.min(b.x0),
            y0: a.y0.min(b.y0),
            x1: a.x1.max(b.x1),
            y1: a.y1.max(b.y1),
        })
}

/// Infers which side of `within_border(outer, border)` a clipped accent bar hugs, if any.
fn infer_accent_side(outer: Rect, border: i32, sym: Rect) -> Option<Side> {
    let inner = within_border(outer, border);
    let tol = 4;
    if sym.x0 < inner.x0.saturating_sub(tol)
        || sym.y0 < inner.y0.saturating_sub(tol)
        || sym.x1 > inner.x1.saturating_add(tol)
        || sym.y1 > inner.y1.saturating_add(tol)
    {
        return None;
    }
    let flush_n = (sym.y0.saturating_sub(inner.y0)).abs() <= tol;
    let flush_s = (sym.y1.saturating_sub(inner.y1)).abs() <= tol;
    let flush_w = (sym.x0.saturating_sub(inner.x0)).abs() <= tol;
    let flush_e = (sym.x1.saturating_sub(inner.x1)).abs() <= tol;
    match (flush_n, flush_s, flush_w, flush_e) {
        (true, false, _, _) => Some(Side::N),
        (false, true, _, _) => Some(Side::S),
        (_, _, true, false) => Some(Side::W),
        (_, _, false, true) => Some(Side::E),
        _ => None,
    }
}

/// Re-clips snapped accent-bar [`OpKind::Symbol`] entries and header-band [`OpKind::Rect`]
/// entries directly against each box's already-snapped [`OpKind::Rect`] frame `(rect, stroke,
/// radius)` so downscaled raster exports stay strictly inside snapped rounded corners at every
/// export width (`#441`).
pub fn resnap_box_chrome(orig_ops: &[Op], snapped_ops: &mut [Op], snapped_thick: i32) {
    let frames: Vec<(usize, Rect, i32, Rect, i32, i32)> = orig_ops
        .iter()
        .zip(snapped_ops.iter())
        .filter_map(|(orig, snap)| {
            let OpKind::Rect {
                rect: o_rect,
                stroke: Some(o_stroke),
                ..
            } = &orig.kind
            else {
                return None;
            };
            let OpKind::Rect {
                rect: s_rect,
                radius: s_radius,
                stroke: s_stroke,
                ..
            } = &snap.kind
            else {
                return None;
            };
            let s_border = s_stroke.map_or(0, |s| s.width);
            Some((
                orig.item,
                *o_rect,
                o_stroke.width,
                *s_rect,
                *s_radius,
                s_border,
            ))
        })
        .collect();

    for (orig, snap) in orig_ops.iter().zip(snapped_ops.iter_mut()) {
        match &orig.kind {
            OpKind::Symbol { origin, shapes } => {
                let [shape] = shapes.as_slice() else {
                    continue;
                };
                if shape.stroke.is_some() || !shape.round_joins {
                    continue;
                }
                let Some(Paint::Solid(color)) = shape.fill else {
                    continue;
                };
                let Some(sym_ink) = shape_ink(*origin, shape) else {
                    continue;
                };
                let matched = frames.iter().rev().find_map(
                    |&(item, o_rect, o_border, s_rect, s_radius, s_border)| {
                        if item != orig.item {
                            return None;
                        }
                        let side = infer_accent_side(o_rect, o_border, sym_ink)?;
                        Some((s_rect, s_radius, s_border, side))
                    },
                );
                if let Some((s_rect, s_radius, s_border, side)) = matched {
                    *snap = clipped_accent_op(
                        orig.item,
                        s_rect,
                        s_border,
                        s_radius,
                        snapped_thick,
                        side,
                        color,
                    );
                }
            }
            OpKind::Rect {
                rect: o_band,
                radius: o_band_r,
                stroke: None,
                ..
            } => {
                let tol = 4;
                let matched = frames.iter().rev().find_map(
                    |&(item, o_rect, o_border, s_rect, s_radius, s_border)| {
                        if item != orig.item {
                            return None;
                        }
                        let o_inner = within_border(o_rect, o_border);
                        let flush_lr = (o_band.x0.saturating_sub(o_inner.x0)).abs() <= tol
                            && (o_band.x1.saturating_sub(o_inner.x1)).abs() <= tol;
                        if !flush_lr {
                            return None;
                        }
                        let flush_top = (o_band.y0.saturating_sub(o_inner.y0)).abs() <= tol
                            && o_band.y1 < o_inner.y1;
                        let inner_mid =
                            *o_band_r == 0 && o_band.y0 > o_inner.y0 && o_band.y1 < o_inner.y1;
                        (flush_top || inner_mid).then_some((s_rect, s_radius, s_border, flush_top))
                    },
                );
                if let Some((s_rect, s_radius, s_border, flush_top)) = matched
                    && let OpKind::Rect {
                        rect: s_band,
                        radius: s_band_r,
                        ..
                    } = &mut snap.kind
                {
                    let s_inner = within_border(s_rect, s_border);
                    let s_round = inner_radius(s_rect, s_radius, s_border);
                    s_band.x0 = s_inner.x0;
                    s_band.x1 = s_inner.x1;
                    if flush_top {
                        s_band.y0 = s_inner.y0;
                        s_band.y1 = s_band.y1.min(s_inner.y1).max(s_inner.y0);
                        let bar_h = s_band.y1.saturating_sub(s_band.y0);
                        *s_band_r = s_round.min(bar_h >> 1);
                    } else {
                        let y_min = s_inner.y0.saturating_add(s_round);
                        let y_max = s_inner.y1.saturating_sub(s_round).max(y_min);
                        s_band.y0 = s_band.y0.max(y_min).min(y_max);
                        s_band.y1 = s_band.y1.min(y_max).max(s_band.y0);
                        *s_band_r = 0;
                    }
                }
            }
            _ => {}
        }
    }
}
