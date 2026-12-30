//! Small multiples: each series in its own plot, on shared scales ([charts RFC, "Small
//! multiples"]). Every plot is the same size to the sub-unit, whatever is written in it.
//!
//! [charts RFC, "Small multiples"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-charts.md#small-multiples

use std::collections::BTreeSet;
use tympan_kernel::{Item, Role};
use tympan_model::chart::{Chart, Mark, Number};
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::drawing::{Op, OpKind};
use tympan_model::figure::Figure;
use tympan_model::geom::{Point, Rect};
use tympan_model::id::{ChartPart, ItemRef, ItemTable};
use tympan_model::kit::{ColorRole, Kit, Rgb8};
use tympan_model::placed::Placed;
use tympan_model::text::Measure;

use crate::place::colors::{no_colour, role};
use crate::place::frame::{baseline, box_rect, line_box, tabular, titles, too_wide, within_box};
use crate::place::geometry::{NOWHERE, U, down, mix, up};
use crate::place::groups::{level_group, mark_group, series_group};
use crate::place::line::Need;
use crate::place::look::{
    DENSE, END_DOT, FINE_LINE, GAP_DOT, HUES, LEVEL, LEVEL_DASH, LINE, QUIET, SIZE,
};
use crate::place::naming::{Marked, Plot, level_place, level_rows, name_mark};
use crate::place::sheet::obstacles::Obstacles;
use crate::place::sheet::{At, Set, Sheet, Spot, finished};
use crate::place::span;
use crate::place::words::{
    end_value, series_name, styled, with_level, with_unit, with_x_unit, worded,
};
use crate::place::yaxis::range;
use crate::scale;
use crate::scale::Tick;

/// Between two plots side by side, and between a row's plots and the next row's headings.
const BETWEEN_COLUMNS: i32 = 22 * U;
/// Between the x label at one plot's end and the nearest label of the next, at least.
const CLEAR: i32 = 8 * U;
const BETWEEN_ROWS: i32 = 24 * U;
/// From the top of a heading to the top of its plot.
const HEADING: i32 = 30 * U;
/// The default height a row adds once the single chart's height is passed.
const ROW: i32 = 150 * U;

/// The columns and rows of `count` panels in a box of `size`: the fewest rows whose panels are
/// still about three wide to two high.
fn grid(chart: &Chart) -> (usize, usize) {
    let count = chart.series.len().max(1);
    if let Some(columns) = &chart.columns {
        let columns = columns.value.clamp(1, count);
        return (columns, count.div_ceil(columns));
    }
    for rows in 1..=count {
        let columns = count.div_ceil(rows);
        let (width, height) = chart
            .size
            .as_ref()
            .map_or((SIZE.0, tall_for(rows)), |s| s.value);
        let wide = i64::from(width).checked_div(i64::try_from(columns).unwrap_or(1));
        let high = i64::from(height).checked_div(i64::try_from(rows).unwrap_or(1));
        // Five wide to four high, at the least.
        if wide.unwrap_or(0).saturating_mul(4) >= high.unwrap_or(0).saturating_mul(5) {
            return (columns, rows);
        }
    }
    (1, count)
}

fn tall_for(rows: usize) -> i32 {
    let rows = i32::try_from(rows).unwrap_or(i32::MAX);
    ROW.saturating_mul(rows).max(SIZE.1)
}

/// The size, in sub-units, of a chart box that states none.
#[must_use]
pub fn default_size(chart: &Chart) -> (i32, i32) {
    if chart.panels {
        (SIZE.0, tall_for(grid(chart).1))
    } else {
        SIZE
    }
}

/// The room between two columns of plots whose end labels reach `(left, right)` past them.
fn column_gap((left, right): (i32, i32)) -> i32 {
    BETWEEN_COLUMNS.max(left.saturating_add(right).saturating_add(CLEAR))
}

