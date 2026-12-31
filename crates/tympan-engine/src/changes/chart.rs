//! What differs between two versions of a chart: its data, what its axes show, and which part
//! of the earlier version each part of the later one is.

use std::collections::{BTreeMap, BTreeSet};

use tympan_chart::scale;
use tympan_model::chart::{Chart, Number, Series, XColumn};
use tympan_model::diag::{
    AxisChange, AxisEnds, ChartChanges, MarkChange, SeriesChange, SourceChange, ValueChange,
    ValuePoint,
};
use tympan_model::id::{ChartPart, ItemRef};
use tympan_model::placed::Placed;

/// The x of a row, by which rows of the two versions are matched.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum At {
    Number(Number),
    Time(i64),
    Name(String),
}

/// Each row's x, and which of the rows with that x it is: a scatter chart may repeat one.
fn rows(x: &XColumn) -> Vec<(At, usize)> {
    let mut seen: BTreeMap<At, usize> = BTreeMap::new();
    let mut all = Vec::with_capacity(x.len());
    for at in places(x) {
        let turn = seen.entry(at.clone()).or_default();
        all.push((at, *turn));
        *turn = turn.saturating_add(1);
    }
    all
}

fn places(x: &XColumn) -> Vec<At> {
    match x {
        XColumn::Numbers(all) => all.iter().copied().map(At::Number).collect(),
        XColumn::Times { at, .. } => at.iter().copied().map(At::Time).collect(),
        XColumn::Names(all) => all.iter().cloned().map(At::Name).collect(),
    }
}

/// A value as the chart writes it.
fn written(value: Number) -> String {
    let mut text = value.written(value.places());
    scale::group_four(&mut text);
    scale::minus(&text)
}

/// The values a column has, by x: each with its row.
fn values(column: &[Option<Number>], at: &[(At, usize)]) -> BTreeMap<(At, usize), (usize, Number)> {
    at.iter()
        .zip(column)
        .enumerate()
        .filter_map(|(row, (x, value))| Some((x.clone(), (row, (*value)?))))
        .collect()
}

fn series_change(
    column: &str,
    (was, a): (&Chart, &[Option<Number>]),
    (is, b): (&Chart, &[Option<Number>]),
) -> SeriesChange {
    let before = values(a, &rows(&was.x.values));
    let after = values(b, &rows(&is.x.values));
    let mut change = SeriesChange {
        column: column.to_owned(),
        added: after.keys().filter(|x| !before.contains_key(x)).count(),
        removed: before.keys().filter(|x| !after.contains_key(x)).count(),
        changed: 0,
        largest: None,
    };
    let mut most = 0;
    // In the order of the later rows, so that the first of equal changes is named.
    let mut both: Vec<(usize, Number, Number)> = after
        .iter()
        .filter_map(|(x, &(row, new))| Some((row, before.get(x)?.1, new)))
        .filter(|(_, old, new)| old != new)
        .collect();
    both.sort_unstable_by_key(|&(row, ..)| row);
    for (row, old, new) in both {
        change.changed = change.changed.saturating_add(1);
        let by = new.parts().saturating_sub(old.parts()).unsigned_abs();
        if by > most {
            most = by;
            change.largest = Some(ValueChange {
                x: scale::moment(&is.x.values, row),
                before: written(old),
                after: written(new),
            });
        }
    }
    change
}

fn x_ends(x: &XColumn) -> AxisEnds {
    let count = x.len();
    // The rows of a scatter chart are in any order.
    let points = scale::points(x);
    let rows = || points.iter().enumerate();
    let least = rows().min_by_key(|(_, at)| **at).map_or(0, |(row, _)| row);
    let most = rows().max_by_key(|(_, at)| **at).map_or(0, |(row, _)| row);
    AxisEnds {
        from: scale::moment(x, least),
        to: scale::moment(x, most),
        count,
    }
}

fn y_ends(axis: &[String]) -> Option<AxisEnds> {
    Some(AxisEnds {
        from: axis.first()?.clone(),
        to: axis.last()?.clone(),
        count: axis.len(),
    })
}

