//! A line, area or scatter chart in one plot.

use std::collections::BTreeSet;
use tympan_kernel::{Item, Role};
use tympan_model::chart::{Chart, Kind, Mark, Number, Series};
use tympan_model::diag::Diagnostic;
use tympan_model::drawing::{Op, OpKind};
use tympan_model::figure::Figure;
use tympan_model::geom::{Point, Rect};
use tympan_model::id::{ChartPart, ItemRef, ItemTable};
use tympan_model::kit::{ColorRole, Kit, Rgb8};
use tympan_model::placed::Placed;
use tympan_model::text::Measure;

use crate::place::area;
use crate::place::colors::{colors, role};
use crate::place::frame::{baseline, box_rect, line_box, tabular, titles, too_wide, within_box};
use crate::place::geometry::{EASE, NOWHERE, U, down, mark_air, mix, up};
use crate::place::groups::{band_group, level_group, mark_group, series_group};
use crate::place::look::{
    DENSE, END_DOT, FINE_LINE, GAP_DOT, LEAST_DOT, LEVEL, LEVEL_DASH, LINE, SIZE,
};
use crate::place::naming::spread::spread;
use crate::place::naming::{Level, Marked, Plot, level_place, name_mark};
use crate::place::range;
use crate::place::scatter;
use crate::place::sheet::obstacles::Obstacles;
use crate::place::sheet::{At, Set, Sheet, Spot, finished};
use crate::place::span;
use crate::place::stack;
use crate::place::words::{
    along_x, end_value, series_name, styled, with_level, with_unit, with_x_unit, worded,
};
use crate::place::yaxis::{range, steps_that_fit};
use crate::scale;
use crate::scale::Tick;

/// From the plot to the names, with one name and with several, whose leaders need room to fan.
pub(super) const GAP_ONE: i32 = 13 * U;

pub(super) const GAP_FAN: i32 = 22 * U;

/// A series that ends this far short of the right edge is named beside its last point.
pub(super) const SHORT: i32 = 24 * U;

/// What a drawing is given room for beyond its first.
#[derive(Default)]
pub(super) struct Need {
    /// The lines (`false`) and bands (`true`) whose names stand outside the plot, in the
    /// column of names at the right.
    pub(super) outside: BTreeSet<(bool, usize)>,
    /// The layers of a stack whose names stand there too.
    pub(super) layers: BTreeSet<usize>,
    /// Steps added above the data, where `to` is not stated.
    pub(super) higher: u32,
}

/// What a drawing found no room for.
#[derive(Default)]
pub(super) struct Short {
    pub(super) outside: Vec<(bool, usize)>,
    pub(super) layers: Vec<usize>,
    pub(super) higher: bool,
}

impl Need {
    /// Makes room for what was short; whether that changes anything.
    pub(super) fn take(&mut self, short: &Short) -> bool {
        let mut more = false;
        for &name in &short.outside {
            more |= self.outside.insert(name);
        }
        for &layer in &short.layers {
            more |= self.layers.insert(layer);
        }
        if short.higher && self.higher < 2 {
            self.higher = self.higher.saturating_add(1);
            more = true;
        }
        more
    }
}

/// A name in the column at the right of the plot: of a series with its last value, of a line or
/// of a band.
pub(super) struct Entry {
    /// Where the plot's part of it ends.
    pub(super) end: Point,
    pub(super) line: Rgb8,
    pub(super) group: usize,
    pub(super) name: (Set, Rgb8, ItemRef),
    pub(super) value: Option<(Set, Rgb8, ItemRef)>,
}

pub(super) struct Trace {
    /// The unbroken runs of points.
    pub(super) runs: Vec<Vec<Point>>,
    pub(super) color: ColorRole,
    /// The name and the last value, unless the series asks for none.
    pub(super) end: Option<(Set, Set)>,
}

impl Trace {
    pub(super) fn last(&self) -> Point {
        self.runs
            .last()
            .and_then(|r| r.last())
            .copied()
            .unwrap_or_default()
    }
}

/// The unbroken runs of a series' points.
pub(super) fn runs(
    points: &[i128],
    series: &Series,
    place_x: impl Fn(i128) -> i32,
    place_y: impl Fn(i128) -> i32,
) -> Vec<Vec<Point>> {
    let mut runs: Vec<Vec<Point>> = vec![Vec::new()];
    for (at, v) in points.iter().zip(&series.values) {
        match v {
            Some(v) => {
                let point = Point {
                    x: place_x(*at),
                    y: place_y(v.parts()),
                };
                if let Some(run) = runs.last_mut() {
                    run.push(point);
                }
            }
            None => runs.push(Vec::new()),
        }
    }
    runs.retain(|r| !r.is_empty());
    runs
}

