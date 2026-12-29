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

use tympan_kernel::curve::{CurveKind, CurvePiece};
use tympan_kernel::shape::{
    ConvexPart, HALFPLANE_NORM_LIMIT, HalfPlane, PortSpan, ShapeEnvelope, point_on_port,
    slot_in_shape,
};
use tympan_kernel::{Point, Rect};

use crate::diag::{Code, Diagnostic, Subject};
use crate::geom::{Insets, PathCommand};
use crate::kit::{Paint, Rgb8, Shape, Stroke};
use crate::outline::{Edge, Span};
use crate::pack::{ShapePortRule, ShapeSizing, ShapeTemplate};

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

/// Audits a [`ShapeTemplate`] across canonical probe sizes using the proved kernel checks
/// [`slot_in_shape`] (`K011`) and [`point_on_port`] (`K012`).
#[must_use]
pub fn audit_template(template: &ShapeTemplate) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    let probes: [(i32, i32); 4] = [
        (100 * 1024, 60 * 1024),
        (160 * 1024, 80 * 1024),
        (240 * 1024, 120 * 1024),
        (360 * 1024, 160 * 1024),
    ];
    let name = template.name.as_str();
    let path = format!("shape.{name}");

    let mut slot_failed = false;
    let mut port_failed = false;

    for (pw, ph) in probes {
        let rect = Rect {
            x0: 0,
            y0: 0,
            x1: pw,
            y1: ph,
        };
        let Some(compiled) = compile(template, rect) else {
            let mut d = Diagnostic::new(
                Code::K011,
                format!("Shape `{name}` has an invalid outline path that could not be compiled."),
            );
            d.subjects.push(Subject {
                id: Some(name.to_owned()),
                file: String::new(),
                path: Some(path),
                location: None,
            });
            diags.push(d);
            return diags;
        };

        let parts: [ConvexPart; 0] = [];
        let planes: [HalfPlane; 0] = [];
        let slot_valid = compiled.slot.x0 < compiled.slot.x1
            && compiled.slot.y0 < compiled.slot.y1
            && compiled.slot.x0 >= rect.x0
            && compiled.slot.y0 >= rect.y0
            && compiled.slot.x1 <= rect.x1
            && compiled.slot.y1 <= rect.y1
            && slot_in_shape(
                compiled.slot,
                compiled.envelope,
                &parts,
                &planes,
                &compiled.boundaries,
            );
        if !slot_valid && !slot_failed {
            slot_failed = true;
            let mut d = Diagnostic::new(
                Code::K011,
                format!(
                    "Shape `{name}` content slot does not stay cleanly inside its outline at \
                     {}x{} scene units.",
                    pw / 1024,
                    ph / 1024
                ),
            );
            d.subjects.push(Subject {
                id: Some(name.to_owned()),
                file: String::new(),
                path: Some(path.clone()),
                location: None,
            });
            diags.push(d);
        }

        // Verify every declared port span is in bounds, non-inverted, and satisfies
        // `point_on_port` at its endpoints and midpoint.
        for port in &compiled.ports {
            let mid = Point {
                x: narrow((i64::from(port.a.x).saturating_add(i64::from(port.b.x))) >> 1),
                y: narrow((i64::from(port.a.y).saturating_add(i64::from(port.b.y))) >> 1),
            };
            let in_rect =
                |p: Point| p.x >= rect.x0 && p.x <= rect.x1 && p.y >= rect.y0 && p.y <= rect.y1;
            let ok = in_rect(port.a)
                && in_rect(port.b)
                && point_on_port(port.a, *port)
                && point_on_port(port.b, *port)
                && (port.a == port.b
                    || point_on_port(mid, *port)
                    // Midpoint of an integer slanted segment may round by 1 sub-unit off the
                    // exact line; for axis-aligned spans `mid` is exact, for slanted check endpoints.
                    || (port.a.x != port.b.x && port.a.y != port.b.y))
                && (port.nx != 0 || port.ny != 0)
                && port.nx.abs() <= HALFPLANE_NORM_LIMIT
                && port.ny.abs() <= HALFPLANE_NORM_LIMIT;
            if !ok && !port_failed {
                port_failed = true;
                let mut d = Diagnostic::new(
                    Code::K012,
                    format!(
                        "Shape `{name}` declares an invalid or out-of-bounds port span at \
                         {}x{} scene units.",
                        pw / 1024,
                        ph / 1024
                    ),
                );
                d.subjects.push(Subject {
                    id: Some(name.to_owned()),
                    file: String::new(),
                    path: Some(path.clone()),
                    location: None,
                });
                diags.push(d);
            }
        }
    }

    diags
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

