//! Certified generic shape envelopes, layout box chrome kinds, and box-anchored exterior captions.
//!
//! Instead of hardcoding individual box shapes (`parallelogram`, `folded-note`, `cloud-backdrop`,
//! etc.) inside the kernel, any shape is lowered to a [`ShapeEnvelope`]:
//!
//! - a finite union of [`ConvexPart`]s (each an axis-aligned `bounds` intersected with integer
//!   [`HalfPlane`]s),
//! - its drawn boundary [`CurvePiece`]s (straight sides and round/lobe cubics), and
//! - its declared [`PortSpan`]s with outward integer normals.
//!
//! This unifies and proves slot containment (`K009`, `G002`, `G004`) and port attachment/outward
//! departure (`G009`, `G017`, `#233`) for all built-in and imported parametric shapes.

use crate::INK_GAP;
use crate::curve::{CurvePiece, curve_meets_rect_gap};
use crate::geom::{self, Point, Rect};
use crate::snap::times;

/// Maximum magnitude of a [`HalfPlane`] or [`PortSpan`] normal component (`2^16`).
/// Guarantees `|nx * x + ny * y| <= 2 * 2^16 * 2^27 = 2^44 << i64::MAX` on admitted coordinates.
pub const HALFPLANE_NORM_LIMIT: i32 = 65_536;

/// Visual/semantic blocking mode of a box in the layout hierarchy.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BoxKind {
    /// Framed or filled box/container: enforces all box, label and route clearance rules.
    Solid,
    /// Invisible layout subgrid (`surface = "none"`): `slot == rect`, enforces containment and
    /// sibling clearance while allowing routes through empty inter-child channels.
    BorderlessGroup,
    /// Soft tinted backdrop region (`[zone.*]`): protects children and headings; when
    /// `pass_edges` is `true`, foreign connectors may pass over the backdrop wash.
    SoftBackdrop {
        /// Whether foreign routes may cross the backdrop fill.
        pass_edges: bool,
    },
}

/// An integer linear half-plane `nx * x + ny * y <= c`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct HalfPlane {
    /// Horizontal normal component (`|nx| <= HALFPLANE_NORM_LIMIT`).
    pub nx: i32,
    /// Vertical normal component (`|ny| <= HALFPLANE_NORM_LIMIT`).
    pub ny: i32,
    /// Right-hand bound.
    pub c: i64,
}

/// One convex piece of a shape's solid interior: `bounds` intersected with `planes`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ConvexPart {
    /// Conservative axis-aligned bounding box of this convex piece.
    pub bounds: Rect,
    /// Start index into the scene's `HalfPlane` slice.
    pub first_plane: usize,
    /// Number of half-planes (`0..=8`).
    pub plane_count: usize,
}

/// A valid port attachment locus on a shape's boundary with an outward integer normal.
/// Single-point port when `a == b`; straight (axis-aligned or slanted) span otherwise.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PortSpan {
    /// Start endpoint of the port span.
    pub a: Point,
    /// End endpoint of the port span.
    pub b: Point,
    /// Outward normal X component.
    pub nx: i32,
    /// Outward normal Y component.
    pub ny: i32,
    /// Index of the boundary [`CurvePiece`] this port lies on.
    pub on_boundary: usize,
}

/// Flat arena descriptor for one shape's solid interior, drawn outline and valid ports.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ShapeEnvelope {
    /// Start index into the scene's `ConvexPart` slice.
    pub first_part: usize,
    /// Number of convex parts (`0` means the box's full `rect`).
    pub part_count: usize,
    /// Start index into the scene's boundary `CurvePiece` slice.
    pub first_boundary: usize,
    /// Number of drawn boundary pieces.
    pub boundary_count: usize,
    /// Whether the boundary forms a closed ring.
    pub closed: bool,
    /// Start index into the scene's `PortSpan` slice.
    pub first_port: usize,
    /// Number of valid port spans.
    pub port_count: usize,
}

