//! W007: reference lines and band edges too close to tell apart.

use super::common::SHOWN;
use crate::stroke;
use tympan_model::chart::Chart;
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::drawing::{Drawing, OpKind};
use tympan_model::figure::Figure;
use tympan_model::span::Span;

/// W007: two reference lines, or a line and the edge of a band, with less than a unit of paper
/// between their ink, which read as one. A warning: the drawing is true to the data.
pub(super) fn merged(figure: &Figure, chart: &Chart, drawing: &Drawing) -> Vec<Diagnostic> {
    // The height of each reference line with its half width, and of each edge of a band.
    let mut lines = Vec::new();
    let mut edges = Vec::new();
    let mut bands = 0_usize;
    let mut spans = 0_usize;
    // Panels draw each span once each.
    let plots = if chart.layout.panels {
        chart.series.len()
    } else {
        1
    };
    let tints = chart.overlays.spans.len().saturating_mul(plots);
    for op in &drawing.ops {
        match &op.kind {
            OpKind::Rule {
                from,
                width,
                group,
                dash: Some(_),
                ..
            } => {
                let n = group.saturating_sub(chart.series.len().saturating_add(1));
                lines.push((from.y, *width >> 1, n));
            }
            // The spans are the first fills, then the bands; bars and keys follow.
            OpKind::Polygon { .. } if spans < tints => {
                spans = spans.saturating_add(1);
            }
            OpKind::Polygon { points, .. } if bands < chart.overlays.bands.len() => {
                edges.extend(points.first().map(|p| (p.y, bands)));
                edges.extend(points.get(2).map(|p| (p.y, bands)));
                bands = bands.saturating_add(1);
            }
            OpKind::Rule { .. }
            | OpKind::Line { .. }
            | OpKind::Dot { .. }
            | OpKind::Rect { .. }
            | OpKind::Route { .. }
            | OpKind::Head { .. }
            | OpKind::Polygon { .. }
            | OpKind::Area { .. }
            | OpKind::Glyphs { .. }
            | OpKind::Outline { .. }
            | OpKind::Curve { .. }
            | OpKind::Symbol { .. } => {}
        }
    }
    // Panels repeat every line: the first panel's say how they lie to one another.
    if chart.layout.panels {
        lines.sort_unstable_by_key(|&(y, _, n)| (n, y));
        lines.dedup_by_key(|&mut (_, _, n)| n);
    }
    lines.sort_unstable();
    let near = |a: i32, b: i32, ink: i32| {
        a.abs_diff(b) < ink.saturating_add(stroke::INK_GAP).unsigned_abs()
    };
    let level = |n: usize| {
        let y = chart.overlays.lines.get(n).map(|l| &l.y);
        y.map(|y| (y.path.clone(), y.span, y.value.written(y.value.places())))
    };
    let mut found = Vec::new();
    let mut warn = |one: (String, Span, String), two: (String, Span, String), what: &str| {
        let mut diagnostic = Diagnostic::new(
            Code::W007,
            format!(
                "{} ({}) and {what}{} ({}) are drawn too close to tell apart.",
                one.0, one.2, two.0, two.2
            ),
        );
        for (path, span, _) in [one, two] {
            diagnostic.subjects.push(figure.subject(None, &path, span));
        }
        found.push(diagnostic);
    };
    for pair in lines.windows(2) {
        if let [(y0, h0, a), (y1, h1, b)] = *pair
            && near(y0, y1, h0.saturating_add(h1))
            && let (Some(one), Some(two)) = (level(a.min(b)), level(a.max(b)))
        {
            warn(one, two, "");
        }
    }
    for &(y, half, n) in &lines {
        let close = edges.iter().find(|&&(edge, _)| near(y, edge, half));
        if let Some(&(_, band)) = close
            && let Some(one) = level(n)
            && let Some(b) = chart.overlays.bands.get(band)
        {
            let (low, high) = b.y.value;
            let range = format!(
                "{} to {}",
                low.written(low.places()),
                high.written(high.places())
            );
            warn(one, (b.y.path.clone(), b.y.span, range), "an edge of ");
        }
    }
    figure.keep_most(&mut found, SHOWN);
    found
}
