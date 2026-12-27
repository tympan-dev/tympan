//! Heat maps (`kind = "heatmap"`, matrix and ISO-week calendar) and waffle charts
//! (`kind = "waffle"`) ([cells-in-a-grid RFC]).
//!
//! [cells-in-a-grid RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-cells-in-a-grid.md

use std::collections::BTreeMap;

use toml::de::DeValue;
use tympan_model::chart::{
    Bars, Chart, DataFiles, HeatmapLayout, HeatmapSpec, Kind, MAX_CELLS, Number, TimeForm,
    ValueAxis, WafflePart, WaffleSpec, XColumn,
};
use tympan_model::diag::Code;
use tympan_model::id::Name;
use tympan_model::span::Located;

use crate::chart::{
    Data, bad_cell, column, data, date, flag, no_rows, number, size, why_no_date, y_values,
};
use crate::read::{Field, Table};
use crate::sink::{Sink, quote};

/// The most named parts of a waffle chart.
const MAX_WAFFLE_PARTS: usize = 16;
/// The most calendar weeks that fit cleanly within a year and `MAX_CELLS`.
const MAX_CALENDAR_WEEKS: usize = 53;
/// The default number of discrete ramp buckets on a heat map.
const DEFAULT_STEPS: usize = 5;
/// The default rows and columns of a waffle chart.
const DEFAULT_WAFFLE_SIDE: usize = 10;

/// Days since Monday (Mon = 0 .. Sun = 6) for a day count from 1970-01-01 (Thursday = 3).
fn iso_weekday(days: i64) -> i64 {
    days.saturating_add(3).rem_euclid(7)
}

