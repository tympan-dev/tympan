//! What a drawn timeline warns of about its lines and bands.

use tympan_model::diag::{Code, Diagnostic};
use tympan_model::drawing::{Drawing, OpKind};
use tympan_model::figure::Figure;
use tympan_model::id::ItemRef;
use tympan_model::span::Located;
use tympan_model::timeline::Timeline;

use super::label_of;
use crate::place::look::LEVEL;
use crate::stroke;

/// W007: two lines, or a line and the edge of a band, that name different moments and are drawn
/// with less than a unit of paper between them; and two lines at one moment, of which only one
/// is seen. A line on the very date a band begins or ends says what it shows.
#[must_use]
pub fn timeline_findings(
    figure: &Figure,
    timeline: &Timeline,
    drawing: &Drawing,
) -> Vec<Diagnostic> {
    let mut lines: Vec<(i32, usize)> = Vec::new();
    for op in &drawing.ops {
        if let OpKind::Rule {
            from,
            group,
            dash: Some(_),
            ..
        } = &op.kind
            && let Some(n) = group.checked_sub(1)
            && !lines.iter().any(|&(_, m)| m == n)
        {
            lines.push((from.x, n));
        }
    }
    lines.sort_unstable();
    let near = |a: i32, b: i32, ink: i32| {
        a.abs_diff(b) < ink.saturating_add(stroke::INK_GAP).unsigned_abs()
    };
    let mut found = Vec::new();
    let mut warn = |one: &Located<String>, two: &Located<String>, what: &str| {
        let message = format!(
            "{} ({}) and {what}{} ({}) are drawn too close to tell apart.",
            one.path, one.value, two.path, two.value
        );
        let mut diagnostic = Diagnostic::new(Code::W007, message);
        for at in [one, two] {
            let subject = figure.subject(None, &at.path, at.span);
            diagnostic.subjects.push(subject);
        }
        found.push(diagnostic);
    };
    for pair in lines.windows(2) {
        if let [(a, n), (b, m)] = *pair
            && near(a, b, LEVEL)
            && let (Some(one), Some(two)) =
                (timeline.lines.get(n.min(m)), timeline.lines.get(n.max(m)))
        {
            warn(&one.x.written, &two.x.written, "");
        }
    }
    // The bands are the first things painted, in their order.
    let fills = drawing.ops.iter().filter_map(|op| {
        let OpKind::Polygon { points, .. } = &op.kind else {
            return None;
        };
        Some((points.first()?.x, points.get(1)?.x))
    });
    for (band, (x0, x1)) in timeline.bands.iter().zip(fills) {
        let ends = [
            (x0, band.from.begins, &band.from),
            (x1, band.to.ends, &band.to),
        ];
        for &(x, n) in &lines {
            let Some(day) = timeline.lines.get(n) else {
                continue;
            };
            let close = ends
                .iter()
                .find(|&&(edge, date, _)| near(x, edge, LEVEL >> 1) && date != day.x.begins);
            if let Some((_, _, when)) = close {
                warn(&day.x.written, &when.written, "an edge of the band to ");
            }
        }
    }
    found
}

/// G013 for words that stand on a line of a timeline, which only a `label_offset` can do.
#[must_use]
pub fn timeline_stroke_finding(
    figure: &Figure,
    timeline: &Timeline,
    what: &ItemRef,
    group: usize,
) -> Option<Diagnostic> {
    let ItemRef::Chart(_, part) = what else {
        return None;
    };
    let label = label_of(timeline, *part)?;
    let line = match group.checked_sub(1) {
        None => "the axis or a rule of the lanes".to_owned(),
        Some(n) => format!("the line at {}", timeline.lines.get(n)?.x.written.value),
    };
    let message = format!(
        "The name \"{}\" stands on {line}. Change or take out its label_offset.",
        label.value.replace('\n', " ")
    );
    let mut diagnostic = Diagnostic::new(Code::G013, message);
    diagnostic
        .subjects
        .push(figure.subject(Some(what), &label.path, label.span));
    Some(diagnostic)
}