/// Result of checking a box-anchored exterior caption (`Label.anchor`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CaptionStatus {
    /// Does not overlap its anchor, stays within `max_gap`, and clears every foreign box by
    /// `INK_GAP`.
    Ok,
    /// Overlaps its own anchor box (G005).
    OverlapsAnchor,
    /// Exceeds `max_gap` from its anchor box on at least one axis (G019).
    Detached,
    /// Comes within `INK_GAP` of a foreign box on both axes (G005 disambiguation).
    TooCloseForeign,
}

/// Whether `r` lies completely inside the half-plane `hp.nx * x + hp.ny * y <= hp.c`.
///
/// By convexity of a rectangle and linearity of `hp`, testing the four corners is exact for all
/// real/rational points in `[r.x0, r.x1] x [r.y0, r.y1]`.
#[must_use]
pub fn rect_in_halfplane(r: Rect, hp: HalfPlane) -> bool {
    point_in_halfplane(r.x0, r.y0, hp)
        && point_in_halfplane(r.x1, r.y0, hp)
        && point_in_halfplane(r.x1, r.y1, hp)
        && point_in_halfplane(r.x0, r.y1, hp)
}

fn point_in_halfplane(x: i32, y: i32, hp: HalfPlane) -> bool {
    let lhs =
        times(i64::from(hp.nx), i64::from(x)).saturating_add(times(i64::from(hp.ny), i64::from(y)));
    lhs <= hp.c
}

/// Whether `r` lies completely inside `part` (both `part.bounds` and all of its half-planes).
#[must_use]
pub fn rect_in_part(r: Rect, part: ConvexPart, planes: &[HalfPlane]) -> bool {
    if !geom::contains(part.bounds, r) {
        return false;
    }
    let end = part.first_plane.saturating_add(part.plane_count);
    if end > planes.len() {
        return false;
    }
    let mut all_ok = true;
    let mut k = part.first_plane;
    while k < end {
        if let Some(hp) = planes.get(k)
            && !rect_in_halfplane(r, *hp)
        {
            all_ok = false;
        }
        k = k.saturating_add(1);
    }
    all_ok
}

/// Whether `slot` lies cleanly inside a shape's interior and stays disjoint from every drawn
/// boundary curve piece (`gap = 0`, unifying `K009`, `G002` and `G004` across all shapes).
#[must_use]
pub fn slot_in_shape(
    slot: Rect,
    env: ShapeEnvelope,
    parts: &[ConvexPart],
    planes: &[HalfPlane],
    boundaries: &[CurvePiece],
) -> bool {
    if env.part_count > 0 && !slot_in_some_part(slot, env, parts, planes) {
        return false;
    }
    slot_clears_boundaries(slot, env, boundaries)
}

fn slot_in_some_part(
    slot: Rect,
    env: ShapeEnvelope,
    parts: &[ConvexPart],
    planes: &[HalfPlane],
) -> bool {
    let end = env.first_part.saturating_add(env.part_count);
    if end > parts.len() {
        return false;
    }
    let mut found = false;
    let mut k = env.first_part;
    while k < end && !found {
        if let Some(part) = parts.get(k)
            && rect_in_part(slot, *part, planes)
        {
            found = true;
        }
        k = k.saturating_add(1);
    }
    found
}

fn slot_clears_boundaries(slot: Rect, env: ShapeEnvelope, boundaries: &[CurvePiece]) -> bool {
    let end = env.first_boundary.saturating_add(env.boundary_count);
    if end > boundaries.len() {
        return false;
    }
    let mut clear = true;
    let mut k = env.first_boundary;
    while k < end {
        if let Some(piece) = boundaries.get(k)
            && curve_meets_rect_gap(*piece, slot, 0)
        {
            clear = false;
        }
        k = k.saturating_add(1);
    }
    clear
}

