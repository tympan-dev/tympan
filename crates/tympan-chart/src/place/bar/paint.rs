//! What the bars are painted with: spans and bands behind them, the lines across and the keys.

use super::KEY;
use super::job::{Job, Styles, Turn, corners};
use super::layout::Layout;
use super::names::centred;
use super::piles::Piles;
use crate::place::colors::{band_role, role, wash};
use crate::place::frame::baseline;
use crate::place::geometry::{U, down, up};
use crate::place::groups::level_group;
use crate::place::look::{LEVEL, LEVEL_DASH};
use crate::place::sheet::{At, Sheet};
use crate::place::span;
use tympan_model::diag::Diagnostic;
use tympan_model::drawing::OpKind;
use tympan_model::geom::{Point, Rect};
use tympan_model::id::{ChartPart, ItemRef};

/// Where the lines across the plot stop, and where the one the bars stand on lies.
pub(super) struct Across {
    /// The plot's ends along the categories, a unit in from each.
    pub(super) ends: (i32, i32),
    pub(super) foot: i32,
}

impl Across {
    pub(super) fn of(job: &Job<'_>, piles: &Piles, layout: &Layout) -> Across {
        let upward = piles.values_at.upward;
        let (positive, zero) = (job.extent.positive, piles.zero);
        let half = U >> 1;
        // Lines stop a unit short of the plot's ends, so that their ink stays in the chart.
        let ends = (
            layout.c_start.saturating_add(U),
            layout.c_end.saturating_sub(U),
        );
        // Centred on the half unit beyond the bars' feet, so that it fills one pixel.
        let foot_line = if (positive && upward) || (!positive && !upward) {
            zero.saturating_add(half)
        } else {
            zero.saturating_sub(half)
        };
        Across {
            ends,
            foot: foot_line,
        }
    }

    /// The two ends of a line across the plot at `v`.
    pub(super) fn line(&self, turn: Turn, v: i32) -> ((i32, i32), (i32, i32)) {
        let ends = self.ends;
        if turn.across {
            ((v, ends.0), (v, ends.1))
        } else {
            ((ends.0, v), (ends.1, v))
        }
    }
}

/// The spans behind everything, with their names.
pub(super) fn spans(
    job: &Job<'_>,
    sheet: &mut Sheet<'_>,
    span_names: Vec<span::Name>,
    layout: &Layout,
    piles: &Piles,
) -> Result<(), Vec<Diagnostic>> {
    let &Job {
        figure,
        chart,
        kit,
        turn,
        right,
        styles: Styles { ref strong, .. },
        ..
    } = job;
    let &Layout {
        c_start,
        names_edge,
        span_bounds,
        span_top,
        ref span_places,
        ..
    } = layout;
    let pitch = piles.pitch;
    // Bands behind the bars, then the bars, the zero line and the reference lines.
    for (span, fill) in chart
        .overlays
        .spans
        .iter()
        .zip(span::tints(figure, chart, kit)?)
    {
        // Its categories' whole room, less a hair between neighbouring spans.
        let at = |v: i128| {
            let v = i32::try_from(v).unwrap_or(0);
            c_start.saturating_add(v.saturating_mul(pitch))
        };
        let (from, to) = span.x.value;
        let near = at(from).saturating_add(2 * U);
        let far = at(to.saturating_add(1)).saturating_sub(2 * U);
        let shape = if turn.across {
            turn.rect(near, far, names_edge, right)
        } else {
            turn.rect(near, far, span_bounds.0, span_bounds.1)
        };
        sheet.draw(OpKind::Polygon {
            points: corners(shape),
            fill,
        });
    }
    if turn.across {
        for name in span_names {
            let (from, to) = chart
                .overlays
                .spans
                .get(name.span)
                .map_or((0, 0), |s| s.x.value);
            let halves = i32::try_from(from.saturating_add(to).saturating_add(1)).unwrap_or(0);
            let middle = c_start.saturating_add(halves.saturating_mul(pitch >> 1));
            let spot = centred(&name.set, At::Right, right.saturating_sub(4 * U), middle);
            let (side, x, y) = (spot.at, spot.x, spot.y);
            let at = chart.overlays.bands.len().saturating_add(name.span);
            let what = ItemRef::Chart(chart.name.value.clone(), ChartPart::Band(at));
            sheet.label(name.set, side, x, y, name.color, Some(0), what);
        }
    } else {
        span::label(
            sheet,
            chart,
            span_names,
            span_places,
            span_top,
            strong,
            |set| baseline(set, strong),
        );
    }
    Ok(())
}

