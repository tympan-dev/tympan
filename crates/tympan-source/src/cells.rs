//! Heat maps (`kind = "heatmap"`, matrix and ISO-week calendar) and waffle charts
//! (`kind = "waffle"`) ([cells-in-a-grid RFC]).
//!
//! [cells-in-a-grid RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-cells-in-a-grid.md

mod calendar;
mod matrix;
mod waffle;

use self::calendar::build_calendar;
use self::matrix::{build_matrix, category_order};
pub(crate) use self::waffle::waffle;
use self::waffle::whole_usize;
use crate::chart::{Data, column, data, flag, number, size, y_values};
use crate::read::Table;
use crate::sink::{Sink, quote};
use tympan_model::chart::{
    Bars, Chart, DataFiles, HeatmapSpec, Kind, Layout, Number, Overlays, ValueAxis, XAxis,
};
use tympan_model::diag::Code;
use tympan_model::id::Name;
use tympan_model::span::Located;

/// The default number of discrete ramp buckets on a heat map.
const DEFAULT_STEPS: usize = 5;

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
        "source",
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
    let source = table.string(sink, "source");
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
    let color = table.color_key(sink, "color");
    let low_color = table.color_key(sink, "low_color");
    let high_color = table.color_key(sink, "high_color");
    let steps = ramp_steps(sink, table);
    let range = stated_range(sink, table);
    let mid = table.get("mid").and_then(|f| number(sink, &f));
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
        source,
        kind: Kind::Heatmap,
        bars: Bars::default(),
        x: XAxis {
            values: x_column_data,
            log: false,
            column: x_name,
            title: None,
            unit: None,
        },
        names: None,
        y: ValueAxis::default(),
        series: Vec::new(),
        overlays: Overlays::default(),
        layout: Layout {
            size,
            ..Layout::default()
        },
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
        field.error(sink, Code::S013, || {
            format!("{} must be a whole number from 2 to 6.", field.path)
        });
        return None;
    }
    Some(Located::new(valid?, field.node.span, field.path))
}

/// Reads an optional `range = [min, max]` pair with `min < max`.
fn stated_range(sink: &mut Sink, table: &Table<'_, '_>) -> Option<Located<(Number, Number)>> {
    let field = table.get("range")?;
    let elements = field.array(sink, "[min, max]")?;
    let [low, high] = elements.as_slice() else {
        field.error(sink, Code::S013, || {
            format!("{} must be [min, max].", field.path)
        });
        return None;
    };
    let low = number(sink, low);
    let high = number(sink, high);
    let (low, high) = (low?.value, high?.value);
    if low >= high {
        field.error(sink, Code::S013, || {
            format!("{} must have min strictly less than max.", field.path)
        });
        return None;
    }
    Some(Located::new((low, high), field.node.span, field.path))
}