/// Which part of the earlier chart each part of the later one is.
pub(super) struct Matched {
    /// The later series of each earlier one, by column.
    series: BTreeMap<usize, usize>,
    /// The later line, band or span, and mark of each earlier one.
    lines: BTreeMap<usize, usize>,
    bands: BTreeMap<usize, usize>,
    marks: BTreeMap<usize, usize>,
    /// The later row of each earlier one, by x.
    rows: BTreeMap<usize, usize>,
}

/// The later of each earlier element: the one with the same key, alike ones in their order.
fn by<K: Ord>(
    old: impl Iterator<Item = K>,
    new: impl Iterator<Item = K>,
) -> BTreeMap<usize, usize> {
    let mut at: BTreeMap<K, Vec<usize>> = BTreeMap::new();
    for (j, key) in new.enumerate().collect::<Vec<_>>().into_iter().rev() {
        at.entry(key).or_default().push(j);
    }
    old.enumerate()
        .filter_map(|(i, key)| Some((i, at.get_mut(&key)?.pop()?)))
        .collect()
}

/// [`by`] the label, then by the place in the list among those left.
fn labelled<'a>(
    old: impl Iterator<Item = Option<&'a str>> + Clone,
    new: impl Iterator<Item = Option<&'a str>> + Clone,
) -> BTreeMap<usize, usize> {
    let mut found = by(
        old.clone()
            .enumerate()
            .map(|(i, l)| (l.is_none().then_some(i), l)),
        new.clone()
            .enumerate()
            .map(|(i, l)| (l.is_none().then_some(i), l)),
    );
    let taken: BTreeSet<usize> = found.values().copied().collect();
    let count = new.count();
    for i in 0..old.count() {
        if !found.contains_key(&i) && i < count && !taken.contains(&i) {
            found.insert(i, i);
        }
    }
    found
}

impl Matched {
    pub(super) fn new(was: &Chart, is: &Chart) -> Matched {
        let column = |s: &Series| s.column.value.clone();
        let bands = |c: &Chart| -> Vec<Option<String>> {
            // Spans are numbered after the bands, and ranges after them, as their labels are.
            let bands = c.overlays.bands.iter().map(|b| b.label.as_ref());
            let spans = c.overlays.spans.iter().map(|s| s.label.as_ref());
            bands
                .chain(spans)
                .chain(c.overlays.ranges.iter().map(|r| r.label.as_ref()))
                .map(|l| l.map(|l| l.value.clone()))
                .collect()
        };
        let (bands_was, bands_is) = (bands(was), bands(is));
        Matched {
            series: by(was.series.iter().map(column), is.series.iter().map(column)),
            lines: labelled(
                was.overlays
                    .lines
                    .iter()
                    .map(|l| l.label.as_ref().map(|l| l.value.as_str())),
                is.overlays
                    .lines
                    .iter()
                    .map(|l| l.label.as_ref().map(|l| l.value.as_str())),
            ),
            bands: labelled(
                bands_was.iter().map(Option::as_deref),
                bands_is.iter().map(Option::as_deref),
            ),
            marks: labelled(
                was.overlays
                    .marks
                    .iter()
                    .map(|m| Some(m.label.value.as_str())),
                is.overlays
                    .marks
                    .iter()
                    .map(|m| Some(m.label.value.as_str())),
            ),
            rows: by(
                rows(&was.x.values).into_iter(),
                rows(&is.x.values).into_iter(),
            ),
        }
    }

