//! Parametric declarative shape compiler and kernel-audited validator (`#427`, `#233`).
//!
//! Compiles a [`ShapeTemplate`] from a kit or imported pack at any concrete rectangle into:
//! - exact integer sub-unit [`PathCommand`]s for outline and optional interior detail stroke,
//! - exact [`tympan_kernel::CurvePiece`] boundary pieces,
//! - a [`tympan_kernel::ShapeEnvelope`] + [`tympan_kernel::PortSpan`]s, and
//! - layout [`Insets`] and side [`Span`]s.
//!
//! At pack-load time, [`audit_template`] evaluates the template across canonical probe sizes and
//! checks every size with the proved kernel predicates [`tympan_kernel::shape::slot_in_shape`]
//! (`K011`) and [`tympan_kernel::shape::point_on_port`] (`K012`).

use tympan_kernel::curve::CurvePiece;
use tympan_kernel::shape::{HALFPLANE_NORM_LIMIT, PortSpan, ShapeEnvelope};
use tympan_kernel::{Point, Rect};

use crate::geom::{Insets, PathCommand};
use crate::kit::{Paint, Rgb8, Shape, Stroke};
use crate::outline::{Edge, Span};
use crate::pack::{ShapePortRule, ShapeSizing, ShapeTemplate};

mod audit;
mod eval;

pub use audit::audit_template;

use eval::{ceil_div, commands_to_pieces, eval_path, floor_div};

const U: i64 = 1024;

/// A [`ShapeTemplate`] compiled at a concrete bounding rectangle.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CompiledShape {
    /// Bounding rectangle in sub-units.
    pub rect: Rect,
    /// Certified content slot inside `rect`.
    pub slot: Rect,
    /// Content padding insets inside `rect`.
    pub padding: Insets,
    /// Outline path commands in canvas coordinates (sub-units).
    pub outline: Vec<PathCommand>,
    /// Optional interior detail stroke commands in canvas coordinates.
    pub detail: Option<Vec<PathCommand>>,
    /// Boundary curve pieces for kernel containment/clearance checks.
    pub boundaries: Vec<CurvePiece>,
    /// Kernel shape envelope descriptor (indexes into `boundaries` and `ports`).
    pub envelope: ShapeEnvelope,
    /// Certified port spans with outward normals.
    pub ports: Vec<PortSpan>,
    /// Layout side spans (`[Top, Right, Bottom, Left]`).
    pub side_spans: [Span; 4],
}

impl CompiledShape {
    /// Side port span for `edge`, matching [`crate::outline::BoxShape::port_span`].
    #[must_use]
    pub fn port_span(&self, edge: Edge) -> Span {
        match edge {
            Edge::Top => self.side_spans[0],
            Edge::Right => self.side_spans[1],
            Edge::Bottom => self.side_spans[2],
            Edge::Left => self.side_spans[3],
        }
    }

    /// Lowers this compiled shape to drawable vector [`Shape`] primitives (relative to `origin`
    /// = `(0, 0)`, i.e. directly in canvas coordinates).
    #[must_use]
    pub fn to_shapes(&self, fill: Option<Rgb8>, stroke: Option<Stroke<Rgb8>>) -> Vec<Shape<Rgb8>> {
        let mut out = Vec::new();
        out.push(Shape {
            path: self.outline.clone(),
            fill: fill.map(Paint::Solid),
            stroke,
            round_caps: false,
            round_joins: true,
        });
        if let Some(detail) = &self.detail
            && !detail.is_empty()
            && let Some(s) = stroke
        {
            out.push(Shape {
                path: detail.clone(),
                fill: None,
                stroke: Some(s),
                round_caps: false,
                round_joins: true,
            });
        }
        out
    }
}

/// Compiles `template` into exact integer sub-unit geometry for `rect`.
///
/// Returns `None` if `rect` has non-positive area or the template path syntax is invalid.
#[must_use]
pub fn compile(template: &ShapeTemplate, rect: Rect) -> Option<CompiledShape> {
    let w = i64::from(rect.x1).saturating_sub(i64::from(rect.x0));
    let h = i64::from(rect.y1).saturating_sub(i64::from(rect.y0));
    if w <= 0 || h <= 0 {
        return None;
    }

    let outline = eval_path(&template.path, rect, w, h, template.normalized_1000)?;
    if outline.is_empty() {
        return None;
    }
    let detail = match &template.detail {
        Some(d) => Some(eval_path(d, rect, w, h, template.normalized_1000)?),
        None => None,
    };

    let (slot, padding) = compute_slot(rect, w, h, &template.sizing);
    let (boundaries, closed) = commands_to_pieces(&outline);
    let slant = match &template.sizing {
        ShapeSizing::NineSlice { slant, .. } => *slant,
        _ => 0,
    };
    let (ports, side_spans) = compute_ports(rect, w, h, slant, template);

    let envelope = ShapeEnvelope {
        first_part: 0,
        part_count: 0,
        first_boundary: 0,
        boundary_count: boundaries.len(),
        closed,
        first_port: 0,
        port_count: ports.len(),
    };

    Some(CompiledShape {
        rect,
        slot,
        padding,
        outline,
        detail,
        boundaries,
        envelope,
        ports,
        side_spans,
    })
}