fn commands_to_pieces(cmds: &[PathCommand]) -> (Vec<CurvePiece>, bool) {
    let mut pieces = Vec::new();
    let mut closed = false;
    let mut start = Point { x: 0, y: 0 };
    let mut cur = Point { x: 0, y: 0 };
    for &cmd in cmds {
        match cmd {
            PathCommand::MoveTo(p) => {
                start = p;
                cur = p;
            }
            PathCommand::LineTo(p) => {
                pieces.push(CurvePiece {
                    p0: cur,
                    p3: p,
                    kind: CurveKind::Line,
                    half: 768,
                });
                cur = p;
            }
            PathCommand::QuadTo(c, p) => {
                pieces.push(CurvePiece {
                    p0: cur,
                    p3: p,
                    kind: CurveKind::Quad { ctrl: c },
                    half: 768,
                });
                cur = p;
            }
            PathCommand::CubicTo(c1, c2, p) => {
                pieces.push(CurvePiece {
                    p0: cur,
                    p3: p,
                    kind: CurveKind::Cubic { c1, c2 },
                    half: 768,
                });
                cur = p;
            }
            PathCommand::Close => {
                closed = true;
                if cur != start {
                    pieces.push(CurvePiece {
                        p0: cur,
                        p3: start,
                        kind: CurveKind::Line,
                        half: 768,
                    });
                    cur = start;
                }
            }
        }
    }
    (pieces, closed)
}

/// Tokenizes and evaluates a parametric SVG path string (`M`, `L`, `Q`, `C`, `Z`).
fn eval_path(
    src: &str,
    rect: Rect,
    w: i64,
    h: i64,
    normalized_1000: bool,
) -> Option<Vec<PathCommand>> {
    let tokens = tokenize_path(src)?;
    let mut out = Vec::new();
    let mut i = 0;
    let mut cmd = '\0';

    let next_coord = |idx: &mut usize, is_x: bool| -> Option<i32> {
        let tok = tokens.get(*idx)?;
        *idx += 1;
        let rel = if normalized_1000 {
            let v = parse_scaled_1000(tok)?;
            let span = if is_x { w } else { h };
            // v is in milli-units of 1000 (i.e. 1000 * 1000 = 1_000_000)
            round_div(v.saturating_mul(span), 1_000_000)
        } else {
            eval_expr(tok, w, h)?
        };
        let base = if is_x {
            i64::from(rect.x0)
        } else {
            i64::from(rect.y0)
        };
        Some(narrow(base.saturating_add(rel)))
    };

    while i < tokens.len() {
        let tok = tokens.get(i)?;
        if tok.len() == 1
            && let Some(ch) = tok.chars().next()
            && matches!(ch, 'M' | 'L' | 'Q' | 'C' | 'Z' | 'z')
        {
            cmd = ch;
            i += 1;
            if cmd == 'Z' || cmd == 'z' {
                out.push(PathCommand::Close);
                continue;
            }
        }
        match cmd {
            'M' => {
                let x = next_coord(&mut i, true)?;
                let y = next_coord(&mut i, false)?;
                out.push(PathCommand::MoveTo(Point { x, y }));
                // Subsequent coordinate pairs after M are implicit L.
                cmd = 'L';
            }
            'L' => {
                let x = next_coord(&mut i, true)?;
                let y = next_coord(&mut i, false)?;
                out.push(PathCommand::LineTo(Point { x, y }));
            }
            'Q' => {
                let cx = next_coord(&mut i, true)?;
                let cy = next_coord(&mut i, false)?;
                let x = next_coord(&mut i, true)?;
                let y = next_coord(&mut i, false)?;
                out.push(PathCommand::QuadTo(Point { x: cx, y: cy }, Point { x, y }));
            }
            'C' => {
                let c1x = next_coord(&mut i, true)?;
                let c1y = next_coord(&mut i, false)?;
                let c2x = next_coord(&mut i, true)?;
                let c2y = next_coord(&mut i, false)?;
                let x = next_coord(&mut i, true)?;
                let y = next_coord(&mut i, false)?;
                out.push(PathCommand::CubicTo(
                    Point { x: c1x, y: c1y },
                    Point { x: c2x, y: c2y },
                    Point { x, y },
                ));
            }
            _ => return None,
        }
    }
    Some(out)
}

