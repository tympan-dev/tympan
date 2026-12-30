//! What the data itself is warned of.

use tympan_model::chart::{Chart, Kind, Number, Series, XColumn};
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::figure::Figure;

/// The key that would read a column of numbers as Unix time, `"unix"` or `"unix-ms"`, when it
/// looks like one: whole numbers, rising, within 2001 to 2100. An x with a unit is a number.
#[must_use]
pub fn looks_like_unix_time(chart: &Chart) -> Option<&'static str> {
    let XColumn::Numbers(all) = &chart.x.values else {
        return None;
    };
    if matches!(chart.kind, Kind::Bar | Kind::Heatmap | Kind::Waffle)
        || chart.x.unit.is_some()
        || all.len() < 2
    {
        return None;
    }
    let (first, last) = (all.iter().min()?.parts(), all.iter().max()?.parts());
    let one = Number::ONE.parts();
    if all.iter().any(|n| n.parts().rem_euclid(one) != 0) {
        return None;
    }
    // 2001-01-01 and 2101-01-01, in seconds from 1970.
    let within = |per: i128| {
        let from = one.saturating_mul(per).saturating_mul(978_307_200);
        let to = one.saturating_mul(per).saturating_mul(4_133_980_800);
        first >= from && last < to
    };
    if within(1) {
        Some("unix")
    } else {
        within(1000).then_some("unix-ms")
    }
}

/// W016: numbers along x that look like Unix time are never drawn as times without a word.
pub(super) fn unix_like(figure: &Figure, chart: &Chart) -> Option<Diagnostic> {
    let kind = looks_like_unix_time(chart)?;
    let mut diagnostic = Diagnostic::new(
        Code::W016,
        format!(
            "The x of {} looks like Unix time and is drawn as plain numbers. If it is a time, \
             give x the key time = \"{kind}\", and it is drawn as UTC.",
            chart.name.value
        ),
    );
    let column = &chart.x.column;
    diagnostic
        .subjects
        .push(figure.subject(None, &column.path, column.span));
    Some(diagnostic)
}

/// W019: a series of a stack that is, exactly and in every row, the sum of all the others.
pub(super) fn counted_twice(figure: &Figure, chart: &Chart) -> Option<Diagnostic> {
    if !chart.bars.stack
        || matches!(chart.kind, Kind::Line | Kind::Heatmap | Kind::Waffle)
        || chart.series.len() < 3
    {
        return None;
    }
    let value = |s: &Series, row: usize| s.values.get(row).copied().flatten().map(Number::parts);
    let rows: Option<Vec<i128>> = (0..chart.x.values.len())
        .map(|row| {
            let mut parts = chart.series.iter().map(|s| value(s, row));
            parts.try_fold(0_i128, |sum, v| sum.checked_add(v?))
        })
        .collect();
    let sums = rows?;
    let is_total = |series: &Series| {
        let mut rows = sums.iter().enumerate();
        rows.all(|(row, sum)| value(series, row).and_then(|v| v.checked_mul(2)) == Some(*sum))
    };
    let (n, total) = chart.series.iter().enumerate().find(|(_, s)| is_total(s))?;
    // Beside one other that is ever more than nothing it is that one's equal, not a total.
    let others = chart
        .series
        .iter()
        .enumerate()
        .filter(|(m, s)| *m != n && s.values.iter().flatten().any(|v| v.parts() != 0));
    if others.count() < 2 {
        return None;
    }
    let mut diagnostic = Diagnostic::new(
        Code::W019,
        format!(
            "{}.series[{n}], column `{}`, is in every row the sum of the other series, so the \
             stack counts everything twice. Take it out: the top of the stack is the total.",
            chart.name.value, total.column.value
        ),
    );
    diagnostic
        .subjects
        .push(figure.subject(None, &total.column.path, total.column.span));
    Some(diagnostic)
}

/// W020: the ranges inside another or round one that have no name, so that nobody can tell what
/// each step of the tint stands for.
pub(super) fn unnamed(figure: &Figure, chart: &Chart) -> Vec<Diagnostic> {
    let holds = |n: usize| chart.overlays.ranges.iter().any(|r| r.inside == Some(n));
    let ranges = chart.overlays.ranges.iter().enumerate();
    ranges
        .filter(|(n, r)| r.label.is_none() && (r.inside.is_some() || holds(*n)))
        .map(|(_, range)| {
            let mut diagnostic = Diagnostic::new(
                Code::W020,
                format!(
                    "{}: the range `{}` to `{}` is one of several inside one another and has no \
                     `label`, so nobody can tell what its tint stands for. Give it one.",
                    range.low.path, range.low.value, range.high.value
                ),
            );
            diagnostic
                .subjects
                .push(figure.subject(None, &range.low.path, range.low.span));
            diagnostic
        })
        .collect()
}