/// What the `t`th tick of x says: the last carries the unit.
fn x_label(chart: &Chart, ticks: &[Tick], t: usize) -> String {
    let label = ticks
        .get(t)
        .map_or_else(String::new, |tick| tick.label.clone());
    if t.saturating_add(1) == ticks.len() {
        with_x_unit(chart, label)
    } else {
        label
    }
}

/// One panel: its plot and the values drawn in it.
struct Panel {
    x0: i32,
    x1: i32,
    y0: i32,
    bottom: i32,
    /// The top of its heading.
    head: i32,
    bands: Vec<(i32, i32, ColorRole)>,
    /// Where a span's tint starts or ends inside the plot.
    edges: Vec<i32>,
    color: ColorRole,
}

impl Panel {
    fn inner(&self) -> Rect {
        Rect {
            x0: self.x0.saturating_add(2 * U),
            x1: self.x1.saturating_sub(2 * U),
            y0: self.y0,
            y1: self.bottom.saturating_sub(2 * U),
        }
    }

    fn plot<'a>(&'a self, canvas: i32, across: i32) -> Plot<'a> {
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

/// The colour of each panel: one hue for all, as their headings name them, unless a series
/// states its own.
#[expect(
    clippy::result_large_err,
    reason = "a diagnostic is what a run returns"
)]
fn hues(figure: &Figure, chart: &Chart, kit: &Kit) -> Result<Vec<ColorRole>, Diagnostic> {
    chart
        .series
        .iter()
        .map(|series| match &series.color {
            Some(color) => role(figure, chart, kit, Some(color)),
            None => {
                let first = HUES.first().copied().unwrap_or(QUIET);
                let found = kit.colors.iter().find(|(n, _)| n.as_str() == first);
                found.map(|(_, role)| *role).ok_or_else(|| {
                    let path = &series.column.path;
                    let mut diagnostic = Diagnostic::new(Code::K003, no_colour(kit, path, first));
                    let span = series.column.span;
                    diagnostic.subjects.push(figure.subject(None, path, span));
                    diagnostic
                })
            }
        })
        .collect()
}