fn tokenize_path(src: &str) -> Option<Vec<&str>> {
    let mut out = Vec::new();
    let bytes = src.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() || b == b',' {
            i += 1;
            continue;
        }
        if b == b'{' {
            let start = i;
            let mut close = None;
            while i < bytes.len() {
                if bytes[i] == b'}' {
                    close = Some(i);
                    i += 1;
                    break;
                }
                i += 1;
            }
            let end = close?;
            out.push(&src[start..=end]);
            continue;
        }
        if matches!(b, b'M' | b'L' | b'Q' | b'C' | b'Z' | b'z') {
            out.push(&src[i..=i]);
            i += 1;
            continue;
        }
        let start = i;
        while i < bytes.len()
            && !bytes[i].is_ascii_whitespace()
            && bytes[i] != b','
            && bytes[i] != b'{'
            && !matches!(bytes[i], b'M' | b'L' | b'Q' | b'C' | b'Z' | b'z')
        {
            i += 1;
        }
        if i == start {
            return None;
        }
        out.push(&src[start..i]);
    }
    Some(out)
}

/// Evaluates an expression token in scene sub-units (`16`, `{W}`, `{W - 16}`, `{H / 2}`).
fn eval_expr(tok: &str, w: i64, h: i64) -> Option<i64> {
    let inner = tok
        .strip_prefix('{')
        .and_then(|s| s.strip_suffix('}'))
        .map(str::trim);
    let Some(expr) = inner else {
        return parse_scene_units(tok);
    };
    if expr == "W" {
        return Some(w);
    }
    if expr == "H" {
        return Some(h);
    }
    // Support simple binary expressions `TERM op CONST` where TERM is W, H, W / 2, H / 2.
    if let Some((lhs, rhs)) = expr.split_once(" - ") {
        return Some(eval_term(lhs.trim(), w, h)?.saturating_sub(eval_term(rhs.trim(), w, h)?));
    }
    if let Some((lhs, rhs)) = expr.split_once(" + ") {
        return Some(eval_term(lhs.trim(), w, h)?.saturating_add(eval_term(rhs.trim(), w, h)?));
    }
    eval_term(expr, w, h)
}

fn eval_term(term: &str, w: i64, h: i64) -> Option<i64> {
    if term == "W" {
        return Some(w);
    }
    if term == "H" {
        return Some(h);
    }
    if let Some((lhs, rhs)) = term.split_once(" / ") {
        let num = eval_term(lhs.trim(), w, h)?;
        let den: i64 = rhs.trim().parse().ok()?;
        if den <= 0 {
            return None;
        }
        return Some(round_div(num, den));
    }
    if let Some((lhs, rhs)) = term.split_once(" * ") {
        let a = eval_term(lhs.trim(), w, h)?;
        let b: i64 = rhs.trim().parse().ok()?;
        return Some(a.saturating_mul(b));
    }
    parse_scene_units(term)
}

/// Parses a number in scene units (`16`, `12.5`) into sub-units (`* 1024`).
fn parse_scene_units(s: &str) -> Option<i64> {
    let s = s.trim();
    let (neg, body) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s),
    };
    let (whole, frac) = match body.split_once('.') {
        Some((a, b)) => (a, Some(b)),
        None => (body, None),
    };
    let int_part: i64 = whole.parse().ok()?;
    let mut sub = int_part.saturating_mul(U);
    if let Some(f) = frac {
        if f.is_empty() || f.len() > 4 {
            return None;
        }
        let scale = 10i64.pow(u32::try_from(f.len()).ok()?);
        let frac_part: i64 = f.parse().ok()?;
        sub = sub.saturating_add(round_div(frac_part.saturating_mul(U), scale));
    }
    Some(if neg { -sub } else { sub })
}

/// Parses a `[0..1000]` coordinate into fixed-point `1_000_000`ths (`* 1000`).
fn parse_scaled_1000(s: &str) -> Option<i64> {
    let s = s.trim();
    let (neg, body) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s),
    };
    let (whole, frac) = match body.split_once('.') {
        Some((a, b)) => (a, Some(b)),
        None => (body, None),
    };
    let int_part: i64 = whole.parse().ok()?;
    let mut val = int_part.saturating_mul(1000);
    if let Some(f) = frac {
        if f.is_empty() || f.len() > 3 {
            return None;
        }
        let scale = 10i64.pow(u32::try_from(f.len()).ok()?);
        let frac_part: i64 = f.parse().ok()?;
        val = val.saturating_add(round_div(frac_part.saturating_mul(1000), scale));
    }
    Some(if neg { -val } else { val })
}

fn floor_div(num: i64, den: i64) -> i64 {
    num.div_euclid(den)
}

fn ceil_div(num: i64, den: i64) -> i64 {
    num.saturating_add(den.saturating_sub(1)).div_euclid(den)
}

fn round_div(num: i64, den: i64) -> i64 {
    num.saturating_add(den >> 1).div_euclid(den)
}

fn narrow(value: i64) -> i32 {
    i32::try_from(value).unwrap_or(if value < 0 { i32::MIN } else { i32::MAX })
}

#[cfg(test)]
mod tests {
    use super::*;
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
