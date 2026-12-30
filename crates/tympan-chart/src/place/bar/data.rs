//! What the figures of a bar chart add up to.

use tympan_model::chart::{Chart, Number};
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::figure::Figure;

use crate::place::yaxis::{not_zero, outside};

/// The values drawn, in drawing order, as `(series, row)`: the fills after those of the bands.
pub(crate) fn fills(chart: &Chart) -> Vec<(usize, usize)> {
    let mut all = Vec::new();
    for row in 0..chart.x.values.len() {
        for (n, series) in chart.series.iter().enumerate() {
            if series.values.get(row).copied().flatten().is_some() {
                all.push((n, row));
            }
        }
    }
    all
}

/// The exact sums of a category's parts: those above zero and those below.
pub(super) fn sums(chart: &Chart, row: usize) -> (i128, i128) {
    let parts = chart.series.iter().filter_map(|s| {
        let v = s.values.get(row).copied().flatten()?;
        Some(v.parts())
    });
    parts.fold((0, 0), |(up, under), v| {
        if v < 0 {
            (up, under.saturating_add(v))
        } else {
            (up.saturating_add(v), under)
        }
    })
}

/// What the values span, zero included.
pub(super) fn span(chart: &Chart) -> (i128, i128) {
    let (mut low, mut high) = (0_i128, 0_i128);
    for row in 0..chart.x.values.len() {
        if chart.bars.stack {
            let (above, under) = sums(chart, row);
            (low, high) = (low.min(under), high.max(above));
        } else {
            for v in chart
                .series
                .iter()
                .filter_map(|s| s.values.get(row).copied().flatten())
            {
                (low, high) = (low.min(v.parts()), high.max(v.parts()));
            }
        }
    }
    for level in &chart.overlays.lines {
        let v = level.y.value.parts();
        (low, high) = (low.min(v), high.max(v));
    }
    for band in &chart.overlays.bands {
        let (a, b) = band.y.value;
        (low, high) = (low.min(a.parts()), high.max(b.parts()));
    }
    (low, high)
}

/// The total written for a row: of a stack of several series, where it is one end of one pile.
pub(super) fn total_of(chart: &Chart, row: usize) -> Option<Number> {
    let whole = chart
        .series
        .iter()
        .all(|s| s.values.get(row).copied().flatten().is_some());
    let (above, under) = sums(chart, row);
    (chart.bars.stack && chart.series.len() > 1 && whole && (above == 0 || under == 0))
        .then(|| Number::from_parts(above.saturating_add(under)))
        .flatten()
}

/// The rows that have a total to write.
pub(crate) fn totalled(chart: &Chart) -> Vec<usize> {
    (0..chart.x.values.len())
        .filter(|&row| total_of(chart, row).is_some())
        .collect()
}

/// G015 for bars that would not start at zero; G014 for a stated end that leaves a value out.
pub(super) fn check(figure: &Figure, chart: &Chart) -> Result<(), Vec<Diagnostic>> {
    if let Some(found) = not_zero(figure, chart) {
        return Err(vec![found]);
    }
    let found: Vec<Diagnostic> = [
        crate::place::yaxis::Side::From,
        crate::place::yaxis::Side::To,
    ]
    .into_iter()
    .filter_map(|side| outside(figure, chart, side))
    .collect();
    if !found.is_empty() {
        return Err(found);
    }
    if !chart.bars.stack {
        return Ok(());
    }
    // A pile past a stated end would be cut.
    let (mut low, mut high) = (0_i128, 0_i128);
    for row in 0..chart.x.values.len() {
        let (above, under) = sums(chart, row);
        (low, high) = (low.min(under), high.max(above));
    }
    for (end, sum, past) in [
        (
            &chart.y.from,
            low,
            chart.y.from.as_ref().is_some_and(|f| low < f.value.parts()),
        ),
        (
            &chart.y.to,
            high,
            chart.y.to.as_ref().is_some_and(|t| high > t.value.parts()),
        ),
    ] {
        if past
            && let Some(end) = end
            && let Some(sum) = Number::from_parts(sum)
        {
            let mut diagnostic = Diagnostic::new(
                Code::G014,
                format!(
                    "A stack of the chart reaches {}, past {} = {}. Widen it or remove it.",
                    sum.written(sum.places()),
                    end.path,
                    end.value.written(end.value.places())
                ),
            );
            diagnostic
                .subjects
                .push(figure.subject(None, &end.path, end.span));
            return Err(vec![diagnostic]);
        }
    }
    Ok(())
}
