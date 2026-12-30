//! The data of the panels: reference lines and each series.

use super::draw::{Panel, Scales};
use super::layout::Job;
use crate::place::colors::role;
use crate::place::groups::{level_group, series_group};
use crate::place::look::{DENSE, END_DOT, FINE_LINE, GAP_DOT, LEVEL, LEVEL_DASH, LINE};
use crate::place::sheet::Sheet;
use tympan_model::chart::Series;
use tympan_model::diag::Diagnostic;
use tympan_model::drawing::OpKind;
use tympan_model::geom::Point;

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

fn reference_lines(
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
    for (l, level) in chart.overlays.lines.iter().enumerate() {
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
fn series_line(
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