    /// A part of the earlier chart as the later one numbers it; `None` when it is gone.
    pub(super) fn part(&self, part: ChartPart) -> Option<ChartPart> {
        let of = |map: &BTreeMap<usize, usize>, i: usize| map.get(&i).copied();
        Some(match part {
            ChartPart::SeriesName(n) => ChartPart::SeriesName(of(&self.series, n)?),
            ChartPart::SeriesValue(n) => ChartPart::SeriesValue(of(&self.series, n)?),
            ChartPart::Line(n) => ChartPart::Line(of(&self.lines, n)?),
            ChartPart::Band(n) => ChartPart::Band(of(&self.bands, n)?),
            ChartPart::Mark(n) => ChartPart::Mark(of(&self.marks, n)?),
            ChartPart::MarkNote(n) => ChartPart::MarkNote(of(&self.marks, n)?),
            ChartPart::Value(s, r) => ChartPart::Value(of(&self.series, s)?, of(&self.rows, r)?),
            ChartPart::Total(r) => ChartPart::Total(of(&self.rows, r)?),
            ChartPart::Subtitle
            | ChartPart::Source
            | ChartPart::YTitle
            | ChartPart::XTitle
            | ChartPart::XTick(_)
            | ChartPart::XPeriod(_)
            | ChartPart::YTick(_)
            | ChartPart::PanelXTick(..)
            | ChartPart::PanelXPeriod(..)
            | ChartPart::PanelYTick(..)
            | ChartPart::Item(_)
            | ChartPart::ItemLabel(_)
            | ChartPart::Lane(_)
            | ChartPart::Cell(_)
            | ChartPart::CellValue(_)
            | ChartPart::KeySwatch(_)
            | ChartPart::KeyLabel(_)
            | ChartPart::Drawn(_) => part,
        })
    }
}

/// Whether a part is told by the axes or the data, and so is not listed among the things that
/// moved: ticks, and the values written at bars.
pub(super) fn counted_apart(item: &ItemRef) -> bool {
    matches!(
        item,
        ItemRef::Chart(
            _,
            ChartPart::XTick(_)
                | ChartPart::XPeriod(_)
                | ChartPart::YTick(_)
                | ChartPart::PanelXTick(..)
                | ChartPart::PanelXPeriod(..)
                | ChartPart::PanelYTick(..)
                | ChartPart::Value(..)
                | ChartPart::Total(_)
        )
    )
}

/// Whether the source changes speak of a part of the later chart `name`.
pub(super) fn named(
    source: &[SourceChange],
    data: &ChartChanges,
    chart: &Chart,
    part: ChartPart,
) -> bool {
    let id = &chart.name.value;
    let spoken = |path: String| {
        source.iter().any(|c| {
            c.path
                .strip_prefix(&path)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
        })
    };
    let under = |key: &str| spoken(format!("chart.{id}.{key}"));
    match part {
        ChartPart::Subtitle => under("subtitle"),
        ChartPart::Source => under("source"),
        ChartPart::YTitle => under("y.title"),
        ChartPart::XTitle => under("x.title"),
        ChartPart::SeriesName(n) | ChartPart::SeriesValue(n) => {
            under(&format!("series[{n}]"))
                || chart
                    .series
                    .get(n)
                    .is_some_and(|s| data.values.iter().any(|v| v.column == s.column.value))
        }
        ChartPart::Line(n) => under(&format!("lines[{n}]")),
        ChartPart::Band(n) => {
            // The number counts bands, then spans, then ranges; the path has the place written.
            let bands = chart.overlays.bands.iter().map(|b| &b.y.path);
            let spans = chart.overlays.spans.iter().map(|s| &s.x.path);
            let ranges = chart.overlays.ranges.iter().map(|r| &r.low.path);
            let path = bands.chain(spans).chain(ranges).nth(n);
            let entry = path.and_then(|p| Some(p.get(..=p.rfind("].")?)?.to_owned()));
            let range = n.checked_sub(
                chart
                    .overlays
                    .bands
                    .len()
                    .saturating_add(chart.overlays.spans.len()),
            );
            let columns = range
                .and_then(|n| chart.overlays.ranges.get(n))
                .map(|r| [&r.low.value, &r.high.value]);
            entry.is_some_and(spoken)
                || columns.is_some_and(|c| data.values.iter().any(|v| c.contains(&&v.column)))
        }
        ChartPart::Mark(n) | ChartPart::MarkNote(n) => {
            let mark = format!("{id}.mark[{n}]");
            under(&format!("marks[{n}]")) || data.marks.iter().any(|m| m.id == mark)
        }
        ChartPart::Item(_)
        | ChartPart::ItemLabel(_)
        | ChartPart::Lane(_)
        | ChartPart::Cell(_)
        | ChartPart::CellValue(_)
        | ChartPart::KeySwatch(_)
        | ChartPart::KeyLabel(_)
        | ChartPart::XTick(_)
        | ChartPart::XPeriod(_)
        | ChartPart::YTick(_)
        | ChartPart::PanelXTick(..)
        | ChartPart::PanelXPeriod(..)
        | ChartPart::PanelYTick(..)
        | ChartPart::Value(..)
        | ChartPart::Total(_)
        | ChartPart::Drawn(_) => false,
    }
}

