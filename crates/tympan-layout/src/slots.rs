//! Unified `slots` compartment cards (`#88`): header + stacked item rows with optional
//! right-aligned `meta` tags, per-row `color`/`surface` highlights, `---` dividers, `...`
//! omission rows, and optional `footer`, with row-level `w`/`e` edge ports via [`SetSlots::middle_of`].

use tympan_kernel::Rect;
use tympan_model::contrast::solid_ink;
use tympan_model::diag::Diagnostic;
use tympan_model::drawing::{Op, OpKind};
use tympan_model::figure::{BoxDecl, Figure, HeadingMode, SlotRow, SlotsCard, Surface};
use tympan_model::geom::Point;
use tympan_model::id::{ItemRef, RowPart};
use tympan_model::kit::{ColorRole, Kit, Stroke};
use tympan_model::span::Located;
use tympan_model::text::Measure;

use crate::block::{Caption, Flush, add, half, rect, sub, to_i32, up_whole};
use crate::draw::{self, mix_rgb};
use crate::place::{MeasuredBox, text_fault};
use crate::scene::{Out, Side as TextSide, Spot, within_border};

const U: i64 = 1024;
const ROW_PAD_X: i64 = 12 * U;
const ROW_PAD_Y: i64 = 5 * U;
const META_GAP: i64 = 14 * U;
const DIVIDER_H: i64 = 9 * U;
const HEAD_PAD_Y: i64 = 8 * U;
const FOOT_PAD_Y: i64 = 6 * U;

enum SetRow {
    Item {
        id: Option<String>,
        label: Box<Caption>,
        meta: Option<Box<Caption>>,
        color: Option<ColorRole>,
        surface: Option<Surface>,
        height: i64,
        y_offset: i64,
    },
    Divider {
        height: i64,
        y_offset: i64,
    },
    Ellipsis {
        text: Caption,
        height: i64,
        y_offset: i64,
    },
}

/// A `slots = '''...'''` compartment card, shaped and measured.
pub(crate) struct SetSlots {
    rows: Vec<SetRow>,
    head_height: i64,
    foot_height: i64,
    pub width: i64,
    pub height: i64,
}

impl SetSlots {
    /// Shapes every row of `slots`; returns `None` and records text diagnostics on failure.
    #[expect(clippy::too_many_arguments, reason = "slot card measurement inputs")]
    pub(crate) fn new(
        figure: &Figure,
        kit: &Kit,
        decl: &BoxDecl,
        slots: &SlotsCard,
        head: &Caption,
        footer: Option<&Caption>,
        measure: &dyn Measure,
        found: &mut Vec<Diagnostic>,
    ) -> Option<SetSlots> {
        let head_height = if head.is_empty() {
            0
        } else {
            up_whole(add(head.height, add(HEAD_PAD_Y, HEAD_PAD_Y)))
        };
        let foot_height = match footer {
            Some(f) if !f.is_empty() => up_whole(add(f.height, add(FOOT_PAD_Y, FOOT_PAD_Y))),
            _ => 0,
        };

        let mut max_w = head.width;
        if let Some(f) = footer {
            max_w = max_w.max(f.width);
        }

        let mut y = add(head_height, 4 * U);
        let mut set_rows = Vec::with_capacity(slots.rows.len());
        let mut ok = true;

        for (idx, row) in slots.rows.iter().enumerate() {
            match &row.value {
                SlotRow::Item {
                    id,
                    label,
                    meta,
                    color,
                    surface,
                } => {
                    let row_key = id.clone().unwrap_or_else(|| format!("row_{idx}"));
                    let lbl = match Caption::shape(
                        Some((label.as_str(), &kit.text.label)),
                        None,
                        Flush::Left,
                        measure,
                    ) {
                        Ok(c) => c,
                        Err((_, err)) => {
                            let item =
                                ItemRef::Row(decl.name.value.clone(), row_key, RowPart::Name);
                            let loc = Located::new(label.clone(), row.span, row.path.clone());
                            found.push(text_fault(figure, &item, &loc, err));
                            ok = false;
                            continue;
                        }
                    };
                    let meta_cap = match meta {
                        Some(m) if !m.trim().is_empty() => {
                            match Caption::shape(
                                Some((m.as_str(), &kit.text.note)),
                                None,
                                Flush::Right,
                                measure,
                            ) {
                                Ok(c) => Some(c),
                                Err((_, err)) => {
                                    let item = ItemRef::Row(
                                        decl.name.value.clone(),
                                        row_key,
                                        RowPart::Kind,
                                    );
                                    let loc = Located::new(m.clone(), row.span, row.path.clone());
                                    found.push(text_fault(figure, &item, &loc, err));
                                    ok = false;
                                    continue;
                                }
                            }
                        }
                        _ => None,
                    };
                    let resolved_color = color.as_ref().and_then(|c| kit.colors.get(c).copied());
                    let text_h = lbl.height.max(meta_cap.as_ref().map_or(0, |m| m.height));
                    let row_h = up_whole(add(text_h, add(ROW_PAD_Y, ROW_PAD_Y)).max(22 * U));
                    let row_w = match &meta_cap {
                        Some(m) => add(add(lbl.width, META_GAP), m.width),
                        None => lbl.width,
                    };
                    max_w = max_w.max(row_w);
                    set_rows.push(SetRow::Item {
                        id: id.clone(),
                        label: Box::new(lbl),
                        meta: meta_cap.map(Box::new),
                        color: resolved_color,
                        surface: *surface,
                        height: row_h,
                        y_offset: y,
                    });
                    y = add(y, row_h);
                }
                SlotRow::Divider => {
                    set_rows.push(SetRow::Divider {
                        height: DIVIDER_H,
                        y_offset: y,
                    });
                    y = add(y, DIVIDER_H);
                }
                SlotRow::Ellipsis(text) => {
                    let cap = match Caption::shape(
                        Some((text.as_str(), &kit.text.note)),
                        None,
                        Flush::Left,
                        measure,
                    ) {
                        Ok(c) => c,
                        Err((_, err)) => {
                            let item =
                                ItemRef::Row(decl.name.value.clone(), text.clone(), RowPart::Name);
                            let loc = Located::new(text.clone(), row.span, row.path.clone());
                            found.push(text_fault(figure, &item, &loc, err));
                            ok = false;
                            continue;
                        }
                    };
                    let row_h = up_whole(add(cap.height, add(ROW_PAD_Y, ROW_PAD_Y)).max(20 * U));
                    max_w = max_w.max(cap.width);
                    set_rows.push(SetRow::Ellipsis {
                        text: cap,
                        height: row_h,
                        y_offset: y,
                    });
                    y = add(y, row_h);
                }
            }
        }
        if !ok {
            return None;
        }
        let body_bottom = add(y, 4 * U);
        let total_h = up_whole(add(body_bottom, foot_height));
        let total_w = up_whole(add(max_w, add(ROW_PAD_X, ROW_PAD_X)));
        Some(SetSlots {
            rows: set_rows,
            head_height,
            foot_height,
            width: total_w,
            height: total_h,
        })
    }