/// Computes the minimum insets required by a [`ShapeTemplate`] before final box sizing.
#[must_use]
pub fn base_padding(template: &ShapeTemplate) -> Insets {
    match &template.sizing {
        ShapeSizing::NineSlice { insets, .. } => *insets,
        ShapeSizing::Extruded { insets, cap } => Insets {
            top: insets.top.max(*cap),
            right: insets.right,
            bottom: insets.bottom.max(*cap),
            left: insets.left,
        },
        ShapeSizing::Proportional { slot_permille, .. } => {
            // Use a conservative default padding for initial text measurement; final layout
            // enforces proportional room.
            let ref_w = 180 * U;
            let ref_h = 90 * U;
            let left = narrow(ceil_div(i64::from(slot_permille[0].max(0)) * ref_w, 1000));
            let top = narrow(ceil_div(i64::from(slot_permille[1].max(0)) * ref_h, 1000));
            let right = narrow(ceil_div(
                i64::from(1000i32.saturating_sub(slot_permille[2]).max(0)) * ref_w,
                1000,
            ));
            let bottom = narrow(ceil_div(
                i64::from(1000i32.saturating_sub(slot_permille[3]).max(0)) * ref_h,
                1000,
            ));
            Insets {
                top,
                right,
                bottom,
                left,
            }
        }
    }
}

fn compute_slot(rect: Rect, w: i64, h: i64, sizing: &ShapeSizing) -> (Rect, Insets) {
    match sizing {
        ShapeSizing::NineSlice { insets, .. } => {
            let slot = Rect {
                x0: rect.x0.saturating_add(insets.left),
                y0: rect.y0.saturating_add(insets.top),
                x1: rect.x1.saturating_sub(insets.right),
                y1: rect.y1.saturating_sub(insets.bottom),
            };
            (slot, *insets)
        }
        ShapeSizing::Extruded { insets, cap } => {
            let pad = Insets {
                top: insets.top.max(*cap),
                right: insets.right,
                bottom: insets.bottom.max(*cap),
                left: insets.left,
            };
            let slot = Rect {
                x0: rect.x0.saturating_add(pad.left),
                y0: rect.y0.saturating_add(pad.top),
                x1: rect.x1.saturating_sub(pad.right),
                y1: rect.y1.saturating_sub(pad.bottom),
            };
            (slot, pad)
        }
        ShapeSizing::Proportional { slot_permille, .. } => {
            // Round room inward (Hard Rule 2): ceil for x0/y0, floor for x1/y1.
            let left = ceil_div(i64::from(slot_permille[0].max(0)).saturating_mul(w), 1000);
            let top = ceil_div(i64::from(slot_permille[1].max(0)).saturating_mul(h), 1000);
            let right_x = floor_div(
                i64::from(slot_permille[2].clamp(0, 1000)).saturating_mul(w),
                1000,
            );
            let bot_y = floor_div(
                i64::from(slot_permille[3].clamp(0, 1000)).saturating_mul(h),
                1000,
            );
            let slot = Rect {
                x0: narrow(i64::from(rect.x0).saturating_add(left)),
                y0: narrow(i64::from(rect.y0).saturating_add(top)),
                x1: narrow(i64::from(rect.x0).saturating_add(right_x)),
                y1: narrow(i64::from(rect.y0).saturating_add(bot_y)),
            };
            let pad = Insets {
                top: narrow(top),
                right: narrow(w.saturating_sub(right_x).max(0)),
                bottom: narrow(h.saturating_sub(bot_y).max(0)),
                left: narrow(left),
            };
            (slot, pad)
        }
    }
}

