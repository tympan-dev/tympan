//! An ISO-week daily calendar heat map.

use tympan_model::chart::{Number, civil_from_days};
use tympan_model::diag::Diagnostic;
use tympan_model::geom::Rect;
use tympan_model::id::{ChartPart, ItemRef};
use tympan_model::kit::{Stroke, TextStyle};
use tympan_model::placed::Placed;

use super::Heat;
use super::grid::{self, Opened, empty_cell_border, push_box, try_cell_value};
use super::key::{heatmap_key_entries, place_key};
use super::summary::calendar_days;
use crate::place::frame::{baseline, line_box};
use crate::place::geometry::{U, down, up};
use crate::place::look::SIZE;
use crate::place::sheet::{At, Set};
use crate::place::words::styled;

/// Abbreviated month names for ISO-week calendar headers.
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// Abbreviated weekday names shown on rows 0, 2 and 4 of a calendar.
const WEEKDAYS: [(usize, &str); 3] = [(0, "Mon"), (2, "Wed"), (4, "Fri")];

/// The weeks and days of a calendar.
#[derive(Clone, Copy)]
pub(super) struct Calendar<'a> {
    pub(super) first_monday: i64,
    pub(super) weeks: usize,
    pub(super) first_day: i64,
    pub(super) last_day: i64,
    pub(super) cells: &'a [Option<Number>],
}

/// Where the cells of a calendar stand.
#[derive(Clone, Copy)]
struct Grid {
    x0: i32,
    y0: i32,
    cell: i32,
    pitch: i32,
}

/// The names round a calendar, measured.
struct Headings {
    wd_sets: Vec<(usize, Set)>,
    wd_max_w: i32,
    month_h: i32,
    month_base: i32,
}

