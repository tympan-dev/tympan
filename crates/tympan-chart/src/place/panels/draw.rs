//! The plots as drawn: the tints, the headings and axes, then the data.

use tympan_model::chart::Series;
use tympan_model::diag::Diagnostic;
use tympan_model::drawing::OpKind;
use tympan_model::geom::{Point, Rect};
use tympan_model::id::{ChartPart, ItemRef};
use tympan_model::kit::ColorRole;

use super::layout::{Columns, Job, Rows};
use super::{BETWEEN_ROWS, HEADING, x_label};
use crate::place::colors::role;
use crate::place::frame::{baseline, within_box};
use crate::place::geometry::{U, down, mix};
use crate::place::groups::{level_group, series_group};
use crate::place::look::{DENSE, END_DOT, FINE_LINE, GAP_DOT, LEVEL, LEVEL_DASH, LINE};
use crate::place::naming::Plot;
use crate::place::sheet::{At, Set, Sheet};
use crate::place::span;
use crate::place::words::{end_value, series_name};
use crate::place::yaxis::Range;
use crate::scale;

/// One panel: its plot and the values drawn in it.
pub(super) struct Panel {
    pub(super) x0: i32,
    pub(super) x1: i32,
    pub(super) y0: i32,
    pub(super) bottom: i32,
    /// The top of its heading.
    pub(super) head: i32,
    pub(super) bands: Vec<(i32, i32, ColorRole)>,
    /// Where a span's tint starts or ends inside the plot.
    pub(super) edges: Vec<i32>,
    pub(super) color: ColorRole,
}

impl Panel {
    pub(super) fn inner(&self) -> Rect {
        Rect {
            x0: self.x0.saturating_add(2 * U),
            x1: self.x1.saturating_sub(2 * U),
            y0: self.y0,
            y1: self.bottom.saturating_sub(2 * U),
        }
    }

    pub(super) fn plot<'a>(&'a self, canvas: i32, across: i32) -> Plot<'a> {
        Plot {
            x0: self.x0,
            x1: self.x1,
            inner: self.inner(),
            bands: &self.bands,
            edges: &self.edges,
            stack: &[],
            canvas,
            across,
        }
    }
}
/// Where a value stands in a panel.
pub(super) struct Scales {
    pub(super) y: Range,
    pub(super) points: Vec<i128>,
    /// The height and the width of every plot.
    pub(super) tall: i32,
    pub(super) wide: i32,
}

impl Scales {
    pub(super) fn x(&self, panel: &Panel, v: i128) -> i32 {
        let first = self.points.first().copied().unwrap_or(0);
        let last = self.points.last().copied().unwrap_or(0);
        scale::along(v, first, last, self.wide).map_or(panel.x0, |d| panel.x0.saturating_add(d))
    }

    pub(super) fn y(&self, panel: &Panel, v: i128) -> i32 {
        let log = self.y.log;
        let measured = |v: i128| if log { scale::log(v) } else { v };
        let (low, high) = (measured(self.y.low), measured(self.y.high));
        scale::along(measured(v), low, high, self.tall)
            .map_or(panel.bottom, |d| panel.bottom.saturating_sub(d))
    }
}

/// A panel for each series, in rows and then columns.
pub(super) fn panels_in_rows(
    colors: &[ColorRole],
    rows: &Rows,
    across: &Columns,
    scales: &Scales,
    left_edge: i32,
) -> Vec<Panel> {
    let &Rows {
        columns,
        count,
        first_top,
        ..
    } = rows;
    let &Columns { wide, between, .. } = across;
    let tall = scales.tall;
    let mut panels = Vec::with_capacity(count);
    for (n, &color) in colors.iter().enumerate() {
        let row = i32::try_from(n.checked_div(columns).unwrap_or(0)).unwrap_or(0);
        let column = i32::try_from(n.checked_rem(columns).unwrap_or(0)).unwrap_or(0);
        let x0 = left_edge.saturating_add(wide.saturating_add(between).saturating_mul(column));
        let pitch = HEADING.saturating_add(tall).saturating_add(BETWEEN_ROWS);
        let head = first_top.saturating_add(pitch.saturating_mul(row));
        let y0 = down(head.saturating_add(HEADING)).saturating_add(U >> 1);
        panels.push(Panel {
            x0,
            x1: x0.saturating_add(wide),
            y0,
            bottom: y0.saturating_add(tall),
            head,
            bands: Vec::new(),
            edges: Vec::new(),
            color,
        });
    }
    panels
}