#[expect(
    clippy::too_many_lines,
    reason = "the drawing is laid out from the top down, and each step needs the ones before"
)]
pub(super) fn place(
    figure: &Figure,
    chart: &Chart,
    kit: &Kit,
    measure: &dyn Measure,
) -> Result<Placed, Vec<Diagnostic>> {
    let one = |d: Diagnostic| vec![d];
    let mut sheet = Sheet {
        figure,
        measure,
        items: Vec::new(),
        table: ItemTable::default(),
        ops: Vec::new(),
    };
    let margin = kit.spacing.margin;
    let note = tabular(&kit.text.note);
    let edge = tabular(&kit.text.edge);
    let panel = kit.colors.iter().find(|(n, _)| n.as_str() == "panel");
    let panel = panel.map_or(kit.muted, |(_, role)| role.line);
    let grid_color = mix(kit.paper, panel, 55);
    let base = mix(kit.paper, kit.muted, 60);
    let mut strong = edge.clone();
    strong.weight = 700;

    let name = chart.name.value.clone();
    sheet.table.push(ItemRef::Box(name.clone()));
    sheet.items.push(Item {
        role: Role::Box,
        rect: NOWHERE,
        slot: NOWHERE,
        parent: None,
        edge: None,
    });
    let (width, height) = chart
        .size
        .as_ref()
        .map_or_else(|| default_size(chart), |s| s.value);
    let across = up(width);
    let (width, height) = (up(width), up(height));
    let left = margin.left;
    let (top, title_width) = titles(
        &mut sheet,
        figure,
        (&chart.name.value, chart.subtitle.as_ref()),
        kit,
        &note,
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

    // The rows and the columns of the plots, from the height first.
    let (columns, rows) = grid(chart);
    let count = chart.series.len();
    let mut first_top = frame.y0.saturating_add(4 * U);
    if let Some(title) = &chart.y.title {
        let set = sheet
            .set(&title.value, &note, &title.path, title.span)
            .map_err(one)?;
        let line = baseline(&set, &note);
        let deep = line_box(&set, &note);
        let what = ItemRef::Chart(name.clone(), ChartPart::YTitle);
        let y = frame.y0.saturating_add(line);
        sheet.label(set, At::Left, frame.x0, y, kit.muted, Some(0), what);
        first_top = first_top.saturating_add(up(deep).saturating_add(8 * U));
    }
    let titled = match &chart.x_title {
        Some(title) => Some(
            sheet
                .set(&title.value, &note, &title.path, title.span)
                .map_err(one)?,
        ),
        None => None,
    };
    let under = titled
        .as_ref()
        .map_or(0, |set| up(line_box(set, &note)).saturating_add(4 * U));
    // As many ticks as a plot of about this width takes.
    let about = width.checked_div(i32::try_from(columns).unwrap_or(1).max(1));
    let about = about.unwrap_or(width).checked_div(56 * U).unwrap_or(1);
    let about = usize::try_from(about).unwrap_or(1).saturating_add(1);
    let dated = scale::x_ticks(&chart.x, about)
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
            .set(label, &note, &chart.name.path, chart.span)
            .map_err(one)?;
        sheet.stacked(&mut set, label, &note);
        y_width = y_width.max(set.width());
    }
    let after = frame.x0.saturating_add(y_width).saturating_add(11 * U - 1);
    let left_edge = down(after).saturating_add(U >> 1);
    let columns_i = i32::try_from(columns).unwrap_or(1).max(1);
    let points = scale::points(&chart.x);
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
        ticks = scale::x_ticks(&chart.x, most);
        for (t, tick) in ticks.iter().enumerate() {
            let at = scale::along(tick.at, first, last, wide).unwrap_or(0);
            let written = x_label(chart, &ticks, t);
            let mut half = sheet
                .set(&written, &note, &chart.name.path, chart.span)
                .map_err(one)?
                .width()
                >> 1;
            if let Some(period) = &tick.period {
                let set = sheet
                    .set(period, &strong, &chart.name.path, chart.span)
                    .map_err(one)?;
                half = half.max(set.width() >> 1);
            }
            let half = up(half.saturating_add(U));
            reach.0 = reach.0.max(half.saturating_sub(at));
            reach.1 = reach.1.max(half.saturating_sub(wide.saturating_sub(at)));
        }
    }
    let between = column_gap(reach);

    let colors = hues(figure, chart, kit).map_err(one)?;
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
    let measured = |v: i128| if y.log { scale::log(v) } else { v };
    let (low, high) = (measured(y.low), measured(y.high));
    let place_y = |panel: &Panel, v: i128| {
        scale::along(measured(v), low, high, tall)
            .map_or(panel.bottom, |d| panel.bottom.saturating_sub(d))
    };
    let place_x = |panel: &Panel, v: i128| {
        scale::along(v, first, last, wide).map_or(panel.x0, |d| panel.x0.saturating_add(d))
    };

    // Spans lie under everything, then bands: every panel's spans first.
    let tints = span::tints(figure, chart, kit)?;
    for panel in &mut panels {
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
    for panel in &mut panels {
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

    // Headings, gridlines and axes. The gridlines are kept aside: a level's name may break one.
    let mut gridlines: Vec<(usize, (i32, i32), i32)> = Vec::new();
    for (n, (panel, series)) in panels.iter().zip(&chart.series).enumerate() {
        let shown = series_name(figure, series);
        let heading = sheet
            .set(&shown.value, &strong, &shown.path, shown.span)
            .map_err(one)?;
        let line = panel.head.saturating_add(baseline(&heading, &strong));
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
                .set(&text, &edge, &series.column.path, series.column.span)
                .map_err(one)?;
            let what = ItemRef::Chart(name.clone(), ChartPart::SeriesValue(n));
            sheet.label(value, At::Left, after, line, kit.muted, Some(0), what);
        }

        if y.log && !y.ticks.contains(&y.low) {
            sheet.rule((panel.x0, panel.bottom), (panel.x1, panel.bottom), base);
        }
        let leftmost = n.checked_rem(columns) == Some(0);
        for (t, (&tick, label)) in y.ticks.iter().zip(&labels).enumerate() {
            let mut at = place_y(panel, tick);
            if y.log && at != panel.bottom {
                at = down(at).saturating_add(U >> 1);
            }
            if at == panel.bottom {
                sheet.rule((panel.x0, at), (panel.x1, at), base);
            } else {
                gridlines.push((sheet.ops.len(), (panel.x0, panel.x1), at));
                sheet.rule((panel.x0, at), (panel.x1, at), grid_color);
            }
            if !leftmost {
                continue;
            }
            let mut set = sheet
                .set(label, &note, &chart.name.path, chart.span)
                .map_err(one)?;
            sheet.stacked(&mut set, label, &note);
            let what = ItemRef::Chart(name.clone(), ChartPart::PanelYTick(n, t));
            let y = at.saturating_add(set.line.ink.y0.saturating_abs() >> 1);
            let right = panel.x0.saturating_sub(10 * U);
            sheet.label(set, At::Right, right, y, kit.muted, Some(0), what);
        }
        // The x labels, and their tick marks, stand under the lowest panel of each column.
        if n.saturating_add(columns) < count {
            continue;
        }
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
            let written = x_label(chart, &ticks, t);
            let set = sheet
                .set(&written, &note, &chart.name.path, chart.span)
                .map_err(one)?;
            let what = ItemRef::Chart(name.clone(), ChartPart::PanelXTick(n, t));
            let y = panel.bottom.saturating_add(22 * U);
            let (side, x) = within_box(&set, at, held);
            sheet.label(set, side, x, y, kit.muted, Some(0), what);
            if let Some(period) = &tick.period {
                let set = sheet
                    .set(period, &strong, &chart.name.path, chart.span)
                    .map_err(one)?;
                let what = ItemRef::Chart(name.clone(), ChartPart::PanelXPeriod(n, t));
                let y = panel.bottom.saturating_add(40 * U);
                let (side, x) = within_box(&set, at, held);
                sheet.label(set, side, x, y, kit.ink, Some(0), what);
            }
        }
    }
    if let Some(set) = titled {
        let middle = left_edge.saturating_add(frame.x1) >> 1;
        let top = frame.y1.saturating_sub(under).saturating_add(2 * U);
        let y = top.saturating_add(baseline(&set, &note));
        let what = ItemRef::Chart(name.clone(), ChartPart::XTitle);
        sheet.label(set, At::Centre, middle, y, kit.muted, Some(0), what);
    }

    // Reference lines, then each panel's series.
    let stroke_width = if points.len() > DENSE {
        FINE_LINE
    } else {
        LINE
    };
    for (n, (panel, series)) in panels.iter().zip(&chart.series).enumerate() {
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

    // Every marked point first, then their names.
    let marked = |mark: &Mark| {
        let series = chart.series.get(mark.series)?;
        let value = series.values.get(mark.row).copied().flatten()?;
        let panel = panels.get(mark.series)?;
        let at = Point {
            x: place_x(panel, *points.get(mark.row)?),
            y: place_y(panel, value.parts()),
        };
        Some((panel, series, value, at))
    };
    for (n, mark) in chart.marks.iter().enumerate() {
        if let Some((panel, _, _, centre)) = marked(mark) {
            sheet.draw(OpKind::Dot {
                centre,
                radius: END_DOT,
                color: panel.color.line,
                group: mark_group(chart, n),
            });
        }
    }
    for (n, mark) in chart.marks.iter().enumerate() {
        let Some((panel, series, value, at)) = marked(mark) else {
            continue;
        };
        let point = Marked {
            n,
            mark,
            series,
            value,
            at,
            color: panel.color.line,
        };
        name_mark(
            &mut sheet,
            chart,
            kit,
            &panel.plot(canvas.x1, across),
            &point,
        )?;
    }

    // A line or band is named once: in the last panel of the first row, or in the next that
    // has a free place. A span is named once too, over the data of the first plot that has
    // room. A name may stand over a gridline, which then stops for it.
    let seen: Vec<Op> = sheet
        .ops
        .iter()
        .enumerate()
        .filter(|(n, _)| !gridlines.iter().any(|g| g.0 == *n))
        .map(|(_, op)| op.clone())
        .collect();
    let lines = Obstacles::of(&seen, canvas.x1);
    let clearance = kit.spacing.clearance;
    let start = columns.min(count).saturating_sub(1);
    let order: Vec<&Panel> = panels
        .iter()
        .skip(start)
        .chain(panels.iter().take(start))
        .collect();
    // A span's name is tied to its place along x, so it is placed before the level names.
    for name_of in span::names(&sheet, figure, chart, kit, &strong)? {
        let Some(span) = chart.spans.get(name_of.span) else {
            continue;
        };
        let (from, to) = span.x.value;
        let width = name_of.set.width();
        if width > wide {
            let at = span
                .label
                .as_ref()
                .map_or((chart.name.path.as_str(), chart.span), |l| {
                    (l.path.as_str(), l.span)
                });
            return Err(vec![too_wide(figure, at, width, wide, false)]);
        }
        let Some((x, y_at)) = span_place(
            &sheet,
            &lines,
            &name_of.set,
            &panels,
            (from, to),
            &place_x,
            clearance,
        ) else {
            continue;
        };
        let part = ChartPart::Band(chart.bands.len().saturating_add(name_of.span));
        let what = ItemRef::Chart(name.clone(), part);
        sheet.label(name_of.set, At::Left, x, y_at, name_of.color, Some(0), what);
    }
    let mut named = Vec::new();
    for (n, level) in chart.lines.iter().enumerate() {
        let Some(label) = &level.label else { continue };
        let value = worded(chart, level.y.value, y.places);
        let color = role(figure, chart, kit, level.color.as_ref()).map_err(one)?;
        let text = with_level(figure, &label.value, &value);
        named.push((None, level.y.value, text, label, ChartPart::Line(n), color));
    }
    for (n, band) in chart.bands.iter().enumerate() {
        let Some(label) = &band.label else { continue };
        let (from, to) = band.y.value;
        let from_written = styled(from, y.places.max(from.places()));
        let range = format!("{from_written} to {}", worded(chart, to, y.places));
        let color = role(figure, chart, kit, band.color.as_ref()).map_err(one)?;
        let text = with_level(figure, &label.value, &range);
        named.push((Some(n), to, text, label, ChartPart::Band(n), color));
    }
    for (band, level, text, label, part, color) in named {
        let set = sheet
            .set(&text, &strong, &label.path, label.span)
            .map_err(one)?;
        let rows_in = |panel: &Panel| {
            let edges = band.and_then(|n| panel.bands.get(n));
            level_rows(
                edges.map(|&(top, foot, _)| (top, foot)),
                place_y(panel, level.parts()),
            )
        };
        let found = [
            crate::place::geometry::mark_air(canvas.x1),
            crate::place::geometry::EASE,
        ]
        .into_iter()
        .find_map(|ease| {
            order.iter().find_map(|panel| {
                let plot = panel.plot(canvas.x1, across);
                level_place(
                    &sheet,
                    &lines,
                    &set,
                    &rows_in(panel),
                    &plot,
                    (clearance, ease),
                )
            })
        });
        // With no free place it is written where it would first be, and refused there.
        let Some((side, x, y_at)) = found.or_else(|| {
            let panel = order.first()?;
            let row = rows_in(panel).first().copied()?;
            Some((At::Left, panel.x0.saturating_add(8 * U), row))
        }) else {
            continue;
        };
        let what = ItemRef::Chart(name.clone(), part);
        sheet.label(set, side, x, y_at, color.text, Some(0), what);
    }

    // The gridlines again, under everything but the bands, broken where a name stands.
    let taken: BTreeSet<usize> = gridlines.iter().map(|g| g.0).collect();
    let mut kept = Vec::with_capacity(sheet.ops.len());
    for (n, op) in std::mem::take(&mut sheet.ops).into_iter().enumerate() {
        if !taken.contains(&n) {
            kept.push(op);
        }
    }
    sheet.ops = kept;
    let mut under = Vec::new();
    for &(_, ends, at) in &gridlines {
        under.extend(sheet.broken(ends, &[at], grid_color, 3 * U));
    }
    let tinted = chart.bands.len().saturating_add(chart.spans.len());
    let tinted = tinted.saturating_mul(count);
    sheet.ops.splice(tinted..tinted, under);

    if y.log {
        let minor = scale::log_minor(y.low, y.high, &y.ticks);
        for panel in &panels {
            let heights: Vec<i32> = minor
                .iter()
                .map(|&v| down(place_y(panel, v)).saturating_add(U >> 1))
                .collect();
            sheet.between(
                (panel.x0, panel.x1),
                &heights,
                mix(kit.paper, panel_line(kit), 30),
                3 * U,
            );
        }
    }
    Ok(finished(sheet, canvas, kit)?.with_axis(axis))
}