fn compute_ports(
    rect: Rect,
    w: i64,
    h: i64,
    slant: i32,
    template: &ShapeTemplate,
) -> (Vec<PortSpan>, [Span; 4]) {
    let mut ports = Vec::with_capacity(4);
    let mid_x = narrow(i64::from(rect.x0).saturating_add(w >> 1));
    let mid_y = narrow(i64::from(rect.y0).saturating_add(h >> 1));

    let make_h = |rule: &ShapePortRule, y: i32, ny: i32| -> (PortSpan, Span) {
        match rule {
            ShapePortRule::All => (
                PortSpan {
                    a: Point { x: rect.x0, y },
                    b: Point { x: rect.x1, y },
                    nx: 0,
                    ny,
                    on_boundary: 0,
                },
                Span::All(rect.x0, rect.x1),
            ),
            ShapePortRule::Mid | ShapePortRule::SlantEast | ShapePortRule::SlantWest => (
                PortSpan {
                    a: Point { x: mid_x, y },
                    b: Point { x: mid_x, y },
                    nx: 0,
                    ny,
                    on_boundary: 0,
                },
                Span::Point(mid_x),
            ),
            ShapePortRule::Span { start, end_inset } => {
                let a = rect.x0.saturating_add(*start);
                let b = rect.x1.saturating_sub(*end_inset);
                let span = if a < b {
                    Span::All(a, b)
                } else if a == b {
                    Span::Point(a)
                } else {
                    Span::Nothing
                };
                (
                    PortSpan {
                        a: Point { x: a, y },
                        b: Point { x: b, y },
                        nx: 0,
                        ny,
                        on_boundary: 0,
                    },
                    span,
                )
            }
        }
    };

    let make_v = |rule: &ShapePortRule, x: i32, nx: i32| -> (PortSpan, Span) {
        match rule {
            ShapePortRule::All => (
                PortSpan {
                    a: Point { x, y: rect.y0 },
                    b: Point { x, y: rect.y1 },
                    nx,
                    ny: 0,
                    on_boundary: 0,
                },
                Span::All(rect.y0, rect.y1),
            ),
            ShapePortRule::Mid => (
                PortSpan {
                    a: Point { x, y: mid_y },
                    b: Point { x, y: mid_y },
                    nx,
                    ny: 0,
                    on_boundary: 0,
                },
                Span::Point(mid_y),
            ),
            ShapePortRule::Span { start, end_inset } => {
                let a = rect.y0.saturating_add(*start);
                let b = rect.y1.saturating_sub(*end_inset);
                let span = if a < b {
                    Span::All(a, b)
                } else if a == b {
                    Span::Point(a)
                } else {
                    Span::Nothing
                };
                (
                    PortSpan {
                        a: Point { x, y: a },
                        b: Point { x, y: b },
                        nx,
                        ny: 0,
                        on_boundary: 0,
                    },
                    span,
                )
            }
            ShapePortRule::SlantEast => {
                let s = slant.max(0);
                let a = Point {
                    x: rect.x1,
                    y: rect.y0,
                };
                let b = Point {
                    x: rect.x1.saturating_sub(s),
                    y: rect.y1,
                };
                // Outward normal to (b - a) = (-s, h) pointing east-south is (h_u, s_u).
                let hu = (h / U).clamp(1, i64::from(HALFPLANE_NORM_LIMIT));
                let su = (i64::from(s) / U).clamp(0, i64::from(HALFPLANE_NORM_LIMIT));
                (
                    PortSpan {
                        a,
                        b,
                        nx: narrow(hu),
                        ny: narrow(su),
                        on_boundary: 0,
                    },
                    Span::Point(mid_y),
                )
            }
            ShapePortRule::SlantWest => {
                let s = slant.max(0);
                let a = Point {
                    x: rect.x0.saturating_add(s),
                    y: rect.y0,
                };
                let b = Point {
                    x: rect.x0,
                    y: rect.y1,
                };
                let hu = (h / U).clamp(1, i64::from(HALFPLANE_NORM_LIMIT));
                let su = (i64::from(s) / U).clamp(0, i64::from(HALFPLANE_NORM_LIMIT));
                (
                    PortSpan {
                        a,
                        b,
                        nx: narrow(-hu),
                        ny: narrow(-su),
                        on_boundary: 0,
                    },
                    Span::Point(mid_y),
                )
            }
        }
    };

    let (pn, sn) = make_h(&template.ports.n, rect.y0, -1);
    let (pe, se) = make_v(&template.ports.e, rect.x1, 1);
    let (ps, ss) = make_h(&template.ports.s, rect.y1, 1);
    let (pw, sw) = make_v(&template.ports.w, rect.x0, -1);
    ports.push(pn);
    ports.push(pe);
    ports.push(ps);
    ports.push(pw);
    (ports, [sn, se, ss, sw])
}

