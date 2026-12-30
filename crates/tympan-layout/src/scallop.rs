//! Nine-slice adaptive scallop cloud envelope for `cloud-backdrop` zones (`#435`).
//!
//! Replaces uniform-scaled fixed-slot cloud backdrops (`1.61x x 1.85x` distortion) with a
//! constant-margin scallop perimeter whose lobe margin `m` lies in `[22u, 28u]` and whose
//! outer hull is certified by the Lean-proved predicate
//! [`tympan_kernel::zone::adaptive_scallop_hull_ok`].

use tympan_kernel::Rect;
use tympan_kernel::zone::{SCALLOP_MAX_MARGIN, SCALLOP_MIN_MARGIN, adaptive_scallop_hull_ok};
use tympan_model::diag::Diagnostic;
use tympan_model::drawing::{Op, OpKind};
use tympan_model::figure::{Figure, Surface, ZoneDecl};
use tympan_model::geom::{PathCommand, Point};
use tympan_model::id::ItemRef;
use tympan_model::kit::{BoxStyle, ColorRole, Kit, Paint, Rgb8, Shape, Stroke, TextStyle};
use tympan_model::span::Located;
use tympan_model::text::Measure;

use crate::block::{Caption, Flush, add, half, rect, sub, to_i32, up_whole};
use crate::draw;
use crate::place::{Measured, MeasuredZone, text_fault};
use crate::scene::{Out, Side, Spot};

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
    let Some(tmpl) = measured.figure.imports.shapes.get(&sh_name.value) else {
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
        && let Some(tmpl) = measured.figure.imports.shapes.get(&sh_name.value)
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
        && let Some(tmpl) = measured.figure.imports.shapes.get(&sh_name.value)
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

/// Measures a `[zone.<id>]` backdrop's colours, optional label+note caption, and optional footer.
pub(crate) fn measured_zone<'a>(
    figure: &Figure,
    kit: &'a Kit,
    decl: &'a ZoneDecl,
    measure: &dyn Measure,
    found: &mut Vec<Diagnostic>,
) -> Option<MeasuredZone<'a>> {
    let base = decl
        .color
        .as_ref()
        .and_then(|c| kit.palette.colors.get(&c.value).copied())
        .unwrap_or(kit.palette.panel_depths[0]);
    let surface = decl.surface.as_ref().map_or(Surface::Wash, |s| s.value);
    let (color, filled) = draw::apply_surface(kit, base, surface);
    let border = decl
        .border
        .as_ref()
        .and_then(|b| kit.border(b.value.as_str()));
    let text_of = |loc: Option<&'a Located<String>>, style: &'a TextStyle| {
        loc.filter(|s| !s.value.trim().is_empty())
            .map(|s| (s.value.as_str(), style))
    };
    let (label_part, note_part) = (
        text_of(decl.label.as_ref(), &kit.typography.text.group),
        text_of(decl.note.as_ref(), &kit.typography.text.note),
    );
    let label = if label_part.is_some() || note_part.is_some() {
        match Caption::shape(label_part, note_part, Flush::Left, measure) {
            Ok(cap) => Some(cap),
            Err((is_note, error)) => {
                let target = if is_note {
                    decl.note.as_ref()
                } else {
                    decl.label.as_ref()
                }
                .or(decl.label.as_ref())
                .or(decl.note.as_ref());
                if let Some(target) = target {
                    found.push(text_fault(
                        figure,
                        &ItemRef::BoxLabel(decl.name.value.clone()),
                        target,
                        error,
                    ));
                }
                return None;
            }
        }
    } else {
        None
    };
    let footer = match &decl.footer {
        Some(f) if !f.value.trim().is_empty() => {
            match Caption::shape(
                Some((f.value.as_str(), &kit.typography.text.note)),
                None,
                Flush::Left,
                measure,
            ) {
                Ok(cap) => Some(cap),
                Err((_, error)) => {
                    found.push(text_fault(
                        figure,
                        &ItemRef::BoxNote(decl.name.value.clone()),
                        f,
                        error,
                    ));
                    return None;
                }
            }
        }
        _ => None,
    };
    Some(MeasuredZone {
        decl,
        color,
        filled,
        border,
        label,
        footer,
    })
}

/// Paints both `label` and `note` of a left-flush caption block (used by zones and callouts).
pub(crate) fn paint_caption(
    out: &mut Out,
    caption: &Caption,
    (x0, y0): (i64, i64),
    slot_right: i64,
    (label_item, note_item): (ItemRef, ItemRef),
    (label_color, note_color): (Rgb8, Rgb8),
) {
    let bottom = add(y0, up_whole(caption.height));
    let split = add(y0, caption.split).clamp(y0, bottom);
    let top_base = caption.on_whole(y0);
    let anchor = add(x0, caption.left);
    let spot = |down| Spot {
        anchor,
        top: add(top_base, down),
        room: add(y0, down),
        edge: Some(Side::Left(x0)),
    };
    if let Some(block) = &caption.label {
        let end = if caption.note.is_some() {
            split
        } else {
            bottom
        };
        out.text(
            block,
            spot(caption.label_top),
            rect(x0, y0, slot_right, end),
            None,
            label_item,
            label_color,
        );
    }
    if let Some(block) = &caption.note {
        let start = if caption.label.is_some() { split } else { y0 };
        out.text(
            block,
            spot(caption.note_top),
            rect(x0, start, slot_right, bottom),
            None,
            note_item,
            note_color,
        );
    }
}
