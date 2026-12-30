//! Unified `slots` compartment cards (`#88`): header + stacked item rows with optional
//! right-aligned `meta` tags, per-row `color`/`surface` highlights, `---` dividers, `...`
//! omission rows, and optional `footer`, with row-level `w`/`e` edge ports via [`SetSlots::middle_of`].

mod paint;

use tympan_model::diag::Diagnostic;
use tympan_model::figure::{BoxDecl, Figure, SlotRow, SlotsCard, Surface};
use tympan_model::id::{ItemRef, RowPart};
use tympan_model::kit::{ColorRole, Kit};
use tympan_model::text::Measure;

use crate::block::{Caption, Flush, add, half, up_whole};
use crate::place::text_fault;

const U: i64 = 1024;
const ROW_PAD_X: i64 = 16 * U;
const ROW_PAD_Y: i64 = 5 * U;
const META_GAP: i64 = 20 * U;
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
                        Some((label.value.as_str(), &kit.typography.text.label)),
                        None,
                        Flush::Left,
                        measure,
                    ) {
                        Ok(c) => c,
                        Err((_, err)) => {
                            let item =
                                ItemRef::Row(decl.name.value.clone(), row_key, RowPart::Name);
                            found.push(text_fault(figure, &item, label, err));
                            ok = false;
                            continue;
                        }
                    };
                    let meta_cap = match meta {
                        Some(m) if !m.value.trim().is_empty() => {
                            match Caption::shape(
                                Some((m.value.as_str(), &kit.typography.text.note)),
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
                                    found.push(text_fault(figure, &item, m, err));
                                    ok = false;
                                    continue;
                                }
                            }
                        }
                        _ => None,
                    };
                    let resolved_color = color
                        .as_ref()
                        .and_then(|c| kit.palette.colors.get(c).copied());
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
                        Some((text.value.as_str(), &kit.typography.text.note)),
                        None,
                        Flush::Left,
                        measure,
                    ) {
                        Ok(c) => c,
                        Err((_, err)) => {
                            let item = ItemRef::Row(
                                decl.name.value.clone(),
                                text.value.clone(),
                                RowPart::Name,
                            );
                            found.push(text_fault(figure, &item, text, err));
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
        let body_bottom = add(y, 6 * U);
        let total_h = up_whole(add(body_bottom, foot_height));
        let raw_w = up_whole(add(max_w, add(ROW_PAD_X, ROW_PAD_X)));
        let total_w = decl.geometry.width.as_ref().map_or_else(
            || crate::harmonize::snap_slots_width(raw_w, total_h, &kit.boxes.plain.widths),
            |_| raw_w,
        );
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
}