/// Reads a `[chart.<id>]` with `kind = "heatmap"`.
pub(crate) fn heatmap(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    named: Located<Name>,
    files: &dyn DataFiles,
) -> Option<Chart> {
    let keys = [
        "kind",
        "subtitle",
        "data",
        "separator",
        "decimal",
        "x",
        "y",
        "value",
        "x_order",
        "y_order",
        "color",
        "steps",
        "range",
        "mid",
        "low_color",
        "high_color",
        "values",
        "unit",
        "size",
    ];
    table.known_keys(sink, &keys, |_, _| None);

    let subtitle = table.string(sink, "subtitle");
    let size = size(sink, table);
    let data = data(sink, table, files);
    let x_name = table
        .require(sink, "x", "the x column (categories or daily dates)")
        .and_then(|_| table.string(sink, "x"));
    let y_name = table.string(sink, "y");
    let value_name = table
        .require(sink, "value", "the column holding numeric values")
        .and_then(|_| table.string(sink, "value"));
    let x_order = category_order(sink, table, "x_order");
    let y_order = category_order(sink, table, "y_order");
    let color = table.color(sink);
    let low_color = table.color_key(sink, "low_color");
    let high_color = table.color_key(sink, "high_color");
    let steps = ramp_steps(sink, table);
    let range = stated_range(sink, table);
    let mid = table.get("mid").and_then(|f| number(sink, table, &f));
    let values = flag(sink, table, "values").unwrap_or(false);
    let unit = table.string(sink, "unit");

    let mut valid = true;
    if mid.is_none() {
        for side in [&low_color, &high_color].into_iter().flatten() {
            sink.error(
                Code::S013,
                table.id.as_deref(),
                Some(&side.path),
                side.span,
                || format!("{}: a diverging colour requires `mid`.", side.path),
            );
            valid = false;
        }
    }
    if let (Some(range), Some(mid)) = (&range, &mid)
        && (mid.value <= range.value.0 || mid.value >= range.value.1)
    {
        sink.error(
            Code::S013,
            table.id.as_deref(),
            Some(&mid.path),
            mid.span,
            || {
                format!(
                    "{} = {} must lie strictly between {} and {}.",
                    mid.path,
                    mid.value.written(mid.value.places()),
                    range.value.0.written(range.value.0.places()),
                    range.value.1.written(range.value.1.places()),
                )
            },
        );
        valid = false;
    }
    if y_name.is_none() {
        for order in [&x_order, &y_order].into_iter().flatten() {
            sink.error(
                Code::S013,
                table.id.as_deref(),
                Some(&order.path),
                order.span,
                || {
                    format!(
                        "{}: category ordering is for a matrix heat map with `y`, not a calendar.",
                        order.path
                    )
                },
            );
            valid = false;
        }
    }

    let data = data?;
    let x_name = x_name?;
    let value_name = value_name?;
    let steps = steps?;
    if !valid {
        return None;
    }

    let x_cells = column(sink, table, &data, &x_name);
    let val_cells = column(sink, table, &data, &value_name);
    let (x_cells, val_cells) = (x_cells?, val_cells?);
    let nums = y_values(sink, table, &data, &value_name, val_cells)?;
    if let Some(range) = &range
        && !within_range(sink, table, &data, &value_name, &nums, range)
    {
        return None;
    }

    let data_rows = nums.len();
    let (layout, x_column_data) = match &y_name {
        Some(y_col) => {
            let y_cells = column(sink, table, &data, y_col)?;
            build_matrix(
                sink,
                table,
                &data,
                (&x_name, x_cells, x_order.as_ref()),
                (y_col, y_cells, y_order.as_ref()),
                &nums,
            )?
        }
        None => build_calendar(sink, table, &data, &x_name, x_cells, &nums)?,
    };

    let spec = HeatmapSpec {
        layout,
        value_column: value_name,
        y_column: y_name,
        unit,
        color,
        steps,
        range,
        mid,
        low_color,
        high_color,
        values,
        data_rows,
    };

    Some(Chart {
        name: named,
        span: table.span,
        subtitle,
        kind: Kind::Heatmap,
        bars: Bars::default(),
        x: x_column_data,
        x_log: false,
        names: None,
        x_column: x_name,
        x_title: None,
        x_unit: None,
        y: ValueAxis::default(),
        series: Vec::new(),
        lines: Vec::new(),
        bands: Vec::new(),
        spans: Vec::new(),
        ranges: Vec::new(),
        marks: Vec::new(),
        panels: false,
        columns: None,
        size,
        heatmap: Some(spec),
        waffle: None,
    })
}

/// Verifies every numeric cell lies inside a stated `range = [min, max]`.
fn within_range(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    data: &Data,
    value_name: &Located<String>,
    nums: &[Option<Number>],
    range: &Located<(Number, Number)>,
) -> bool {
    let (low, high) = range.value;
    for (row, val) in nums.iter().enumerate() {
        let Some(v) = val else { continue };
        if *v < low || *v > high {
            let message = format!(
                "Row {} of column {} in {}: value {} lies outside stated {} = [{}, {}].",
                data.row_number(row),
                quote(&value_name.value),
                data.place,
                v.written(v.places()),
                range.path,
                low.written(low.places()),
                high.written(high.places()),
            );
            sink.error(
                Code::S012,
                table.id.as_deref(),
                Some(&value_name.path),
                value_name.span,
                || message,
            );
            return false;
        }
    }
    true
}

type AxisInput<'a> = (
    &'a Located<String>,
    &'a [Option<String>],
    Option<&'a Located<Vec<String>>>,
);

