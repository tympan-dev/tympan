//! Where the plot lies and where a value stands in it.

use tympan_model::diag::Diagnostic;
use tympan_model::id::{ChartPart, ItemRef};

use super::job::{Head, Job};
use super::texts::Names;
use super::{GAP_FAN, GAP_ONE};
use crate::place::frame::{baseline, line_box};
use crate::place::geometry::{U, down, up};
use crate::place::scatter;
use crate::place::sheet::{At, Set, Sheet};
use crate::place::span;
use crate::place::words::along_x;
use crate::place::yaxis::Range;
use crate::scale;

/// The plot, between the labels of its axes and the names at its right.
pub(super) struct Plane<'a> {
    pub(super) x0: i32,
    pub(super) x1: i32,
    /// The top and the foot of the plot.
    pub(super) y0: i32,
    pub(super) bottom: i32,
    /// From the plot to the names at the right.
    pub(super) gap: i32,
    /// The height of the rows of span names over the plot.
    pub(super) header: i32,
    pub(super) span_names: Vec<span::Name>,
    pub(super) span_places: Vec<(i32, usize)>,
    pub(super) axis_x: scatter::Axis,
    /// The title of the x axis, and the room it takes under the labels.
    pub(super) titled: Option<Set>,
    pub(super) under: i32,
    pub(super) y: &'a Range,
}

impl Plane<'_> {
    pub(super) fn x(&self, v: i128) -> i32 {
        self.axis_x.place(v, (self.x0, self.x1))
    }

    pub(super) fn y(&self, v: i128) -> i32 {
        let log = self.y.log;
        let measured = |v: i128| if log { scale::log(v) } else { v };
        let (low, high) = (measured(self.y.low), measured(self.y.high));
        let tall = self.bottom.saturating_sub(self.y0);
        scale::along(measured(v), low, high, tall)
            .map_or(self.bottom, |d| self.bottom.saturating_sub(d))
    }
}

/// Places the title of the value axis, then measures the plot.
pub(super) fn plane<'a>(
    job: &Job<'_>,
    sheet: &mut Sheet<'_>,
    head: &'a Head,
    labels_width: i32,
    names: &Names<'_>,
) -> Result<Plane<'a>, Vec<Diagnostic>> {
    let &Job {
        figure,
        chart,
        kit,
        stacked,
        ref note,
        ref strong,
        ref name,
        ..
    } = job;
    let &Head {
        frame,
        foot,
        ref y,
        ref points,
        ..
    } = head;
    let one = |d: Diagnostic| vec![d];
    let mut plot_top = foot.saturating_add(8 * U);
    if let Some(title) = &chart.y.title {
        let set = sheet
            .set(&title.value, note, &title.path, title.span)
            .map_err(one)?;
        let line = baseline(&set, note);
        let deep = line_box(&set, note);
        let what = ItemRef::Chart(name.clone(), ChartPart::YTitle);
        let parent = Some(0);
        sheet.label(
            set,
            At::Left,
            frame.x0,
            foot.saturating_add(line),
            kit.palette.muted,
            parent,
            what,
        );
        plot_top = plot_top.saturating_add(up(deep).saturating_add(8 * U));
    }
    // Gridlines are centred on the half unit, so that at 1x one fills one pixel.
    let after = frame
        .x0
        .saturating_add(labels_width)
        .saturating_add(11 * U - 1);
    let x0 = down(after).saturating_add(U >> 1);
    let entries = if stacked {
        names.beside_layers.len()
    } else {
        names.ends.iter().flatten().count()
    };
    let gap = if entries.saturating_add(names.outside.len()) > 1 {
        GAP_FAN
    } else {
        GAP_ONE
    };
    // With no names the plot takes the box, less a dot's radius.
    let beside = if names.width > 0 {
        names.width.saturating_add(gap)
    } else {
        6 * U
    };
    let before = frame.x1.saturating_sub(beside);
    let x1 = down(before).saturating_add(U >> 1);
    let room = x1.saturating_sub(x0).max(U);
    let mut widest = if points.len() > 1 { 72 * U } else { U };
    // The last label carries the x axis's unit, so ticks stand further apart for a long one.
    if chart.x.unit.is_some() {
        let written = along_x(chart, chart.x.values.len().saturating_sub(1));
        let set = sheet
            .set_figures(&written, note, &chart.name.path, chart.span)
            .map_err(one)?;
        let need = set.width().saturating_add(set.width() >> 1);
        widest = widest.max(need.saturating_add(8 * U));
    }
    let most = usize::try_from(room.checked_div(widest.max(U)).unwrap_or(1))
        .unwrap_or(1)
        .saturating_add(1);
    // The names of spans stand in rows over the plot.
    let span_names = span::names(sheet, figure, chart, kit, strong)?;
    let axis_x = scatter::Axis::of(chart, points, most);
    let place_x = |v: i128| axis_x.place(v, (x0, x1));
    let middle = |n: usize| {
        let ends = chart.overlays.spans.get(n).map(|s| s.x.value);
        let (from, to) = ends.unwrap_or((axis_x.low, axis_x.low));
        place_x(from).saturating_add(place_x(to)) >> 1
    };
    let (span_places, span_rows) = span::rows(figure, chart, &span_names, middle, (x0, x1))?;
    let header = match i32::try_from(span_rows).unwrap_or(0) {
        0 => 0,
        rows => rows
            .saturating_mul(span::row_height(&span_names, strong))
            .saturating_add(4 * U),
    };
    plot_top = plot_top.saturating_add(header);
    let periods = axis_x.ticks.iter().any(|t| t.period.is_some());
    // The title of the x axis stands under its labels.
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
    Ok(Plane {
        x0,
        x1,
        y0: bottom.saturating_sub(tall),
        bottom,
        gap,
        header,
        span_names,
        span_places,
        axis_x,
        titled,
        under,
        y,
    })
}
