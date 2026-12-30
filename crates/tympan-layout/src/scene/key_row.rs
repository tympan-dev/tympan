//! The figure key (`[[key]]`) as a row below the grid.

use tympan_kernel::scene::{CANVAS_LIMIT, ITEM_LIMIT};
use tympan_kernel::{Item, Role};
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::drawing::{Dash, Op, OpKind};
use tympan_model::geom::Point;
use tympan_model::id::{ItemRef, KeyPart};
use tympan_model::kit::BoxStyle;
use tympan_model::outline::BoxShape;

use super::{Out, Side, Spot, within_border};
use crate::block::{add, floor_whole, half, rect, sub, to_i32, up_whole};
use crate::draw;
use crate::of_file;
use crate::place::{Arrangement, KeySwatch, Measured, MeasuredKey, Sides, too_large};

const UNIT: i64 = 1024;
const LINE_WIDTH: i64 = 26 * UNIT;
const SWATCH_GAP: i64 = 8 * UNIT;

/// An entry in its row: its number, its swatch's width and height, and its whole width.
type Entry = (usize, i64, i64, i64);

/// Places the figure key (`[[key]]`) as a quiet horizontal row below the grid, wrapping into
/// rows within the grid's width so the key never widens the canvas.
pub(crate) fn key(
    measured: &Measured<'_>,
    arrangement: &mut Arrangement,
    out: &mut Out,
) -> Result<(), Vec<Diagnostic>> {
    if measured.key.is_empty() || measured.figure.decor.key_card.in_grid {
        return Ok(());
    }

    let spacing = measured.kit.spacing;
    let margin = Sides::new(spacing.margin, 0);
    let clearance = i64::from(spacing.clearance).max(0);
    let top_gap = up_whole(i64::from(spacing.title_gap).max(clearance));
    let entry_gap = (20 * UNIT).max(up_whole(clearance));
    let row_gap = (10 * UNIT).max(up_whole(clearance));
    let x_start = margin.left;
    let avail = sub(sub(i64::from(arrangement.canvas.x1), margin.right), x_start).max(0);

    let lowest = out
        .items
        .iter()
        .map(|item| i64::from(item.rect.y1.max(item.slot.y1)))
        .max()
        .unwrap_or(margin.top);
    let content_bottom = sub(i64::from(arrangement.canvas.y1), margin.bottom).max(lowest);
    if crate::key_dock::wants_framed_card(measured) {
        let (card_w, card_h) = crate::key_dock::framed_card_size(measured);
        let outer = crate::key_dock::dock_card_rect(
            measured,
            arrangement,
            out,
            card_w,
            card_h,
            content_bottom,
        );
        crate::key_dock::draw_floating_card(measured, arrangement, outer, out);
        return Ok(());
    }
    let mut row_y = up_whole(add(content_bottom, top_gap));
    let mut last_bottom = content_bottom;
    for row in rows(measured, avail, entry_gap) {
        let row_height = row
            .iter()
            .filter_map(|&(n, _, sh, _)| Some(sh.max(measured.key.get(n)?.caption.height)))
            .max()
            .unwrap_or(0);
        let row_height = up_whole(row_height);
        let row_mid = floor_whole(add(row_y, half(row_height)));
        let mut x = x_start;
        for (n, sw, sh, width) in row {
            let Some(entry) = measured.key.get(n) else {
                continue;
            };
            swatch(entry, n, (x, row_mid), (sw, sh), out);
            label(
                measured,
                (entry, n),
                (add(x, add(sw, SWATCH_GAP)), row_mid),
                out,
            );
            x = add(x, add(width, entry_gap));
        }
        last_bottom = add(row_y, row_height);
        row_y = up_whole(add(last_bottom, row_gap));
    }

    if out.items.len() > ITEM_LIMIT {
        return Err(vec![of_file(
            measured.figure,
            Code::S016,
            format!(
                "The figure draws {} items; the most is {ITEM_LIMIT}.",
                out.items.len()
            ),
        )]);
    }
    let height = up_whole(add(last_bottom, margin.bottom));
    if height > i64::from(CANVAS_LIMIT) {
        return Err(vec![too_large(measured.figure)]);
    }
    arrangement.canvas.y1 = arrangement.canvas.y1.max(to_i32(height));
    Ok(())
}

