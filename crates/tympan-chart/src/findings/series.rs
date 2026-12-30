//! W010: a series hidden under later ones.

use super::common::{SHOWN, UNIT};
use crate::scale;
use tympan_model::chart::Chart;
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::drawing::{Drawing, OpKind};
use tympan_model::figure::Figure;
use tympan_model::geom::Point;

/// One step of a series as drawn: the two rows it joins, its ends and the width of its line.
pub(super) struct Drawn {
    pub(super) rows: (usize, usize),
    pub(super) a: Point,
    pub(super) b: Point,
    pub(super) width: i32,
}

/// The steps of series `n`, by their rows, rising. The drawing has a line for each unbroken run
/// of two values or more, in order.
pub(super) fn steps(chart: &Chart, drawing: &Drawing, n: usize) -> Vec<Drawn> {
    let Some(series) = chart.series.get(n) else {
        return Vec::new();
    };
    let rows: Vec<usize> = series
        .values
        .iter()
        .enumerate()
        .filter_map(|(row, v)| v.map(|_| row))
        .collect();
    let runs = rows.chunk_by(|a, b| a.checked_add(1) == Some(*b));
    let lines = drawing.ops.iter().filter_map(|op| match &op.kind {
        OpKind::Line {
            points,
            width,
            group,
            ..
        } if *width > UNIT && *group == n.saturating_add(1) => Some((points, *width)),
        OpKind::Line { .. }
        | OpKind::Rule { .. }
        | OpKind::Dot { .. }
        | OpKind::Rect { .. }
        | OpKind::Route { .. }
        | OpKind::Head { .. }
        | OpKind::Polygon { .. }
        | OpKind::Area { .. }
        | OpKind::Glyphs { .. }
        | OpKind::Outline { .. }
        | OpKind::Curve { .. }
        | OpKind::Symbol { .. } => None,
    });
    let mut all = Vec::new();
    for (run, (points, width)) in runs.filter(|r| r.len() > 1).zip(lines) {
        for (rows, ends) in run.windows(2).zip(points.windows(2)) {
            if let ([from, to], [a, b]) = (rows, ends) {
                all.push(Drawn {
                    rows: (*from, *to),
                    a: *a,
                    b: *b,
                    width,
                });
            }
        }
    }
    all
}

/// W010: a series that lies under later ones along more than half of its length, where a
/// reader cannot see it. Series that agree for a stretch and then part are ordinary.
pub(super) fn hidden(figure: &Figure, chart: &Chart, drawing: &Drawing) -> Vec<Diagnostic> {
    let drawn: Vec<_> = (0..chart.series.len())
        .map(|n| steps(chart, drawing, n))
        .collect();
    let mut found = Vec::new();
    for (n, own) in drawn.iter().enumerate() {
        let (mut length, mut under) = (0_u64, 0_u64);
        let mut covering = Vec::new();
        let mut span: Option<(usize, usize)> = None;
        for &Drawn { rows, a, b, width } in own {
            let long = u64::from(a.x.abs_diff(b.x));
            length = length.saturating_add(long);
            // Nearer than half a width, at both ends: more than half of its ink is covered.
            let near = |p: Point, q: Point| p.y.abs_diff(q.y) <= (width >> 1).unsigned_abs();
            let over = drawn
                .iter()
                .enumerate()
                .skip(n.saturating_add(1))
                // A series has one step at most for a pair of rows: it is looked up, since every
                // step of every later series is too much to read for each ([#241]).
                //
                // [#241]: https://github.com/tympan-dev/tympan/issues/241
                .find(|(_, later)| {
                    later
                        .binary_search_by_key(&rows, |s| s.rows)
                        .ok()
                        .and_then(|i| later.get(i))
                        .is_some_and(|s| near(a, s.a) && near(b, s.b))
                });
            let Some((m, _)) = over else { continue };
            under = under.saturating_add(long);
            if !covering.contains(&m) {
                covering.push(m);
            }
            span = Some((span.map_or(rows.0, |s| s.0), rows.1));
        }
        let Some((from, to)) = span else { continue };
        if under.saturating_mul(2) <= length {
            continue;
        }
        let Some(series) = chart.series.get(n) else {
            continue;
        };
        covering.sort_unstable();
        let above: Vec<String> = covering
            .iter()
            .map(|m| format!("{}.series[{m}]", chart.name.value))
            .collect();
        let percent = under.saturating_mul(100).checked_div(length).unwrap_or(100);
        let mut diagnostic = Diagnostic::new(
            Code::W010,
            format!(
                "{}.series[{n}] lies under {} along {percent}% of its length, between {} and {}: \
                 it cannot be seen there. Chart them apart, or draw one of them only where \
                 they differ.",
                chart.name.value,
                above.join(" and "),
                scale::moment(&chart.x.values, from),
                scale::moment(&chart.x.values, to),
            ),
        );
        diagnostic
            .subjects
            .push(figure.subject(None, &series.column.path, series.column.span));
        found.push(diagnostic);
    }
    figure.keep_most(&mut found, SHOWN);
    found
}
