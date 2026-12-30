//! W009: points that cannot all be seen.

use super::common::UNIT;
use crate::place;
use tympan_model::chart::Chart;
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::drawing::{Drawing, OpKind};
use tympan_model::figure::Figure;

/// W009: neighbouring points of a series in one column of device pixels, the chart drawn
/// `pixels` wide. All are drawn, but not all can be seen.
#[must_use]
pub fn crowded(
    figure: &Figure,
    chart: &Chart,
    drawing: &Drawing,
    pixels: u32,
) -> Option<Diagnostic> {
    crowded_in(figure, chart, drawing, drawing.width, pixels)
}

/// Like [`crowded`], when `chart` is embedded in a wider canvas of `canvas_width` sub-units
/// exported `pixels` wide.
#[must_use]
pub fn crowded_in(
    figure: &Figure,
    chart: &Chart,
    drawing: &Drawing,
    canvas_width: i32,
    pixels: u32,
) -> Option<Diagnostic> {
    // Points hide one another whatever the width: `covered` judges them.
    if place::scatter::is(chart) {
        return None;
    }
    let canvas = u64::try_from(canvas_width).ok().filter(|&w| w > 0)?;
    let column = |x: i32| {
        u64::try_from(x)
            .unwrap_or(0)
            .saturating_mul(u64::from(pixels))
            .checked_div(canvas)
            .unwrap_or(0)
    };
    let (mut shared, mut pairs, mut least) = (0_usize, 0_usize, u64::MAX);
    for op in &drawing.ops {
        let (points, group) = match &op.kind {
            OpKind::Line {
                points,
                width,
                group,
                ..
            } if *width > UNIT => (points, group),
            // A layer of a stack is its fill alone.
            OpKind::Area { upper, group, .. } if place::stack::is(chart) => (upper, group),
            OpKind::Line { .. }
            | OpKind::Area { .. }
            | OpKind::Rule { .. }
            | OpKind::Dot { .. }
            | OpKind::Rect { .. }
            | OpKind::Route { .. }
            | OpKind::Head { .. }
            | OpKind::Polygon { .. }
            | OpKind::Glyphs { .. }
            | OpKind::Outline { .. }
            | OpKind::Curve { .. }
            | OpKind::Symbol { .. } => continue,
        };
        if !(1..=chart.series.len()).contains(group) {
            continue;
        }
        for pair in points.windows(2) {
            if let [a, b] = pair {
                pairs = pairs.saturating_add(1);
                if column(a.x) == column(b.x) {
                    shared = shared.saturating_add(1);
                }
                let step = u64::from(a.x.abs_diff(b.x));
                if step > 0 {
                    least = least.min(step);
                }
            }
        }
    }
    if shared == 0 {
        return None;
    }
    let enough = canvas.div_ceil(least.max(1));
    let mut diagnostic = Diagnostic::new(
        Code::W009,
        format!(
            "{shared} of {pairs} steps between neighbouring points fall within one column of \
             pixels at {pixels} pixels wide: every point is drawn, but not every one can be \
             seen. Export {enough} pixels wide or more, or give the data at coarser steps."
        ),
    );
    diagnostic
        .subjects
        .push(figure.subject(None, &chart.name.path, chart.name.span));
    Some(diagnostic)
}

/// W009 for a scatter chart: points that others hide.
pub(super) fn covered(figure: &Figure, chart: &Chart, drawing: &Drawing) -> Option<Diagnostic> {
    if !place::scatter::is(chart) {
        return None;
    }
    let points = place::scatter::drawn(chart, &drawing.ops);
    let hidden = place::scatter::hidden(&points);
    if hidden == 0 {
        return None;
    }
    let mut diagnostic = Diagnostic::new(
        Code::W009,
        format!(
            "{hidden} of {} points {} under others, with less than a quarter of {} to be seen: \
             every point is drawn, but not every one can be seen. Give the chart a larger \
             `size`, or a log scale where the data crowds at one end.",
            points.len(),
            if hidden == 1 { "lies" } else { "lie" },
            if hidden == 1 { "it" } else { "each" },
        ),
    );
    diagnostic
        .subjects
        .push(figure.subject(None, &chart.name.path, chart.name.span));
    Some(diagnostic)
}