/// Spans lie under everything, then bands: every panel's spans first.
pub(super) fn tints(
    job: &Job<'_>,
    sheet: &mut Sheet<'_>,
    panels: &mut [Panel],
    scales: &Scales,
) -> Result<(), Vec<Diagnostic>> {
    let &Job {
        figure, chart, kit, ..
    } = job;
    let place_x = |panel: &Panel, v: i128| scales.x(panel, v);
    let place_y = |panel: &Panel, v: i128| scales.y(panel, v);
    let one = |d: Diagnostic| vec![d];
    let tints = span::tints(figure, chart, kit)?;
    for panel in panels.iter_mut() {
        for (span, &fill) in chart.spans.iter().zip(&tints) {
            let (from, to) = span.x.value;
            let (near, far) = (place_x(panel, from), place_x(panel, to));
            let (x0, x1) = (panel.x0, panel.x1);
            panel
                .edges
                .extend([near, far].into_iter().filter(|&x| x0 < x && x < x1));
            let corner = |x: i32, y: i32| Point { x, y };
            sheet.draw(OpKind::Polygon {
                points: vec![
                    corner(near, panel.y0),
                    corner(far, panel.y0),
                    corner(far, panel.bottom),
                    corner(near, panel.bottom),
                ],
                fill,
            });
        }
    }
    for panel in panels.iter_mut() {
        for band in &chart.bands {
            let color = role(figure, chart, kit, band.color.as_ref()).map_err(one)?;
            let (from, to) = band.y.value;
            let (top, foot) = (place_y(panel, to.parts()), place_y(panel, from.parts()));
            let corner = |x: i32, y: i32| Point { x, y };
            sheet.draw(OpKind::Polygon {
                points: vec![
                    corner(panel.x0, top),
                    corner(panel.x1, top),
                    corner(panel.x1, foot),
                    corner(panel.x0, foot),
                ],
                fill: mix(kit.paper, color.line, 14),
            });
            panel.bands.push((top, foot, color));
        }
    }
    Ok(())
}

/// What the headings and axes are drawn with.
pub(super) struct Axes<'a> {
    pub(super) job: &'a Job<'a>,
    pub(super) scales: &'a Scales,
    pub(super) across: &'a Columns,
    pub(super) labels: &'a [String],
    pub(super) frame: Rect,
}

/// A gridline: the op it is, its ends and its height.
pub(super) type Gridline = (usize, (i32, i32), i32);

/// The series' name over its plot, with its last value.
pub(super) fn heading(
    job: &Job<'_>,
    sheet: &mut Sheet<'_>,
    n: usize,
    (panel, series): (&Panel, &Series),
) -> Result<(), Vec<Diagnostic>> {
    let &Job {
        figure,
        chart,
        kit,
        ref strong,
        ref edge,
        ref name,
        ..
    } = job;
    let one = |d: Diagnostic| vec![d];
    let shown = series_name(figure, series);
    let heading = sheet
        .set(&shown.value, strong, &shown.path, shown.span)
        .map_err(one)?;
    let line = panel.head.saturating_add(baseline(&heading, strong));
    let after = panel
        .x0
        .saturating_add(heading.width())
        .saturating_add(6 * U);
    let what = ItemRef::Chart(name.clone(), ChartPart::SeriesName(n));
    sheet.label(heading, At::Left, panel.x0, line, kit.ink, Some(0), what);
    if series.end_label
        && let Some(text) = end_value(chart, series, true)
    {
        let value = sheet
            .set(&text, edge, &series.column.path, series.column.span)
            .map_err(one)?;
        let what = ItemRef::Chart(name.clone(), ChartPart::SeriesValue(n));
        sheet.label(value, At::Left, after, line, kit.muted, Some(0), what);
    }

    Ok(())
}

