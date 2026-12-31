//! Perceptual OKLab visual-mass `[key]` card auto-docking and consistent framed floating legend
//! rendering (`#436`).
//!
//! Honors `[key]` card properties (`title`, `surface`, `columns`) for both grid-placed and
//! floating keys, computes the figure's integer-scaled OKLab perceptual visual center of mass
//! `M_i = area_i * |L_oklab(item) - L_oklab(paper)|`, and docks a framed floating `[key]` card in
//! the quietest clear corner bay or bottom-band anchor verified by
//! [`tympan_kernel::zone::soft_backdrop_foreign_disjoint`].

use tympan_kernel::Rect;
use tympan_kernel::scene::Role;
use tympan_kernel::zone::soft_backdrop_foreign_disjoint;
use tympan_model::drawing::{Dash, Op, OpKind};
use tympan_model::figure::Surface;
use tympan_model::geom::Point;
use tympan_model::id::{FigurePart, ItemRef, KeyPart};
use tympan_model::kit::{BoxStyle, Rgb8, Stroke};
use tympan_model::outline::BoxShape;

use crate::block::{add, floor_whole, half, rect, sub, to_i32, up_whole};
use crate::draw;
use crate::place::{Arrangement, KeySwatch, Measured, Sides};
use crate::scene::{Out, Side, Spot, within_border};

const U: i64 = 1024;
const SWATCH_W: i64 = 24 * U;
const SWATCH_H: i64 = 14 * U;
const SWATCH_GAP: i64 = 8 * U;
const COL_GAP: i64 = 16 * U;
const ROW_GAP: i64 = 7 * U;
const PAD_X: i64 = 14 * U;
const PAD_Y: i64 = 11 * U;

/// True iff the floating `[key]` requests framed card presentation (`title`, `surface`, or
/// `columns` set explicitly).
#[must_use]
pub(crate) fn wants_framed_card(measured: &Measured<'_>) -> bool {
    let kc = &measured.figure.decor.key_card;
    kc.title.is_some() || kc.surface.is_some() || kc.columns.is_some()
}

/// Integer-scaled perceptual OKLab lightness `L ∈ [0..1000]` from sRGB `Rgb8` (exact integer
/// cube-root of Rec.709 linear luminance proxy, zero floats).
#[must_use]
pub(crate) fn oklab_lightness_milli(c: Rgb8) -> i64 {
    // Approximate sRGB gamma 2.0 via squaring: `c_lin ∈ [0..65025]`.
    let lin = |v: u8| {
        let x = u64::from(v);
        x.saturating_mul(x)
    };
    let y = lin(c.r)
        .saturating_mul(2126)
        .saturating_add(lin(c.g).saturating_mul(7152))
        .saturating_add(lin(c.b).saturating_mul(722));
    // Max `y` = 65025 * 10000 = 650_250_000. Scale so cube root yields `[0..1000]`.
    let scaled = y.saturating_mul(1_000_000_000) / 650_250_000;
    i64::try_from(icbrt(scaled)).unwrap_or(0).clamp(0, 1000)
}

/// Computes the figure's OKLab perceptual center of mass `(cx, cy)` over all placed boxes.
#[must_use]
pub(crate) fn visual_center_of_mass(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
) -> (i64, i64) {
    let paper_l = oklab_lightness_milli(measured.kit.palette.paper);
    let mut sum_m = 0_i128;
    let mut sum_mx = 0_i128;
    let mut sum_my = 0_i128;

    for (name, frame) in &arrangement.boxes {
        let Some(b) = measured.boxes.get(name) else {
            continue;
        };
        let r = frame.rect;
        let w = i128::from(sub(i64::from(r.x1), i64::from(r.x0)).max(1) / U);
        let h = i128::from(sub(i64::from(r.y1), i64::from(r.y0)).max(1) / U);
        let fill_l = oklab_lightness_milli(b.color.fill);
        let border_l = oklab_lightness_milli(b.color.border);
        let delta_l = fill_l
            .saturating_sub(paper_l)
            .abs()
            .max(border_l.saturating_sub(paper_l).abs() / 2)
            .max(50);
        let mass = w.saturating_mul(h).saturating_mul(i128::from(delta_l));
        let cx = i128::from(half(add(i64::from(r.x0), i64::from(r.x1))));
        let cy = i128::from(half(add(i64::from(r.y0), i64::from(r.y1))));
        sum_m = sum_m.saturating_add(mass);
        sum_mx = sum_mx.saturating_add(mass.saturating_mul(cx));
        sum_my = sum_my.saturating_add(mass.saturating_mul(cy));
    }

    if sum_m <= 0 {
        let cx = half(i64::from(arrangement.canvas.x1));
        let cy = half(i64::from(arrangement.canvas.y1));
        return (cx, cy);
    }
    (
        i64::try_from(sum_mx / sum_m).unwrap_or(0),
        i64::try_from(sum_my / sum_m).unwrap_or(0),
    )
}

