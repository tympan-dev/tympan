//! The y values of the series, also gathered from long data by `by`.

use super::data::{Data, bad_cell, column};
use super::series::{Asked, ByValue};
use crate::csv;
use crate::read::Table;
use crate::sink::{Sink, meant, quote};
use std::collections::BTreeMap;
use tympan_model::chart::{MAX_PANELS, Number};
use tympan_model::diag::Code;
use tympan_model::span::Located;

/// Data in long form, one value a row, as one column of values for each value of `by`: the rows
/// in the order of x, and a gap where a series has no row for an x.
pub(super) fn gathered(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    data: &Data,
    (x, by): (&Located<String>, &Located<String>),
    (series, by_value): (Vec<Asked>, Vec<ByValue>),
    most: usize,
) -> Option<(Data, Vec<Asked>)> {
    let Some((first, rest)) = series.split_first() else {
        let message = format!(
            "{}: with `by`, one entry of series names the column of values: add one such as \
             {{ column = \"...\" }} beside the entries that name a `value`.",
            by.path
        );
        sink.error(
            Code::S004,
            table.id.as_deref(),
            Some(&by.path),
            by.span,
            || message,
        );
        return None;
    };
    let (label, color, value, end_label) = first;
    let mut refuse = |code: Code, at: &Located<String>, message: String| {
        sink.error(code, table.id.as_deref(), Some(&at.path), at.span, || {
            message
        });
    };
    if !rest.is_empty() || label.is_some() {
        let message = format!(
            "{}: with `by`, one entry of series names the column of values, with no label: each \
             series is named by its value of {}. To label or colour one, add an entry such as \
             {{ value = \"...\", label = \"...\" }}.",
            value.path,
            quote(&by.value)
        );
        refuse(Code::S013, value, message);
        return None;
    }
    let names = column(sink, table, data, by);
    let at = column(sink, table, data, x);
    let values = column(sink, table, data, value);
    let (names, at, values) = (names?, at?, values?);
    // Every cell is judged here, where its row is the file's.
    y_values(sink, table, data, value, values)?;
    let mut keys: Vec<&str> = Vec::new();
    // What x sorts by: its number, or the text of a date with a `T` for a space.
    let mut order: BTreeMap<(Option<Number>, String), usize> = BTreeMap::new();
    let mut held: BTreeMap<(usize, (Option<Number>, String)), usize> = BTreeMap::new();
    for (row, (name, cell)) in names.iter().zip(at).enumerate() {
        let empty = if name.is_none() {
            Some(by)
        } else {
            cell.is_none().then_some(x)
        };
        if let Some(named) = empty {
            bad_cell(
                sink,
                table,
                data,
                named,
                row,
                "",
                "is empty, and every row needs one",
            );
            return None;
        }
        // An export with stray spaces would split one series in two, or join two: say so.
        let name = name.as_deref().unwrap_or_default();
        if name.is_empty() || name != name.trim() {
            let why = "is empty or has a space before or after it: a series is named by its \
                       value as written, so take the space out where the data is made";
            bad_cell(sink, table, data, by, row, name, why);
            return None;
        }
        let text = cell.as_deref().unwrap_or_default().trim();
        let key = (data.number(text).ok(), text.replacen(' ', "T", 1));
        order.entry(key.clone()).or_insert(row);
        let found = keys.iter().position(|k| *k == name);
        let n = found.unwrap_or_else(|| {
            keys.push(name);
            keys.len().saturating_sub(1)
        });
        if keys.len() > most {
            let message = format!(
                "{} = {} has more than {most} values; this chart draws {most} series, and \
                 {MAX_PANELS} with a panel each.",
                by.path,
                quote(&by.value)
            );
            sink.error(
                Code::S013,
                table.id.as_deref(),
                Some(&by.path),
                by.span,
                || message,
            );
            return None;
        }
        if let Some(before) = held.insert((n, key), row) {
            let message = format!(
                "Rows {} and {} of {} are both {} at {}.",
                data.row_number(before),
                data.row_number(row),
                data.place,
                quote(name),
                quote(text)
            );
            sink.error(
                Code::S021,
                table.id.as_deref(),
                Some(&x.path),
                x.span,
                || message,
            );
            return None;
        }
    }
    let mut written: Vec<Option<ByValue>> = keys.iter().map(|_| None).collect();
    for entry in by_value {
        let name = entry.value.value.as_str();
        let Some(n) = keys.iter().position(|k| *k == name) else {
            let message = format!(
                "{} is {}; {} holds no such value{}.",
                entry.value.path,
                quote(name),
                quote(&by.value),
                meant(name, keys.iter().copied())
            );
            let (at, id) = (&entry.value, table.id.as_deref());
            sink.error(Code::S022, id, Some(&at.path), at.span, || message);
            return None;
        };
        let slot = written.get_mut(n)?;
        if slot.is_some() {
            let message = format!(
                "{}: {} already has an entry; say all of it in one.",
                entry.value.path,
                quote(name)
            );
            let (at, id) = (&entry.value, table.id.as_deref());
            sink.error(Code::S013, id, Some(&at.path), at.span, || message);
            return None;
        }
        *slot = Some(entry);
    }
    let rows: Vec<usize> = order.values().copied().collect();
    let cell = |cells: &[Option<String>], row: usize| cells.get(row).cloned().flatten();
    let mut columns: Vec<csv::Column> = vec![(
        x.value.clone(),
        rows.iter().map(|&row| cell(at, row)).collect(),
    )];
    let mut asked = Vec::with_capacity(keys.len());
    for (n, name) in keys.iter().enumerate() {
        let column = order
            .keys()
            .map(|key| {
                let row = held.get(&(n, key.clone()))?;
                cell(values, *row)
            })
            .collect();
        columns.push(((*name).to_owned(), column));
        let named = Located::new((*name).to_owned(), value.span, value.path.clone());
        let own = written.get_mut(n).and_then(Option::take);
        let (label, own_color, shown) =
            own.map_or((None, None, None), |e| (e.label, e.color, e.end_label));
        let color = own_color.or_else(|| color.clone());
        asked.push((label, color, named, shown.unwrap_or(*end_label)));
    }
    let gathered = Data {
        columns,
        place: data.place.clone(),
        comma: data.comma,
        rows,
    };
    Some((gathered, asked))
}

pub(crate) fn y_values(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    data: &Data,
    named: &Located<String>,
    cells: &[Option<String>],
) -> Option<Vec<Option<Number>>> {
    let mut values = Vec::with_capacity(cells.len());
    for (row, cell) in cells.iter().enumerate() {
        let Some(text) = cell else {
            values.push(None);
            continue;
        };
        match data.number(text.trim()) {
            Ok(n) => values.push(Some(n)),
            Err(why) => {
                let word = text.trim().to_ascii_lowercase();
                let why =
                    if ["na", "n/a", "#n/a", "nan", "null", "none", "-"].contains(&word.as_str()) {
                        "is not a number: a missing value is left empty, and is drawn as a gap"
                    } else {
                        why
                    };
                bad_cell(sink, table, data, named, row, text, why);
                return None;
            }
        }
    }
    if values.iter().all(Option::is_none) {
        sink.error(
            Code::S021,
            table.id.as_deref(),
            Some(&named.path),
            named.span,
            || format!("Column {} has no value to draw.", quote(&named.value)),
        );
        return None;
    }
    Some(values)
}
