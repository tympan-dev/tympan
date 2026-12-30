//! Drawing a measured slots card.

use tympan_kernel::Rect;
use tympan_model::drawing::{Op, OpKind};
use tympan_model::figure::{HeadingMode, Surface};
use tympan_model::geom::Point;
use tympan_model::id::{ItemRef, RowPart};
use tympan_model::kit::{ColorRole, Kit, Rgb8, Stroke};

use crate::block::{add, half, rect, sub, to_i32};
use crate::draw::{self, mix_rgb};
use crate::place::MeasuredBox;
use crate::scene::{Out, Side as TextSide, Spot, within_border};

use super::{META_GAP, ROW_PAD_X, SetRow, SetSlots, U};

/// How one item row is painted: the fill and stroke of its pill, if it has one, and the colours
/// of its name and its tag.
struct RowPaint {
    pill: Option<(Option<Rgb8>, Option<Stroke<Rgb8>>)>,
    text: Rgb8,
    meta: Rgb8,
}

fn row_paint(
    kit: &Kit,
    painted_color: ColorRole,
    color: Option<ColorRole>,
    surface: Option<Surface>,
) -> RowPaint {
    let row_role = color.unwrap_or(painted_color);
    let note_lc = tympan_model::contrast::apca_threshold(
        kit.typography.text.note.size,
        kit.typography.text.note.weight,
    );
    if let Some(sf) = surface {
        let (fill, stroke, text, meta) = draw::slot_row_surface(kit, row_role, sf, note_lc);
        let pill = (fill.is_some() || stroke.is_some()).then_some((fill, stroke));
        return RowPaint { pill, text, meta };
    }
    RowPaint {
        pill: color.map(|_| (Some(row_role.fill), None)),
        text: row_role.text,
        meta: tympan_model::color_clamp::ensure_pair_lc(
            kit.palette.muted,
            painted_color.fill,
            kit.palette.ink,
            note_lc,
        ),
    }
}