/// Builds a categorical matrix heat map, refusing duplicate `(x, y)` pairs (`S012`) and grids
/// above `MAX_CELLS` (`S016`).
fn build_matrix(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    data: &Data,
    (x_name, x_cells, x_order): AxisInput<'_>,
    (y_name, y_cells, y_order): AxisInput<'_>,
    nums: &[Option<Number>],
) -> Option<(HeatmapLayout, XColumn)> {
    let mut x_categories: Vec<String> = x_order.map_or_else(Vec::new, |o| o.value.clone());
    let mut y_categories: Vec<String> = y_order.map_or_else(Vec::new, |o| o.value.clone());

    let mut pairs: Vec<(usize, usize)> = Vec::with_capacity(nums.len());
    for row in 0..nums.len() {
        let x_text = x_cells
            .get(row)
            .and_then(Option::as_deref)
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let Some(x_text) = x_text else {
            bad_cell(
                sink,
                table,
                data,
                x_name,
                row,
                "",
                "is empty; every heat map row needs an x category",
            );
            return None;
        };
        let y_text = y_cells
            .get(row)
            .and_then(Option::as_deref)
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let Some(y_text) = y_text else {
            bad_cell(
                sink,
                table,
                data,
                y_name,
                row,
                "",
                "is empty; every matrix heat map row needs a y category",
            );
            return None;
        };

        let xi = match x_categories.iter().position(|c| c == x_text) {
            Some(i) => i,
            None if x_order.is_some() => {
                let order = x_order?;
                sink.error(
                    Code::S012,
                    table.id.as_deref(),
                    Some(&order.path),
                    order.span,
                    || {
                        format!(
                            "Row {} of column {} in {}: {} is not listed in {}.",
                            data.row_number(row),
                            quote(&x_name.value),
                            data.place,
                            quote(x_text),
                            order.path,
                        )
                    },
                );
                return None;
            }
            None => {
                x_categories.push(x_text.to_owned());
                x_categories.len().saturating_sub(1)
            }
        };

        let yi = match y_categories.iter().position(|c| c == y_text) {
            Some(i) => i,
            None if y_order.is_some() => {
                let order = y_order?;
                sink.error(
                    Code::S012,
                    table.id.as_deref(),
                    Some(&order.path),
                    order.span,
                    || {
                        format!(
                            "Row {} of column {} in {}: {} is not listed in {}.",
                            data.row_number(row),
                            quote(&y_name.value),
                            data.place,
                            quote(y_text),
                            order.path,
                        )
                    },
                );
                return None;
            }
            None => {
                y_categories.push(y_text.to_owned());
                y_categories.len().saturating_sub(1)
            }
        };

        pairs.push((xi, yi));
    }

    if x_categories.is_empty() || y_categories.is_empty() {
        no_rows(sink, table, data, x_name);
        return None;
    }

    let cols = x_categories.len();
    let rows = y_categories.len();
    let total = rows.saturating_mul(cols);
    if total > MAX_CELLS {
        sink.error(
            Code::S016,
            table.id.as_deref(),
            Some(&table.path),
            table.span,
            || {
                format!(
                    "{}: the heat map has {rows} rows by {cols} columns ({total} cells); at most \
                     {MAX_CELLS} cells are drawn.",
                    table.path
                )
            },
        );
        return None;
    }

    let mut seen: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    let mut cells: Vec<Option<Number>> = vec![None; total];
    for (row, &(xi, yi)) in pairs.iter().enumerate() {
        if let Some(first) = seen.insert((xi, yi), row) {
            let x_label = x_categories.get(xi).map_or("", String::as_str);
            let y_label = y_categories.get(yi).map_or("", String::as_str);
            sink.error(
                Code::S012,
                table.id.as_deref(),
                Some(&x_name.path),
                x_name.span,
                || {
                    format!(
                        "Rows {} and {} of {} both give cell ({}, {}); each (x, y) pair may \
                         appear once.",
                        data.row_number(first),
                        data.row_number(row),
                        data.place,
                        quote(x_label),
                        quote(y_label),
                    )
                },
            );
            return None;
        }
        let idx = yi.saturating_mul(cols).saturating_add(xi);
        if let Some(slot) = cells.get_mut(idx) {
            *slot = nums.get(row).copied().flatten();
        }
    }

    let x_col = XColumn::Names(x_categories.clone());
    Some((
        HeatmapLayout::Matrix {
            x_categories,
            y_categories,
            cells,
        },
        x_col,
    ))
}

