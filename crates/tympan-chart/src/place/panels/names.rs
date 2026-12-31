//! The names inside the panels: of marked points, of spans, and of lines and bands, and the
//! gridlines that give way to them.

use std::collections::BTreeSet;
use tympan_model::chart::Mark;
use tympan_model::diag::Diagnostic;
use tympan_model::drawing::{Op, OpKind};
use tympan_model::geom::{Point, Rect};
use tympan_model::id::{ChartPart, ItemRef};
use tympan_model::kit::{Kit, Rgb8};

use super::draw::{Gridline, Panel, Scales};
use super::layout::Job;
use crate::place::colors::{band_role, role};
use crate::place::frame::too_wide;
use crate::place::geometry::{U, down, mix};
use crate::place::groups::mark_group;
use crate::place::look::END_DOT;
use crate::place::naming::{Marked, level_place, level_rows, name_mark};
use crate::place::sheet::obstacles::Obstacles;
use crate::place::sheet::{At, Set, Sheet, Spot};
use crate::place::span;
use crate::place::words::{styled, with_level, worded};
use crate::scale;

/// Where the name of a span can stand: over the data in the first plot, as they are read, that
/// has a free place there within the span's tint, or else by it; then under the data in the
/// same way. With no free place it is written where it would first be, and refused there.
pub(super) fn span_place(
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
/// The panels the names are placed in.
pub(super) struct Plots<'a> {
    pub(super) job: &'a Job<'a>,
    pub(super) panels: &'a [Panel],
    pub(super) scales: &'a Scales,
    pub(super) canvas: i32,
    pub(super) across: i32,
}

/// Every marked point first, then their names.
pub(super) fn marks(plots: &Plots<'_>, sheet: &mut Sheet<'_>) -> Result<(), Vec<Diagnostic>> {
    let &Job { chart, kit, .. } = plots.job;
    let &Plots {
        panels,
        scales,
        canvas,
        across,
        ..
    } = plots;
    let points = &scales.points;
    let place_x = |panel: &Panel, v: i128| scales.x(panel, v);
    let place_y = |panel: &Panel, v: i128| scales.y(panel, v);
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
    for (n, mark) in chart.overlays.marks.iter().enumerate() {
        if let Some((panel, _, _, centre)) = marked(mark) {
            sheet.draw(OpKind::Dot {
                centre,
                radius: END_DOT,
                color: panel.color.line,
                group: mark_group(chart, n),
            });
        }
    }
    for (n, mark) in chart.overlays.marks.iter().enumerate() {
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
        name_mark(sheet, chart, kit, &panel.plot(canvas, across), &point)?;
    }
    Ok(())
}

/// A line or band is named once: in the last panel of the first row, or in the next that has a
/// free place. A span is named once too, over the data of the first plot that has room. A name
/// may stand over a gridline, which then stops for it.
pub(super) fn shared_names(
    plots: &Plots<'_>,
    sheet: &mut Sheet<'_>,
    gridlines: &[Gridline],
    columns: usize,
) -> Result<(), Vec<Diagnostic>> {
    let seen: Vec<Op> = sheet
        .ops
        .iter()
        .enumerate()
        .filter(|(n, _)| !gridlines.iter().any(|g| g.0 == *n))
        .map(|(_, op)| op.clone())
        .collect();
    let lines = Obstacles::of(&seen, plots.canvas);
    let panels = plots.panels;
    let start = columns.min(panels.len()).saturating_sub(1);
    let order: Vec<&Panel> = panels
        .iter()
        .skip(start)
        .chain(panels.iter().take(start))
        .collect();
    // A span's name is tied to its place along x, so it is placed before the level names.
    span_names(plots, sheet, &lines)?;
    level_names(plots, sheet, &lines, &order)
}

pub(super) fn span_names(
    plots: &Plots<'_>,
    sheet: &mut Sheet<'_>,
    lines: &Obstacles,
) -> Result<(), Vec<Diagnostic>> {
    let &Job {
        figure,
        chart,
        kit,
        ref strong,
        ref name,
        ..
    } = plots.job;
    let panels = plots.panels;
    let wide = plots.scales.wide;
    let place_x = |panel: &Panel, v: i128| plots.scales.x(panel, v);
    let clearance = kit.spacing.clearance;
    for name_of in span::names(sheet, figure, chart, kit, strong)? {
        let Some(span) = chart.overlays.spans.get(name_of.span) else {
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
            sheet,
            lines,
            &name_of.set,
            panels,
            (from, to),
            &place_x,
            clearance,
        ) else {
            continue;
        };
        let part = ChartPart::Band(chart.overlays.bands.len().saturating_add(name_of.span));
        let what = ItemRef::Chart(name.clone(), part);
        sheet.label(name_of.set, At::Left, x, y_at, name_of.color, Some(0), what);
    }
    Ok(())
}