/// The gridlines of one plot, with their labels beside those of the first column.
pub(super) fn value_axis(
    axes: &Axes<'_>,
    sheet: &mut Sheet<'_>,
    (n, panel): (usize, &Panel),
    leftmost: bool,
    gridlines: &mut Vec<Gridline>,
) -> Result<(), Vec<Diagnostic>> {
    let &Job {
        chart,
        kit,
        grid,
        base,
        ref note,
        ref name,
        ..
    } = axes.job;
    let y = &axes.scales.y;
    let labels = axes.labels;
    let place_y = |panel: &Panel, v: i128| axes.scales.y(panel, v);
    let one = |d: Diagnostic| vec![d];
    if y.log && !y.ticks.contains(&y.low) {
        sheet.rule((panel.x0, panel.bottom), (panel.x1, panel.bottom), base);
    }
    for (t, (&tick, label)) in y.ticks.iter().zip(labels).enumerate() {
        let mut at = place_y(panel, tick);
        if y.log && at != panel.bottom {
            at = down(at).saturating_add(U >> 1);
        }
        if at == panel.bottom {
            sheet.rule((panel.x0, at), (panel.x1, at), base);
        } else {
            gridlines.push((sheet.ops.len(), (panel.x0, panel.x1), at));
            sheet.rule((panel.x0, at), (panel.x1, at), grid);
        }
        if !leftmost {
            continue;
        }
        let mut set = sheet
            .set(label, note, &chart.name.path, chart.span)
            .map_err(one)?;
        sheet.stacked(&mut set, label, note);
        let what = ItemRef::Chart(name.clone(), ChartPart::PanelYTick(n, t));
        let y = at.saturating_add(set.line.ink.y0.saturating_abs() >> 1);
        let right = panel.x0.saturating_sub(10 * U);
        sheet.label(set, At::Right, right, y, kit.muted, Some(0), what);
    }
    Ok(())
}

/// The x labels and tick marks under one plot.
pub(super) fn x_axis(
    axes: &Axes<'_>,
    sheet: &mut Sheet<'_>,
    (n, panel): (usize, &Panel),
) -> Result<(), Vec<Diagnostic>> {
    let &Job {
        chart,
        kit,
        base,
        ref note,
        ref strong,
        ref name,
        ..
    } = axes.job;
    let &Columns {
        reach, ref ticks, ..
    } = axes.across;
    let frame = axes.frame;
    let place_x = |panel: &Panel, v: i128| axes.scales.x(panel, v);
    let one = |d: Diagnostic| vec![d];
    // Room for every label centred on its tick.
    let held = Rect {
        x0: panel.x0.saturating_sub(reach.0).max(frame.x0),
        x1: panel.x1.saturating_add(reach.1),
        ..frame
    };
    for (t, tick) in ticks.iter().enumerate() {
        let at = down(place_x(panel, tick.at)).saturating_add(U >> 1);
        sheet.rule(
            (at, panel.bottom),
            (at, panel.bottom.saturating_add(5 * U)),
            base,
        );
        let written = x_label(chart, ticks, t);
        let set = sheet
            .set(&written, note, &chart.name.path, chart.span)
            .map_err(one)?;
        let what = ItemRef::Chart(name.clone(), ChartPart::PanelXTick(n, t));
        let y = panel.bottom.saturating_add(22 * U);
        let (side, x) = within_box(&set, at, held);
        sheet.label(set, side, x, y, kit.muted, Some(0), what);
        if let Some(period) = &tick.period {
            let set = sheet
                .set(period, strong, &chart.name.path, chart.span)
                .map_err(one)?;
            let what = ItemRef::Chart(name.clone(), ChartPart::PanelXPeriod(n, t));
            let y = panel.bottom.saturating_add(40 * U);
            let (side, x) = within_box(&set, at, held);
            sheet.label(set, side, x, y, kit.ink, Some(0), what);
        }
    }
    Ok(())
}

/// Headings, gridlines and axes. The gridlines are kept aside: a level's name may break one.
pub(super) fn frames(
    axes: &Axes<'_>,
    sheet: &mut Sheet<'_>,
    panels: &[Panel],
    columns: usize,
) -> Result<Vec<Gridline>, Vec<Diagnostic>> {
    let job = axes.job;
    let chart = job.chart;
    let count = chart.series.len();
    let mut gridlines = Vec::new();
    for (n, (panel, series)) in panels.iter().zip(&chart.series).enumerate() {
        heading(job, sheet, n, (panel, series))?;
        let leftmost = n.checked_rem(columns) == Some(0);
        value_axis(axes, sheet, (n, panel), leftmost, &mut gridlines)?;
        // The x labels, and their tick marks, stand under the lowest panel of each column.
        if n.saturating_add(columns) >= count {
            x_axis(axes, sheet, (n, panel))?;
        }
    }
    Ok(gridlines)
}