fn narrow(value: i64) -> i32 {
    i32::try_from(value).unwrap_or(if value < 0 { i32::MIN } else { i32::MAX })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diag::Code;
    use crate::id::Name;
    use crate::pack::ShapePorts;

    fn rect(w: i32, h: i32) -> Rect {
        Rect {
            x0: 0,
            y0: 0,
            x1: w * 1024,
            y1: h * 1024,
        }
    }

    #[test]
    fn parallelogram_compiles_and_passes_kernel_audit() {
        let tmpl = ShapeTemplate {
            name: Name::new("parallelogram").expect("name"),
            sizing: ShapeSizing::NineSlice {
                insets: Insets {
                    top: 10 * 1024,
                    right: 22 * 1024,
                    bottom: 10 * 1024,
                    left: 22 * 1024,
                },
                slant: 16 * 1024,
            },
            path: "M 16 0 L {W} 0 L {W - 16} {H} L 0 {H} Z".to_owned(),
            detail: None,
            normalized_1000: false,
            ports: ShapePorts {
                n: ShapePortRule::Span {
                    start: 16 * 1024,
                    end_inset: 0,
                },
                s: ShapePortRule::Span {
                    start: 0,
                    end_inset: 16 * 1024,
                },
                e: ShapePortRule::SlantEast,
                w: ShapePortRule::SlantWest,
            },
        };
        assert!(audit_template(&tmpl).is_empty());
        let compiled = compile(&tmpl, rect(160, 80)).expect("compile");
        assert_eq!(compiled.boundaries.len(), 4);
        assert!(compiled.envelope.closed);
    }

    #[test]
    fn cloud_backdrop_compiles_and_passes_kernel_audit() {
        let tmpl = ShapeTemplate {
            name: Name::new("cloud-backdrop").expect("name"),
            sizing: ShapeSizing::Proportional {
                slot_permille: [190, 250, 810, 770],
                aspect_permille: Some([1300, 3200]),
            },
            path: "M 175 815 C 40 810 15 660 120 520 C 20 390 55 210 170 220 C 225 60 440 50 490 175 C 560 55 780 65 830 220 C 955 225 985 390 885 520 C 985 660 955 815 825 815 C 750 930 570 930 500 845 C 430 930 250 930 175 815 Z".to_owned(),
            detail: None,
            normalized_1000: true,
            ports: ShapePorts {
                n: ShapePortRule::Mid,
                e: ShapePortRule::Mid,
                s: ShapePortRule::Mid,
                w: ShapePortRule::Mid,
            },
        };
        let diags = audit_template(&tmpl);
        assert!(diags.is_empty(), "unexpected diags: {diags:?}");
    }

    #[test]
    fn slot_overlapping_boundary_fails_with_k011() {
        let bad = ShapeTemplate {
            name: Name::new("bad-slot").expect("name"),
            sizing: ShapeSizing::NineSlice {
                insets: Insets {
                    top: 0,
                    right: 0,
                    bottom: 0,
                    left: 0,
                },
                slant: 0,
            },
            path: "M 0 0 L {W} 0 L {W} {H} L 0 {H} Z".to_owned(),
            detail: None,
            normalized_1000: false,
            ports: ShapePorts::default(),
        };
        let diags = audit_template(&bad);
        assert!(
            diags.iter().any(|d| d.code() == Code::K011),
            "expected K011, got {diags:?}"
        );
    }

    #[test]
    fn inverted_port_span_fails_with_k012() {
        let bad = ShapeTemplate {
            name: Name::new("bad-port").expect("name"),
            sizing: ShapeSizing::NineSlice {
                insets: Insets {
                    top: 10 * 1024,
                    right: 10 * 1024,
                    bottom: 10 * 1024,
                    left: 10 * 1024,
                },
                slant: 0,
            },
            path: "M 0 0 L {W} 0 L {W} {H} L 0 {H} Z".to_owned(),
            detail: None,
            normalized_1000: false,
            ports: ShapePorts {
                n: ShapePortRule::Span {
                    start: 200 * 1024,
                    end_inset: 0,
                },
                ..ShapePorts::default()
            },
        };
        let diags = audit_template(&bad);
        assert!(
            diags.iter().any(|d| d.code() == Code::K012),
            "expected K012, got {diags:?}"
        );
    }
}
