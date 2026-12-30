//! The rows a chart draws: written in the file or read from a file beside it.

use super::series::{Dialect, dialect, written};
use crate::read::{Field, Table};
use crate::sink::{Sink, list, meant, quote};
use crate::{csv, json};
use std::collections::BTreeMap;
use toml::de::{DeTable, DeValue};
use tympan_model::chart::{DataFiles, MAX_DATA_BYTES, MAX_VALUES, Number, NumberError};
use tympan_model::diag::Code;
use tympan_model::span::Located;

/// The columns of the data, in order: a name and one cell of text a row, `None` where empty.
pub(crate) struct Data {
    pub(super) columns: Vec<csv::Column>,
    /// How a message names the place of the data.
    pub(crate) place: String,
    /// `decimal = ","`: a number's decimals follow a comma.
    pub(super) comma: bool,
    /// The row of the file each row here came from, where `by` gathered them; else empty.
    pub(super) rows: Vec<usize>,
}

impl Data {
    /// The row of the file that row `n` here is, counted from 1 without the header.
    pub(crate) fn row_number(&self, n: usize) -> usize {
        self.rows.get(n).copied().unwrap_or(n).saturating_add(1)
    }

    /// A number as a cell of this data writes it, or why it is none.
    pub(super) fn number(&self, text: &str) -> Result<Number, &'static str> {
        if !self.comma {
            return Number::parse(text).map_err(explain);
        }
        // Read as a decimal point, `1.234` would be a thousandth of what its writer meant.
        if text.contains('.') {
            return Err(
                "has a point, and with decimal = \",\" a comma is the decimal mark: thousands \
                 separators are not read, so take the point out",
            );
        }
        Number::parse(&text.replacen(',', ".", 1)).map_err(explain)
    }

    pub(super) fn column(&self, name: &str) -> Option<&[Option<String>]> {
        let (_, cells) = self.columns.iter().find(|(n, _)| n == name)?;
        Some(cells)
    }

    pub(super) fn names(&self) -> impl Iterator<Item = &str> {
        self.columns.iter().map(|(n, _)| n.as_str())
    }
}

/// A column named by the chart, with where it was named.
pub(crate) fn column<'d>(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    data: &'d Data,
    named: &Located<String>,
) -> Option<&'d [Option<String>]> {
    let found = data.column(&named.value);
    if found.is_none() {
        sink.error(
            Code::S022,
            table.id.as_deref(),
            Some(&named.path),
            named.span,
            || {
                let near = meant(&named.value, data.names());
                let after = if near.is_empty() {
                    format!("; its columns are {}.", list(data.names()))
                } else {
                    near
                };
                format!(
                    "{} is {}, which {} does not have{after}",
                    named.path,
                    quote(&named.value),
                    data.place
                )
            },
        );
    }
    found
}

pub(crate) fn data(sink: &mut Sink, table: &Table<'_, '_>, files: &dyn DataFiles) -> Option<Data> {
    let field = table.require(
        sink,
        "data",
        "a .csv or .json file beside the figure, a table of columns, or an array of rows",
    )?;
    let dialect = dialect(sink, table);
    let is_csv = matches!(field.node.value, DeValue::String(path) if path.ends_with(".csv"));
    for key in ["separator", "decimal"] {
        if !is_csv && let Some(said) = table.get(key) {
            let message = format!(
                "{} says how a .csv file is written; data written here or in JSON takes no such key.",
                said.path
            );
            said.error(sink, Code::S013, || message);
            return None;
        }
    }
    match field.node.value {
        DeValue::Table(inner) => inline(sink, table, &field, inner),
        DeValue::Array(_) => inline_rows(sink, table, &field),
        DeValue::String(path) => file(sink, table, &field, path, files, &dialect),
        DeValue::Integer(_) | DeValue::Float(_) | DeValue::Boolean(_) | DeValue::Datetime(_) => {
            field.wrong_type(sink, "a file name, a table of columns, or an array of rows");
            None
        }
    }
}

/// Inline data written as an array of row tables, e.g. `[{ day = "Mon", hour = "06:00", loaves = 18 }]`.
fn inline_rows(sink: &mut Sink, table: &Table<'_, '_>, field: &Field<'_, '_>) -> Option<Data> {
    let elements = field.array(sink, "an array of row tables")?;
    if elements.len() > MAX_VALUES {
        field.error(sink, Code::S016, || {
            format!(
                "{} has {} rows; at most {MAX_VALUES} are accepted.",
                field.path,
                elements.len()
            )
        });
        return None;
    }
    let mut names: Vec<String> = Vec::new();
    let mut rows: Vec<BTreeMap<String, Option<String>>> = Vec::with_capacity(elements.len());
    for element in elements {
        let Some(inner) = element.node.value.as_table() else {
            element.wrong_type(sink, "a table of one row's fields");
            return None;
        };
        let inner = Table::new(inner, element.path, table.id.clone(), element.node.span);
        let mut record: BTreeMap<String, Option<String>> = BTreeMap::new();
        for (name, cell) in inner.fields() {
            let Some(text) = written(cell.node.value) else {
                cell.wrong_type(sink, "a number, a date, text or nan");
                return None;
            };
            let missing = text.is_empty() || text.trim_start_matches(['+', '-']) == "nan";
            if !names.iter().any(|n| n == name) {
                names.push(name.to_owned());
            }
            record.insert(name.to_owned(), (!missing).then_some(text));
        }
        rows.push(record);
    }
    let columns = names
        .into_iter()
        .map(|name| {
            let cells = rows
                .iter()
                .map(|record| record.get(&name).cloned().flatten())
                .collect();
            (name, cells)
        })
        .collect();
    Some(Data {
        columns,
        comma: false,
        place: "the inline data".to_owned(),
        rows: Vec::new(),
    })
}