/// The title of the x axis, under every column.
pub(super) fn x_title(
    job: &Job<'_>,
    sheet: &mut Sheet<'_>,
    set: Set,
    frame: Rect,
    (left_edge, under): (i32, i32),
) {
    let &Job {
        kit,
        ref note,
        ref name,
        ..
    } = job;
    let middle = left_edge.saturating_add(frame.x1) >> 1;
    let top = frame.y1.saturating_sub(under).saturating_add(2 * U);
    let y = top.saturating_add(baseline(&set, note));
    let what = ItemRef::Chart(name.clone(), ChartPart::XTitle);
    sheet.label(set, At::Centre, middle, y, kit.muted, Some(0), what);
}

/// Reference lines, then each panel's series.
pub(super) fn data(
    job: &Job<'_>,
    sheet: &mut Sheet<'_>,
    panels: &[Panel],
    scales: &Scales,
) -> Result<(), Vec<Diagnostic>> {
    let &Job { chart, .. } = job;
    let stroke_width = if scales.points.len() > DENSE {
        FINE_LINE
    } else {
        LINE
    };
    for (n, (panel, series)) in panels.iter().zip(&chart.series).enumerate() {
        reference_lines(job, sheet, panel, scales)?;
        series_line(sheet, (n, panel, series), scales, stroke_width);
    }
    Ok(())
}

pub(super) fn reference_lines(
    job: &Job<'_>,
    sheet: &mut Sheet<'_>,
    panel: &Panel,
    scales: &Scales,
) -> Result<(), Vec<Diagnostic>> {
    let &Job {
        figure, chart, kit, ..
    } = job;
    let place_y = |panel: &Panel, v: i128| scales.y(panel, v);
    let one = |d: Diagnostic| vec![d];
    for (l, level) in chart.lines.iter().enumerate() {
        let color = role(figure, chart, kit, level.color.as_ref()).map_err(one)?;
        let y = place_y(panel, level.y.value.parts());
        sheet.draw(OpKind::Rule {
            from: Point { x: panel.x0, y },
            to: Point { x: panel.x1, y },
            width: LEVEL,
            color: color.line,
            group: level_group(chart, l),
            dash: Some(LEVEL_DASH),
        });
    }
    Ok(())
}

/// One series in its panel: its runs, and dots at its gaps and its end.
pub(super) fn series_line(
    sheet: &mut Sheet<'_>,
    (n, panel, series): (usize, &Panel, &Series),
    scales: &Scales,
    stroke_width: i32,
) {
    let points = &scales.points;
    let place_x = |panel: &Panel, v: i128| scales.x(panel, v);
    let place_y = |panel: &Panel, v: i128| scales.y(panel, v);
    let mut runs: Vec<Vec<Point>> = vec![Vec::new()];
    for (at, v) in points.iter().zip(&series.values) {
        match v {
            Some(v) => {
                let point = Point {
                    x: place_x(panel, *at),
                    y: place_y(panel, v.parts()),
                };
                if let Some(run) = runs.last_mut() {
                    run.push(point);
                }
            }
            None => runs.push(Vec::new()),
        }
    }
    runs.retain(|r| !r.is_empty());
    let (color, group) = (panel.color.line, series_group(n));
    for run in &runs {
        if run.len() > 1 {
            sheet.draw(OpKind::Line {
                points: run.clone(),
                width: stroke_width,
                color,
                group,
            });
        }
    }
    let gaps = runs.len();
    for (r, run) in runs.iter().enumerate() {
        let mut marked = Vec::new();
        if r > 0 {
            marked.extend(run.first().copied());
        }
        if r.saturating_add(1) < gaps {
            marked.extend(run.last().copied());
        }
        marked.dedup();
        for centre in marked {
            sheet.draw(OpKind::Dot {
                centre,
                radius: GAP_DOT,
                color,
                group,
            });
        }
    }
    if series.end_label
        && let Some(&centre) = runs.last().and_then(|r| r.last())
    {
        sheet.draw(OpKind::Dot {
            centre,
            radius: END_DOT,
            color,
            group,
        });
    }
}