    /// Distance from the top of the card to the vertical midpoint of slot row `id`.
    pub(crate) fn middle_of(&self, id: &str) -> Option<i64> {
        self.rows.iter().find_map(|r| match r {
            SetRow::Item {
                id: Some(rid),
                height,
                y_offset,
                ..
            } if rid == id => Some(add(*y_offset, half(*height))),
            _ => None,
        })
    }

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
        if let Some(side) = b.decl.accent.as_ref().map(|a| a.value) {
            out.ops.push(draw::accent_bar(
                index,
                outer,
                b.style.stroke,
                side,
                painted_color.line,
            ));
        }

        let inner = within_border(outer, b.style.stroke);
        let top = i64::from(outer.y0);
        let left = add(i64::from(outer.x0), ROW_PAD_X);
        let right = sub(i64::from(outer.x1), ROW_PAD_X);
        let inner_x0 = i64::from(inner.x0);
        let inner_x1 = i64::from(inner.x1);

        // Header band (banner tint or subtle card header with divider rule below).
        if self.head_height > 0 {
            let head_y1 = add(top, self.head_height).min(i64::from(inner.y1));
            let is_banner = matches!(
                b.decl.heading_mode.as_ref().map(|m| m.value),
                Some(HeadingMode::Banner)
            );
            let head_bg = if is_banner {
                mix_rgb(painted_color.fill, painted_color.line, 18)
            } else {
                mix_rgb(kit.paper, painted_color.fill, 65)
            };
            let head_rect = rect(inner_x0, i64::from(inner.y0), inner_x1, head_y1);
            out.ops.push(Op {
                item: index,
                parts: false,
                kind: OpKind::Rect {
                    rect: head_rect,
                    radius: b.style.radius.min(to_i32(half(self.head_height))),
                    fill: Some(head_bg),
                    stroke: None,
                    dash: None,
                    gaps: Vec::new(),
                },
            });
            out.ops.push(Op {
                item: index,
                parts: false,
                kind: OpKind::Rule {
                    from: Point {
                        x: inner.x0,
                        y: to_i32(head_y1),
                    },
                    to: Point {
                        x: inner.x1,
                        y: to_i32(head_y1),
                    },
                    width: to_i32(U),
                    color: painted_color.border,
                    group: 0,
                    dash: None,
                },
            });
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
                    let row_role = color.unwrap_or(painted_color);
                    let mut text_color = row_role.text;
                    let mut meta_color = kit.muted;

                    if let Some(sf) = surface {
                        let (fill, stroke) = match sf {
                            Surface::Solid => {
                                let ink = solid_ink(kit.paper, kit.ink, row_role.solid);
                                text_color = ink;
                                meta_color = ink;
                                (Some(row_role.solid), None)
                            }
                            Surface::Tint => {
                                meta_color = row_role.text;
                                (
                                    Some(mix_rgb(row_role.fill, row_role.line, 12)),
                                    Some(Stroke {
                                        color: row_role.border,
                                        width: to_i32(U),
                                    }),
                                )
                            }
                            Surface::Wash => (Some(mix_rgb(kit.paper, row_role.fill, 60)), None),
                            Surface::Card => (
                                Some(row_role.fill),
                                Some(Stroke {
                                    color: mix_rgb(kit.paper, row_role.border, 55),
                                    width: to_i32(U),
                                }),
                            ),
                            Surface::None => (None, None),
                        };
                        if fill.is_some() || stroke.is_some() {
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
                    } else if color.is_some() {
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
                                fill: Some(row_role.fill),
                                stroke: None,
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
                            kit.muted,
                        );
                    }
                }
            }
        }

        // Optional footer band at bottom.
        if self.foot_height > 0
            && let Some(foot) = &b.footer
            && let Some(lbl) = &foot.label
        {
            let foot_y0 = sub(i64::from(inner.y1), self.foot_height);
            let foot_y1 = i64::from(inner.y1);
            let mid_y = add(foot_y0, half(self.foot_height));
            let slot = rect(left, foot_y0, right, foot_y1);
            let spot = Spot {
                anchor: add(left, foot.left),
                top: add(foot.centred(mid_y), foot.label_top),
                room: add(sub(mid_y, half(foot.height)), foot.label_top),
                edge: Some(TextSide::Left(left)),
            };
            out.text(
                lbl,
                spot,
                slot,
                Some(index),
                ItemRef::BoxNote(name.clone()),
                kit.muted,
            );
        }
    }
}