fn inline(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    field: &Field<'_, '_>,
    inner: &DeTable<'_>,
) -> Option<Data> {
    let inner = Table::new(inner, field.path.clone(), table.id.clone(), field.node.span);
    let mut columns: Vec<csv::Column> = Vec::new();
    for (name, field) in inner.fields() {
        let elements = field.array(sink, "an array, one value a row")?;
        let mut cells = Vec::with_capacity(elements.len());
        for element in &elements {
            let Some(text) = written(element.node.value) else {
                element.wrong_type(sink, "a number, a date or nan");
                return None;
            };
            let missing = text.is_empty() || text.trim_start_matches(['+', '-']) == "nan";
            cells.push((!missing).then_some(text));
        }
        if let Some((first, held)) = columns.first()
            && held.len() != cells.len()
        {
            let message = format!(
                "{} has {} values and {} has {}; every column has one a row.",
                field.path,
                cells.len(),
                quote(first),
                held.len()
            );
            field.error(sink, Code::S022, || message);
            return None;
        }
        columns.push((name.to_owned(), cells));
    }
    Some(Data {
        columns,
        comma: false,
        place: "the inline data".to_owned(),
        rows: Vec::new(),
    })
}

/// Whether a data path stays in the figure's directory.
fn beside(path: &str) -> bool {
    !path.is_empty()
        && !path.contains(['\\', '\0'])
        && path
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}

fn file(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    field: &Field<'_, '_>,
    path: &str,
    files: &dyn DataFiles,
    dialect: &Dialect,
) -> Option<Data> {
    let mut refuse = |why: String| {
        let message = format!("{} = {}: {why}", field.path, quote(path));
        field.error(sink, Code::S020, || message);
        None
    };
    if !beside(path) {
        return refuse("a data file is named relative to the figure, without `..`.".to_owned());
    }
    let is_csv = path.ends_with(".csv");
    if !is_csv && !path.ends_with(".json") {
        return refuse(
            "a data file is a .csv or .json file, or the data is written inline as \
             [chart.<id>.data]."
                .to_owned(),
        );
    };
    let Some(bytes) = files.read(path) else {
        return refuse("there is no such file beside the figure, or it cannot be read.".to_owned());
    };
    if bytes.len() > MAX_DATA_BYTES {
        return refuse(format!("the file is larger than {MAX_DATA_BYTES} bytes."));
    }
    // The separator is never guessed, but a header that shows another one is told of it.
    let header = bytes.split(|&b| b == b'\n').next().unwrap_or_default();
    if is_csv && dialect.separator.is_none() && !header.contains(&b',') {
        let other = [(b';', ";"), (b'\t', "\\t")]
            .into_iter()
            .find(|(b, _)| header.contains(b));
        if let Some((_, written)) = other {
            let id = table.id.as_deref().unwrap_or_default();
            return refuse(format!(
                "the file is read as comma-separated, and its header is separated otherwise. Add \
                 separator = \"{written}\" to [chart.{id}], and decimal = \",\" if its numbers are \
                 written like 1,5."
            ));
        }
    }
    let read = if is_csv {
        csv::columns(&bytes, MAX_VALUES, dialect.separator.unwrap_or(','))
    } else {
        json::columns(&bytes, MAX_VALUES)
    };
    match read {
        Ok(columns) => Some(Data {
            columns,
            place: quote(path),
            comma: dialect.comma,
            rows: Vec::new(),
        }),
        Err(why) => refuse(why),
    }
}

pub(super) fn explain(why: NumberError) -> &'static str {
    match why {
        NumberError::NotANumber => "is not a number",
        NumberError::OutOfRange => {
            "cannot be held exactly: at most 15 significant digits, between 10^-12 and 10^13"
        }
    }
}

/// Reports a cell of the data, naming its row from 1 as the file counts them without the header.
pub(crate) fn bad_cell(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    data: &Data,
    named: &Located<String>,
    row: usize,
    cell: &str,
    why: &str,
) {
    sink.error(
        Code::S021,
        table.id.as_deref(),
        Some(&named.path),
        named.span,
        || {
            let plain = cell.replace(',', "");
            let why = if !data.comma && cell.contains(',') && Number::parse(&plain).is_ok() {
                format!("{why}: thousands separators are not read, so write {plain}")
            } else {
                why.to_owned()
            };
            format!(
                "Row {} of column {} in {}: {} {why}.",
                data.row_number(row),
                quote(&named.value),
                data.place,
                quote(cell)
            )
        },
    );
}
