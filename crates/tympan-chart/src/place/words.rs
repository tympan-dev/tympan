//! How a chart writes its names and numbers.

use tympan_model::chart::{Chart, Number, Series};
use tympan_model::figure::Figure;
use tympan_model::span::Located;
use tympan_model::text::{literal, outside_math};

use crate::scale;

/// A series' name as it is written. A column's name is data, so its dollar sign is one.
pub(crate) fn series_name(figure: &Figure, series: &Series) -> Located<String> {
    if let Some(label) = &series.label {
        return label.clone();
    }
    let mut column = series.column.clone();
    if figure.settings.math {
        column.value = literal(&column.value);
    }
    column
}

/// The name of a line or band with `{y}` filled in, outside math only.
pub(crate) fn with_level(figure: &Figure, label: &str, y: &str) -> String {
    if figure.settings.math {
        outside_math(label, |words| words.replace("{y}", y))
    } else {
        label.replace("{y}", y)
    }
}

/// The most decimals any value of a series is written with.
pub(super) fn places(series: &Series) -> u32 {
    let all = series.values.iter().flatten();
    all.map(|v| v.places()).max().unwrap_or(0)
}

/// A value as a label writes it: with at least `least` decimals and never fewer than it has, so
/// that nothing is rounded, and the unit of the axis.
pub(super) fn worded(chart: &Chart, value: Number, least: u32) -> String {
    with_unit(chart, styled(value, least.max(value.places())))
}

/// `written`, a number on the y axis, followed by the axis's unit.
pub(super) fn with_unit(chart: &Chart, written: String) -> String {
    match chart.y.unit.as_ref().map(|u| u.value.as_str()) {
        Some(unit) if unit.starts_with(['%', '\u{b0}']) => format!("{written}{unit}"),
        Some(unit) => format!("{written} {unit}"),
        None => written,
    }
}

/// The x of a row as a label writes it, with the unit of the axis.
pub(crate) fn along_x(chart: &Chart, row: usize) -> String {
    with_x_unit(chart, scale::moment(&chart.x.values, row))
}

/// `written`, an x, followed by the axis's unit.
pub(super) fn with_x_unit(chart: &Chart, written: String) -> String {
    match chart.x.unit.as_ref().map(|u| u.value.as_str()) {
        Some(unit) if unit.starts_with(['%', '\u{b0}']) => format!("{written}{unit}"),
        Some(unit) => format!("{written} {unit}"),
        None => written,
    }
}

/// What stands beside a series' name: its last value, with the axis's unit if asked, and where
/// the series ends before the chart's last x, when that value is from.
pub(super) fn end_value(chart: &Chart, series: &Series, unit: bool) -> Option<String> {
    let rows = series.values.iter().enumerate().rev();
    let (row, value) = rows.filter_map(|(row, v)| Some((row, (*v)?))).next()?;
    let mut written = styled(value, places(series));
    if unit {
        written = with_unit(chart, written);
    }
    if row.saturating_add(1) < series.values.len() {
        written = format!("{written}, {}", along_x(chart, row));
    }
    Some(written)
}

/// A number as a label of a chart writes it.
pub(super) fn styled(value: Number, places: u32) -> String {
    let mut written = value.written(places);
    scale::group_four(&mut written);
    scale::minus(&written)
}

#[cfg(test)]
mod tests {
    use tympan_model::chart::Number;

    use super::styled;

    #[test]
    fn a_number_of_four_digits_or_more_has_its_separators() {
        let written = |n: &str| styled(Number::parse(n).unwrap(), 0);
        assert_eq!(written("7742"), "7,742");
        assert_eq!(written("10250"), "10,250");
        assert_eq!(written("-7742"), "\u{2212}7,742");
        assert_eq!(written("900"), "900");
    }
}