/// Where the name of a span can stand: over the data in the first plot, as they are read, that
/// has a free place there within the span's tint, or else by it; then under the data in the
/// same way. With no free place it is written where it would first be, and refused there.
fn span_place(
    sheet: &Sheet<'_>,
    lines: &Obstacles,
    set: &Set,
    panels: &[Panel],
    (from, to): (i128, i128),
    place_x: &dyn Fn(&Panel, i128) -> i32,
    clearance: i32,
) -> Option<(i32, i32)> {
    let width = set.width();
    let mut places = Vec::new();
    for over in [true, false] {
        for panel in panels {
            let (near, far) = (place_x(panel, from), place_x(panel, to));
            let last = panel.x1.saturating_sub(width).max(panel.x0);
            let centred = (near.saturating_add(far) >> 1).saturating_sub(width >> 1);
            let starts = [
                centred,
                near.saturating_add(6 * U),
                far.saturating_sub(width.saturating_add(6 * U)),
            ];
            let rows = if over {
                [16 * U, 34 * U].map(|d| panel.y0.saturating_add(d))
            } else {
                [9 * U, 27 * U].map(|d| panel.bottom.saturating_sub(d))
            };
            for y in rows {
                for x in starts.map(|x| x.clamp(panel.x0, last)) {
                    let inside = x >= near && x.saturating_add(width) <= far;
                    places.push((over, panel, x, y, inside));
                }
            }
        }
    }
    let free = |place: &&(bool, &Panel, i32, i32, bool)| {
        let &(_, panel, x, y, _) = *place;
        let area = Rect {
            x0: panel.x0,
            x1: panel.x1,
            ..panel.inner()
        };
        let spot = Spot {
            set,
            at: At::Left,
            x,
            y,
        };
        sheet.free(lines, &[spot], area, clearance)
    };
    let among = |over: bool| {
        let here = places.iter().filter(move |p| p.0 == over).filter(free);
        here.clone().find(|p| p.4).or_else(|| {
            let mut here = here;
            here.next()
        })
    };
    among(true)
        .or_else(|| among(false))
        .or_else(|| places.first())
        .map(|&(_, _, x, y, _)| (x, y))
}

fn panel_line(kit: &Kit) -> Rgb8 {
    let panel = kit.colors.iter().find(|(n, _)| n.as_str() == "panel");
    panel.map_or(kit.muted, |(_, role)| role.line)
}