/// Builds an ISO-week calendar heat map (`y` omitted, daily dates `YYYY-MM-DD`).
fn build_calendar(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    data: &Data,
    x_name: &Located<String>,
    x_cells: &[Option<String>],
    nums: &[Option<Number>],
) -> Option<(HeatmapLayout, XColumn)> {
    let mut seen: BTreeMap<i64, usize> = BTreeMap::new();
    for (row, cell) in x_cells.iter().enumerate() {
        let Some(text) = cell.as_deref().map(str::trim).filter(|s| !s.is_empty()) else {
            bad_cell(
                sink,
                table,
                data,
                x_name,
                row,
                "",
                "is empty; a calendar heat map needs a YYYY-MM-DD date on every row",
            );
            return None;
        };
        let Some(stamp) = date(text).filter(|s| s.form == TimeForm::Day) else {
            let why = why_no_date(text).unwrap_or(
                "is not a daily date YYYY-MM-DD (without `y`, a heat map is a calendar)",
            );
            bad_cell(sink, table, data, x_name, row, text, why);
            return None;
        };
        if let Some(first) = seen.insert(stamp.point, row) {
            sink.error(
                Code::S012,
                table.id.as_deref(),
                Some(&x_name.path),
                x_name.span,
                || {
                    format!(
                        "Rows {} and {} of {} both give date {}; each calendar day may appear \
                         once.",
                        data.row_number(first),
                        data.row_number(row),
                        data.place,
                        quote(text),
                    )
                },
            );
            return None;
        }
    }

    let (Some(&first_day), Some(&last_day)) = (seen.keys().next(), seen.keys().next_back()) else {
        no_rows(sink, table, data, x_name);
        return None;
    };

    let first_monday = first_day.saturating_sub(iso_weekday(first_day));
    let last_monday = last_day.saturating_sub(iso_weekday(last_day));
    let weeks_span = last_monday
        .saturating_sub(first_monday)
        .div_euclid(7)
        .saturating_add(1);
    let weeks = usize::try_from(weeks_span).unwrap_or(usize::MAX);
    let total = weeks.saturating_mul(7);
    if weeks > MAX_CALENDAR_WEEKS || total > MAX_CELLS {
        sink.error(
            Code::S016,
            table.id.as_deref(),
            Some(&table.path),
            table.span,
            || {
                format!(
                    "{}: the calendar spans {weeks} weeks ({total} cells); at most \
                     {MAX_CALENDAR_WEEKS} weeks ({MAX_CELLS} cells) are drawn.",
                    table.path
                )
            },
        );
        return None;
    }

    let mut cells: Vec<Option<Number>> = vec![None; total];
    for (&day, &row) in &seen {
        let week = usize::try_from(day.saturating_sub(first_monday).div_euclid(7)).ok()?;
        let wd = usize::try_from(iso_weekday(day)).ok()?;
        let idx = wd.saturating_mul(weeks).saturating_add(week);
        if let Some(slot) = cells.get_mut(idx) {
            *slot = nums.get(row).copied().flatten();
        }
    }

    let at: Vec<i64> = seen.keys().copied().collect();
    Some((
        HeatmapLayout::Calendar {
            first_monday,
            weeks,
            first_day,
            last_day,
            cells,
        },
        XColumn::Times {
            form: TimeForm::Day,
            offset: None,
            at,
        },
    ))
}

