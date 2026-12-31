//! Where every plot lies: the height first, as the rows share it, then the width, which the x
//! labels reach past.

use tympan_kernel::{Item, Role};
use tympan_model::chart::{Chart, Number};
use tympan_model::diag::Diagnostic;
use tympan_model::figure::Figure;
use tympan_model::geom::Rect;
use tympan_model::id::{ChartPart, ItemRef, Name};
use tympan_model::kit::{Kit, Rgb8, TextStyle};

use super::grid::{default_size, grid};
use super::{BETWEEN_ROWS, HEADING, column_gap, x_label};
use crate::place::frame::{baseline, box_rect, line_box, titles};
use crate::place::geometry::{NOWHERE, U, down, mix, up};
use crate::place::line::Need;
use crate::place::sheet::{At, Set, Sheet};
use crate::place::words::with_unit;
use crate::place::yaxis::{Range, range};
use crate::scale;
use crate::scale::Tick;

/// What every step of the drawing reads.
pub(super) struct Job<'a> {
    pub(super) figure: &'a Figure,
    pub(super) chart: &'a Chart,
    pub(super) kit: &'a Kit,
    pub(super) note: TextStyle,
    pub(super) edge: TextStyle,
    pub(super) strong: TextStyle,
    /// The colours of the gridlines and of the line under them all.
    pub(super) grid: Rgb8,
    pub(super) base: Rgb8,
    pub(super) name: Name,
}

