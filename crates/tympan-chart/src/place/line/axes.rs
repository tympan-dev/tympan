//! The gridlines and the two axes with their labels.

use tympan_model::chart::Kind;
use tympan_model::diag::Diagnostic;
use tympan_model::geom::Rect;
use tympan_model::id::{ChartPart, ItemRef};

use super::job::{Head, Job};
use super::plane::Plane;
use crate::place::frame::{baseline, within_box};
use crate::place::geometry::{U, down};
use crate::place::range;
use crate::place::sheet::{At, Set, Sheet};
use crate::place::stack;
use crate::place::words::with_x_unit;
use crate::scale::Tick;

/// Draws a gridline at each tick of the value axis, with its label, and the x axis under them.
pub(super) fn axes(
    job: &Job<'_>,
    sheet: &mut Sheet<'_>,
    head: &Head,
    plane: &mut Plane<'_>,
    labels: Vec<(i128, Set)>,
    layers: &[range::Run],
) -> Result<(), Vec<Diagnostic>> {
    value_axis(job, sheet, plane, labels, layers);
    x_axis(job, sheet, head.frame, plane)
}

pub(super) fn value_axis(
    job: &Job<'_>,
    sheet: &mut Sheet<'_>,
    plane: &Plane<'_>,
    y_labels: Vec<(i128, Set)>,
    layers: &[range::Run],
) {
    let &Job {
        chart,
        kit,
        grid,
        base,
        ref name,
        ..
    } = job;
    let &Plane {
        x0, x1, bottom, y, ..
    } = plane;
    let place_y = |v: i128| plane.y(v);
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
        sheet.label(set, At::Right, right, y, kit.palette.muted, Some(0), what);
    }
}

/// The title, ticks and minor ticks of the x axis.
pub(super) fn x_axis(
    job: &Job<'_>,
    sheet: &mut Sheet<'_>,
    frame: Rect,
    plane: &mut Plane<'_>,
) -> Result<(), Vec<Diagnostic>> {
    let &Job {
        chart,
        kit,
        base,
        ref note,
        ref strong,
        ref name,
        ..
    } = job;
    let titled = plane.titled.take();
    let &mut Plane {
        x0,
        x1,
        bottom,
        under,
        ref axis_x,
        ..
    } = plane;
    let place_x = |v: i128| plane.x(v);
    let ticks: &[Tick] = &axis_x.ticks;
    let one = |d: Diagnostic| vec![d];
    if let Some(set) = titled {
        let middle = x0.saturating_add(x1) >> 1;
        let top = frame.y1.saturating_sub(under).saturating_add(2 * U);
        let y = top.saturating_add(baseline(&set, note));
        let what = ItemRef::Chart(name.clone(), ChartPart::XTitle);
        sheet.label(set, At::Centre, middle, y, kit.palette.muted, Some(0), what);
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
            .set_figures(&written, note, &chart.name.path, chart.span)
            .map_err(one)?;
        let what = ItemRef::Chart(name.clone(), ChartPart::XTick(n));
        let y = bottom.saturating_add(22 * U);
        // A label that would leave the box ends at its edge.
        let (side, x) = within_box(&set, at, frame);
        sheet.label(set, side, x, y, kit.palette.muted, Some(0), what);
        if let Some(period) = &tick.period {
            let set = sheet
                .set_figures(period, strong, &chart.name.path, chart.span)
                .map_err(one)?;
            let what = ItemRef::Chart(name.clone(), ChartPart::XPeriod(n));
            let y = bottom.saturating_add(40 * U);
            let (side, x) = within_box(&set, at, frame);
            sheet.label(set, side, x, y, kit.palette.ink, Some(0), what);
        }
    }

    for &at in &axis_x.minor {
        let at = down(place_x(at)).saturating_add(U >> 1);
        sheet.rule((at, bottom), (at, bottom.saturating_add(3 * U)), base);
    }
    Ok(())
}