impl SetSlots {
    /// Draws the slots card frame, header band, slot rows, dividers, and optional footer.
    pub(crate) fn draw(
        &self,
        kit: &Kit,
        b: &MeasuredBox<'_>,
        outer: Rect,
        index: usize,
        painted_color: ColorRole,
        out: &mut Out,
    ) {
        let name = &b.decl.name.value;
        out.ops
            .push(draw::frame(index, outer, &b.style, painted_color));

        let inner = within_border(outer, b.style.stroke);
        let accent_side = b.decl.look.accent.as_ref().map(|a| a.value);
        let left_inset = if accent_side == Some(tympan_model::figure::Side::W) {
            ROW_PAD_X + 4 * U
        } else {
            ROW_PAD_X
        };
        let right_inset = if accent_side == Some(tympan_model::figure::Side::E) {
            ROW_PAD_X + 4 * U
        } else {
            ROW_PAD_X
        };
        let top = i64::from(outer.y0);
        let left = add(i64::from(outer.x0), left_inset);
        let right = sub(i64::from(outer.x1), right_inset);
        let inner_x0 = i64::from(inner.x0);
        let inner_x1 = i64::from(inner.x1);

        // Header band (rounded top matching inner radius, square bottom above 1u divider rule).
        if self.head_height > 0 {
            let head_y1 = add(top, self.head_height).min(i64::from(inner.y1));
            let is_banner = matches!(
                b.decl.inside.heading_mode.as_ref().map(|m| m.value),
                Some(HeadingMode::Banner)
            );
            let head_bg = if is_banner {
                mix_rgb(painted_color.fill, painted_color.line, 18)
            } else {
                mix_rgb(kit.palette.paper, painted_color.fill, 65)
            };
            crate::chrome::header_band_ops(
                index,
                outer,
                b.style.radius,
                b.style.stroke,
                to_i32(head_y1),
                head_bg,
                painted_color.border,
                &mut out.ops,
            );
            if let Some(lbl) = &b.caption.label {
                let mid_y = add(top, half(self.head_height));
                let slot = rect(left, i64::from(inner.y0), right, head_y1);
                let spot = Spot {
                    anchor: add(left, b.caption.left),
                    top: add(b.caption.centred(mid_y), b.caption.label_top),
                    room: add(sub(mid_y, half(b.caption.height)), b.caption.label_top),
                    edge: Some(TextSide::Left(left)),
                };
                out.text(
                    lbl,
                    spot,
                    slot,
                    Some(index),
                    ItemRef::BoxLabel(name.clone()),
                    painted_color.text,
                );
            }
        }
        // Paint accent bar AFTER header band so the stripe stays visible along the full side.
        if let Some(side) = accent_side {
            out.ops.push(draw::accent_bar(
                index,
                outer,
                b.style.stroke,
                b.style.radius,
                side,
                painted_color.line,
            ));
        }

        // Slot rows.
        for (idx, row) in self.rows.iter().enumerate() {
            match row {
                SetRow::Item {
                    id,
                    label,
                    meta,
                    color,
                    surface,
                    height,
                    y_offset,
                } => {
                    let y0 = add(top, *y_offset);
                    let y1 = add(y0, *height);
                    let RowPaint {
                        pill,
                        text: text_color,
                        meta: meta_color,
                    } = row_paint(kit, painted_color, *color, *surface);
                    if let Some((fill, stroke)) = pill {
                        let pill = rect(
                            add(inner_x0, 4 * U),
                            add(y0, U),
                            sub(inner_x1, 4 * U),
                            sub(y1, U),
                        );
                        out.ops.push(Op {
                            item: index,
                            parts: false,
                            kind: OpKind::Rect {
                                rect: pill,
                                radius: to_i32(4 * U),
                                fill,
                                stroke,
                                dash: None,
                                gaps: Vec::new(),
                            },
                        });
                    }

                    let row_key = id.clone().unwrap_or_else(|| format!("row_{idx}"));
                    let mid_y = add(y0, half(*height));
                    let lbl_right = match meta {
                        Some(m) => sub(right, add(m.width, META_GAP)).max(left),
                        None => right,
                    };
                    if let Some(blk) = &label.label {
                        let lbl_slot = rect(left, y0, lbl_right, y1);
                        let lbl_spot = Spot {
                            anchor: add(left, label.left),
                            top: add(label.centred(mid_y), label.label_top),
                            room: add(sub(mid_y, half(label.height)), label.label_top),
                            edge: Some(TextSide::Left(left)),
                        };
                        out.text(
                            blk,
                            lbl_spot,
                            lbl_slot,
                            Some(index),
                            ItemRef::Row(name.clone(), row_key.clone(), RowPart::Name),
                            text_color,
                        );
                    }

                    if let Some(m) = meta
                        && let Some(mblk) = &m.label
                    {
                        let m_left = sub(right, m.width).max(left);
                        let m_slot = rect(m_left, y0, right, y1);
                        let m_spot = Spot {
                            anchor: add(m_left, m.left),
                            top: add(m.centred(mid_y), m.label_top),
                            room: add(sub(mid_y, half(m.height)), m.label_top),
                            edge: Some(TextSide::Right(right)),
                        };
                        out.text(
                            mblk,
                            m_spot,
                            m_slot,
                            Some(index),
                            ItemRef::Row(name.clone(), row_key, RowPart::Kind),
                            meta_color,
                        );
                    }
                }
                SetRow::Divider { height, y_offset } => {
                    let y_mid = to_i32(add(top, add(*y_offset, half(*height))));
                    out.ops.push(Op {
                        item: index,
                        parts: false,
                        kind: OpKind::Rule {
                            from: Point {
                                x: to_i32(add(inner_x0, 6 * U)),
                                y: y_mid,
                            },
                            to: Point {
                                x: to_i32(sub(inner_x1, 6 * U)),
                                y: y_mid,
                            },
                            width: to_i32(U),
                            color: painted_color.border,
                            group: 0,
                            dash: None,
                        },
                    });
                }
                SetRow::Ellipsis {
                    text,
                    height,
                    y_offset,
                } => {
                    let y0 = add(top, *y_offset);
                    let y1 = add(y0, *height);
                    let mid_y = add(y0, half(*height));
                    if let Some(blk) = &text.label {
                        let slot = rect(left, y0, right, y1);
                        let spot = Spot {
                            anchor: add(left, text.left),
                            top: add(text.centred(mid_y), text.label_top),
                            room: add(sub(mid_y, half(text.height)), text.label_top),
                            edge: Some(TextSide::Left(left)),
                        };
                        out.text(
                            blk,
                            spot,
                            slot,
                            Some(index),
                            ItemRef::BoxNote(name.clone()),
                            kit.palette.muted,
                        );
                    }
                }
            }
        }

        // Optional footer band at bottom with 1u hairline divider rule (#436).
        if self.foot_height > 0
            && let Some(foot) = &b.footer
        {
            let rule_color = mix_rgb(painted_color.border, kit.palette.paper, 45);
            crate::harmonize::draw_slots_footer(
                out,
                index,
                name,
                foot,
                self.foot_height,
                inner_x0,
                inner_x1,
                i64::from(inner.y1),
                left,
                right,
                rule_color,
                kit.palette.muted,
            );
        }
    }
}
