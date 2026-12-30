//! A heatmap of two categories.

use crate::chart::{Data, bad_cell, no_rows};
use crate::read::Table;
use crate::sink::{Sink, quote};
use std::collections::BTreeMap;
use tympan_model::chart::{HeatmapLayout, MAX_CELLS, Number, XColumn};
use tympan_model::diag::Code;
use tympan_model::span::Located;

type AxisInput<'a> = (
    &'a Located<String>,
    &'a [Option<String>],
    Option<&'a Located<Vec<String>>>,
);

/// Builds a categorical matrix heat map, refusing duplicate `(x, y)` pairs (`S012`) and grids
/// above `MAX_CELLS` (`S016`).
pub(super) fn build_matrix(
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

/// Reads an optional `x_order` or `y_order` array of distinct non-empty category strings.
pub(super) fn category_order(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    key: &str,
) -> Option<Located<Vec<String>>> {
    let field = table.get(key)?;
    let elements = field.array(sink, "an array of category names")?;
    if elements.is_empty() {
        field.error(sink, Code::S013, || {
            format!("{} must name at least one category.", field.path)
        });
        return None;
    }
    let mut names: Vec<String> = Vec::with_capacity(elements.len());
    for element in elements {
        let text = element.text(sink)?;
        let text = text.trim();
        if text.is_empty() {
            element.error(sink, Code::S013, || {
                format!("{} must not be empty.", element.path)
            });
            return None;
        }
        if names.iter().any(|n| n == text) {
            element.error(sink, Code::S013, || {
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
