//! What lies under the lines of data: the tints of spans and bands, the ranges, and the areas.

use tympan_model::chart::{Chart, Kind};
use tympan_model::diag::Diagnostic;
use tympan_model::drawing::{Op, OpKind};
use tympan_model::geom::Point;
use tympan_model::kit::ColorRole;

use super::ends::runs;
use super::job::{Head, Job};
use super::plane::Plane;
use crate::place::area;
use crate::place::colors::role;
use crate::place::frame::baseline;
use crate::place::geometry::mix;
use crate::place::groups::{band_group, series_group};
use crate::place::range;
use crate::place::sheet::Sheet;
use crate::place::span;
use crate::place::stack;

/// What was drawn under the data, as names are later placed by it.
pub(super) struct Under {
    /// Where a span's tint starts or ends inside the plot.
    pub(super) edges: Vec<i32>,
    /// The top, the foot and the colour of each band.
    pub(super) bands: Vec<(i32, i32, ColorRole)>,
    /// The runs and the group of each range.
    pub(super) ranges: Vec<(Vec<range::Run>, usize)>,
    /// The layers of a stack.
    pub(super) layers: Vec<range::Run>,
}

impl Under {
    /// The runs of the ranges that range `n` holds.
    pub(super) fn held_by(&self, chart: &Chart, n: usize) -> Vec<&range::Run> {
        let inner = self.ranges.iter().enumerate();
        inner
            .filter(|(m, _)| range::holders(&chart.overlays.ranges, *m).any(|h| h == n))
            .flat_map(|(_, (runs, _))| runs)
            .collect()
    }
}

/// Draws the spans with their names, the bands, the ranges and the areas, from the bottom up.
pub(super) fn under(
    job: &Job<'_>,
    sheet: &mut Sheet<'_>,
    head: &Head,
    plane: &mut Plane<'_>,
) -> Result<Under, Vec<Diagnostic>> {
    let edges = spans(job, sheet, plane)?;
    let bands = bands(job, sheet, plane)?;
    let ranges = ranges(job, sheet, head, plane)?;
    let layers = areas(job, sheet, head, plane);
    Ok(Under {
        edges,
        bands,
        ranges,
        layers,
    })
}

/// Tints each span behind the plot and names it; where the tints start and end inside the plot.
pub(super) fn spans(
    job: &Job<'_>,
    sheet: &mut Sheet<'_>,
    plane: &mut Plane<'_>,
) -> Result<Vec<i32>, Vec<Diagnostic>> {
    let &Job {
        figure,
        chart,
        kit,
        ref strong,
        ..
    } = job;
    let span_names = std::mem::take(&mut plane.span_names);
    let &mut Plane {
        x0,
        x1,
        y0,
        bottom,
        header,
        ref span_places,
        ..
    } = plane;
    // Spans lie under everything, then bands.
    // Where a span's tint starts or ends inside the plot: a name reads better on one side.
    let mut edges = Vec::new();
    for (span, fill) in chart
        .overlays
        .spans
        .iter()
        .zip(span::tints(figure, chart, kit)?)
    {
        let (from, to) = span.x.value;
        let (near, far) = (plane.x(from), plane.x(to));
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
        sheet,
        chart,
        span_names,
        span_places,
        y0.saturating_sub(header),
        strong,
        |set| baseline(set, strong),
    );
    Ok(edges)
}

/// Tints each band.
pub(super) fn bands(
    job: &Job<'_>,
    sheet: &mut Sheet<'_>,
    plane: &Plane<'_>,
) -> Result<Vec<(i32, i32, ColorRole)>, Vec<Diagnostic>> {
    let &Job {
        figure, chart, kit, ..
    } = job;
    let &Plane { x0, x1, .. } = plane;
    let place_y = |v: i128| plane.y(v);
    let one = |d: Diagnostic| vec![d];
    let mut bands = Vec::new();
    for band in &chart.overlays.bands {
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
            fill: mix(kit.palette.paper, color.line, 14),
        });
        bands.push((top, foot, color));
    }
    Ok(bands)
}

/// Paints the ranges, the widest of those inside one another first.
pub(super) fn ranges(
    job: &Job<'_>,
    sheet: &mut Sheet<'_>,
    head: &Head,
    plane: &Plane<'_>,
) -> Result<Vec<(Vec<range::Run>, usize)>, Vec<Diagnostic>> {
    let &Job {
        figure, chart, kit, ..
    } = job;
    let points = &head.points;
    let place_x = |v: i128| plane.x(v);
    let place_y = |v: i128| plane.y(v);
    let first_range = chart.overlays.bands.len();
    let one = |d: Diagnostic| vec![d];
    let mut ranges = Vec::new();
    let mut painted = Vec::new();
    for (n, asked) in chart.overlays.ranges.iter().enumerate() {
        let color = role(figure, chart, kit, asked.color.as_ref()).map_err(one)?;
        let runs = range::runs(points, asked, place_x, place_y);
        let at = first_range.saturating_add(chart.overlays.spans.len());
        let group = band_group(chart, at.saturating_add(n));
        let (step, steps) = range::step(&chart.overlays.ranges, n);
        let fills = range::tints(kit.palette.paper, color, steps);
        let fill = fills.get(step).copied().unwrap_or(kit.palette.paper);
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
    Ok(ranges)
}

/// The areas under the lines, or the solid layers of a stack; the layers.
pub(super) fn areas(
    job: &Job<'_>,
    sheet: &mut Sheet<'_>,
    head: &Head,
    plane: &Plane<'_>,
) -> Vec<range::Run> {
    let &Job {
        chart,
        kit,
        stacked,
        ..
    } = job;
    let Head { points, hues, .. } = head;
    let place_x = |v: i128| plane.x(v);
    let place_y = |v: i128| plane.y(v);
    // An area lies under the gridlines, so that its values can be read off them. A stack is
    // solid, and they stop at it.
    let layers = if stacked {
        stack::layers(points, chart, place_x, place_y)
    } else {
        Vec::new()
    };
    for ((n, layer), hue) in layers.iter().enumerate().zip(hues) {
        sheet
            .ops
            .push(layer.op(hue.solid, hue.line, series_group(n), 0));
    }
    if chart.kind == Kind::Area && !stacked {
        for ((n, series), hue) in chart.series.iter().enumerate().zip(hues) {
            let fill = area::tint(kit, hue);
            for run in runs(points, series, place_x, place_y) {
                sheet
                    .ops
                    .extend(area::under(&run, place_y(0), fill, series_group(n)));
            }
        }
    }
    layers
}