/// Measures a framed floating `[key]` card (`width`, `height`) honoring `title` and `columns`.
#[must_use]
pub(crate) fn framed_card_size(measured: &Measured<'_>) -> (i64, i64) {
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
    let grid_w =
        col_widths.iter().copied().fold(0_i64, add).saturating_add(
            COL_GAP.saturating_mul(i64::try_from(cols.saturating_sub(1)).unwrap_or(0)),
        );
    let title_w = measured.key_card_title.as_ref().map_or(0, |t| t.width);
    let content_w = grid_w.max(title_w);

    let mut content_h = 0_i64;
    if let Some(title) = &measured.key_card_title {
        content_h = add(up_whole(title.height), 8 * U);
    }
    let rows = measured.key.chunks(cols).len();
    for (r_idx, chunk) in measured.key.chunks(cols).enumerate() {
        let row_h = up_whole(
            chunk
                .iter()
                .map(|e| e.caption.height.max(SWATCH_H))
                .max()
                .unwrap_or(SWATCH_H),
        );
        content_h = add(content_h, row_h);
        if r_idx + 1 < rows {
            content_h = add(content_h, ROW_GAP);
        }
    }
    let stroke = i64::from(measured.kit.boxes.plain.stroke.max(0));
    (
        up_whole(add(content_w, add(add(PAD_X, PAD_X), add(stroke, stroke)))),
        up_whole(add(content_h, add(add(PAD_Y, PAD_Y), add(stroke, stroke)))),
    )
}

/// Chooses the deterministic OKLab-balanced placement for a framed floating `[key]` card of
/// size `(card_w, card_h)`, checking zero overlap against every scene item and every zone hull
/// via [`soft_backdrop_foreign_disjoint`].
#[must_use]
pub(crate) fn dock_card_rect(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    out: &Out,
    card_w: i64,
    card_h: i64,
    content_bottom: i64,
) -> Rect {
    let margin = Sides::new(measured.kit.spacing.margin, 0);
    let gap = i64::from(measured.kit.spacing.clearance.max(12 * 1024));
    let cw = i64::from(arrangement.canvas.x1);
    let ch = i64::from(arrangement.canvas.y1);
    let min_top = arrangement.title.max(margin.top);

    let (com_x, com_y) = visual_center_of_mass(measured, arrangement);
    let mid_x = half(cw);
    let mid_y = half(ch);

    // 1. Try quiet corner bays inside the existing canvas first (zero canvas growth), ordered
    //    to counter-balance the OKLab visual center of mass (ties: BR, BL, TR, TL).
    let br = rect(
        sub(sub(cw, margin.right), card_w),
        sub(sub(ch, margin.bottom), card_h),
        sub(cw, margin.right),
        sub(ch, margin.bottom),
    );
    let bl = rect(
        margin.left,
        sub(sub(ch, margin.bottom), card_h),
        add(margin.left, card_w),
        sub(ch, margin.bottom),
    );
    let tr = rect(
        sub(sub(cw, margin.right), card_w),
        min_top,
        sub(cw, margin.right),
        add(min_top, card_h),
    );
    let tl = rect(
        margin.left,
        min_top,
        add(margin.left, card_w),
        add(min_top, card_h),
    );

    let mut bays = [(0_usize, br), (1, bl), (2, tr), (3, tl)];
    bays.sort_by_key(|&(tie, r)| {
        let bx = half(add(i64::from(r.x0), i64::from(r.x1)));
        let by = half(add(i64::from(r.y0), i64::from(r.y1)));
        // Prefer placing the key on the opposite side of `(mid_x, mid_y)` from `(com_x, com_y)`
        // to counter-balance visual weight toward canvas center.
        let dot = (bx - mid_x)
            .saturating_mul(com_x - mid_x)
            .saturating_add((by - mid_y).saturating_mul(com_y - mid_y));
        (dot, tie)
    });

    for &(_, cand) in &bays {
        if i64::from(cand.x0) >= margin.left
            && i64::from(cand.y0) >= min_top
            && i64::from(cand.x1) <= sub(cw, margin.right)
            && i64::from(cand.y1) <= sub(ch, margin.bottom)
            && rect_clears_scene(cand, out, to_i32(gap))
        {
            return cand;
        }
    }

    // 2. Otherwise dock cleanly in the bottom band below all content, balanced left/right
    //    against the OKLab visual center of mass.
    let y0 = up_whole(add(content_bottom, gap.max(18 * U)));
    let max_x = sub(cw, margin.right).max(add(margin.left, card_w));
    let x0 = if com_x > mid_x {
        margin.left
    } else if sub(max_x, card_w) >= margin.left {
        sub(max_x, card_w)
    } else {
        margin.left
    };
    rect(x0, y0, add(x0, card_w), add(y0, card_h))
}