/// What differs in the data and the axes.
pub(super) fn compare(
    was: &Chart,
    old: &Placed,
    is: &Chart,
    new: &Placed,
    matched: &Matched,
) -> ChartChanges {
    compare_axes(was, old.axis(), is, new.axis(), matched)
}

/// What differs in the data and the axes, given each chart's placed y-axis labels.
pub(super) fn compare_axes(
    was: &Chart,
    old_axis: &[String],
    is: &Chart,
    new_axis: &[String],
    matched: &Matched,
) -> ChartChanges {
    let (before, after) = (rows(&was.x.values), rows(&is.x.values));
    let had: BTreeSet<&(At, usize)> = before.iter().collect();
    let has: BTreeSet<&(At, usize)> = after.iter().collect();
    let mut found = ChartChanges {
        rows_added: has.difference(&had).count(),
        rows_removed: had.difference(&has).count(),
        ..ChartChanges::default()
    };
    let kept: BTreeSet<usize> = matched.series.values().copied().collect();
    for (i, a) in was.series.iter().enumerate() {
        let column = &a.column.value;
        let Some(b) = matched.series.get(&i).and_then(|&j| is.series.get(j)) else {
            found.series_removed.push(column.clone());
            continue;
        };
        let change = series_change(column, (was, &a.values), (is, &b.values));
        if change.added == 0 && change.removed == 0 && change.changed == 0 {
            found.series_same.push(column.clone());
        } else {
            found.values.push(change);
        }
    }
    // The columns of ranges, where both versions draw them: a range that came or went is told
    // by the source.
    let ends = |chart: &Chart| -> BTreeMap<String, Vec<Option<Number>>> {
        let ranges = chart.overlays.ranges.iter().flat_map(|r| {
            let low = r.rows.iter().map(|e| e.map(|e| e.0)).collect();
            let high = r.rows.iter().map(|e| e.map(|e| e.1)).collect();
            [(r.low.value.clone(), low), (r.high.value.clone(), high)]
        });
        ranges.collect()
    };
    let later = ends(is);
    for (column, a) in ends(was) {
        let Some(b) = later.get(&column) else {
            continue;
        };
        let change = series_change(&column, (was, &a), (is, b));
        let told = found.values.iter().any(|v| v.column == column);
        if !told && (change.added, change.removed, change.changed) != (0, 0, 0) {
            found.values.push(change);
        }
    }
    found.series_added = is
        .series
        .iter()
        .enumerate()
        .filter(|(j, _)| !kept.contains(j))
        .map(|(_, s)| s.column.value.clone())
        .collect();
    let (a, b) = (x_ends(&was.x.values), x_ends(&is.x.values));
    found.x = (a != b).then_some(AxisChange {
        before: a,
        after: b,
    });
    if let (Some(a), Some(b)) = (y_ends(old_axis), y_ends(new_axis))
        && old_axis != new_axis
    {
        found.y = Some(AxisChange {
            before: a,
            after: b,
        });
    }
    let point = |chart: &Chart, series: usize, row: usize| {
        let value = chart.series.get(series)?.values.get(row).copied()??;
        Some(ValuePoint {
            x: scale::moment(&chart.x.values, row),
            value: written(value),
        })
    };
    for (&i, &j) in &matched.marks {
        let (Some(a), Some(b)) = (was.overlays.marks.get(i), is.overlays.marks.get(j)) else {
            continue;
        };
        let (Some(before), Some(after)) = (point(was, a.series, a.row), point(is, b.series, b.row))
        else {
            continue;
        };
        if before != after {
            found.marks.push(MarkChange {
                id: format!("{}.mark[{j}]", is.name.value),
                before,
                after,
            });
        }
    }
    found
}