/// Reads a `[chart.<id>]` with `kind = "waffle"`.
pub(crate) fn waffle(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    named: Located<Name>,
) -> Option<Chart> {
    let keys = ["kind", "subtitle", "rows", "columns", "parts", "size"];
    table.known_keys(sink, &keys, |_, _| None);

    let subtitle = table.string(sink, "subtitle");
    let size = size(sink, table);
    let rows = grid_side(sink, table, "rows", DEFAULT_WAFFLE_SIDE);
    let columns = grid_side(sink, table, "columns", DEFAULT_WAFFLE_SIDE);
    let parts = waffle_parts(sink, table);

    let (rows, columns, parts) = (rows?, columns?, parts?);
    let total = rows.value.saturating_mul(columns.value);
    if rows.value > MAX_CELLS || columns.value > MAX_CELLS || total > MAX_CELLS {
        sink.error(
            Code::S016,
            table.id.as_deref(),
            Some(&table.path),
            table.span,
            || {
                format!(
                    "{}: the waffle grid is {} rows by {} columns ({total} cells); at most \
                     {MAX_CELLS} cells are drawn.",
                    table.path, rows.value, columns.value
                )
            },
        );
        return None;
    }

    let sum: usize = parts
        .iter()
        .fold(0_usize, |acc, part| acc.saturating_add(part.count.value));
    if sum > total {
        let place = parts.last().map_or(&table.path, |p| &p.count.path);
        let span = parts.last().map_or(table.span, |p| p.count.span);
        sink.error(Code::S012, table.id.as_deref(), Some(place), span, || {
            format!(
                "{}: part counts sum to {sum}, which exceeds the {} x {} grid ({total} cells).",
                table.path, rows.value, columns.value
            )
        });
        return None;
    }

    let spec = WaffleSpec {
        rows,
        columns,
        parts,
    };

    Some(Chart {
        name: named,
        span: table.span,
        subtitle,
        kind: Kind::Waffle,
        bars: Bars::default(),
        x: XColumn::Names(Vec::new()),
        x_log: false,
        names: None,
        x_column: Located::new(String::new(), table.span, table.path.clone()),
        x_title: None,
        x_unit: None,
        y: ValueAxis::default(),
        series: Vec::new(),
        lines: Vec::new(),
        bands: Vec::new(),
        spans: Vec::new(),
        ranges: Vec::new(),
        marks: Vec::new(),
        panels: false,
        columns: None,
        size,
        heatmap: None,
        waffle: Some(spec),
    })
}

/// Reads an optional `steps` integer in `2..=6` (default 5).
fn ramp_steps(sink: &mut Sink, table: &Table<'_, '_>) -> Option<Located<usize>> {
    let Some(field) = table.get("steps") else {
        return Some(Located::new(
            DEFAULT_STEPS,
            table.span,
            table.path_of("steps"),
        ));
    };
    let parsed = whole_usize(&field);
    let valid = parsed.filter(|n| (2..=6).contains(n));
    if valid.is_none() {
        table.error(sink, Code::S013, &field, || {
            format!("{} must be a whole number from 2 to 6.", field.path)
        });
        return None;
    }
    Some(Located::new(valid?, field.node.span, field.path))
}

/// Reads an optional `range = [min, max]` pair with `min < max`.
fn stated_range(sink: &mut Sink, table: &Table<'_, '_>) -> Option<Located<(Number, Number)>> {
    let field = table.get("range")?;
    let elements = table.array(sink, &field, "[min, max]")?;
    let [low, high] = elements.as_slice() else {
        table.error(sink, Code::S013, &field, || {
            format!("{} must be [min, max].", field.path)
        });
        return None;
    };
    let low = number(sink, table, low);
    let high = number(sink, table, high);
    let (low, high) = (low?.value, high?.value);
    if low >= high {
        table.error(sink, Code::S013, &field, || {
            format!("{} must have min strictly less than max.", field.path)
        });
        return None;
    }
    Some(Located::new((low, high), field.node.span, field.path))
}