/// Paints a framed floating `[key]` card at `outer` and updates `arrangement.canvas` to enclose it.
pub(crate) fn draw_floating_card(
    measured: &Measured<'_>,
    arrangement: &mut Arrangement,
    outer: Rect,
    out: &mut Out,
) {
    let margin = Sides::new(measured.kit.spacing.margin, 0);
    let surface = measured
        .figure
        .decor
        .key_card
        .surface
        .as_ref()
        .map_or(Surface::Card, |s| s.value);
    let (card_color, filled) =
        draw::apply_surface(measured.kit, measured.kit.palette.neutral, surface);
    let style = &measured.kit.boxes.plain;

    let card_item = tympan_kernel::scene::Item {
        role: Role::Box,
        rect: outer,
        slot: within_border(outer, style.stroke),
        parent: None,
        edge: None,
    };
    let index = out.push(card_item, ItemRef::Figure(FigurePart::KeyCard));
    if filled || style.stroke > 0 {
        out.ops.push(Op {
            item: index,
            parts: false,
            kind: OpKind::Rect {
                rect: outer,
                radius: style.radius.max(0),
                fill: filled.then_some(card_color.fill),
                stroke: (style.stroke > 0).then_some(Stroke {
                    color: card_color.border,
                    width: style.stroke,
                }),
                dash: None,
                gaps: Vec::new(),
            },
        });
    }

    let stroke = i64::from(style.stroke.max(0));
    let left = add(add(i64::from(outer.x0), stroke), PAD_X);
    let right = sub(sub(i64::from(outer.x1), stroke), PAD_X);
    let mut y = add(add(i64::from(outer.y0), stroke), PAD_Y);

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
            ItemRef::Figure(FigurePart::KeyTitle),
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
            draw_swatch(entry, index, x, row_mid, out);
            let lx = add(x, add(SWATCH_W, SWATCH_GAP));
            if let Some(block) = &entry.caption.label {
                let room_top = sub(row_mid, half(entry.caption.height));
                let slot = rect(
                    lx,
                    room_top,
                    add(lx, entry.caption.width).min(right),
                    add(room_top, entry.caption.height),
                );
                let spot = Spot {
                    anchor: add(lx, entry.caption.left),
                    top: add(entry.caption.centred(row_mid), entry.caption.label_top),
                    room: add(room_top, entry.caption.label_top),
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
            x = add(x, add(col_widths.get(c).copied().unwrap_or(0), COL_GAP));
        }
        y = up_whole(add(add(y, row_h), ROW_GAP));
    }

    let req_w = up_whole(add(i64::from(outer.x1), margin.right));
    let req_h = up_whole(add(i64::from(outer.y1), margin.bottom));
    arrangement.canvas.x1 = arrangement.canvas.x1.max(to_i32(req_w));
    arrangement.canvas.y1 = arrangement.canvas.y1.max(to_i32(req_h));
}

fn draw_swatch(
    entry: &crate::place::MeasuredKey,
    index: usize,
    x: i64,
    row_mid: i64,
    out: &mut Out,
) {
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
                .push(draw::frame(index, r, &swatch_style, entry.color));
        }
    }
}

fn rect_clears_scene(cand: Rect, out: &Out, gap: i32) -> bool {
    out.items
        .iter()
        .all(|it| soft_backdrop_foreign_disjoint(cand, it.rect, gap))
}

fn icbrt(v: u64) -> u64 {
    if v == 0 {
        return 0;
    }
    let mut lo = 0_u64;
    let mut hi = 2_097_152_u64; // > cbrt(u64::MAX) / 1000
    while lo < hi {
        let mid = lo + (hi - lo).div_ceil(2);
        let cube = u128::from(mid)
            .saturating_mul(u128::from(mid))
            .saturating_mul(u128::from(mid));
        if cube <= u128::from(v) {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    lo
}
