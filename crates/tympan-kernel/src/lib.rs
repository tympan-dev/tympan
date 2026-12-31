//! Tympan's kernel: the decisions an agent relies on when a report says `ok`.
//!
//! Everything here is integer arithmetic over owned data. The crate is `no_std`, has no
//! dependencies and uses no floating point, so that its functions can be translated by
//! Charon and Aeneas and proved in Lean 4 (`docs/spec/kernel.md` is the statement of record
//! for what is proved, what is tested and what is trusted).
//!
//! Geometry is measured in sub-units: one scene unit is [`SUBUNITS_PER_UNIT`] sub-units.
//! A coordinate is admitted only when its magnitude is at most [`COORD_LIMIT`], which keeps
//! every sum of two coordinates inside `i32` and every product of two inside `i64`.
#![no_std]

extern crate alloc;

pub mod check;
pub mod curve;
pub mod curves;
pub mod fit;
pub mod geom;
pub mod print;
pub mod route;
pub mod scene;
pub mod shape;
pub mod snap;
pub mod stroke;
pub mod tracks;
pub mod zone;

pub use check::check;
pub use curve::{
    CurveKind, CurvePiece, control_hull_ink, cubic_err_1d, curve_in_rect, curve_meets_rect,
    curve_meets_rect_gap, pieces_meet, pieces_meet_gap, quad_err_1d, transverse_crossing, wang_err,
};
pub use curves::{LEAD_GAP, check_curves};
pub use fit::{Fit, Lines, Takes, fit, fit_bottom, fit_lines, fit_top};
pub use geom::{Point, Rect};
pub use print::print_size_holds;
pub use route::{check_routes, crossings};
pub use scene::{
    Admitted, Allow, Curve, Curved, Edge, Finding, Head, Item, Refusal, Role, Rule, Scene, Shape,
    Stroke, StrokeGroup, StrokeGroupKind, admit,
};
pub use shape::{
    BoxKind, CaptionStatus, ConvexPart, HALFPLANE_NORM_LIMIT, HalfPlane, PortSpan, ShapeEnvelope,
    check_anchored_caption, outward_dot, point_on_port, port_departure_ok, rect_in_halfplane,
    rect_in_part, slot_in_shape,
};
pub use snap::check_merged;
pub use stroke::{check_strokes, stroke_meets};
pub use zone::{
    SCALLOP_MAX_MARGIN, SCALLOP_MIN_MARGIN, adaptive_scallop_hull_ok, curve_box_clear,
    curve_label_clear, curve_pair_clear, direct_incidence_cone_ok, soft_backdrop_foreign_disjoint,
    soft_backdrop_member_contained,
};

/// Sub-units in one scene unit. A power of two, so halves and quarters of a unit are exact
/// and every sub-unit count prints as a finite decimal number of scene units.
pub const SUBUNITS_PER_UNIT: i32 = 1024;

/// The least distance, on some axis, between what an edge paints and anything it is not joined
/// to: one scene unit. Ink that only touches reads as joined. It is one device pixel on a
/// snapped scene, whose pixels are one unit each, and no kit can lower it.
pub const INK_GAP: i32 = SUBUNITS_PER_UNIT;

/// The largest canvas side, in scene units.
pub const CANVAS_LIMIT_UNITS: i32 = 65_536;

/// The largest magnitude of an admitted coordinate, in sub-units: twice the canvas limit,
/// so that items may be measured a full canvas outside the canvas before being refused.
pub const COORD_LIMIT: i32 = 2 * CANVAS_LIMIT_UNITS * SUBUNITS_PER_UNIT;

/// The largest export ratio term: a device-pixel width or a scene width of up to 2^16.
pub const SCALE_LIMIT: i64 = 1 << 16;

// The bounds the rest of the kernel relies on, checked when the crate is compiled.
const _: () = {
    // The same limit in the width products are computed in; no cast is involved.
    let limit: i64 = 1 << 27;
    assert!(COORD_LIMIT == 1 << 27);
    // Two admitted coordinates add inside i32 and multiply inside i64.
    assert!(i32::MAX - COORD_LIMIT >= COORD_LIMIT);
    assert!(limit.checked_mul(limit).is_some());
    // A coordinate scaled by an export ratio term stays inside i64 with room to add.
    assert!(limit.checked_mul(SCALE_LIMIT * 4).is_some());
    // 1/1024 = 0.0009765625 exactly: every sub-unit count is a decimal of at most ten places.
    assert!(SUBUNITS_PER_UNIT == 1 << 10);
    let ten_places: i64 = 10_000_000_000;
    assert!(ten_places % (1 << 10) == 0);
};
