//! The data itself: reference lines, the lines of the series and their dots.

use tympan_model::diag::Diagnostic;
use tympan_model::drawing::OpKind;
use tympan_model::geom::Point;
use tympan_model::kit::ColorRole;

use super::ends::{Trace, runs};
use super::job::{Head, Job};
use super::plane::Plane;
use super::texts::EndNames;
use crate::place::colors::role;
use crate::place::groups::{level_group, series_group};
use crate::place::look::{DENSE, END_DOT, FINE_LINE, GAP_DOT, LEAST_DOT, LEVEL, LEVEL_DASH, LINE};
use crate::place::scatter;
use crate::place::sheet::Sheet;

/// The data as drawn.
pub(super) struct Data {
    pub(super) traces: Vec<Trace>,
    /// The height and colour of each reference line.
    pub(super) levels: Vec<(i32, ColorRole)>,
    /// How a scatter chart draws its points.
    pub(super) look: Option<scatter::Look>,
}

/// Draws the reference lines, then the series over them, then their dots.
pub(super) fn data(
    job: &Job<'_>,
    sheet: &mut Sheet<'_>,
    head: &Head,
    plane: &Plane<'_>,
    end_names: EndNames,
) -> Result<Data, Vec<Diagnostic>> {
    let &Job {
        chart,
        kit,
        stacked,
        ..
    } = job;
    let Head { points, hues, .. } = head;
    let &Plane { bottom, .. } = plane;
    let place_x = |v: i128| plane.x(v);
    let place_y = |v: i128| plane.y(v);
    let traces: Vec<Trace> = chart
        .series
        .iter()
        .zip(hues.iter().copied())
        .zip(end_names)
        // A layer of a stack is its fill alone, and points are joined by nothing.
        .filter(|_| !stacked && !scatter::is(chart))
        .map(|((series, color), end)| {
            let runs = runs(points, series, place_x, place_y);
            Trace { runs, color, end }
        })
        .collect();
    let levels = reference_lines(job, sheet, plane)?;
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
        let colors = (hues.as_slice(), kit.palette.ink, kit.palette.paper);
        let places = (&place_x, &place_y, bottom);
        scatter::cloud(sheet, chart, points, places, colors)
    });
    gap_dots(sheet, &traces);
    end_dots(sheet, &traces);
    Ok(Data {
        traces,
        levels,
        look,
    })
}

/// The height and colour of each reference line, as each is drawn.
pub(super) fn reference_lines(
    job: &Job<'_>,
    sheet: &mut Sheet<'_>,
    plane: &Plane<'_>,
) -> Result<Vec<(i32, ColorRole)>, Vec<Diagnostic>> {
    let &Job {
        figure,
        chart,
        kit,
        stacked,
        ..
    } = job;
    let &Plane { x0, x1, .. } = plane;
    let place_y = |v: i128| plane.y(v);
    let one = |d: Diagnostic| vec![d];
    let mut levels = Vec::new();
    for (n, level) in chart.overlays.lines.iter().enumerate() {
        let color = role(figure, chart, kit, level.color.as_ref()).map_err(one)?;
        let y = place_y(level.y.value.parts());
        if stacked {
            // Any hue may be under it: paper on both sides keeps it apart from all of them.
            sheet.part(OpKind::Rule {
                from: Point { x: x0, y },
                to: Point { x: x1, y },
                width: 2 * LEVEL,
                color: kit.palette.paper,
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
    Ok(levels)
}

/// Marks both sides of each gap in the series.
pub(super) fn gap_dots(sheet: &mut Sheet<'_>, traces: &[Trace]) {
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
}

/// A dot at each named series' end.
pub(super) fn end_dots(sheet: &mut Sheet<'_>, traces: &[Trace]) {
    // End dots, all of one size: small enough that the closest two stay apart. Ends closer
    // than the smallest dots are one place, and neither is marked.
    let ends: Vec<Point> = traces.iter().map(Trace::last).collect();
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
}