/// Reads an optional `x_order` or `y_order` array of distinct non-empty category strings.
fn category_order(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    key: &str,
) -> Option<Located<Vec<String>>> {
    let field = table.get(key)?;
    let elements = table.array(sink, &field, "an array of category names")?;
    if elements.is_empty() {
        table.error(sink, Code::S013, &field, || {
            format!("{} must name at least one category.", field.path)
        });
        return None;
    }
    let mut names: Vec<String> = Vec::with_capacity(elements.len());
    for element in elements {
        let text = table.text(sink, &element)?;
        let text = text.trim();
        if text.is_empty() {
            table.error(sink, Code::S013, &element, || {
                format!("{} must not be empty.", element.path)
            });
            return None;
        }
        if names.iter().any(|n| n == text) {
            table.error(sink, Code::S013, &element, || {
                format!(
                    "{} names {} twice; list each category once.",
                    element.path,
                    quote(text)
                )
            });
            return None;
        }
        names.push(text.to_owned());
    }
    Some(Located::new(names, field.node.span, field.path))
}

/// Reads an optional positive grid dimension (`rows` or `columns`).
fn grid_side(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    key: &str,
    default: usize,
) -> Option<Located<usize>> {
    let Some(field) = table.get(key) else {
        return Some(Located::new(default, table.span, table.path_of(key)));
    };
    let parsed = whole_usize(&field).filter(|&n| n >= 1);
    if parsed.is_none() {
        table.error(sink, Code::S013, &field, || {
            format!("{} must be a whole number of at least 1.", field.path)
        });
        return None;
    }
    Some(Located::new(parsed?, field.node.span, field.path))
}

/// Reads `parts = [{ label, count, color }]` of a waffle chart.
fn waffle_parts(sink: &mut Sink, table: &Table<'_, '_>) -> Option<Vec<WafflePart>> {
    let field = table.require(
        sink,
        "parts",
        "an array of { label = \"...\", count = N } entries",
    )?;
    let elements = table.array(sink, &field, "an array of { label, count, color } tables")?;
    if elements.is_empty() || elements.len() > MAX_WAFFLE_PARTS {
        table.error(sink, Code::S013, &field, || {
            format!(
                "{} has {} entries; a waffle chart takes 1 to {MAX_WAFFLE_PARTS} parts.",
                field.path,
                elements.len()
            )
        });
        return None;
    }
    let mut parts = Vec::with_capacity(elements.len());
    let mut whole = true;
    for element in elements {
        let Some(inner) = element.node.value.as_table() else {
            table.wrong_type(
                sink,
                &element,
                "a table such as { label = \"A\", count = 40 }",
            );
            whole = false;
            continue;
        };
        let inner = Table::new(
            inner,
            element.path.clone(),
            table.id.clone(),
            element.node.span,
        );
        inner.known_keys(sink, &["label", "count", "color"], |_, _| None);
        let label = inner
            .require(sink, "label", "the part's label")
            .and_then(|_| inner.string(sink, "label"));
        let label = match label {
            Some(l) if l.value.trim().is_empty() => {
                sink.error(
                    Code::S013,
                    table.id.as_deref(),
                    Some(&l.path),
                    l.span,
                    || format!("{} must not be empty.", l.path),
                );
                None
            }
            other => other,
        };
        let count_field = inner.require(sink, "count", "how many cells this part fills");
        let count = count_field.and_then(|f| {
            let value = whole_usize(&f);
            if value.is_none() {
                inner.error(sink, Code::S013, &f, || {
                    format!("{} must be a non-negative whole number.", f.path)
                });
            }
            value.map(|v| Located::new(v, f.node.span, f.path))
        });
        let color = inner.color(sink);
        match (label, count) {
            (Some(label), Some(count)) => parts.push(WafflePart {
                label,
                count,
                color,
            }),
            _ => whole = false,
        }
    }
    whole.then_some(parts)
}

/// Reads a base-10 non-negative integer into `usize`.
fn whole_usize(field: &Field<'_, '_>) -> Option<usize> {
    match field.node.value {
        DeValue::Integer(n) if n.radix() == 10 => n.as_str().parse::<usize>().ok(),
        DeValue::Integer(_)
        | DeValue::String(_)
        | DeValue::Float(_)
        | DeValue::Boolean(_)
        | DeValue::Datetime(_)
        | DeValue::Array(_)
        | DeValue::Table(_) => None,
    }
}
