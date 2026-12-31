//! The marked points of a plot: their dots, then their names.

use tympan_model::chart::{Chart, Mark, Number, Series};
use tympan_model::diag::Diagnostic;
use tympan_model::drawing::OpKind;
use tympan_model::geom::{Point, Rect};

use super::job::{Head, Job};
use super::plane::Plane;
use super::under::Under;
use crate::place::geometry::U;
use crate::place::groups::mark_group;
use crate::place::look::END_DOT;
use crate::place::naming::{Marked, Plot, name_mark};
use crate::place::scatter;
use crate::place::sheet::Sheet;

/// A marked point's series, value and place.
pub(super) fn marked<'a>(
    chart: &'a Chart,
    head: &Head,
    plane: &Plane<'_>,
    mark: &Mark,
) -> Option<(&'a Series, Number, Point)> {
    let series = chart.series.get(mark.series)?;
    let value = series.values.get(mark.row).copied().flatten()?;
    let at = Point {
        x: plane.x(*head.points.get(mark.row)?),
        y: plane.y(value.parts()),
    };
    Some((series, value, at))
}

/// Dots every marked point, then names each; whether one at the top found no room.
pub(super) fn marks(
    job: &Job<'_>,
    sheet: &mut Sheet<'_>,
    (head, plane): (&Head, &Plane<'_>),
    under: &Under,
    look: Option<scatter::Look>,
    area: Rect,
) -> Result<bool, Vec<Diagnostic>> {
    let &Job {
        chart,
        kit,
        across_chart,
        ..
    } = job;
    let &Plane { x0, x1, y0, .. } = plane;
    let hues = &head.hues;
    let mut higher = false;
    let inner = Rect {
        x0: x0.saturating_add(2 * U),
        x1: x1.saturating_sub(2 * U),
        ..area
    };
    // Every marked point first, so that no name or leader is put where another point will be.
    for (n, mark) in chart.overlays.marks.iter().enumerate() {
        if let Some((_, _, centre)) = marked(chart, head, plane, mark) {
            if let Some(look) = look {
                let color = hues.get(mark.series).map_or(kit.palette.ink, |c| c.line);
                let group = mark_group(chart, n);
                let colors = (color, kit.palette.paper);
                look.marked().point(sheet, centre, group, colors);
                continue;
            }
            sheet.draw(OpKind::Dot {
                centre,
                radius: END_DOT,
                color: hues.get(mark.series).map_or(kit.palette.ink, |c| c.line),
                group: mark_group(chart, n),
            });
        }
    }
    let plot = Plot {
        x0,
        x1,
        inner,
        bands: &under.bands,
        edges: &under.edges,
        stack: under.layers.last().map_or(&[], |l| l.upper.as_slice()),
        canvas: head.canvas.x1,
        across: across_chart,
    };
    for (n, mark) in chart.overlays.marks.iter().enumerate() {
        let Some((series, value, at)) = marked(chart, head, plane, mark) else {
            continue;
        };
        let color = hues.get(mark.series).map_or(kit.palette.ink, |c| c.line);
        let point = Marked {
            n,
            mark,
            series,
            value,
            at,
            color,
        };
        let standing = name_mark(sheet, chart, kit, &plot, &point)?;
        // A point at the top with no room beside it is given more above, and so is one whose
        // name could be reached only through the data.
        let near_top = at.y < y0.saturating_add(60 * U);
        if standing.crowded && chart.y.to.is_none() && (near_top || standing.buried) {
            higher = true;
        }
    }
    Ok(higher)
}
