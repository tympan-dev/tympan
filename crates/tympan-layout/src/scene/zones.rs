//! Non-hierarchical `[zone.<id>]` backdrops, behind all boxes and edges (`#426`).

use tympan_kernel::Rect;
use tympan_model::diag::Diagnostic;
use tympan_model::drawing::Op;
use tympan_model::id::ItemRef;

use super::callouts::callouts;
use super::{Out, moved};
use crate::block::{add, rect, sub, to_i32, up_whole};
use crate::place::{Arrangement, Measured, MeasuredZone, Sides};

const U: i64 = 1024;

/// What zones and callouts keep inside: the margin, and the foot of the title.
#[derive(Clone, Copy)]
pub(super) struct Bounds {
    pub(super) margin: Sides,
    pub(super) min_top: i64,
}

/// Emits non-hierarchical `[zone.<id>]` z-layer `-1` backdrops and `[callout.<id>]` box-anchored
/// exterior captions (checked via proved `tympan_kernel::shape::check_anchored_caption`, `#426`).
pub(crate) fn zones_and_callouts(
    measured: &Measured<'_>,
    arrangement: &mut Arrangement,
    out: &mut Out,
) -> Result<(), Vec<Diagnostic>> {
    let margin = Sides::new(measured.kit.spacing.margin, 0);
    let min_top = if arrangement.title > 0 {
        add(
            arrangement.title,
            up_whole(i64::from(measured.kit.spacing.title_gap).max(4 * U)),
        )
    } else {
        margin.top
    };
    let bounds = Bounds { margin, min_top };
    // 1. Compute and prepend `[zone.<id>]` backdrops at z-layer `-1` behind all boxes & edges.
    backdrops(measured, bounds, arrangement, out);
    // 2. Place `[callout.<id>]` box-anchored exterior captions and verify with proved kernel.
    callouts(measured, bounds, arrangement, out)
}

/// Where a zone stands round the boxes it is over, if any of them is drawn.
fn zone_rect(
    measured: &Measured<'_>,
    zone: &MeasuredZone<'_>,
    arrangement: &Arrangement,
) -> Option<Rect> {
    let mut union: Option<Rect> = None;
    for m in &zone.decl.over {
        if let Some(f) = arrangement.boxes.get(&m.value) {
            union = Some(match union {
                None => f.rect,
                Some(u) => Rect {
                    x0: u.x0.min(f.rect.x0),
                    y0: u.y0.min(f.rect.y0),
                    x1: u.x1.max(f.rect.x1),
                    y1: u.y1.max(f.rect.y1),
                },
            });
        }
    }
    let u = union?;
    let label_h = zone
        .label
        .as_ref()
        .map_or(0, |c| add(up_whole(c.height), 8 * U));
    let foot_h = zone
        .footer
        .as_ref()
        .map_or(0, |c| add(up_whole(c.height), 8 * U));
    let pad_x = 18 * U;
    let pad_top = add(14 * U, label_h);
    let pad_bot = add(14 * U, foot_h);
    let zr = rect(
        sub(i64::from(u.x0), pad_x),
        sub(i64::from(u.y0), pad_top),
        add(i64::from(u.x1), pad_x),
        add(i64::from(u.y1), pad_bot),
    );
    Some(crate::scallop::zone_outer_rect(measured, zone, zr))
}

/// Every zone's rectangle, the figure moved right and down where one would leave its bounds.
fn zone_rects(
    measured: &Measured<'_>,
    Bounds { margin, min_top }: Bounds,
    arrangement: &mut Arrangement,
    out: &mut Out,
) -> Vec<Option<Rect>> {
    let mut shift_x = 0_i64;
    let mut shift_y = 0_i64;
    let mut zone_rects: Vec<Option<Rect>> = Vec::with_capacity(measured.zones.len());
    for zone in &measured.zones {
        let zr = zone_rect(measured, zone, arrangement);
        if let Some(zr) = zr {
            if i64::from(zr.x0) < margin.left {
                shift_x = shift_x.max(sub(margin.left, i64::from(zr.x0)));
            }
            if i64::from(zr.y0) < min_top {
                shift_y = shift_y.max(sub(min_top, i64::from(zr.y0)));
            }
        }
        zone_rects.push(zr);
    }

    if shift_x > 0 || shift_y > 0 {
        let dx = to_i32(up_whole(shift_x));
        let dy = to_i32(up_whole(shift_y));
        moved(arrangement, out, (dx, dy));
        for zr in zone_rects.iter_mut().flatten() {
            zr.x0 = zr.x0.saturating_add(dx);
            zr.y0 = zr.y0.saturating_add(dy);
            zr.x1 = zr.x1.saturating_add(dx);
            zr.y1 = zr.y1.saturating_add(dy);
        }
    }
    zone_rects
}

/// Paints every zone behind what is already drawn.
fn backdrops(
    measured: &Measured<'_>,
    bounds: Bounds,
    arrangement: &mut Arrangement,
    out: &mut Out,
) {
    let margin = bounds.margin;
    let zone_rects = zone_rects(measured, bounds, arrangement, out);
    let mut backdrop_ops: Vec<Op> = Vec::new();
    for (zone, zr) in measured.zones.iter().zip(&zone_rects) {
        let Some(&zr) = zr.as_ref() else { continue };
        arrangement.canvas.x1 = arrangement
            .canvas
            .x1
            .max(to_i32(up_whole(add(i64::from(zr.x1), margin.right))));
        arrangement.canvas.y1 = arrangement
            .canvas
            .y1
            .max(to_i32(up_whole(add(i64::from(zr.y1), margin.bottom))));
        backdrop_ops.extend(backdrop(measured, zone, zr, out));
    }
    if !backdrop_ops.is_empty() {
        out.backdrops = backdrop_ops.len();
        backdrop_ops.append(&mut out.ops);
        out.ops = backdrop_ops;
    }
}

/// Writes a zone's captions, and returns the paint of its backdrop.
fn backdrop(
    measured: &Measured<'_>,
    zone: &MeasuredZone<'_>,
    zr: Rect,
    out: &mut Out,
) -> Option<Op> {
    let mut zstyle = measured.kit.boxes.container.clone();
    if let Some(border) = zone.border {
        zstyle = border.on(&zstyle);
    } else if zone
        .decl
        .border
        .as_ref()
        .is_some_and(|b| b.value.as_str() == "none")
    {
        zstyle.stroke = 0;
    }
    let (op, (inner_x0, inner_y0, inner_x1, inner_y1)) =
        crate::scallop::zone_backdrop(measured, zone, zr, &zstyle);
    let zname = &zone.decl.name.value;
    let muted = measured.kit.palette.muted;
    if let Some(lbl) = &zone.label {
        crate::scallop::paint_caption(
            out,
            lbl,
            (inner_x0, inner_y0),
            add(inner_x0, lbl.width).min(inner_x1),
            (
                ItemRef::BoxLabel(zname.clone()),
                ItemRef::BoxNote(zname.clone()),
            ),
            (muted, muted),
        );
    }
    if let Some(foot) = &zone.footer {
        let fy0 = sub(inner_y1, up_whole(foot.height));
        let note = ItemRef::BoxNote(zname.clone());
        crate::scallop::paint_caption(
            out,
            foot,
            (inner_x0, fy0),
            add(inner_x0, foot.width).min(inner_x1),
            (note.clone(), note),
            (muted, muted),
        );
    }
    op
}