pub(super) fn level_names(
    plots: &Plots<'_>,
    sheet: &mut Sheet<'_>,
    lines: &Obstacles,
    order: &[&Panel],
) -> Result<(), Vec<Diagnostic>> {
    let &Job {
        figure,
        chart,
        kit,
        ref strong,
        ref name,
        ..
    } = plots.job;
    let &Plots { canvas, across, .. } = plots;
    let y = &plots.scales.y;
    let place_y = |panel: &Panel, v: i128| plots.scales.y(panel, v);
    let clearance = kit.spacing.clearance;
    let one = |d: Diagnostic| vec![d];
    let mut named = Vec::new();
    for (n, level) in chart.overlays.lines.iter().enumerate() {
        let Some(label) = &level.label else { continue };
        let value = worded(chart, level.y.value, y.places);
        let color = role(figure, chart, kit, level.color.as_ref()).map_err(one)?;
        let text = with_level(figure, &label.value, &value);
        named.push((None, level.y.value, text, label, ChartPart::Line(n), color));
    }
    for (n, band) in chart.overlays.bands.iter().enumerate() {
        let Some(label) = &band.label else { continue };
        let (from, to) = band.y.value;
        let from_written = styled(from, y.places.max(from.places()));
        let range = format!("{from_written} to {}", worded(chart, to, y.places));
        let color = band_role(figure, chart, kit, band.color.as_ref()).map_err(one)?;
        let text = with_level(figure, &label.value, &range);
        named.push((Some(n), to, text, label, ChartPart::Band(n), color));
    }
    for (band, level, text, label, part, color) in named {
        let set = sheet
            .set(&text, strong, &label.path, label.span)
            .map_err(one)?;
        let rows_in = |panel: &Panel| {
            let edges = band.and_then(|n| panel.bands.get(n));
            level_rows(
                edges.map(|&(top, foot, _)| (top, foot)),
                place_y(panel, level.parts()),
            )
        };
        let found = [
            crate::place::geometry::mark_air(canvas),
            crate::place::geometry::EASE,
        ]
        .into_iter()
        .find_map(|ease| {
            order.iter().find_map(|panel| {
                let plot = panel.plot(canvas, across);
                level_place(
                    sheet,
                    lines,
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
    Ok(())
}

/// The gridlines again, under everything but the bands, broken where a name stands, and the
/// minor ones of a log scale.
pub(super) fn gridlines_again(plots: &Plots<'_>, sheet: &mut Sheet<'_>, gridlines: &[Gridline]) {
    let &Job {
        chart, kit, grid, ..
    } = plots.job;
    let &Plots { panels, scales, .. } = plots;
    let count = chart.series.len();
    let y = &scales.y;
    let place_y = |panel: &Panel, v: i128| scales.y(panel, v);
    let taken: BTreeSet<usize> = gridlines.iter().map(|g| g.0).collect();
    let mut kept = Vec::with_capacity(sheet.ops.len());
    for (n, op) in std::mem::take(&mut sheet.ops).into_iter().enumerate() {
        if !taken.contains(&n) {
            kept.push(op);
        }
    }
    sheet.ops = kept;
    let mut under = Vec::new();
    for &(_, ends, at) in gridlines {
        under.extend(sheet.broken(ends, &[at], grid, 3 * U));
    }
    let tinted = chart
        .overlays
        .bands
        .len()
        .saturating_add(chart.overlays.spans.len());
    sheet.over_tints(tinted.saturating_mul(count), under);

    if y.log {
        let minor = scale::log_minor(y.low, y.high, &y.ticks);
        for panel in panels {
            let heights: Vec<i32> = minor
                .iter()
                .map(|&v| down(place_y(panel, v)).saturating_add(U >> 1))
                .collect();
            sheet.between(
                (panel.x0, panel.x1),
                &heights,
                mix(kit.palette.paper, panel_line(kit), 30),
                3 * U,
            );
        }
    }
}

pub(super) fn panel_line(kit: &Kit) -> Rgb8 {
    let panel = kit
        .palette
        .colors
        .iter()
        .find(|(n, _)| n.as_str() == "panel");
    panel.map_or(kit.palette.muted, |(_, role)| role.line)
}
