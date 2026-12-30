//! The x column of a chart, read as numbers, names or categories.

use super::data::{Data, bad_cell};
use super::time::{date, mixed, why_no_date};
use crate::read::Table;
use crate::sink::{Sink, quote};
use tympan_model::chart::{TimeForm, XColumn};
use tympan_model::diag::Code;
use tympan_model::span::Located;

pub(crate) fn no_rows(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    data: &Data,
    named: &Located<String>,
) {
    sink.error(
        Code::S021,
        table.id.as_deref(),
        Some(&named.path),
        named.span,
        || format!("{} has no rows.", data.place),
    );
}

pub(super) fn x_values(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    data: &Data,
    named: &Located<String>,
    (cells, rising): (&[Option<String>], bool),
) -> Option<XColumn> {
    let first = cells.first().and_then(Option::as_deref).map(str::trim);
    // A date with a `-` says its form; four digits alone are years only if every cell is.
    let year = |c: &str| {
        date(c.trim()).is_some_and(|s| s.form == TimeForm::Year && (1800..=2200).contains(&s.point))
    };
    let form = match first.and_then(date).map(|s| s.form) {
        Some(TimeForm::Year) if !cells.iter().flatten().all(|c| year(c)) => None,
        found => found,
    };
    // The offset of the first row, which every other row has too.
    let offset = first.and_then(date).and_then(|s| s.offset);
    let mut numbers = Vec::new();
    let mut at = Vec::new();
    for (row, cell) in cells.iter().enumerate() {
        let Some(text) = cell.as_deref().map(str::trim) else {
            bad_cell(
                sink,
                table,
                data,
                named,
                row,
                "",
                "is empty, and every row needs an x",
            );
            return None;
        };
        let rises = match form {
            Some(form) => {
                let Some(stamp) = date(text).filter(|s| s.form == form) else {
                    let why =
                        why_no_date(text).unwrap_or("is not a date of the form the first row has");
                    bad_cell(sink, table, data, named, row, text, why);
                    return None;
                };
                if stamp.finer {
                    bad_cell(
                        sink,
                        table,
                        data,
                        named,
                        row,
                        text,
                        "is finer than a microsecond, the finest step a chart holds: round it \
                         where the data is made",
                    );
                    return None;
                }
                if stamp.offset != offset {
                    let message = mixed(
                        data,
                        &named.value,
                        (0, first.unwrap_or_default()),
                        (row, text),
                    );
                    sink.error(
                        Code::S021,
                        table.id.as_deref(),
                        Some(&named.path),
                        named.span,
                        || message,
                    );
                    return None;
                }
                let rises = at.last().is_none_or(|last| *last < stamp.point);
                at.push(stamp.point);
                rises
            }
            None => match data.number(text) {
                Ok(n) => {
                    let rises = numbers.last().is_none_or(|last| *last < n);
                    numbers.push(n);
                    rises
                }
                Err(why) => {
                    let why = why_no_date(text).unwrap_or(why);
                    bad_cell(sink, table, data, named, row, text, why);
                    return None;
                }
            },
        };
        if rising && !rises {
            bad_cell(
                sink,
                table,
                data,
                named,
                row,
                text,
                "does not come after the row before it: sort the rows by this column",
            );
            return None;
        }
    }
    if cells.is_empty() {
        no_rows(sink, table, data, named);
        return None;
    }
    Some(match form {
        Some(form) => XColumn::Times { form, offset, at },
        None => XColumn::Numbers(numbers),
    })
}

/// The categories of a bar chart: any text, each once, in the order written.
pub(super) fn categories(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    data: &Data,
    named: &Located<String>,
    cells: &[Option<String>],
) -> Option<XColumn> {
    let mut names: Vec<String> = Vec::with_capacity(cells.len());
    for (row, cell) in cells.iter().enumerate() {
        let Some(text) = cell.as_deref().map(str::trim) else {
            bad_cell(
                sink,
                table,
                data,
                named,
                row,
                "",
                "is empty; a bar needs a name",
            );
            return None;
        };
        if names.iter().any(|n| n == text) {
            let why = "is named twice; give each category one row";
            bad_cell(sink, table, data, named, row, text, why);
            return None;
        }
        names.push(text.to_owned());
    }
    if names.is_empty() {
        sink.error(
            Code::S021,
            table.id.as_deref(),
            Some(&named.path),
            named.span,
            || format!("Column {} has no category.", quote(&named.value)),
        );
        return None;
    }
    Some(XColumn::Names(names))
}
