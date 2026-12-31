//! A categorical matrix heat map.

use tympan_model::chart::Number;
use tympan_model::diag::Diagnostic;
use tympan_model::geom::Rect;
use tympan_model::id::{ChartPart, ItemRef};
use tympan_model::kit::{Stroke, TextStyle};
use tympan_model::placed::Placed;

use super::Heat;
use super::grid::{self, Opened, empty_cell_border, push_box, try_cell_value};
use super::key::{heatmap_key_entries, place_key};
use crate::place::frame::{baseline, line_box};
use crate::place::geometry::{U, down, up};
use crate::place::look::SIZE;
use crate::place::sheet::{At, Set};
use crate::place::words::styled;

/// The categories and cells of a matrix.
#[derive(Clone, Copy)]
pub(super) struct Matrix<'a> {
    pub(super) x_categories: &'a [String],
    pub(super) y_categories: &'a [String],
    pub(super) cells: &'a [Option<Number>],
}

/// The words round a matrix and in its cells, measured.
struct Headings {
    x_sets: Vec<Set>,
    x_max_w: i32,
    x_header_h: i32,
    y_sets: Vec<Set>,
    y_max_w: i32,
    y_label_h: i32,
    val_sets: Vec<Option<Set>>,
    val_max_w: i32,
}

/// Where the cells of a matrix stand.
#[derive(Clone, Copy)]
struct Grid {
    x0: i32,
    y0: i32,
    cell_w: i32,
    cell_h: i32,
    step_x: i32,
    step_y: i32,
}

/// Places a categorical matrix heat map.
pub(super) fn place(heat: &Heat<'_>, matrix: Matrix<'_>) -> Result<Placed, Vec<Diagnostic>> {
    let &Heat {
        figure,
        chart,
        spec,
        kit,
        ref scale,
        ref ramp,
        ..
    } = heat;
    let mut opened = grid::open(figure, chart, kit, heat.measure)?;
    let (left, top) = (opened.left, opened.top);
    let mut words = measure(heat, &opened, matrix)?;

    let cols = matrix.x_categories.len();
    let rows = matrix.y_categories.len();
    let cols_i = i32::try_from(cols).unwrap_or(1).max(1);
    let rows_i = i32::try_from(rows).unwrap_or(1).max(1);
    let y_gap = 10 * U;
    let x_gap = 8 * U;
    let cell_gap = if cols > 16 || rows > 16 { 2 * U } else { 3 * U };
    let grid_x0 = up(left.saturating_add(words.y_max_w).saturating_add(y_gap));
    let grid_y0 = up(top.saturating_add(words.x_header_h).saturating_add(x_gap));
    let (cell_w, cell_h, max_key_x) = cell_size(
        heat,
        &words,
        (left, grid_x0),
        (cols_i, rows_i),
        (cell_gap, x_gap),
        &opened.note,
    );

    let grid = Grid {
        x0: grid_x0,
        y0: grid_y0,
        cell_w,
        cell_h,
        step_x: cell_w.saturating_add(cell_gap),
        step_y: cell_h.saturating_add(cell_gap),
    };
    let grid_x1 = grid_x0
        .saturating_add(cols_i.saturating_mul(grid.step_x))
        .saturating_sub(cell_gap);
    let grid_y1 = grid_y0
        .saturating_add(rows_i.saturating_mul(grid.step_y))
        .saturating_sub(cell_gap);

    let header_right = column_headers(heat, &mut opened, &mut words, grid, grid_x1);
    row_headers(
        heat,
        &mut opened,
        &mut words,
        grid,
        grid_x0.saturating_sub(y_gap),
    );

    let empty_border = empty_cell_border(kit);
    let has_empty = cells(heat, &mut opened, &mut words, grid, matrix);

    // Stepped horizontal key below the grid.
    let key_entries = heatmap_key_entries(
        &opened.sheet,
        (chart, spec),
        (scale, ramp),
        has_empty.then_some(empty_border),
        &opened.note,
    )?;
    let key_y0 = up(grid_y1.saturating_add(16 * U));
    let (key_right, key_bottom) = place_key(
        &mut opened.sheet,
        &opened.name,
        key_entries,
        (grid_x0, key_y0),
        max_key_x,
        &opened.note,
        kit.palette.muted,
    );

    opened.close(
        (figure, chart),
        kit,
        (header_right.max(key_right), grid_y1.max(key_bottom)),
    )
}

