//! A waffle chart: a grid of unit squares shared out among its parts.

use tympan_model::chart::{Chart, WaffleSpec};
use tympan_model::diag::Diagnostic;
use tympan_model::figure::Figure;
use tympan_model::geom::Rect;
use tympan_model::id::{ChartPart, ItemRef};
use tympan_model::kit::{ColorRole, Kit, Rgb8, Stroke, TextStyle};
use tympan_model::placed::Placed;
use tympan_model::text::Measure;

use super::colors::waffle_colors;
use super::grid::{self, Opened, push_box, waffle_empty_style};
use super::key::{KeyEntry, place_key};
use crate::place::geometry::{U, down, up};

/// Places a waffle chart: unit squares filled column-major bottom-to-top left-to-right, with a
/// checked swatch legend below the grid.
pub(super) fn place(
    figure: &Figure,
    chart: &Chart,
    spec: &WaffleSpec,
    kit: &Kit,
    measure: &dyn Measure,
) -> Result<Placed, Vec<Diagnostic>> {
    let hues = waffle_colors(figure, spec, kit).map_err(|d| vec![d])?;
    let mut opened = grid::open(figure, chart, kit, measure)?;
    let (left, top) = (opened.left, opened.top);

    let rows = spec.rows.value;
    let cols = spec.columns.value;
    let total = rows.saturating_mul(cols);
    let rows_i = i32::try_from(rows).unwrap_or(1).max(1);
    let cols_i = i32::try_from(cols).unwrap_or(1).max(1);
    let gap = if rows > 20 || cols > 20 { 2 * U } else { 3 * U };
    let cell = cell_size(chart, &opened.note, (cols_i, rows_i), gap);

    let pitch = cell.saturating_add(gap);
    let grid_x0 = left;
    let grid_y0 = top;
    let grid_x1 = grid_x0
        .saturating_add(cols_i.saturating_mul(pitch))
        .saturating_sub(gap);
    let grid_y1 = grid_y0
        .saturating_add(rows_i.saturating_mul(pitch))
        .saturating_sub(gap);

    let (owner, filled) = owners(spec, (rows, cols));
    cells(&mut opened, kit, (&hues, &owner, cols), (cell, pitch));

    // Checked swatch legend below the waffle grid.
    let entries = legend(&opened, chart, spec, (kit, &hues), (total, filled))?;
    let key_y0 = up(grid_y1.saturating_add(16 * U));
    let max_key_x = match &chart.layout.size {
        Some(s) => left.saturating_add(up(s.value.0)),
        None => grid_x1.max(left.saturating_add(560 * U)),
    };
    let (key_right, key_bottom) = place_key(
        &mut opened.sheet,
        &opened.name,
        entries,
        (grid_x0, key_y0),
        max_key_x,
        &opened.note,
        kit.palette.ink,
    );

    opened.close(
        (figure, chart),
        kit,
        (grid_x1.max(key_right), grid_y1.max(key_bottom)),
    )
}

/// The side of a cell: the grid fits `size` where one is stated, and stays readable.
fn cell_size(chart: &Chart, note: &TextStyle, (cols_i, rows_i): (i32, i32), gap: i32) -> i32 {
    match &chart.layout.size {
        Some(stated) => {
            let (w, h) = (up(stated.value.0), up(stated.value.1));
            let key_reserve = up(note.line_height).saturating_add(24 * U);
            let avail_h = h
                .saturating_sub(key_reserve)
                .max(rows_i.saturating_mul(8 * U));
            let cw = down(
                w.saturating_sub(cols_i.saturating_sub(1).saturating_mul(gap))
                    .checked_div(cols_i)
                    .unwrap_or(10 * U),
            );
            let ch = down(
                avail_h
                    .saturating_sub(rows_i.saturating_sub(1).saturating_mul(gap))
                    .checked_div(rows_i)
                    .unwrap_or(10 * U),
            );
            cw.min(ch).max(8 * U)
        }
        None => {
            let max_w = down(
                (700 * U)
                    .saturating_sub(cols_i.saturating_sub(1).saturating_mul(gap))
                    .checked_div(cols_i)
                    .unwrap_or(24 * U),
            );
            let max_h = down(
                (300 * U)
                    .saturating_sub(rows_i.saturating_sub(1).saturating_mul(gap))
                    .checked_div(rows_i)
                    .unwrap_or(24 * U),
            );
            max_w.min(max_h).clamp(10 * U, 26 * U)
        }
    }
}

