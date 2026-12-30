//! `[callout.<id>]` box-anchored exterior captions (`#426`).

use tympan_kernel::shape::{CaptionStatus, check_anchored_caption};
use tympan_kernel::{Rect, Role};
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::drawing::{Dash, Op, OpKind};
use tympan_model::figure::Side;
use tympan_model::geom::Point;
use tympan_model::id::ItemRef;

use super::zones::Bounds;
use super::{Out, moved};
use crate::block::{add, half, rect, sub, to_i32, up_whole};
use crate::draw;
use crate::place::{Arrangement, Measured, MeasuredCallout};

const U: i64 = 1024;

/// Places every callout beside its box and draws it.
pub(super) fn callouts(
    measured: &Measured<'_>,
    bounds: Bounds,
    arrangement: &mut Arrangement,
    out: &mut Out,
) -> Result<(), Vec<Diagnostic>> {
    let mut callout_diags = Vec::new();
    for callout in &measured.callouts {
        let Some(anchor_frame) = arrangement.boxes.get(&callout.decl.to.value).cloned() else {
            continue;
        };
        let anchor = anchor_frame.rect;
        let gap = callout
            .decl
            .gap
            .as_ref()
            .map_or(14 * U, |g| i64::from(g.value).max(4 * U));
        let mut cr = beside(callout, anchor, gap);
        step_clear(&mut cr, callout.decl.side.value, out);
        keep_inside(&mut cr, bounds, arrangement, out);

        let anchor_now = arrangement
            .boxes
            .get(&callout.decl.to.value)
            .map_or(anchor, |f| f.rect);
        callout_diags.extend(detached(
            measured,
            callout,
            (cr, anchor_now, gap),
            arrangement,
        ));
        if callout.decl.leader {
            leader(measured, callout, (cr, anchor_now), out);
        }
        let text_color = if callout.decl.color.is_some() {
            callout.color.text
        } else {
            measured.kit.palette.muted
        };
        let item = ItemRef::BoxNote(callout.decl.name.value.clone());
        crate::scallop::paint_caption(
            out,
            &callout.caption,
            (i64::from(cr.x0), i64::from(cr.y0)),
            i64::from(cr.x1),
            (item.clone(), item),
            (text_color, measured.kit.palette.muted),
        );
    }
    if !callout_diags.is_empty() {
        return Err(callout_diags);
    }
    Ok(())
}

/// The caption's rectangle, `gap` off its side of the box.
fn beside(callout: &MeasuredCallout<'_>, anchor: Rect, gap: i64) -> Rect {
    let cw = up_whole(callout.caption.width);
    let ch = up_whole(callout.caption.height);
    let mid_x = half(add(i64::from(anchor.x0), i64::from(anchor.x1)));
    let mid_y = half(add(i64::from(anchor.y0), i64::from(anchor.y1)));

    match callout.decl.side.value {
        Side::N => rect(
            sub(mid_x, half(cw)),
            sub(sub(i64::from(anchor.y0), gap), ch),
            add(sub(mid_x, half(cw)), cw),
            sub(i64::from(anchor.y0), gap),
        ),
        Side::S => rect(
            sub(mid_x, half(cw)),
            add(i64::from(anchor.y1), gap),
            add(sub(mid_x, half(cw)), cw),
            add(add(i64::from(anchor.y1), gap), ch),
        ),
        Side::W => rect(
            sub(sub(i64::from(anchor.x0), gap), cw),
            sub(mid_y, half(ch)),
            sub(i64::from(anchor.x0), gap),
            add(sub(mid_y, half(ch)), ch),
        ),
        Side::E => rect(
            add(i64::from(anchor.x1), gap),
            sub(mid_y, half(ch)),
            add(add(i64::from(anchor.x1), gap), cw),
            add(sub(mid_y, half(ch)), ch),
        ),
    }
}

/// Keep callout clear of any previously placed label (e.g. a `[zone.*]` header or footer) by
/// stepping further along `callout.side` if needed.
fn step_clear(cr: &mut Rect, side: Side, out: &Out) {
    for _ in 0..8 {
        let hits_label = out.items.iter().any(|it| {
            it.role == Role::Label
                && tympan_kernel::geom::gap_x(*cr, it.slot) < 4 * 1024
                && tympan_kernel::geom::gap_y(*cr, it.slot) < 4 * 1024
        });
        if !hits_label {
            break;
        }
        let step = 10 * 1024;
        match side {
            Side::N => {
                cr.y0 = cr.y0.saturating_sub(step);
                cr.y1 = cr.y1.saturating_sub(step);
            }
            Side::S => {
                cr.y0 = cr.y0.saturating_add(step);
                cr.y1 = cr.y1.saturating_add(step);
            }
            Side::W => {
                cr.x0 = cr.x0.saturating_sub(step);
                cr.x1 = cr.x1.saturating_sub(step);
            }
            Side::E => {
                cr.x0 = cr.x0.saturating_add(step);
                cr.x1 = cr.x1.saturating_add(step);
            }
        }
    }
}