fn swatch_size(swatch: &KeySwatch) -> (i64, i64) {
    match swatch {
        KeySwatch::Line { stroke, .. } => {
            let half_h = up_whole(half(i64::from(*stroke)).max(2 * UNIT));
            (LINE_WIDTH, add(half_h, half_h))
        }
        KeySwatch::Box { shape, .. } => match shape {
            BoxShape::Circle => (16 * UNIT, 16 * UNIT),
            BoxShape::Person => (16 * UNIT, 18 * UNIT),
            BoxShape::Cloud => (28 * UNIT, 14 * UNIT),
            BoxShape::Rectangle
            | BoxShape::Cylinder
            | BoxShape::Document
            | BoxShape::Hexagon
            | BoxShape::Queue
            | BoxShape::Diamond
            | BoxShape::Pill
            | BoxShape::Oval
            | BoxShape::Text => (24 * UNIT, 14 * UNIT),
        },
    }
}

/// Pack entries left to right into rows that stay within `avail`.
fn rows(measured: &Measured<'_>, avail: i64, entry_gap: i64) -> Vec<Vec<Entry>> {
    let mut rows: Vec<Vec<Entry>> = Vec::new();
    let mut row_x = 0_i64;
    for (n, entry) in measured.key.iter().enumerate() {
        let (sw, sh) = swatch_size(&entry.swatch);
        let width = add(sw, add(SWATCH_GAP, entry.caption.width));
        let fits = rows.last().is_some_and(|current| {
            current.is_empty() || add(row_x, add(entry_gap, width)) <= avail
        });
        if !fits {
            rows.push(Vec::new());
            row_x = 0;
        }
        if let Some(current) = rows.last_mut() {
            if !current.is_empty() {
                row_x = add(row_x, entry_gap);
            }
            current.push((n, sw, sh, width));
            row_x = add(row_x, width);
        }
    }
    rows
}

fn swatch(
    entry: &MeasuredKey,
    n: usize,
    (x, row_mid): (i64, i64),
    (sw, sh): (i64, i64),
    out: &mut Out,
) {
    match &entry.swatch {
        KeySwatch::Line { stroke, dash } => {
            let half_h = half(sh);
            let r = rect(x, sub(row_mid, half_h), add(x, sw), add(row_mid, half_h));
            let item = Item {
                role: Role::Box,
                rect: r,
                slot: r,
                parent: None,
                edge: None,
            };
            let idx = out.push(item, ItemRef::Key(n, KeyPart::Swatch));
            out.ops.push(Op {
                item: idx,
                parts: false,
                kind: OpKind::Rule {
                    from: Point {
                        x: to_i32(x),
                        y: to_i32(row_mid),
                    },
                    to: Point {
                        x: to_i32(add(x, sw)),
                        y: to_i32(row_mid),
                    },
                    width: *stroke,
                    color: entry.color.line,
                    group: 0,
                    dash: dash.map(|(on, off)| Dash { on, off, grid: 1 }),
                },
            });
        }
        KeySwatch::Box { style, shape } => {
            let sy0 = floor_whole(sub(row_mid, half(sh)));
            let r = rect(x, sy0, add(x, sw), add(sy0, sh));
            let radius = if matches!(
                *shape,
                BoxShape::Rectangle | BoxShape::Document | BoxShape::Person
            ) {
                style.radius.min(3 * 1024)
            } else {
                0
            };
            let swatch_style = BoxStyle {
                radius,
                ..style.clone()
            };
            let item = Item {
                role: Role::Box,
                rect: r,
                slot: within_border(r, swatch_style.stroke),
                parent: None,
                edge: None,
            };
            let idx = out.push(item, ItemRef::Key(n, KeyPart::Swatch));
            out.ops
                .push(draw::frame(idx, r, &swatch_style, entry.color));
        }
    }
}

fn label(
    measured: &Measured<'_>,
    (entry, n): (&MeasuredKey, usize),
    (lx, row_mid): (i64, i64),
    out: &mut Out,
) {
    let caption = &entry.caption;
    if let Some(block) = &caption.label {
        let room_top = sub(row_mid, half(caption.height));
        let slot = rect(
            lx,
            room_top,
            add(lx, caption.width),
            add(room_top, caption.height),
        );
        let spot = Spot {
            anchor: add(lx, caption.left),
            top: add(caption.centred(row_mid), caption.label_top),
            room: add(room_top, caption.label_top),
            edge: Some(Side::Left(lx)),
        };
        out.text(
            block,
            spot,
            slot,
            None,
            ItemRef::Key(n, KeyPart::Label),
            measured.kit.palette.muted,
        );
    }
}