/// The bands, the bars, the line they stand on and the reference lines; which op each series'
/// bars are.
pub(super) fn paint(
    job: &Job<'_>,
    sheet: &mut Sheet<'_>,
    piles: &Piles,
    layout: &Layout,
    across: &Across,
) -> Result<Vec<(usize, usize)>, Vec<Diagnostic>> {
    let &Job {
        figure,
        chart,
        kit,
        turn,
        styles: Styles { base, ref hues, .. },
        ..
    } = job;
    let Piles {
        all,
        shapes,
        values_at,
        ..
    } = piles;
    let one = |d: Diagnostic| vec![d];
    let v_rect = |a: i32, b: i32| turn.rect(layout.c_start, layout.c_end, a, b);
    for band in &chart.overlays.bands {
        let color = band_role(figure, chart, kit, band.color.as_ref()).map_err(one)?;
        let (a, b) = band.y.value;
        sheet.draw(OpKind::Polygon {
            points: corners(v_rect(values_at.at(a.parts()), values_at.at(b.parts()))),
            fill: wash(kit, color.line),
        });
    }
    // Bars and keys are painted in the vivid tone of their lines. A chart that writes a value
    // inside a bar repaints them all in the tone made to hold it.
    let mut painted: Vec<(usize, usize)> = Vec::with_capacity(all.len());
    for (bar, &shape) in all.iter().zip(shapes) {
        let fill = hues.get(bar.series).map_or(kit.palette.ink, |c| c.line);
        painted.push((sheet.ops.len(), bar.series));
        sheet.draw(OpKind::Polygon {
            points: corners(shape),
            fill,
        });
    }
    let (from_end, to_end) = across.line(turn, across.foot);
    sheet.rule(from_end, to_end, base);
    for (n, level) in chart.overlays.lines.iter().enumerate() {
        let color = role(figure, chart, kit, level.color.as_ref()).map_err(one)?;
        let ((x0, y0), (x1, y1)) = across.line(turn, values_at.at(level.y.value.parts()));
        sheet.draw(OpKind::Rule {
            from: Point { x: x0, y: y0 },
            to: Point { x: x1, y: y1 },
            width: LEVEL,
            color: color.line,
            group: level_group(chart, n),
            dash: Some(LEVEL_DASH),
        });
    }
    Ok(painted)
}

/// The squares of the line of keys, noted with the bars for their repainting.
pub(super) fn key_squares(
    job: &Job<'_>,
    sheet: &mut Sheet<'_>,
    keys: &[(i32, i32)],
    painted: &mut Vec<(usize, usize)>,
) {
    let line = up(job.styles.note.line_height);
    let hues = &job.styles.hues;
    // Keys.
    for (n, (&(x, y), color)) in keys.iter().zip(hues).enumerate() {
        let middle = y.saturating_add(line >> 1);
        let square = Rect {
            x0: x,
            y0: down(middle.saturating_sub(KEY >> 1)),
            x1: x.saturating_add(KEY),
            y1: down(middle.saturating_sub(KEY >> 1)).saturating_add(KEY),
        };
        painted.push((sheet.ops.len(), n));
        sheet.draw(OpKind::Polygon {
            points: corners(square),
            fill: color.line,
        });
    }
}

/// Repaints every bar and key in the tone made to hold a value written inside it.
pub(super) fn repaint(job: &Job<'_>, sheet: &mut Sheet<'_>, painted: Vec<(usize, usize)>) {
    for (at, series) in painted {
        if let Some(op) = sheet.ops.get_mut(at)
            && let OpKind::Polygon { fill, .. } = &mut op.kind
            && let Some(color) = job.styles.hues.get(series)
        {
            *fill = color.solid;
        }
    }
}