/// Places an ISO-week daily calendar heat map.
pub(super) fn place(heat: &Heat<'_>, calendar: Calendar<'_>) -> Result<Placed, Vec<Diagnostic>> {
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
    let Headings {
        wd_sets,
        wd_max_w,
        month_h,
        month_base,
    } = measure(heat, &opened)?;

    let weeks_i = i32::try_from(calendar.weeks).unwrap_or(1).max(1);
    let wd_gap = 8 * U;
    let month_gap = 6 * U;
    let grid_x0 = up(left.saturating_add(wd_max_w).saturating_add(wd_gap));
    let grid_y0 = up(top.saturating_add(month_h).saturating_add(month_gap));

    let cell_gap = if calendar.weeks > 26 { 2 * U } else { 3 * U };
    let cell = cell_size(
        heat,
        &opened.note,
        grid_x0.saturating_sub(left),
        (weeks_i, cell_gap),
        month_h.saturating_add(month_gap),
    );
    let grid = Grid {
        x0: grid_x0,
        y0: grid_y0,
        cell,
        pitch: cell.saturating_add(cell_gap),
    };
    let grid_x1 = grid_x0
        .saturating_add(weeks_i.saturating_mul(grid.pitch))
        .saturating_sub(cell_gap);
    let grid_y1 = grid_y0
        .saturating_add(7_i32.saturating_mul(grid.pitch))
        .saturating_sub(cell_gap);

    let baseline = top.saturating_add(month_base);
    let header_right = month_names(heat, &mut opened, calendar, grid, (grid_x1, baseline))?;
    weekday_names(
        heat,
        &mut opened,
        wd_sets,
        grid,
        grid_x0.saturating_sub(wd_gap),
    );
    let has_empty = cells(heat, &mut opened, calendar, grid)?;

    // Stepped horizontal key below the calendar grid.
    let key_entries = heatmap_key_entries(
        &opened.sheet,
        (chart, spec),
        (scale, ramp),
        has_empty.then_some(empty_cell_border(kit)),
        &opened.note,
    )?;
    let key_y0 = up(grid_y1.saturating_add(16 * U));
    let max_key_x = header_right.max(left.saturating_add(SIZE.0));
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

/// Sets the weekday names, and measures the height a month's name takes.
fn measure(heat: &Heat<'_>, opened: &Opened<'_>) -> Result<Headings, Vec<Diagnostic>> {
    let chart = heat.chart;
    let (sheet, note) = (&opened.sheet, &opened.note);
    let one = |d: Diagnostic| vec![d];
    // Measure weekday labels (`Mon`, `Wed`, `Fri`).
    let mut wd_sets = Vec::with_capacity(WEEKDAYS.len());
    let mut wd_max_w = 0_i32;
    for &(row, label) in &WEEKDAYS {
        let set = sheet
            .set(label, note, &chart.name.path, chart.span)
            .map_err(one)?;
        wd_max_w = wd_max_w.max(set.width());
        wd_sets.push((row, set));
    }

    // Measure sample month header height.
    let sample_month = sheet
        .set("Sep", note, &chart.name.path, chart.span)
        .map_err(one)?;
    let month_h = up(line_box(&sample_month, note));
    let month_base = baseline(&sample_month, note);

    Ok(Headings {
        wd_sets,
        wd_max_w,
        month_h,
        month_base,
    })
}

/// The side of a cell: the grid fits `size` where one is stated, and stays readable.
fn cell_size(
    heat: &Heat<'_>,
    note: &TextStyle,
    gutter: i32,
    (weeks_i, cell_gap): (i32, i32),
    head: i32,
) -> i32 {
    let chart = heat.chart;
    let target_w = chart
        .layout
        .size
        .as_ref()
        .map_or(SIZE.0, |s| up(s.value.0))
        .saturating_sub(gutter);
    let total_gaps_x = weeks_i.saturating_sub(1).saturating_mul(cell_gap);
    let fit_cell = down(
        target_w
            .saturating_sub(total_gaps_x)
            .checked_div(weeks_i)
            .unwrap_or(11 * U),
    );
    if let Some(stated) = &chart.layout.size {
        let key_reserve = up(note.line_height).saturating_add(24 * U);
        let avail_h = up(stated.value.1)
            .saturating_sub(head)
            .saturating_sub(key_reserve);
        let fit_h = down(
            avail_h
                .saturating_sub(6_i32.saturating_mul(cell_gap))
                .checked_div(7)
                .unwrap_or(11 * U),
        );
        fit_cell.min(fit_h).max(8 * U)
    } else {
        fit_cell.clamp(11 * U, 24 * U)
    }
}

/// Month labels above the first full week of each month; how far right they or the grid reach.
fn month_names(
    heat: &Heat<'_>,
    opened: &mut Opened<'_>,
    calendar: Calendar<'_>,
    grid: Grid,
    (grid_x1, baseline): (i32, i32),
) -> Result<i32, Vec<Diagnostic>> {
    let &Heat { chart, kit, .. } = heat;
    let Calendar {
        first_monday,
        weeks,
        first_day,
        last_day,
        ..
    } = calendar;
    let (grid_x0, pitch) = (grid.x0, grid.pitch);
    let (note, name) = (&opened.note, &opened.name);
    let sheet = &mut opened.sheet;
    let one = |d: Diagnostic| vec![d];
    let mut last_month_x1 = grid_x0.saturating_sub(8 * U);
    let mut header_right = grid_x1;
    let mut tick_idx = 0_usize;
    for w in 0..weeks {
        let w_i64 = i64::try_from(w).unwrap_or(0);
        let mon = first_monday.saturating_add(w_i64.saturating_mul(7));
        let sun = mon.saturating_add(6);
        if sun < first_day || mon > last_day {
            continue;
        }
        let (_, month, day) = civil_from_days(mon);
        if !(1..=7).contains(&day) {
            continue;
        }
        let m_idx = usize::try_from(month.saturating_sub(1)).unwrap_or(0);
        let Some(&m_name) = MONTHS.get(m_idx) else {
            continue;
        };
        let col_x = grid_x0.saturating_add(i32::try_from(w).unwrap_or(0).saturating_mul(pitch));
        if col_x < last_month_x1.saturating_add(6 * U) {
            continue;
        }
        let set = sheet
            .set(m_name, note, &chart.name.path, chart.span)
            .map_err(one)?;
        let end_x = col_x.saturating_add(set.width());
        sheet.label(
            set,
            At::Left,
            col_x,
            baseline,
            kit.palette.muted,
            Some(0),
            ItemRef::Chart(name.clone(), ChartPart::XTick(tick_idx)),
        );
        last_month_x1 = end_x;
        header_right = header_right.max(end_x);
        tick_idx = tick_idx.saturating_add(1);
    }
    Ok(header_right)
}

/// Weekday labels (`Mon`, `Wed`, `Fri`) on the left, ending at `wd_right`.
fn weekday_names(
    heat: &Heat<'_>,
    opened: &mut Opened<'_>,
    wd_sets: Vec<(usize, Set)>,
    grid: Grid,
    wd_right: i32,
) {
    let kit = heat.kit;
    let name = &opened.name;
    let sheet = &mut opened.sheet;
    let Grid {
        y0: grid_y0,
        cell,
        pitch,
        ..
    } = grid;
    for (n, (row, set)) in wd_sets.into_iter().enumerate() {
        let ry0 = grid_y0.saturating_add(i32::try_from(row).unwrap_or(0).saturating_mul(pitch));
        let mid_y = ry0.saturating_add(cell >> 1);
        let ink = set.line.unfitted;
        let by = mid_y.saturating_sub(ink.y0.saturating_add(ink.y1) >> 1);
        sheet.label(
            set,
            At::Right,
            wd_right,
            by,
            kit.palette.muted,
            Some(0),
            ItemRef::Chart(name.clone(), ChartPart::YTick(n)),
        );
    }
}

/// The cells of the days from `first_day` to `last_day`; whether any is empty.
fn cells(
    heat: &Heat<'_>,
    opened: &mut Opened<'_>,
    calendar: Calendar<'_>,
    grid: Grid,
) -> Result<bool, Vec<Diagnostic>> {
    let &Heat {
        chart, spec, kit, ..
    } = heat;
    let val_style = heat.value_style();
    let mut has_empty = false;
    let radius = 2 * U;
    let days = calendar_days(
        calendar.first_monday,
        calendar.weeks,
        (calendar.first_day, calendar.last_day),
    );
    for (wd, w, _) in days {
        let wd_i = i32::try_from(wd).unwrap_or(0);
        let cy0 = grid.y0.saturating_add(wd_i.saturating_mul(grid.pitch));
        let w_i = i32::try_from(w).unwrap_or(0);
        let cx0 = grid.x0.saturating_add(w_i.saturating_mul(grid.pitch));
        let cell_rect = Rect {
            x0: cx0,
            y0: cy0,
            x1: cx0.saturating_add(grid.cell),
            y1: cy0.saturating_add(grid.cell),
        };
        let idx = wd.saturating_mul(calendar.weeks).saturating_add(w);
        let what = ItemRef::Chart(opened.name.clone(), ChartPart::Cell(idx));
        let sheet = &mut opened.sheet;
        let Some(v) = calendar.cells.get(idx).copied().flatten() else {
            has_empty = true;
            let color = empty_cell_border(kit);
            let border = Some(Stroke { width: U, color });
            push_box(sheet, cell_rect, radius, None, border, what);
            continue;
        };
        let fill = heat.fill(v);
        let item = push_box(sheet, cell_rect, radius, Some(fill), None, what);
        if spec.values {
            let text = styled(v, heat.scale.value_places);
            let set = sheet
                .set(&text, &val_style, &chart.name.path, chart.span)
                .map_err(|d| vec![d])?;
            try_cell_value(sheet, kit, &opened.name, (item, idx), cell_rect, fill, set);
        }
    }
    Ok(has_empty)
}