/// One drawing of the chart with the room `need` gives, and what it found no room for.
pub(super) fn drawn(
    figure: &Figure,
    chart: &Chart,
    kit: &Kit,
    measure: &dyn Measure,
    need: &Need,
) -> Result<(Placed, Short), Vec<Diagnostic>> {
    let mut short = Short::default();
    let one = |d: Diagnostic| vec![d];
    let mut sheet = Sheet {
        figure,
        measure,
        items: Vec::new(),
        table: ItemTable::default(),
        ops: Vec::new(),
    };
    let text = &kit.text;
    let margin = kit.spacing.margin;
    let note = tabular(&text.note);
    let edge = tabular(&text.edge);
    // The approved look: gridlines faint, the line under them all darker, end names bold.
    let panel = kit.colors.iter().find(|(n, _)| n.as_str() == "panel");
    let panel = panel.map_or(kit.muted, |(_, role)| role.line);
    let grid = mix(kit.paper, panel, 55);
    let base = mix(kit.paper, kit.muted, 60);
    let mut strong = edge.clone();
    strong.weight = 700;

    // The chart box is item 0; it gets its rectangle once the head is measured.
    let name = chart.name.value.clone();
    sheet.table.push(ItemRef::Box(name.clone()));
    sheet.items.push(Item {
        role: Role::Box,
        rect: NOWHERE,
        slot: NOWHERE,
        parent: None,
        edge: None,
    });

    let (width, height) = chart.size.as_ref().map_or(SIZE, |s| s.value);
    let across_chart = up(width);
    let (width, height) = (up(width), up(height));
    let left = margin.left;
    let (top, title_width) = titles(
        &mut sheet,
        figure,
        (&chart.name.value, chart.subtitle.as_ref()),
        kit,
        &note,
    )?;
    let hues = colors(figure, chart, kit).map_err(one)?;
    // Points are named in a line of keys right under the subtitle.
    let within = (left, left.saturating_add(width));
    let keys = scatter::keys(&sheet, (figure, chart, kit), (&strong, &note), top, within)?;
    let (box_top, head) = keys.span(top);
    let frame = Rect {
        x0: left,
        y0: box_top,
        x1: left.saturating_add(width),
        // The keys take no height from a plot whose size nobody stated.
        y1: if chart.size.is_none() { head } else { top }.saturating_add(height),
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

    let y = range(figure, chart, need, 6, steps_that_fit(chart))?;
    let axis_places = y.places;
    let points = scale::points(&chart.x);

    // Room to the left for the y labels, to the right for the names, below for the x labels.
    let mut y_labels = Vec::new();
    let mut y_width = 0;
    let mut written: Vec<String> = y
        .ticks
        .iter()
        .map(|&t| {
            let n = Number::from_parts(t);
            n.map_or_else(String::new, |n| {
                n.written(if y.log { n.places() } else { y.places })
            })
        })
        .collect();
    written.iter_mut().for_each(scale::group_four);
    let axis: Vec<String> = written.iter().map(|w| scale::minus(w)).collect();
    let top = y.ticks.len().saturating_sub(1);
    for (n, (&tick, written)) in y.ticks.iter().zip(written).enumerate() {
        let written = scale::minus(&written);
        // A unit is seen at least once: on the topmost label of the axis.
        let written = if n == top {
            with_unit(chart, written)
        } else {
            written
        };
        let mut set = sheet
            .set(&written, &note, &chart.name.path, chart.span)
            .map_err(one)?;
        sheet.stacked(&mut set, &written, &note);
        y_width = y_width.max(set.width());
        y_labels.push((tick, set));
    }
    let mut names = Vec::new();
    let mut end_width = 0;
    let stacked = stack::is(chart);
    for series in &chart.series {
        if !series.end_label || stacked || scatter::is(chart) {
            names.push(None);
            continue;
        }
        let shown = series_name(figure, series);
        let name_set = sheet
            .set(&shown.value, &strong, &shown.path, shown.span)
            .map_err(one)?;
        let written = end_value(chart, series, false).unwrap_or_default();
        // A single number keeps the font's own spacing: only a column of them is evened.
        let value_set = sheet
            .set(&written, &edge, &series.column.path, series.column.span)
            .map_err(one)?;
        let pair = name_set.width().saturating_add(6 * U);
        end_width = end_width.max(pair.saturating_add(value_set.width()));
        names.push(Some((name_set, value_set)));
    }

    // A stack is named in its layers; those with no room there, at the right.
    let mut in_layers = Vec::new();
    let mut beside_layers = Vec::new();
    let layered = chart.series.iter().enumerate();
    for (n, series) in layered.filter(|(_, s)| stacked && s.end_label) {
        let shown = series_name(figure, series);
        let set = sheet
            .set(&shown.value, &strong, &shown.path, shown.span)
            .map_err(one)?;
        if need.layers.contains(&n) {
            end_width = end_width.max(set.width());
            beside_layers.push((n, set));
        } else {
            in_layers.push((n, set));
        }
    }

    // The names of the lines and bands, and those of them that stand outside the plot.
    let mut levels_named = Vec::new();
    for (n, level) in chart.lines.iter().enumerate() {
        let Some(label) = &level.label else { continue };
        let value = worded(chart, level.y.value, axis_places);
        levels_named.push(Level {
            key: (false, n),
            label,
            text: with_level(figure, &label.value, &value),
            part: ChartPart::Line(n),
            color: role(figure, chart, kit, level.color.as_ref()).map_err(one)?,
        });
    }
    for (n, band) in chart.bands.iter().enumerate() {
        let Some(label) = &band.label else { continue };
        let (low, high) = band.y.value;
        let low = styled(low, axis_places.max(low.places()));
        let range = format!("{low} to {}", worded(chart, high, axis_places));
        levels_named.push(Level {
            key: (true, n),
            label,
            text: with_level(figure, &label.value, &range),
            part: ChartPart::Band(n),
            color: role(figure, chart, kit, band.color.as_ref()).map_err(one)?,
        });
    }
    // Ranges between columns are numbered after the bands among names, and after the spans too
    // among the chart's parts.
    let first_range = chart.bands.len();
    for (n, range) in chart.ranges.iter().enumerate() {
        let Some(label) = &range.label else { continue };
        let part = first_range.saturating_add(chart.spans.len());
        levels_named.push(Level {
            key: (true, first_range.saturating_add(n)),
            label,
            text: label.value.clone(),
            part: ChartPart::Band(part.saturating_add(n)),
            color: role(figure, chart, kit, range.color.as_ref()).map_err(one)?,
        });
    }
    let (outside, inside): (Vec<_>, Vec<_>) = levels_named
        .into_iter()
        .partition(|l| need.outside.contains(&l.key));
    let mut outside_sets = Vec::new();
    for level in outside {
        let set = sheet
            .set(&level.text, &strong, &level.label.path, level.label.span)
            .map_err(one)?;
        if set.width() > across_chart >> 1 {
            let at = level.label;
            let found = too_wide(
                figure,
                (&at.path, at.span),
                set.width(),
                across_chart,
                false,
            );
            return Err(vec![found]);
        }
        end_width = end_width.max(set.width());
        outside_sets.push((level, set));
    }
    if end_width > across_chart >> 1 {
        let at = &chart.name;
        let found = too_wide(
            figure,
            (&at.path, chart.span),
            end_width,
            across_chart,
            true,
        );
        return Err(vec![found]);
    }

    let mut plot_top = head.saturating_add(8 * U);
    if let Some(title) = &chart.y.title {
        let set = sheet
            .set(&title.value, &note, &title.path, title.span)
            .map_err(one)?;
        let line = baseline(&set, &note);
        let deep = line_box(&set, &note);
        let what = ItemRef::Chart(name.clone(), ChartPart::YTitle);
        let parent = Some(0);
        sheet.label(
            set,
            At::Left,
            frame.x0,
            head.saturating_add(line),
            kit.muted,
            parent,
            what,
        );
        plot_top = plot_top.saturating_add(up(deep).saturating_add(8 * U));
    }
    // Gridlines are centred on the half unit, so that at 1x one fills one pixel.
    let after = frame.x0.saturating_add(y_width).saturating_add(11 * U - 1);
    let x0 = down(after).saturating_add(U >> 1);
    let entries = if stacked {
        beside_layers.len()
    } else {
        names.iter().flatten().count()
    };
    let gap = if entries.saturating_add(outside_sets.len()) > 1 {
        GAP_FAN
    } else {
        GAP_ONE
    };
    // With no names the plot takes the box, less a dot's radius.
    let beside = if end_width > 0 {
        end_width.saturating_add(gap)
    } else {
        6 * U
    };
    let before = frame.x1.saturating_sub(beside);
    let x1 = down(before).saturating_add(U >> 1);
    let room = x1.saturating_sub(x0).max(U);
    let mut widest = if points.len() > 1 { 72 * U } else { U };
    // The last label carries the x axis's unit, so ticks stand further apart for a long one.
    if chart.x_unit.is_some() {
        let written = along_x(chart, chart.x.len().saturating_sub(1));
        let set = sheet
            .set(&written, &note, &chart.name.path, chart.span)
            .map_err(one)?;
        let need = set.width().saturating_add(set.width() >> 1);
        widest = widest.max(need.saturating_add(8 * U));
    }
    let most = usize::try_from(room.checked_div(widest.max(U)).unwrap_or(1))
        .unwrap_or(1)
        .saturating_add(1);
    // The names of spans stand in rows over the plot.
    let span_names = span::names(&sheet, figure, chart, kit, &strong)?;
    let axis_x = scatter::Axis::of(chart, &points, most);
    let place_x = |v: i128| axis_x.place(v, (x0, x1));
    let middle = |n: usize| {
        let ends = chart.spans.get(n).map(|s| s.x.value);
        let (from, to) = ends.unwrap_or((axis_x.low, axis_x.low));
        place_x(from).saturating_add(place_x(to)) >> 1
    };
    let (span_places, span_rows) = span::rows(figure, chart, &span_names, middle, (x0, x1))?;
    let header = match i32::try_from(span_rows).unwrap_or(0) {
        0 => 0,
        rows => rows
            .saturating_mul(span::row_height(&span_names, &strong))
            .saturating_add(4 * U),
    };
    plot_top = plot_top.saturating_add(header);
    let ticks: &[Tick] = &axis_x.ticks;
    let periods = ticks.iter().any(|t| t.period.is_some());
    // The title of the x axis stands under its labels.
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
    let below = if periods { 46 * U } else { 28 * U };
    let below = below.saturating_add(under);
    let bottom = down(frame.y1.saturating_sub(below)).saturating_add(U >> 1);
    // A height of a whole number of units to each step puts every tick on a gridline exactly.
    let steps = i32::try_from(y.ticks.len().saturating_sub(1))
        .unwrap_or(1)
        .max(1);
    let tall = down(bottom.saturating_sub(plot_top)).max(U);
    let each = tall.div_euclid(U).checked_div(steps).unwrap_or(1).max(1);
    // The steps of a log axis are not all of one size.
    let tall = if y.log {
        tall
    } else {
        each.saturating_mul(steps).saturating_mul(U)
    };
    let y0 = bottom.saturating_sub(tall);
    let measured = |v: i128| if y.log { scale::log(v) } else { v };
    let (low, high) = (measured(y.low), measured(y.high));
    let place_y = |v: i128| {
        scale::along(measured(v), low, high, tall).map_or(bottom, |d| bottom.saturating_sub(d))
    };

    // Spans lie under everything, then bands.
    // Where a span's tint starts or ends inside the plot: a name reads better on one side.
    let mut edges = Vec::new();
    for (span, fill) in chart.spans.iter().zip(span::tints(figure, chart, kit)?) {
        let (from, to) = span.x.value;
        let (near, far) = (place_x(from), place_x(to));
        edges.extend([near, far].into_iter().filter(|&x| x0 < x && x < x1));
        let corner = |x: i32, y: i32| Point { x, y };
        sheet.draw(OpKind::Polygon {
            points: vec![
                corner(near, y0),
                corner(far, y0),
                corner(far, bottom),
                corner(near, bottom),
            ],
            fill,
        });
    }
    span::label(
        &mut sheet,
        chart,
        span_names,
        &span_places,
        y0.saturating_sub(header),
        &strong,
        |set| baseline(set, &strong),
    );
    let mut bands = Vec::new();
    for band in &chart.bands {
        let color = role(figure, chart, kit, band.color.as_ref()).map_err(one)?;
        let (low, high) = band.y.value;
        let (top, foot) = (place_y(high.parts()), place_y(low.parts()));
        let corner = |x: i32, y: i32| Point { x, y };
        sheet.draw(OpKind::Polygon {
            points: vec![
                corner(x0, top),
                corner(x1, top),
                corner(x1, foot),
                corner(x0, foot),
            ],
            fill: mix(kit.paper, color.line, 14),
        });
        bands.push((top, foot, color));
    }

    let mut ranges = Vec::new();
    let mut painted = Vec::new();
    for (n, asked) in chart.ranges.iter().enumerate() {
        let color = role(figure, chart, kit, asked.color.as_ref()).map_err(one)?;
        let runs = range::runs(&points, asked, place_x, place_y);
        let at = first_range.saturating_add(chart.spans.len());
        let group = band_group(chart, at.saturating_add(n));
        let (step, steps) = range::step(&chart.ranges, n);
        let fills = range::tints(kit.paper, color, steps);
        let fill = fills.get(step).copied().unwrap_or(kit.paper);
        let ops: Vec<Op> = runs
            .iter()
            .map(|run| run.op(fill, color.line, group, step))
            .collect();
        painted.push((step, ops));
        ranges.push((runs, group));
    }
    // Of ranges inside one another the widest is painted first.
    painted.sort_by_key(|&(step, _)| step);
    sheet.ops.extend(painted.into_iter().flat_map(|p| p.1));
    // The runs of the ranges that range `n` holds.
    let held_by = |n: usize| -> Vec<&range::Run> {
        let inner = ranges.iter().enumerate();
        inner
            .filter(|(m, _)| range::holders(&chart.ranges, *m).any(|h| h == n))
            .flat_map(|(_, (runs, _))| runs)
            .collect()
    };

    // An area lies under the gridlines, so that its values can be read off them. A stack is
    // solid, and they stop at it.
    let layers = if stacked {
        stack::layers(&points, chart, place_x, place_y)
    } else {
        Vec::new()
    };
    for ((n, layer), hue) in layers.iter().enumerate().zip(&hues) {
        sheet
            .ops
            .push(layer.op(hue.solid, hue.line, series_group(n), 0));
    }
    if chart.kind == Kind::Area && !stacked {
        for ((n, series), hue) in chart.series.iter().enumerate().zip(&hues) {
            let fill = area::tint(kit, hue);
            for run in runs(&points, series, place_x, place_y) {
                sheet
                    .ops
                    .extend(area::under(&run, place_y(0), fill, series_group(n)));
            }
        }
    }
    // The dark line is the foot of an area, zero, and of any other chart the lowest.
    let foot = if chart.kind == Kind::Area {
        place_y(0)
    } else {
        bottom
    };

    if y.log && !y.ticks.contains(&y.low) {
        sheet.rule((x0, bottom), (x1, bottom), base);
    }
    for (n, (tick, set)) in y_labels.into_iter().enumerate() {
        let mut at = place_y(tick);
        // A gridline on a half unit fills one pixel; the data keeps its exact place.
        if y.log && at != bottom {
            at = down(at).saturating_add(U >> 1);
        }
        let color = if at == foot { base } else { grid };
        match layers.last() {
            Some(top) if at != foot => {
                for (from, to) in stack::open(&top.upper, at, (x0, x1)) {
                    sheet.rule((from, at), (to, at), color);
                }
            }
            _ => sheet.rule((x0, at), (x1, at), color),
        }
        let what = ItemRef::Chart(name.clone(), ChartPart::YTick(n));
        let y = at.saturating_add(set.line.unfitted.y0.saturating_abs() >> 1);
        let right = x0.saturating_sub(10 * U);
        sheet.label(set, At::Right, right, y, kit.muted, Some(0), what);
    }
    if let Some(set) = titled {
        let middle = x0.saturating_add(x1) >> 1;
        let top = frame.y1.saturating_sub(under).saturating_add(2 * U);
        let y = top.saturating_add(baseline(&set, &note));
        let what = ItemRef::Chart(name.clone(), ChartPart::XTitle);
        sheet.label(set, At::Centre, middle, y, kit.muted, Some(0), what);
    }
    for (n, tick) in ticks.iter().enumerate() {
        let at = place_x(tick.at);
        let at = down(at).saturating_add(U >> 1);
        sheet.rule((at, bottom), (at, bottom.saturating_add(5 * U)), base);
        // A unit is seen at least once: on the last label of the axis.
        let written = if n.saturating_add(1) == ticks.len() {
            with_x_unit(chart, tick.label.clone())
        } else {
            tick.label.clone()
        };
        let set = sheet
            .set(&written, &note, &chart.name.path, chart.span)
            .map_err(one)?;
        let what = ItemRef::Chart(name.clone(), ChartPart::XTick(n));
        let y = bottom.saturating_add(22 * U);
        // A label that would leave the box ends at its edge.
        let (side, x) = within_box(&set, at, frame);
        sheet.label(set, side, x, y, kit.muted, Some(0), what);
        if let Some(period) = &tick.period {
            let set = sheet
                .set(period, &strong, &chart.name.path, chart.span)
                .map_err(one)?;
            let what = ItemRef::Chart(name.clone(), ChartPart::XPeriod(n));
            let y = bottom.saturating_add(40 * U);
            let (side, x) = within_box(&set, at, frame);
            sheet.label(set, side, x, y, kit.ink, Some(0), what);
        }
    }

    for &at in &axis_x.minor {
        let at = down(place_x(at)).saturating_add(U >> 1);
        sheet.rule((at, bottom), (at, bottom.saturating_add(3 * U)), base);
    }
    keys.draw(&mut sheet, chart, &hues);

    let layer_hues = hues.clone();
    let traces: Vec<Trace> = chart
        .series
        .iter()
        .zip(hues)
        .zip(names)
        // A layer of a stack is its fill alone, and points are joined by nothing.
        .filter(|_| !stacked && !scatter::is(chart))
        .map(|((series, color), end)| {
            let runs = runs(&points, series, place_x, place_y);
            Trace { runs, color, end }
        })
        .collect();

    let mut levels = Vec::new();
    for (n, level) in chart.lines.iter().enumerate() {
        let color = role(figure, chart, kit, level.color.as_ref()).map_err(one)?;
        let y = place_y(level.y.value.parts());
        if stacked {
            // Any hue may be under it: paper on both sides keeps it apart from all of them.
            sheet.part(OpKind::Rule {
                from: Point { x: x0, y },
                to: Point { x: x1, y },
                width: 2 * LEVEL,
                color: kit.paper,
                group: level_group(chart, n),
                dash: None,
            });
        }
        sheet.draw(OpKind::Rule {
            from: Point { x: x0, y },
            to: Point { x: x1, y },
            width: LEVEL,
            color: color.line,
            group: level_group(chart, n),
            dash: Some(LEVEL_DASH),
        });
        levels.push((y, color));
    }

    let width = if points.len() > DENSE {
        FINE_LINE
    } else {
        LINE
    };
    for (n, trace) in traces.iter().enumerate() {
        for run in &trace.runs {
            if run.len() > 1 {
                sheet.draw(OpKind::Line {
                    points: run.clone(),
                    width,
                    color: trace.color.line,
                    group: series_group(n),
                });
            }
        }
    }
    let look = scatter::is(chart).then(|| {
        let colors = (layer_hues.as_slice(), kit.ink, kit.paper);
        let places = (&place_x, &place_y, bottom);
        scatter::cloud(&mut sheet, chart, &points, places, colors)
    });
    // Both sides of a gap, and a value between two gaps, are marked; nothing is bridged.
    for (series, trace) in traces.iter().enumerate() {
        let count = trace.runs.len();
        for (n, run) in trace.runs.iter().enumerate() {
            let mut marked = Vec::new();
            if n > 0 {
                marked.extend(run.first().copied());
            }
            if n.saturating_add(1) < count {
                marked.extend(run.last().copied());
            }
            if run.len() == 1 && marked.is_empty() && n.saturating_add(1) < count {
                marked.extend(run.first().copied());
            }
            marked.dedup();
            for centre in marked {
                sheet.draw(OpKind::Dot {
                    centre,
                    radius: GAP_DOT,
                    color: trace.color.line,
                    group: series_group(series),
                });
            }
        }
    }
    // End dots, all of one size: small enough that the closest two stay apart. Ends closer
    // than the smallest dots are one place, and neither is marked.
    let ends: Vec<Point> = traces.iter().map(Trace::last).collect();
    let line_ends = ends.clone();
    let apart = |n: usize, m: usize| {
        let (a, b) = (ends.get(n)?, ends.get(m)?);
        let (dx, dy) = (a.x.saturating_sub(b.x), a.y.saturating_sub(b.y));
        Some(dx.saturating_abs().max(dy.saturating_abs()))
    };
    let others = |n: usize| {
        let count = ends.len();
        (0..count)
            .filter(move |&m| m != n)
            .filter_map(move |m| apart(n, m))
    };
    let closest = (0..ends.len())
        .flat_map(others)
        .filter(|&d| d >= 2 * LEAST_DOT)
        .min();
    let radius = closest.map_or(END_DOT, |d| (d >> 1).min(END_DOT));
    for (n, (trace, end)) in traces.iter().zip(&ends).enumerate() {
        if trace.end.is_some() && others(n).all(|d| d >= 2 * LEAST_DOT) {
            sheet.draw(OpKind::Dot {
                centre: *end,
                radius,
                color: trace.color.line,
                group: series_group(n),
            });
        }
    }
    // A series that stops short is named beside its last point where there is room; the others,
    // and those with none, in a column at the right, with the lines and bands that stand there.
    let area = Rect {
        x0,
        y0: frame.y0,
        x1: frame.x1,
        y1: bottom.saturating_sub(2 * U),
    };
    let clearance = kit.spacing.clearance;
    let mut entries = Vec::new();
    let lines = Obstacles::of(&sheet.ops, canvas.x1);
    for (n, (trace, end)) in traces.into_iter().zip(ends).enumerate() {
        let Some((shown, value)) = trace.end else {
            continue;
        };
        let what = |part| ItemRef::Chart(name.clone(), part);
        if x1.saturating_sub(end.x) > SHORT {
            let wide = shown
                .width()
                .saturating_add(6 * U)
                .saturating_add(value.width());
            let level = end
                .y
                .saturating_add(value.line.unfitted.y0.saturating_abs() >> 1);
            let middle = end.x.saturating_sub(wide >> 1);
            let choices = [
                (end.x.saturating_add(10 * U), level),
                (middle, end.y.saturating_sub(10 * U)),
                (middle, end.y.saturating_add(20 * U)),
                (end.x.saturating_sub(wide.saturating_add(10 * U)), level),
            ];
            let after = |x: i32| x.saturating_add(shown.width()).saturating_add(6 * U);
            let found = choices.iter().copied().find(|&(x, y)| {
                let spot = |set, x| Spot {
                    set,
                    at: At::Left,
                    x,
                    y,
                };
                let pair = [spot(&shown, x), spot(&value, after(x))];
                sheet.free(&lines, &pair, area, clearance)
            });
            if let Some((x, y)) = found {
                let second = after(x);
                let part = what(ChartPart::SeriesName(n));
                sheet.label(shown, At::Left, x, y, trace.color.text, Some(0), part);
                let part = what(ChartPart::SeriesValue(n));
                sheet.label(value, At::Left, second, y, kit.muted, Some(0), part);
                continue;
            }
        }
        entries.push(Entry {
            end,
            line: trace.color.line,
            group: series_group(n),
            name: (shown, trace.color.text, what(ChartPart::SeriesName(n))),
            value: Some((value, kit.muted, what(ChartPart::SeriesValue(n)))),
        });
    }
    for (n, set) in beside_layers {
        let (Some(layer), Some(hue)) = (layers.get(n), layer_hues.get(n)) else {
            continue;
        };
        let part = ItemRef::Chart(name.clone(), ChartPart::SeriesName(n));
        entries.push(Entry {
            end: layer.end().unwrap_or_default(),
            line: hue.solid,
            group: series_group(n),
            name: (set, hue.text, part),
            value: None,
        });
    }
    for (level, set) in outside_sets {
        let (band, n) = level.key;
        let past = n.checked_sub(first_range).filter(|_| band);
        let ended = past.and_then(|n| {
            let (runs, group) = ranges.get(n)?;
            // A range by itself is pointed at in its middle.
            let one = held_by(n).is_empty() && chart.ranges.get(n)?.inside.is_none();
            let end = runs.last()?.end()?;
            let at_end = line_ends
                .iter()
                .filter(|p| !one && p.x == end.x)
                .map(|p| p.y);
            let crossed: Vec<i32> = at_end.collect();
            Some((runs.last()?.open_end(&held_by(n), &crossed)?, *group))
        });
        let (y, group) = if let Some((end, group)) = ended {
            (end.y, group)
        } else if band {
            let middle = bands
                .get(n)
                .map_or(y0, |&(top, foot, _)| top.saturating_add(foot) >> 1);
            (middle, band_group(chart, n))
        } else {
            let at = levels.get(n).map_or(y0, |&(y, _)| y);
            (at, level_group(chart, n))
        };
        let part = ItemRef::Chart(name.clone(), level.part);
        entries.push(Entry {
            end: Point {
                x: ended.map_or(x1, |(end, _)| end.x),
                y,
            },
            line: level.color.line,
            group,
            name: (set, level.color.text, part),
            value: None,
        });
    }
    let rows: Vec<i32> = entries.iter().map(|e| e.end.y).collect();
    let at = spread(&rows, y0, bottom);
    let x = x1.saturating_add(gap).saturating_sub(U);
    for (entry, &y) in entries.iter().zip(&at) {
        // A leader, where the name has left the end of its line.
        let end = entry.end;
        if y.saturating_sub(end.y).saturating_abs() > 3 * U || x1.saturating_sub(end.x) > U {
            let from = Point {
                x: end.x.saturating_add(5 * U),
                y: end.y,
            };
            let bend = Point {
                x: x1.saturating_add(7 * U),
                y: end.y,
            };
            let to = Point {
                x: x.saturating_sub(3 * U),
                y,
            };
            sheet.draw(OpKind::Line {
                points: vec![from, bend, to],
                width: U,
                color: entry.line,
                group: entry.group,
            });
        }
    }
    for (entry, y) in entries.into_iter().zip(at) {
        let (shown, color, what) = entry.name;
        let size = entry.value.as_ref().map_or(&shown, |v| &v.0);
        let baseline = y.saturating_add(size.line.unfitted.y0.saturating_abs() >> 1);
        let after = x.saturating_add(shown.width()).saturating_add(6 * U);
        sheet.label(shown, At::Left, x, baseline, color, Some(0), what);
        if let Some((value, color, what)) = entry.value {
            sheet.label(value, At::Left, after, baseline, color, Some(0), what);
        }
    }

    // Marked points are tied to a place, so they are placed first.
    let inner = Rect {
        x0: x0.saturating_add(2 * U),
        x1: x1.saturating_sub(2 * U),
        ..area
    };
    let hues = colors(figure, chart, kit).map_err(one)?;
    let marked = |mark: &Mark| {
        let series = chart.series.get(mark.series)?;
        let value = series.values.get(mark.row).copied().flatten()?;
        let at = Point {
            x: place_x(*points.get(mark.row)?),
            y: place_y(value.parts()),
        };
        Some((series, value, at))
    };
    // Every marked point first, so that no name or leader is put where another point will be.
    for (n, mark) in chart.marks.iter().enumerate() {
        if let Some((_, _, centre)) = marked(mark) {
            if let Some(look) = look {
                let color = hues.get(mark.series).map_or(kit.ink, |c| c.line);
                let group = mark_group(chart, n);
                let colors = (color, kit.paper);
                look.marked().point(&mut sheet, centre, group, colors);
                continue;
            }
            sheet.draw(OpKind::Dot {
                centre,
                radius: END_DOT,
                color: hues.get(mark.series).map_or(kit.ink, |c| c.line),
                group: mark_group(chart, n),
            });
        }
    }
    let plot = Plot {
        x0,
        x1,
        inner,
        bands: &bands,
        edges: &edges,
        stack: layers.last().map_or(&[], |l| l.upper.as_slice()),
        canvas: canvas.x1,
        across: across_chart,
    };
    for (n, mark) in chart.marks.iter().enumerate() {
        let Some((series, value, at)) = marked(mark) else {
            continue;
        };
        let color = hues.get(mark.series).map_or(kit.ink, |c| c.line);
        let point = Marked {
            n,
            mark,
            series,
            value,
            at,
            color,
        };
        let crowded = name_mark(&mut sheet, chart, kit, &plot, &point)?;
        // A point at the top with no room beside it is given more above.
        if crowded && chart.y.to.is_none() && at.y < y0.saturating_add(60 * U) {
            short.higher = true;
        }
    }

    // The names of a stack's layers, in the paper's colour, which the solid tones are made for.
    let lines = Obstacles::of(&sheet.ops, canvas.x1);
    for (n, set) in in_layers {
        let Some(layer) = layers.get(n) else { continue };
        let whole = Rect {
            x0,
            x1,
            y0,
            y1: bottom,
        };
        let found = stack::name_place(&sheet, &lines, &set, layer, whole, clearance);
        let Some((x, y)) = found else {
            short.layers.push(n);
            continue;
        };
        let what = ItemRef::Chart(name.clone(), ChartPart::SeriesName(n));
        let fill = layer_hues
            .get(n)
            .map_or(kit.neutral.solid, |color| color.solid);
        let text_color = tympan_model::contrast::solid_ink(kit.paper, kit.ink, fill);
        sheet.label(set, At::Left, x, y, text_color, Some(0), what);
    }

    // A level's name is along its line, a band's at an edge of its tint: first at the usual
    // places, then anywhere along, and where neither is clear, outside at the right.
    let lines = Obstacles::of(&sheet.ops, canvas.x1);
    let (between, inside): (Vec<_>, Vec<_>) = inside
        .into_iter()
        .partition(|l| l.key.0 && l.key.1 >= first_range);
    for level in inside {
        let (band, n) = level.key;
        let rows = if band {
            let Some(&(top, foot, _)) = bands.get(n) else {
                continue;
            };
            vec![
                top.saturating_sub(9 * U),
                top.saturating_add(18 * U),
                foot.saturating_add(20 * U),
                foot.saturating_sub(9 * U),
            ]
        } else {
            let Some(&(y, _)) = levels.get(n) else {
                continue;
            };
            vec![y.saturating_sub(9 * U), y.saturating_add(20 * U)]
        };
        let set = sheet
            .set(&level.text, &strong, &level.label.path, level.label.span)
            .map_err(one)?;
        let first = rows.first().copied().unwrap_or(y0);
        let found = level_place(
            &sheet,
            &lines,
            &set,
            &rows,
            &plot,
            (clearance, mark_air(plot.canvas)),
        )
        .or_else(|| level_place(&sheet, &lines, &set, &rows, &plot, (clearance, EASE)));
        if found.is_none() {
            short.outside.push(level.key);
        }
        let (side, x, y) = found.unwrap_or((At::Left, x0.saturating_add(8 * U), first));
        let what = ItemRef::Chart(name.clone(), level.part);
        sheet.label(set, side, x, y, level.color.text, Some(0), what);
    }

    // A range's name is inside it, where the gridlines give way to it, or else at the right.
    for level in between {
        let n = level.key.1.saturating_sub(first_range);
        let Some((runs, _)) = ranges.get(n) else {
            continue;
        };
        let set = sheet
            .set(&level.text, &strong, &level.label.path, level.label.span)
            .map_err(one)?;
        let kept: Vec<Op> = sheet
            .ops
            .iter()
            .filter(|op| !range::is_grid(op, bottom))
            .cloned()
            .collect();
        let lines = Obstacles::of(&kept, canvas.x1);
        let area = Rect {
            x0,
            x1,
            ..plot.inner
        };
        let early = |r: &range::Run| r.end().is_some_and(|e| x1.saturating_sub(e.x) > SHORT);
        let within = (runs.as_slice(), &*held_by(n));
        let found =
            range::name_place(&sheet, &lines, &set, within, area, clearance).or_else(|| {
                runs.last().filter(|r| early(r))?;
                let others = ranges.iter().enumerate().filter(|(m, _)| *m != n);
                let others: Vec<&range::Run> = others.flat_map(|(_, (runs, _))| runs).collect();
                range::beside(&sheet, &lines, &set, (runs, &others), area, clearance)
            });
        let Some((x, y)) = found else {
            short.outside.push(level.key);
            continue;
        };
        let what = ItemRef::Chart(name.clone(), level.part);
        sheet.label(set, At::Left, x, y, level.color.text, Some(0), what);
        range::give_way(&mut sheet, bottom, mark_air(canvas.x1));
    }

    if y.log {
        let heights: Vec<i32> = scale::log_minor(y.low, y.high, &y.ticks)
            .into_iter()
            .map(|v| down(place_y(v)).saturating_add(U >> 1))
            .collect();
        let light = mix(kit.paper, panel, 30);
        sheet.between((x0, x1), &heights, light, mark_air(canvas.x1));
    }

    let placed = finished(sheet, canvas, kit)?;
    Ok((placed.with_axis(axis), short))
}
