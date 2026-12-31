//! The key below a cell grid: a swatch and its words for each colour.

use tympan_model::chart::{Chart, HeatmapSpec};
use tympan_model::diag::Diagnostic;
use tympan_model::geom::Rect;
use tympan_model::id::{ChartPart, ItemRef, Name};
use tympan_model::kit::{Rgb8, Stroke, TextStyle};
use tympan_model::span::Located;

use super::grid::push_box;
use super::scale::HeatmapScale;
use crate::place::geometry::{U, down, up};
use crate::place::sheet::{At, Set, Sheet};

/// Side length of a key colour swatch.
pub(super) const SWATCH: i32 = 12 * U;

/// One entry in a stepped key or waffle swatch legend.
pub(super) struct KeyEntry {
    pub(super) fill: Option<Rgb8>,
    pub(super) stroke: Option<Rgb8>,
    pub(super) label: Set,
}

/// Places a horizontal wrapping swatch key below the grid; returns `(rightmost_x, bottom_y)`.
pub(super) fn place_key(
    sheet: &mut Sheet<'_>,
    name: &Name,
    entries: Vec<KeyEntry>,
    start: (i32, i32),
    max_x: i32,
    style: &TextStyle,
    text_color: Rgb8,
) -> (i32, i32) {
    let (start_x, start_y) = start;
    let row_h = up(style.line_height.max(SWATCH));
    let row_pitch = row_h.saturating_add(8 * U);
    let label_gap = 6 * U;
    let entry_gap = 16 * U;

    let mut cx = start_x;
    let mut cy = start_y;
    let mut rightmost = start_x;
    let mut bottom = start_y;

    for (k, entry) in entries.into_iter().enumerate() {
        let entry_w = SWATCH
            .saturating_add(label_gap)
            .saturating_add(entry.label.width());
        if cx > start_x && cx.saturating_add(entry_w) > max_x {
            cx = start_x;
            cy = cy.saturating_add(row_pitch);
        }
        let swatch_y0 = down(cy.saturating_add(row_h.saturating_sub(SWATCH) >> 1));
        let swatch_rect = Rect {
            x0: cx,
            y0: swatch_y0,
            x1: cx.saturating_add(SWATCH),
            y1: swatch_y0.saturating_add(SWATCH),
        };
        let border = entry.stroke.map(|color| Stroke { width: U, color });
        push_box(
            sheet,
            swatch_rect,
            2 * U,
            entry.fill,
            border,
            ItemRef::Chart(name.clone(), ChartPart::KeySwatch(k)),
        );
        let label_x = cx.saturating_add(SWATCH).saturating_add(label_gap);
        let ink = entry.label.line.unfitted;
        let mid_y = swatch_y0.saturating_add(SWATCH >> 1);
        let label_y = mid_y.saturating_sub(ink.y0.saturating_add(ink.y1) >> 1);
        let label_right = label_x.saturating_add(entry.label.width());
        sheet.label(
            entry.label,
            At::Left,
            label_x,
            label_y,
            text_color,
            Some(0),
            ItemRef::Chart(name.clone(), ChartPart::KeyLabel(k)),
        );
        rightmost = rightmost.max(label_right);
        bottom = bottom.max(cy.saturating_add(row_h));
        cx = up(label_right.saturating_add(entry_gap));
    }

    (rightmost, bottom)
}

/// Builds the stepped key entries for a heat map.
pub(super) fn heatmap_key_entries(
    sheet: &Sheet<'_>,
    (chart, spec): (&Chart, &HeatmapSpec),
    (scale, ramp): (&HeatmapScale, &[Rgb8]),
    empty_border: Option<Rgb8>,
    note: &TextStyle,
) -> Result<Vec<KeyEntry>, Vec<Diagnostic>> {
    let one = |d: Diagnostic| vec![d];
    let steps = ramp.len();
    let mut entries = Vec::with_capacity(steps.saturating_add(usize::from(empty_border.is_some())));
    // A dash beside a minus sign reads as two dashes: a key that goes below zero says "to".
    let between = if scale.min < 0 { " to " } else { "\u{2013}" };
    for (k, &fill) in ramp.iter().enumerate() {
        let low = scale.edges.get(k).copied().unwrap_or(scale.min);
        let high = scale
            .edges
            .get(k.saturating_add(1))
            .copied()
            .unwrap_or(scale.max);
        let raw = if low == high {
            scale.format_parts(low)
        } else {
            format!(
                "{}{between}{}",
                scale.format_parts(low),
                scale.format_parts(high)
            )
        };
        let text = if k.saturating_add(1) == steps {
            with_optional_unit(spec.unit.as_ref(), raw)
        } else {
            raw
        };
        let set = sheet
            .set(&text, note, &chart.name.path, chart.span)
            .map_err(one)?;
        entries.push(KeyEntry {
            fill: Some(fill),
            stroke: None,
            label: set,
        });
    }
    if let Some(border) = empty_border {
        let set = sheet
            .set("No data", note, &chart.name.path, chart.span)
            .map_err(one)?;
        entries.push(KeyEntry {
            fill: None,
            stroke: Some(border),
            label: set,
        });
    }
    Ok(entries)
}

/// Formats `written` followed by an optional unit (`%` and `°` attach without a space).
pub(super) fn with_optional_unit(unit: Option<&Located<String>>, written: String) -> String {
    match unit.map(|u| u.value.as_str()) {
        Some(u) if u.starts_with(['%', '\u{b0}']) => format!("{written}{u}"),
        Some(u) => format!("{written} {u}"),
        None => written,
    }
}