/// Moves the figure right and down, the caption with it, where the caption would leave its
/// bounds, and grows the canvas to hold it.
fn keep_inside(cr: &mut Rect, bounds: Bounds, arrangement: &mut Arrangement, out: &mut Out) {
    let Bounds { margin, min_top } = bounds;
    let dx = if i64::from(cr.x0) < margin.left {
        to_i32(up_whole(sub(margin.left, i64::from(cr.x0))))
    } else {
        0
    };
    let dy = if i64::from(cr.y0) < min_top {
        to_i32(up_whole(sub(min_top, i64::from(cr.y0))))
    } else {
        0
    };
    if dx > 0 || dy > 0 {
        moved(arrangement, out, (dx, dy));
        cr.x0 = cr.x0.saturating_add(dx);
        cr.y0 = cr.y0.saturating_add(dy);
        cr.x1 = cr.x1.saturating_add(dx);
        cr.y1 = cr.y1.saturating_add(dy);
    }
    arrangement.canvas.x1 = arrangement
        .canvas
        .x1
        .max(to_i32(up_whole(add(i64::from(cr.x1), margin.right))));
    arrangement.canvas.y1 = arrangement
        .canvas
        .y1
        .max(to_i32(up_whole(add(i64::from(cr.y1), margin.bottom))));
}

/// The finding of a caption farther from its box than it may be.
fn detached(
    measured: &Measured<'_>,
    callout: &MeasuredCallout<'_>,
    (cr, anchor_now, gap): (Rect, Rect, i64),
    arrangement: &Arrangement,
) -> Option<Diagnostic> {
    let foreign: Vec<Rect> = arrangement
        .boxes
        .iter()
        .filter(|(k, _)| **k != callout.decl.to.value)
        .map(|(_, f)| f.rect)
        .collect();
    let max_gap = to_i32(gap.max(48 * U));

    if !matches!(
        check_anchored_caption(cr, anchor_now, max_gap, &foreign),
        CaptionStatus::Detached
    ) {
        return None;
    }
    let mut d = Diagnostic::new(
        Code::G019,
        format!(
            "Callout '{}' is farther than its allowed gap from '{}'.",
            callout.decl.name.value, callout.decl.to.value
        ),
    );
    d.subjects.push(measured.figure.subject(
        Some(&ItemRef::BoxNote(callout.decl.name.value.clone())),
        &callout.decl.name.path,
        callout.decl.name.span,
    ));
    Some(d)
}

/// Where the leader rule starts, on the box's side, and ends, short of the caption.
fn leader_ends(side: Side, anchor_now: Rect, cr: Rect) -> (Point, Point) {
    match side {
        Side::N => (
            Point {
                x: to_i32(half(add(
                    i64::from(anchor_now.x0),
                    i64::from(anchor_now.x1),
                ))),
                y: anchor_now.y0,
            },
            Point {
                x: to_i32(half(add(i64::from(cr.x0), i64::from(cr.x1)))),
                y: cr.y1.saturating_add(2 * 1024),
            },
        ),
        Side::S => (
            Point {
                x: to_i32(half(add(
                    i64::from(anchor_now.x0),
                    i64::from(anchor_now.x1),
                ))),
                y: anchor_now.y1,
            },
            Point {
                x: to_i32(half(add(i64::from(cr.x0), i64::from(cr.x1)))),
                y: cr.y0.saturating_sub(2 * 1024),
            },
        ),
        Side::W => (
            Point {
                x: anchor_now.x0,
                y: to_i32(half(add(
                    i64::from(anchor_now.y0),
                    i64::from(anchor_now.y1),
                ))),
            },
            Point {
                x: cr.x1.saturating_add(2 * 1024),
                y: to_i32(half(add(i64::from(cr.y0), i64::from(cr.y1)))),
            },
        ),
        Side::E => (
            Point {
                x: anchor_now.x1,
                y: to_i32(half(add(
                    i64::from(anchor_now.y0),
                    i64::from(anchor_now.y1),
                ))),
            },
            Point {
                x: cr.x0.saturating_sub(2 * 1024),
                y: to_i32(half(add(i64::from(cr.y0), i64::from(cr.y1)))),
            },
        ),
    }
}

/// Draw optional subtle leader rule between anchor edge and callout.
fn leader(
    measured: &Measured<'_>,
    callout: &MeasuredCallout<'_>,
    (cr, anchor_now): (Rect, Rect),
    out: &mut Out,
) {
    let (p0, p1) = leader_ends(callout.decl.side.value, anchor_now, cr);
    out.ops.push(Op {
        item: 0,
        parts: false,
        kind: OpKind::Rule {
            from: p0,
            to: p1,
            width: 1024,
            color: draw::mix_rgb(measured.kit.palette.paper, callout.color.line, 60),
            group: 0,
            dash: Some(Dash {
                on: 3 * 1024,
                off: 3 * 1024,
                grid: 1,
            }),
        },
    });
}