impl<'a> Job<'a> {
    pub(super) fn of(figure: &'a Figure, chart: &'a Chart, kit: &'a Kit) -> Job<'a> {
        let note = kit.typography.text.note.clone();
        let edge = kit.typography.text.edge.clone();
        let panel = kit
            .palette
            .colors
            .iter()
            .find(|(n, _)| n.as_str() == "panel");
        let panel = panel.map_or(kit.palette.muted, |(_, role)| role.line);
        let grid_color = mix(kit.palette.paper, panel, 55);
        let base = mix(kit.palette.paper, kit.palette.muted, 60);
        let mut strong = edge.clone();
        strong.weight = 700;
        Job {
            figure,
            chart,
            kit,
            note,
            edge,
            strong,
            grid: grid_color,
            base,
            name: chart.name.value.clone(),
        }
    }
}

/// The chart's box.
pub(super) struct Outer {
    pub(super) frame: Rect,
    pub(super) canvas: Rect,
    /// The chart's width as its texts are judged against it.
    pub(super) across: i32,
}

/// Sets the titles and measures the chart's box, item 0.
pub(super) fn outer(job: &Job<'_>, sheet: &mut Sheet<'_>) -> Result<Outer, Vec<Diagnostic>> {
    let &Job {
        figure,
        chart,
        kit,
        ref note,
        ref name,
        ..
    } = job;
    let margin = kit.spacing.margin;
    sheet.table.push(ItemRef::Box(name.clone()));
    sheet.items.push(Item {
        role: Role::Box,
        rect: NOWHERE,
        slot: NOWHERE,
        parent: None,
        edge: None,
    });
    let (width, height) = chart
        .layout
        .size
        .as_ref()
        .map_or_else(|| default_size(chart), |s| s.value);
    let across = up(width);
    let (width, height) = (up(width), up(height));
    let left = margin.left;
    let (top, title_width) = titles(
        sheet,
        figure,
        (&chart.name.value, chart.subtitle.as_ref()),
        kit,
        note,
    )?;
    let frame = Rect {
        x0: left,
        y0: top,
        x1: left.saturating_add(width),
        y1: top.saturating_add(height),
    };
    let canvas = Rect {
        x0: 0,
        y0: 0,
        x1: up(frame
            .x1
            .max(left.saturating_add(title_width))
            .saturating_add(margin.right)),
        y1: up(frame.y1.saturating_add(margin.bottom)),
    };
    if let Some(item) = sheet.items.first_mut() {
        item.rect = box_rect(figure, frame, canvas, margin, title_width);
        item.slot = item.rect;
    }
    Ok(Outer {
        frame,
        canvas,
        across,
    })
}

/// The rows of plots: how high each is, the value axis they share and the titles of the axes.
pub(super) struct Rows {
    pub(super) columns: usize,
    pub(super) count: usize,
    /// The top of the first row's headings.
    pub(super) first_top: i32,
    /// The height of one plot.
    pub(super) tall: i32,
    /// The title of the x axis, and the room it takes under the labels.
    pub(super) titled: Option<Set>,
    pub(super) under: i32,
}

/// Places the title of the value axis and shares the height out to the rows.
pub(super) fn rows_of_plots(
    job: &Job<'_>,
    sheet: &mut Sheet<'_>,
    frame: Rect,
) -> Result<(Rows, Range), Vec<Diagnostic>> {
    let &Job {
        figure,
        chart,
        kit,
        ref note,
        ref name,
        ..
    } = job;
    let one = |d: Diagnostic| vec![d];
    let width = frame.x1.saturating_sub(frame.x0);
    // The rows and the columns of the plots, from the height first.
    let (columns, rows) = grid(chart);
    let count = chart.series.len();
    let mut first_top = frame.y0.saturating_add(4 * U);
    if let Some(title) = &chart.y.title {
        let set = sheet
            .set(&title.value, note, &title.path, title.span)
            .map_err(one)?;
        let line = baseline(&set, note);
        let deep = line_box(&set, note);
        let what = ItemRef::Chart(name.clone(), ChartPart::YTitle);
        let y = frame.y0.saturating_add(line);
        sheet.label(set, At::Left, frame.x0, y, kit.palette.muted, Some(0), what);
        first_top = first_top.saturating_add(up(deep).saturating_add(8 * U));
    }
    let titled = match &chart.x.title {
        Some(title) => Some(
            sheet
                .set(&title.value, note, &title.path, title.span)
                .map_err(one)?,
        ),
        None => None,
    };
    let under = titled
        .as_ref()
        .map_or(0, |set| up(line_box(set, note)).saturating_add(4 * U));
    // As many ticks as a plot of about this width takes.
    let about = width.checked_div(i32::try_from(columns).unwrap_or(1).max(1));
    let about = about.unwrap_or(width).checked_div(56 * U).unwrap_or(1);
    let about = usize::try_from(about).unwrap_or(1).saturating_add(1);
    let dated = scale::x_ticks(&chart.x.values, about)
        .iter()
        .any(|t| t.period.is_some());
    let below = if dated { 46 * U } else { 28 * U };
    let last_bottom = frame.y1.saturating_sub(below.saturating_add(under));
    let rows_i = i32::try_from(rows).unwrap_or(1).max(1);
    let spent = HEADING
        .saturating_mul(rows_i)
        .saturating_add(BETWEEN_ROWS.saturating_mul(rows_i.saturating_sub(1)));
    let room = last_bottom.saturating_sub(first_top).saturating_sub(spent);
    let tall = down(room.checked_div(rows_i).unwrap_or(U)).max(U);
    // A low plot has three or four gridlines, a high one as many as a single chart.
    let most = i128::from(tall.div_euclid(44 * U).clamp(2, 6));
    let y = range(figure, chart, &Need::default(), most, most.max(3))?;
    let steps = i32::try_from(y.ticks.len().saturating_sub(1))
        .unwrap_or(1)
        .max(1);
    let each = tall.div_euclid(U).checked_div(steps).unwrap_or(1).max(1);
    let tall = if y.log {
        tall
    } else {
        each.saturating_mul(steps).saturating_mul(U)
    };
    let rows = Rows {
        columns,
        count,
        first_top,
        tall,
        titled,
        under,
    };
    Ok((rows, y))
}

/// The labels of the value axis, on the left of the first column.
pub(super) struct YLabels {
    pub(super) set: Vec<String>,
    /// The ticks as written, without the unit.
    pub(super) written: Vec<String>,
    /// Where the first column's plots start.
    pub(super) left_edge: i32,
}

pub(super) fn y_labels(
    job: &Job<'_>,
    sheet: &Sheet<'_>,
    y: &Range,
    frame: Rect,
) -> Result<YLabels, Vec<Diagnostic>> {
    let &Job {
        chart, ref note, ..
    } = job;
    let one = |d: Diagnostic| vec![d];
    // The y labels stand on the left of the first column.
    let mut written: Vec<String> = y
        .ticks
        .iter()
        .map(|&t| {
            Number::from_parts(t).map_or_else(String::new, |n| {
                n.written(if y.log { n.places() } else { y.places })
            })
        })
        .collect();
    written.iter_mut().for_each(scale::group_four);
    let axis: Vec<String> = written.iter().map(|w| scale::minus(w)).collect();
    let highest = axis.len().saturating_sub(1);
    let mut labels = axis.clone();
    if let Some(last) = labels.get_mut(highest) {
        *last = with_unit(chart, last.clone());
    }
    let mut y_width = 0;
    for label in &labels {
        let mut set = sheet
            .set(label, note, &chart.name.path, chart.span)
            .map_err(one)?;
        set.even(sheet.measure, label, note);
        y_width = y_width.max(set.width());
    }
    let after = frame.x0.saturating_add(y_width).saturating_add(11 * U - 1);
    let left_edge = down(after).saturating_add(U >> 1);
    Ok(YLabels {
        set: labels,
        written: axis,
        left_edge,
    })
}

/// How the plots share the width, and the x ticks each of them takes.
pub(super) struct Columns {
    /// The width of one plot, and the room between two.
    pub(super) wide: i32,
    pub(super) between: i32,
    /// How far the x labels of a plot's ends reach past it, left and right.
    pub(super) reach: (i32, i32),
    pub(super) ticks: Vec<Tick>,
}

pub(super) fn columns_of_plots(
    job: &Job<'_>,
    sheet: &Sheet<'_>,
    frame: Rect,
    (columns, left_edge): (usize, i32),
    points: &[i128],
) -> Result<Columns, Vec<Diagnostic>> {
    let &Job {
        chart,
        ref note,
        ref strong,
        ..
    } = job;
    let one = |d: Diagnostic| vec![d];
    let columns_i = i32::try_from(columns).unwrap_or(1).max(1);
    let (first, last) = (
        points.first().copied().unwrap_or(0),
        points.last().copied().unwrap_or(0),
    );
    // Every x label is centred on its tick, so the room between two columns holds what the
    // labels of one plot's ends reach past it. What they reach follows the plots' width.
    let mut reach = (0, 0);
    let (mut wide, mut ticks) = (U, Vec::new());
    for _ in 0..3 {
        let gaps = column_gap(reach).saturating_mul(columns_i.saturating_sub(1));
        let room = frame
            .x1
            .saturating_sub(reach.1.max(6 * U))
            .saturating_sub(left_edge)
            .saturating_sub(gaps);
        wide = down(room.checked_div(columns_i).unwrap_or(U)).max(U);
        let widest = if points.len() > 1 { 56 * U } else { U };
        let most = usize::try_from(wide.checked_div(widest).unwrap_or(1))
            .unwrap_or(1)
            .saturating_add(1);
        ticks = scale::x_ticks(&chart.x.values, most);
        for (t, tick) in ticks.iter().enumerate() {
            let at = scale::along(tick.at, first, last, wide).unwrap_or(0);
            let written = x_label(chart, &ticks, t);
            let mut half = sheet
                .set_figures(&written, note, &chart.name.path, chart.span)
                .map_err(one)?
                .width()
                >> 1;
            if let Some(period) = &tick.period {
                let set = sheet
                    .set_figures(period, strong, &chart.name.path, chart.span)
                    .map_err(one)?;
                half = half.max(set.width() >> 1);
            }
            let half = up(half.saturating_add(U));
            reach.0 = reach.0.max(half.saturating_sub(at));
            reach.1 = reach.1.max(half.saturating_sub(wide.saturating_sub(at)));
        }
    }
    let between = column_gap(reach);
    Ok(Columns {
        wide,
        between,
        reach,
        ticks,
    })
}