/// Whether integer point `p` lies on the closed straight segment `port.a..port.b`.
#[must_use]
pub fn point_on_port(p: Point, port: PortSpan) -> bool {
    let lo_x = lesser(port.a.x, port.b.x);
    let hi_x = greater(port.a.x, port.b.x);
    let lo_y = lesser(port.a.y, port.b.y);
    let hi_y = greater(port.a.y, port.b.y);
    if p.x < lo_x || p.x > hi_x || p.y < lo_y || p.y > hi_y {
        return false;
    }
    let abx = i64::from(port.b.x).saturating_sub(i64::from(port.a.x));
    let aby = i64::from(port.b.y).saturating_sub(i64::from(port.a.y));
    let apx = i64::from(p.x).saturating_sub(i64::from(port.a.x));
    let apy = i64::from(p.y).saturating_sub(i64::from(port.a.y));
    times(abx, apy) == times(aby, apx)
}

/// Whether a curve leaving `p0` with interior controls `ctrl1`, `ctrl2` and endpoint `p3` starts
/// on `port` and departs strictly into `port`'s outward half-space (`n · (X - p0) >= 0` for all
/// control points and `n · (p3 - p0) > 0`).
///
/// By Bernstein convexity, every point `C(t)` for `t in (0, 1]` then lies strictly in the outward
/// half-space `n · (C(t) - p0) > 0`.
#[must_use]
pub fn port_departure_ok(p0: Point, ctrl1: Point, ctrl2: Point, p3: Point, port: PortSpan) -> bool {
    if !point_on_port(p0, port) {
        return false;
    }
    outward_dot(p0, ctrl1, port) >= 0
        && outward_dot(p0, ctrl2, port) >= 0
        && outward_dot(p0, p3, port) > 0
}

/// Dot product `port.n · (q - p0)` in exact `i64`.
#[must_use]
pub fn outward_dot(p0: Point, q: Point, port: PortSpan) -> i64 {
    let dx = i64::from(q.x).saturating_sub(i64::from(p0.x));
    let dy = i64::from(q.y).saturating_sub(i64::from(p0.y));
    times(i64::from(port.nx), dx).saturating_add(times(i64::from(port.ny), dy))
}

/// Checks an exterior box-anchored caption (`Label.anchor`):
///
/// 1. `label` does not intersect `anchor` (`OverlapsAnchor`);
/// 2. `label` stays within `max_gap` of `anchor` on both axes (`Detached`, G019);
/// 3. `label` keeps at least [`INK_GAP`] from every foreign box on some axis (`TooCloseForeign`,
///    G005 visual disambiguation).
#[must_use]
pub fn check_anchored_caption(
    label: Rect,
    anchor: Rect,
    max_gap: i32,
    foreign: &[Rect],
) -> CaptionStatus {
    if geom::intersects(label, anchor) {
        return CaptionStatus::OverlapsAnchor;
    }
    if geom::gap_x(label, anchor) > max_gap || geom::gap_y(label, anchor) > max_gap {
        return CaptionStatus::Detached;
    }
    let mut clear = true;
    let mut k: usize = 0;
    while k < foreign.len() && clear {
        if let Some(other) = foreign.get(k)
            && geom::gap_x(label, *other) < INK_GAP
            && geom::gap_y(label, *other) < INK_GAP
        {
            clear = false;
        }
        k = k.saturating_add(1);
    }
    if clear {
        CaptionStatus::Ok
    } else {
        CaptionStatus::TooCloseForeign
    }
}

fn lesser(a: i32, b: i32) -> i32 {
    if a <= b { a } else { b }
}