/// Sets the category names and, where the chart shows them, the values.
fn measure(
    heat: &Heat<'_>,
    opened: &Opened<'_>,
    matrix: Matrix<'_>,
) -> Result<Headings, Vec<Diagnostic>> {
    let &Heat {
        chart,
        spec,
        ref scale,
        ..
    } = heat;
    let Matrix {
        x_categories,
        y_categories,
        cells,
    } = matrix;
    let (sheet, note) = (&opened.sheet, &opened.note);
    let val_style = heat.value_style();
    let one = |d: Diagnostic| vec![d];
    let mut x_sets = Vec::with_capacity(x_categories.len());
    let mut x_max_w = 0_i32;
    let mut x_header_h = 0_i32;
    for cat in x_categories {
        let set = sheet
            .set(cat, note, &chart.name.path, chart.span)
            .map_err(one)?;
        x_max_w = x_max_w.max(set.width());
        x_header_h = x_header_h.max(up(line_box(&set, note)));
        x_sets.push(set);
    }

    let mut y_sets = Vec::with_capacity(y_categories.len());
    let mut y_max_w = 0_i32;
    let mut y_label_h = 0_i32;
    for cat in y_categories {
        let set = sheet
            .set(cat, note, &chart.name.path, chart.span)
            .map_err(one)?;
        y_max_w = y_max_w.max(set.width());
        y_label_h = y_label_h.max(up(line_box(&set, note)));
        y_sets.push(set);
    }

    let mut val_max_w = 0_i32;
    let mut val_sets: Vec<Option<Set>> = Vec::with_capacity(cells.len());
    for cell in cells {
        if spec.values
            && let Some(v) = cell
        {
            let text = styled(*v, scale.value_places);
            let set = sheet
                .set(&text, &val_style, &chart.name.path, chart.span)
                .map_err(one)?;
            val_max_w = val_max_w.max(set.width());
            val_sets.push(Some(set));
        } else {
            val_sets.push(None);
        }
    }

    Ok(Headings {
        x_sets,
        x_max_w,
        x_header_h,
        y_sets,
        y_max_w,
        y_label_h,
        val_sets,
        val_max_w,
    })
}

/// The width and height of a cell, and how far right the key may run.
fn cell_size(
    heat: &Heat<'_>,
    words: &Headings,
    (left, grid_x0): (i32, i32),
    (cols_i, rows_i): (i32, i32),
    (cell_gap, x_gap): (i32, i32),
    note: &TextStyle,
) -> (i32, i32, i32) {
    let chart = heat.chart;
    let &Headings {
        x_max_w,
        x_header_h,
        y_label_h,
        val_max_w,
        ..
    } = words;
    match &chart.layout.size {
        Some(stated) => {
            let (w, h) = (up(stated.value.0), up(stated.value.1));
            let avail_w = w
                .saturating_sub(grid_x0.saturating_sub(left))
                .max(cols_i.saturating_mul(10 * U));
            let total_gaps_x = cols_i.saturating_sub(1).saturating_mul(cell_gap);
            let cw = down(
                avail_w
                    .saturating_sub(total_gaps_x)
                    .checked_div(cols_i)
                    .unwrap_or(10 * U),
            )
            .max(8 * U);
            let key_reserve = up(note.line_height).saturating_add(24 * U);
            let avail_h = h
                .saturating_sub(x_header_h.saturating_add(x_gap))
                .saturating_sub(key_reserve)
                .max(rows_i.saturating_mul(10 * U));
            let total_gaps_y = rows_i.saturating_sub(1).saturating_mul(cell_gap);
            let ch = down(
                avail_h
                    .saturating_sub(total_gaps_y)
                    .checked_div(rows_i)
                    .unwrap_or(10 * U),
            )
            .max(8 * U);
            (cw, ch, left.saturating_add(w))
        }
        None => {
            let target_w = SIZE.0.saturating_sub(grid_x0.saturating_sub(left));
            let total_gaps_x = cols_i.saturating_sub(1).saturating_mul(cell_gap);
            let fit_w = down(
                target_w
                    .saturating_sub(total_gaps_x)
                    .checked_div(cols_i)
                    .unwrap_or(40 * U),
            );
            let min_for_labels = up(x_max_w.saturating_add(8 * U).saturating_sub(cell_gap));
            let ideal_w = x_max_w
                .saturating_add(16 * U)
                .max(val_max_w.saturating_add(16 * U))
                .clamp(48 * U, 84 * U);
            let cw = down(ideal_w.min(fit_w).max(min_for_labels)).max(16 * U);
            let ch = down(
                cw.clamp(30 * U, 44 * U)
                    .max(y_label_h.saturating_add(12 * U)),
            );
            let grid_w = cols_i.saturating_mul(cw).saturating_add(total_gaps_x);
            let key_right = grid_x0
                .saturating_add(grid_w)
                .max(left.saturating_add(SIZE.0));
            (cw, ch, key_right)
        }
    }
}