/// Assigns each cell `(row, col)` to its part (column-major, bottom-to-top, left-to-right), and
/// says how many are filled.
fn owners(spec: &WaffleSpec, (rows, cols): (usize, usize)) -> (Vec<Option<usize>>, usize) {
    let total = rows.saturating_mul(cols);
    let mut owner: Vec<Option<usize>> = vec![None; total];
    let mut cursor = 0_usize;
    for (p, part) in spec.parts.iter().enumerate() {
        for _ in 0..part.count.value {
            if cursor >= total {
                break;
            }
            let col = cursor.checked_div(rows).unwrap_or(0);
            let from_bottom = cursor.checked_rem(rows).unwrap_or(0);
            let row = rows.saturating_sub(1).saturating_sub(from_bottom);
            let idx = row.saturating_mul(cols).saturating_add(col);
            if let Some(slot) = owner.get_mut(idx) {
                *slot = Some(p);
            }
            cursor = cursor.saturating_add(1);
        }
    }
    (owner, cursor)
}

/// A square for every cell of the grid, in its part's colour or the empty one.
fn cells(
    opened: &mut Opened<'_>,
    kit: &Kit,
    (hues, owner, cols): (&[ColorRole], &[Option<usize>], usize),
    (cell, pitch): (i32, i32),
) {
    let (grid_x0, grid_y0) = (opened.left, opened.top);
    let (empty_fill, empty_border) = waffle_empty_style(kit);
    let radius = if cell <= 14 * U { 2 * U } else { 3 * U };
    for (idx, part) in owner.iter().enumerate() {
        let r_i = i32::try_from(idx.checked_div(cols).unwrap_or(0)).unwrap_or(0);
        let c_i = i32::try_from(idx.checked_rem(cols).unwrap_or(0)).unwrap_or(0);
        let cy0 = grid_y0.saturating_add(r_i.saturating_mul(pitch));
        let cx0 = grid_x0.saturating_add(c_i.saturating_mul(pitch));
        let cell_rect = Rect {
            x0: cx0,
            y0: cy0,
            x1: cx0.saturating_add(cell),
            y1: cy0.saturating_add(cell),
        };
        let what = ItemRef::Chart(opened.name.clone(), ChartPart::Cell(idx));
        let (fill, border) = match *part {
            Some(p) => (
                hues.get(p).map_or(kit.palette.muted, |role| role.line),
                None,
            ),
            None => {
                let color = empty_border;
                (empty_fill, Some(Stroke { width: U, color }))
            }
        };
        let sheet = &mut opened.sheet;
        push_box(sheet, cell_rect, radius, Some(fill), border, what);
    }
}

/// A key entry for each part, and one for what remains.
fn legend(
    opened: &Opened<'_>,
    chart: &Chart,
    spec: &WaffleSpec,
    (kit, hues): (&Kit, &[ColorRole]),
    (total, filled): (usize, usize),
) -> Result<Vec<KeyEntry>, Vec<Diagnostic>> {
    let (sheet, note) = (&opened.sheet, &opened.note);
    let one = |d: Diagnostic| vec![d];
    let (empty_fill, empty_border): (Rgb8, Rgb8) = waffle_empty_style(kit);
    let empty = total.saturating_sub(filled);
    let mut entries = Vec::with_capacity(spec.parts.len().saturating_add(usize::from(empty > 0)));
    for (p, part) in spec.parts.iter().enumerate() {
        let fill = hues.get(p).map_or(kit.palette.muted, |role| role.line);
        let text = if total == 100 {
            format!("{} ({}%)", part.label.value, part.count.value)
        } else {
            let pct = part
                .count
                .value
                .saturating_mul(100)
                .saturating_add(total >> 1)
                .checked_div(total)
                .unwrap_or(0);
            format!("{} ({}, {}%)", part.label.value, part.count.value, pct)
        };
        let set = sheet
            .set(&text, note, &part.label.path, part.label.span)
            .map_err(one)?;
        entries.push(KeyEntry {
            fill: Some(fill),
            stroke: None,
            label: set,
        });
    }
    if empty > 0 {
        let text = if total == 100 {
            format!("Remaining ({empty}%)")
        } else {
            format!("Remaining ({empty})")
        };
        let set = sheet
            .set(&text, note, &chart.name.path, chart.span)
            .map_err(one)?;
        entries.push(KeyEntry {
            fill: Some(empty_fill),
            stroke: Some(empty_border),
            label: set,
        });
    }
    Ok(entries)
}