fn greater(a: i32, b: i32) -> i32 {
    if a >= b { a } else { b }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::curve::CurveKind;

    fn p(x: i32, y: i32) -> Point {
        Point { x, y }
    }

    fn r(x0: i32, y0: i32, x1: i32, y1: i32) -> Rect {
        Rect { x0, y0, x1, y1 }
    }

    #[test]
    fn parallelogram_envelope_slot_and_slanted_port() {
        // Parallelogram: (20, 0) -> (120, 0) -> (100, 40) -> (0, 40).
        // Left slant line through (20, 0) and (0, 40): 2*x + y >= 40 => -2*x - y <= -40.
        // Right slant line through (120, 0) and (100, 40): 2*x + y <= 240.
        let planes = [
            HalfPlane {
                nx: -2,
                ny: -1,
                c: -40,
            },
            HalfPlane {
                nx: 2,
                ny: 1,
                c: 240,
            },
        ];
        let parts = [ConvexPart {
            bounds: r(0, 0, 120, 40),
            first_plane: 0,
            plane_count: 2,
        }];
        let boundaries = [
            CurvePiece {
                p0: p(20, 0),
                p3: p(120, 0),
                kind: CurveKind::Line,
                half: 1,
            },
            CurvePiece {
                p0: p(120, 0),
                p3: p(100, 40),
                kind: CurveKind::Line,
                half: 1,
            },
            CurvePiece {
                p0: p(100, 40),
                p3: p(0, 40),
                kind: CurveKind::Line,
                half: 1,
            },
            CurvePiece {
                p0: p(0, 40),
                p3: p(20, 0),
                kind: CurveKind::Line,
                half: 1,
            },
        ];
        let env = ShapeEnvelope {
            first_part: 0,
            part_count: 1,
            first_boundary: 0,
            boundary_count: 4,
            closed: true,
            first_port: 0,
            port_count: 1,
        };
        // Inner slot safely clear of both slanted sides and borders:
        assert!(slot_in_shape(
            r(24, 6, 96, 34),
            env,
            &parts,
            &planes,
            &boundaries
        ));
        // Slot protruding past the left slant at (10, 6): -20 - 6 = -26 > -40 => refused!
        assert!(!slot_in_shape(
            r(10, 6, 96, 34),
            env,
            &parts,
            &planes,
            &boundaries
        ));

        // Slanted east port on (120, 0)..(100, 40) with outward normal (2, 1):
        let east_port = PortSpan {
            a: p(120, 0),
            b: p(100, 40),
            nx: 2,
            ny: 1,
            on_boundary: 1,
        };
        // Midpoint (110, 20) lies on the slanted port and departs rightward to (150, 20):
        assert!(port_departure_ok(
            p(110, 20),
            p(125, 20),
            p(140, 20),
            p(150, 20),
            east_port
        ));
        // Point off the slant is rejected:
        assert!(!port_departure_ok(
            p(120, 20),
            p(130, 20),
            p(140, 20),
            p(150, 20),
            east_port
        ));
        // Inward departure into the shape is rejected:
        assert!(!port_departure_ok(
            p(110, 20),
            p(100, 20),
            p(90, 20),
            p(80, 20),
            east_port
        ));
    }

    #[test]
    fn anchored_caption_checks() {
        let anchor = r(0, 0, 10_000, 10_000);
        let foreign = [r(20_000, 0, 30_000, 10_000)];
        // Clean caption 2048 sub-units below anchor:
        assert_eq!(
            check_anchored_caption(r(0, 12_048, 10_000, 15_000), anchor, 4_096, &foreign),
            CaptionStatus::Ok
        );
        // Overlapping anchor:
        assert_eq!(
            check_anchored_caption(r(0, 9_000, 10_000, 15_000), anchor, 4_096, &foreign),
            CaptionStatus::OverlapsAnchor
        );
        // Detached beyond max_gap:
        assert_eq!(
            check_anchored_caption(r(0, 16_000, 10_000, 19_000), anchor, 4_096, &foreign),
            CaptionStatus::Detached
        );
        // Touching foreign box (gap 500 < INK_GAP 1024):
        assert_eq!(
            check_anchored_caption(r(12_000, 0, 19_500, 5_000), anchor, 4_096, &foreign),
            CaptionStatus::TooCloseForeign
        );
    }
}