/// Column headers centred above each column; how far right they or the grid reach.
fn column_headers(
    heat: &Heat<'_>,
    opened: &mut Opened<'_>,
    words: &mut Headings,
    grid: Grid,
    grid_x1: i32,
) -> i32 {
    let kit = heat.kit;
    let (top, note, name) = (opened.top, &opened.note, &opened.name);
    let sheet = &mut opened.sheet;
    let x_sets = std::mem::take(&mut words.x_sets);
    let (grid_x0, step_x, cell_w) = (grid.x0, grid.step_x, grid.cell_w);
    let mut header_right = grid_x1;
    let x_baseline = top.saturating_add(x_sets.first().map_or(0, |s| baseline(s, note)));
    for (c, set) in x_sets.into_iter().enumerate() {
        let c_i = i32::try_from(c).unwrap_or(0);
        let cx = grid_x0
            .saturating_add(c_i.saturating_mul(step_x))
            .saturating_add(cell_w >> 1);
        header_right = header_right.max(cx.saturating_add(set.width() >> 1));
        sheet.label(
            set,
            At::Centre,
            cx,
            x_baseline,
            kit.palette.muted,
            Some(0),
            ItemRef::Chart(name.clone(), ChartPart::XTick(c)),
        );
    }
    header_right
}

/// Row headers right-aligned to the left of each row, ending at `y_right`.
fn row_headers(
    heat: &Heat<'_>,
    opened: &mut Opened<'_>,
    words: &mut Headings,
    grid: Grid,
    y_right: i32,
) {
    let kit = heat.kit;
    let name = &opened.name;
    let sheet = &mut opened.sheet;
    let y_sets = std::mem::take(&mut words.y_sets);
    let (grid_y0, step_y, cell_h) = (grid.y0, grid.step_y, grid.cell_h);
    for (r, set) in y_sets.into_iter().enumerate() {
        let r_i = i32::try_from(r).unwrap_or(0);
        let ry0 = grid_y0.saturating_add(r_i.saturating_mul(step_y));
        let mid_y = ry0.saturating_add(cell_h >> 1);
        let ink = set.line.unfitted;
        let by = mid_y.saturating_sub(ink.y0.saturating_add(ink.y1) >> 1);
        sheet.label(
            set,
            At::Right,
            y_right,
            by,
            kit.palette.muted,
            Some(0),
            ItemRef::Chart(name.clone(), ChartPart::YTick(r)),
        );
    }
}

/// The cells and their centred values; whether any cell is empty.
fn cells(
    heat: &Heat<'_>,
    opened: &mut Opened<'_>,
    words: &mut Headings,
    grid: Grid,
    matrix: Matrix<'_>,
) -> bool {
    let kit = heat.kit;
    let cols = matrix.x_categories.len();
    let mut has_empty = false;
    let radius = if grid.cell_w <= 16 * U { 2 * U } else { 3 * U };
    for r in 0..matrix.y_categories.len() {
        let r_i = i32::try_from(r).unwrap_or(0);
        let cy0 = grid.y0.saturating_add(r_i.saturating_mul(grid.step_y));
        for c in 0..cols {
            let c_i = i32::try_from(c).unwrap_or(0);
            let cx0 = grid.x0.saturating_add(c_i.saturating_mul(grid.step_x));
            let cell_rect = Rect {
                x0: cx0,
                y0: cy0,
                x1: cx0.saturating_add(grid.cell_w),
                y1: cy0.saturating_add(grid.cell_h),
            };
            let idx = r.saturating_mul(cols).saturating_add(c);
            let what = ItemRef::Chart(opened.name.clone(), ChartPart::Cell(idx));
            let sheet = &mut opened.sheet;
            let Some(v) = matrix.cells.get(idx).copied().flatten() else {
                has_empty = true;
                let color = empty_cell_border(kit);
                let border = Some(Stroke { width: U, color });
                push_box(sheet, cell_rect, radius, None, border, what);
                continue;
            };
            let fill = heat.fill(v);
            let item = push_box(sheet, cell_rect, radius, Some(fill), None, what);
            if let Some(set) = words.val_sets.get_mut(idx).and_then(Option::take) {
                try_cell_value(sheet, kit, &opened.name, (item, idx), cell_rect, fill, set);
            }
        }
    }
    has_empty
}
