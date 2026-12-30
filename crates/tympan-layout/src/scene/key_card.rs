//! A grid-placed framed `[key]` legend card, drawn inside its cell (`#426`).

use tympan_kernel::Rect;
use tympan_model::drawing::{Dash, Op, OpKind};
use tympan_model::figure::Surface;
use tympan_model::geom::Point;
use tympan_model::id::{ItemRef, KeyPart};
use tympan_model::kit::{BoxStyle, Stroke};
use tympan_model::outline::BoxShape;

use super::{Out, Side, Spot};
use crate::block::{add, floor_whole, half, rect, sub, to_i32, up_whole};
use crate::draw as paint;
use crate::place::{KeySwatch, Measured, MeasuredBox, MeasuredKey, Sides};

const U: i64 = 1024;
const SWATCH_W: i64 = 24 * U;
const SWATCH_H: i64 = 14 * U;
const SWATCH_GAP: i64 = 8 * U;
const COL_GAP: i64 = 16 * U;
const ROW_GAP: i64 = 7 * U;

pub(super) fn draw(
    measured: &Measured<'_>,
    b: &MeasuredBox<'_>,
    outer: Rect,
    index: usize,
    out: &mut Out,
) {
    background(measured, b, outer, index, out);

    let inset = Sides::new(b.style.padding, b.style.stroke);
    let left = add(i64::from(outer.x0), inset.left);
    let right = sub(i64::from(outer.x1), inset.right);
    let mut y = add(i64::from(outer.y0), inset.top);

    if let Some(title) = &measured.key_card_title
        && let Some(block) = &title.label
    {
        let h = up_whole(title.height);
        let slot = rect(left, y, right, add(y, h));
        let spot = Spot {
            anchor: add(left, title.left),
            top: add(title.on_whole(y), title.label_top),
            room: add(y, title.label_top),
            edge: Some(Side::Left(left)),
        };
        out.text(
            block,
            spot,
            slot,
            Some(index),
            ItemRef::BoxLabel(b.decl.name.value.clone()),
            measured.kit.palette.muted,
        );
        y = add(add(y, h), 8 * U);
    }

    let cols = measured
        .figure
        .decor
        .key_card
        .columns
        .as_ref()
        .map_or(1, |c| c.value)
        .max(1);
    let mut col_widths = vec![0_i64; cols];
    for (idx, entry) in measured.key.iter().enumerate() {
        let c = idx % cols;
        let w = add(add(SWATCH_W, SWATCH_GAP), entry.caption.width);
        if let Some(cw) = col_widths.get_mut(c) {
            *cw = (*cw).max(w);
        }
    }

    for (row_idx, chunk) in measured.key.chunks(cols).enumerate() {
        let row_h = up_whole(
            chunk
                .iter()
                .map(|e| e.caption.height.max(SWATCH_H))
                .max()
                .unwrap_or(SWATCH_H),
        );
        let row_mid = floor_whole(add(y, half(row_h)));
        let mut x = left;
        for (c, entry) in chunk.iter().enumerate() {
            let entry_idx = row_idx.saturating_mul(cols).saturating_add(c);
            swatch(entry, (x, row_mid), index, out);
            label(
                measured,
                (entry, entry_idx),
                (x, row_mid, right),
                index,
                out,
            );
            x = add(x, add(col_widths.get(c).copied().unwrap_or(0), COL_GAP));
        }
        y = up_whole(add(add(y, row_h), ROW_GAP));
    }
}

fn background(
    measured: &Measured<'_>,
    b: &MeasuredBox<'_>,
    outer: Rect,
    index: usize,
    out: &mut Out,
) {
    let surface = measured
        .figure
        .decor
        .key_card
        .surface
        .as_ref()
        .map_or(Surface::Card, |s| s.value);
    let (card_color, filled) =
        paint::apply_surface(measured.kit, measured.kit.palette.neutral, surface);
    if filled || b.style.stroke > 0 {
        out.ops.push(Op {
            item: index,
            parts: false,
            kind: OpKind::Rect {
                rect: outer,
                radius: b.style.radius.max(0),
                fill: filled.then_some(card_color.fill),
                stroke: (b.style.stroke > 0).then_some(Stroke {
                    color: card_color.border,
                    width: b.style.stroke,
                }),
                dash: None,
                gaps: Vec::new(),
            },
        });
    }
}

fn swatch(entry: &MeasuredKey, (x, row_mid): (i64, i64), index: usize, out: &mut Out) {
    match &entry.swatch {
        KeySwatch::Line { stroke, dash } => {
            out.ops.push(Op {
                item: index,
                parts: false,
                kind: OpKind::Rule {
                    from: Point {
                        x: to_i32(x),
                        y: to_i32(row_mid),
                    },
                    to: Point {
                        x: to_i32(add(x, SWATCH_W)),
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
            let sy0 = floor_whole(sub(row_mid, half(SWATCH_H)));
            let r = rect(x, sy0, add(x, SWATCH_W), add(sy0, SWATCH_H));
            let swatch_style = BoxStyle {
                radius: if matches!(
                    *shape,
                    BoxShape::Rectangle | BoxShape::Document | BoxShape::Person
                ) {
                    style.radius.min(3 * 1024)
                } else {
                    0
                },
                ..style.clone()
            };
            out.ops
                .push(paint::frame(index, r, &swatch_style, entry.color));
        }
    }
}

fn label(
    measured: &Measured<'_>,
    (entry, entry_idx): (&MeasuredKey, usize),
    (x, row_mid, right): (i64, i64, i64),
    index: usize,
    out: &mut Out,
) {
    let lx = add(x, add(SWATCH_W, SWATCH_GAP));
    let caption = &entry.caption;
    if let Some(block) = &caption.label {
        let room_top = sub(row_mid, half(caption.height));
        let slot = rect(
            lx,
            room_top,
            add(lx, caption.width).min(right),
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
            Some(index),
            ItemRef::Key(entry_idx, KeyPart::Label),
            measured.kit.palette.muted,
        );
    }
}
