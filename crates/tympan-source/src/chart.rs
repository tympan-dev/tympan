//! `[chart.<id>]` and its data ([charts RFC]): TOML columns or a CSV file beside the figure,
//! both read cell by cell from the written digits.
//!
//! [charts RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-charts.md#source

use toml::de::{DeTable, DeValue};
use tympan_model::chart::{
    Chart, DataFiles, MAX_DATA_BYTES, MAX_SERIES, MAX_VALUES, Number, NumberError, Series,
    TimeForm, ValueAxis, XColumn, civil_from_days, days_from_civil,
};
use tympan_model::diag::Code;
use tympan_model::id::Name;
use tympan_model::span::{Located, Span};

use crate::csv;
use crate::read::{Field, Least, Table, bad_name, entries, kind};
use crate::sink::{Sink, list, meant, quote};

/// The columns of the data, in order: a name and one cell of text a row, `None` where empty.
struct Data {
    columns: Vec<csv::Column>,
    /// How a message names the place of the data.
    place: String,
}

impl Data {
    fn column(&self, name: &str) -> Option<&[Option<String>]> {
        let (_, cells) = self.columns.iter().find(|(n, _)| n == name)?;
        Some(cells)
    }

    fn names(&self) -> impl Iterator<Item = &str> {
        self.columns.iter().map(|(n, _)| n.as_str())
    }
}

/// A column named by the chart, with where it was named.
fn column<'d>(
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

/// Reads the one `[chart.<id>]` of a figure that is a chart. `None` when it cannot be read;
/// the reasons are in the sink.
pub(crate) fn chart(
    sink: &mut Sink,
    section: &DeValue<'_>,
    at: Span,
    files: &dyn DataFiles,
) -> Option<Chart> {
    let Some(charts) = section.as_table() else {
        sink.error(Code::S004, None, Some("chart"), at, || {
            format!(
                "chart must be a table of [chart.<id>] tables, not {}.",
                kind(section)
            )
        });
        return None;
    };
    let mut all = entries(charts).into_iter();
    let (key, key_span, node) = all.next()?;
    if let Some((second, span, _)) = all.next() {
        let path = format!("chart.{second}");
        sink.error(Code::S010, Some(second), Some(&path), span, || {
            format!("{path}: a figure holds one chart; several in one figure are not built yet.")
        });
        return None;
    }
    let path = format!("chart.{key}");
    let Some(name) = Name::new(key) else {
        sink.error(Code::S005, Some(key), Some(&path), key_span, || {
            bad_name(&path, key)
        });
        return None;
    };
    let Some(inner) = node.value.as_table() else {
        sink.error(Code::S004, Some(key), Some(&path), node.span, || {
            format!("{path} must be a table, not {}.", kind(node.value))
        });
        return None;
    };
    let table = Table::new(inner, path.clone(), Some(key.to_owned()), node.span);
    table.known_keys(
        sink,
        &["subtitle", "data", "x", "y", "series", "size"],
        |_, _| None,
    );
    let subtitle = table.string(sink, "subtitle");
    let data = data(sink, &table, files);
    let x_name = x_column(sink, &table);
    let y = value_axis(sink, &table);
    let size = size(sink, &table);
    let series = series(sink, &table);
    let data = data?;
    let x_name = x_name?;
    let x = column(sink, &table, &data, &x_name)
        .and_then(|cells| x_values(sink, &table, &data, &x_name, cells));
    let mut drawn = Vec::new();
    let mut whole = true;
    for (label, color, named) in series? {
        let values = column(sink, &table, &data, &named)
            .and_then(|cells| y_values(sink, &table, &data, &named, cells));
        match values {
            Some(values) => drawn.push(Series {
                column: named,
                label,
                color,
                values,
            }),
            None => whole = false,
        }
    }
    let x = x?;
    if drawn.len().saturating_mul(x.len()) > MAX_VALUES {
        sink.error(Code::S016, Some(key), Some(&path), node.span, || {
            format!(
                "The chart has {} series of {} rows; at most {MAX_VALUES} values are drawn.",
                drawn.len(),
                x.len()
            )
        });
        return None;
    }
    whole.then(|| Chart {
        name: Located::new(name, key_span, path),
        span: node.span,
        subtitle,
        x,
        y,
        series: drawn,
        size,
    })
}

/// `x = "month"`, or `x = { column = "month" }`.
fn x_column(sink: &mut Sink, table: &Table<'_, '_>) -> Option<Located<String>> {
    let field = table.require(sink, "x", "the column along the x axis")?;
    if let Some(inner) = field.node.value.as_table() {
        let inner = Table::new(inner, field.path.clone(), table.id.clone(), field.node.span);
        inner.known_keys(sink, &["column"], |_, _| None);
        inner.require(sink, "column", "the column's name")?;
        return inner.string(sink, "column");
    }
    let text = table.text(sink, &field)?;
    Some(Located::new(text.to_owned(), field.node.span, field.path))
}

fn value_axis(sink: &mut Sink, table: &Table<'_, '_>) -> ValueAxis {
    let mut axis = ValueAxis::default();
    let Some(field) = table.get("y") else {
        return axis;
    };
    let Some(inner) = field.node.value.as_table() else {
        table.wrong_type(sink, &field, "a table such as { from = 0, to = 100 }");
        return axis;
    };
    let inner = Table::new(inner, field.path.clone(), table.id.clone(), field.node.span);
    inner.known_keys(sink, &["title", "from", "to"], |_, _| None);
    axis.title = inner.string(sink, "title");
    let mut bound = |key: &str| {
        let field = inner.get(key)?;
        let Some(text) = written(field.node.value) else {
            inner.wrong_type(sink, &field, "a number");
            return None;
        };
        match Number::parse(&text) {
            Ok(n) => Some(Located::new(n, field.node.span, field.path)),
            Err(why) => {
                let message = format!("{} = {} {}.", field.path, quote(&text), explain(why));
                inner.error(sink, Code::S021, &field, || message);
                None
            }
        }
    };
    axis.from = bound("from");
    axis.to = bound("to");
    if let (Some(from), Some(to)) = (&axis.from, &axis.to)
        && from.value >= to.value
    {
        sink.error(
            Code::S021,
            table.id.as_deref(),
            Some(&to.path),
            to.span,
            || format!("{} must be greater than {}.", to.path, from.path),
        );
    }
    axis
}

fn size(sink: &mut Sink, table: &Table<'_, '_>) -> Option<Located<(i32, i32)>> {
    let field = table.get("size")?;
    let elements = table.array(sink, &field, "[width, height]")?;
    let [width, height] = elements.as_slice() else {
        table.error(sink, Code::S013, &field, || {
            format!("{} must be [width, height].", field.path)
        });
        return None;
    };
    let width = table.length(sink, width, Least::Above0);
    let height = table.length(sink, height, Least::Above0);
    Some(Located::new((width?, height?), field.node.span, field.path))
}

type Asked = (
    Option<Located<String>>,
    Option<Located<Name>>,
    Located<String>,
);

fn series(sink: &mut Sink, table: &Table<'_, '_>) -> Option<Vec<Asked>> {
    let field = table.require(sink, "series", "the columns to draw, in order")?;
    let elements = table.array(sink, &field, "an array of { column = \"...\" }")?;
    if elements.is_empty() || elements.len() > MAX_SERIES {
        table.error(sink, Code::S013, &field, || {
            format!(
                "{} has {} series; a chart draws 1 to {MAX_SERIES}.",
                field.path,
                elements.len()
            )
        });
        return None;
    }
    let mut all = Vec::new();
    for element in elements {
        let Some(inner) = element.node.value.as_table() else {
            table.wrong_type(sink, &element, "a table such as { column = \"visits\" }");
            continue;
        };
        let inner = Table::new(
            inner,
            element.path.clone(),
            table.id.clone(),
            element.node.span,
        );
        inner.known_keys(sink, &["column", "label", "color"], |_, _| None);
        let label = inner.string(sink, "label");
        let color = inner.optional_name(sink, "color");
        if inner
            .require(sink, "column", "the column to draw")
            .is_some()
            && let Some(column) = inner.string(sink, "column")
        {
            all.push((label, color, column));
        }
    }
    Some(all)
}

/// The text of a number or date as it was written; `None` for another type.
fn written(value: &DeValue<'_>) -> Option<String> {
    match value {
        DeValue::Integer(n) => (n.radix() == 10).then(|| n.as_str().to_owned()),
        DeValue::Float(n) => Some(n.as_str().to_owned()),
        DeValue::String(s) => Some(s.to_string()),
        DeValue::Datetime(d) => Some(d.to_string()),
        DeValue::Boolean(_) | DeValue::Array(_) | DeValue::Table(_) => None,
    }
}

fn data(sink: &mut Sink, table: &Table<'_, '_>, files: &dyn DataFiles) -> Option<Data> {
    let field = table.require(
        sink,
        "data",
        "a .csv file beside the figure, or a table of columns",
    )?;
    match field.node.value {
        DeValue::Table(inner) => inline(sink, table, &field, inner),
        DeValue::String(path) => file(sink, table, &field, path, files),
        DeValue::Integer(_)
        | DeValue::Float(_)
        | DeValue::Boolean(_)
        | DeValue::Datetime(_)
        | DeValue::Array(_) => {
            table.wrong_type(sink, &field, "a file name or a table of columns");
            None
        }
    }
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
        let elements = inner.array(sink, &field, "an array, one value a row")?;
        let mut cells = Vec::with_capacity(elements.len());
        for element in &elements {
            let Some(text) = written(element.node.value) else {
                inner.wrong_type(sink, element, "a number, a date or nan");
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
            inner.error(sink, Code::S022, &field, || message);
            return None;
        }
        columns.push((name.to_owned(), cells));
    }
    Some(Data {
        columns,
        place: "the inline data".to_owned(),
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
) -> Option<Data> {
    let mut refuse = |why: String| {
        let message = format!("{} = {}: {why}", field.path, quote(path));
        table.error(sink, Code::S020, field, || message);
        None
    };
    if !beside(path) {
        return refuse("a data file is named relative to the figure, without `..`.".to_owned());
    }
    if !path.ends_with(".csv") {
        return refuse(
            "a data file is a .csv file, or the data is written inline as \
             [chart.<id>.data]."
                .to_owned(),
        );
    }
    let Some(bytes) = files.read(path) else {
        return refuse("there is no such file beside the figure, or it cannot be read.".to_owned());
    };
    if bytes.len() > MAX_DATA_BYTES {
        return refuse(format!("the file is larger than {MAX_DATA_BYTES} bytes."));
    }
    match csv::columns(&bytes, MAX_VALUES) {
        Ok(columns) => Some(Data {
            columns,
            place: quote(path),
        }),
        Err(why) => refuse(why),
    }
}

fn explain(why: NumberError) -> &'static str {
    match why {
        NumberError::NotANumber => "is not a number",
        NumberError::OutOfRange => {
            "cannot be held exactly: at most 15 significant digits, between 10^-12 and 10^13"
        }
    }
}

/// Reports a cell of the data, naming its row from 1 as the file counts them without the header.
fn bad_cell(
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
            format!(
                "Row {} of column {} in {}: {} {why}.",
                row.saturating_add(1),
                quote(&named.value),
                data.place,
                quote(cell)
            )
        },
    );
}

fn y_values(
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
        match Number::parse(text.trim()) {
            Ok(n) => values.push(Some(n)),
            Err(why) => {
                bad_cell(sink, table, data, named, row, text, explain(why));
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

/// A date of a form, as a point in that form's unit.
fn date(text: &str) -> Option<(TimeForm, i64)> {
    let digits = |s: &str, n: usize| {
        (s.len() == n && s.bytes().all(|b| b.is_ascii_digit()))
            .then(|| s.parse::<i64>().ok())
            .flatten()
    };
    let (day, time) = match text.split_once(['T', ' ']) {
        Some((day, time)) => (day, Some(time)),
        None => (text, None),
    };
    let mut parts = day.split('-');
    let year = digits(parts.next()?, 4)?;
    let month = parts.next();
    let number = parts.next();
    if parts.next().is_some() {
        return None;
    }
    let Some(month) = month else {
        return (time.is_none() && (1000..3000).contains(&year)).then_some((TimeForm::Year, year));
    };
    let month = digits(month, 2).filter(|m| (1..=12).contains(m))?;
    let Some(number) = number else {
        return time.is_none().then_some((
            TimeForm::Month,
            year.saturating_mul(12)
                .saturating_add(month)
                .saturating_sub(1),
        ));
    };
    let number = digits(number, 2).filter(|d| (1..=31).contains(d))?;
    let days = days_from_civil(year, month, number);
    // The 30th of February is no date.
    if civil_from_days(days) != (year, month, number) {
        return None;
    }
    let Some(time) = time else {
        return Some((TimeForm::Day, days));
    };
    let mut parts = time.split(':');
    let hour = digits(parts.next()?, 2).filter(|h| *h < 24)?;
    let minute = digits(parts.next()?, 2).filter(|m| *m < 60)?;
    if !matches!(parts.next(), None | Some("00")) || parts.next().is_some() {
        return None;
    }
    let hours = days.saturating_mul(24).saturating_add(hour);
    Some((
        TimeForm::Minute,
        hours.saturating_mul(60).saturating_add(minute),
    ))
}

fn x_values(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    data: &Data,
    named: &Located<String>,
    cells: &[Option<String>],
) -> Option<XColumn> {
    let first = cells.first().and_then(Option::as_deref).map(str::trim);
    // A date with a `-` says its form; four digits alone are years only if every cell is.
    let form = match first.and_then(date) {
        Some((TimeForm::Year, _))
            if !cells.iter().flatten().all(|c| {
                matches!(date(c.trim()), Some((TimeForm::Year, y)) if (1800..=2200).contains(&y))
            }) =>
        {
            None
        }
        found => found.map(|(form, _)| form),
    };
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
                let Some((_, point)) = date(text).filter(|(f, _)| *f == form) else {
                    bad_cell(
                        sink,
                        table,
                        data,
                        named,
                        row,
                        text,
                        "is not a date of the form the first row has",
                    );
                    return None;
                };
                let rises = at.last().is_none_or(|last| *last < point);
                at.push(point);
                rises
            }
            None => match Number::parse(text) {
                Ok(n) => {
                    let rises = numbers.last().is_none_or(|last| *last < n);
                    numbers.push(n);
                    rises
                }
                Err(why) => {
                    bad_cell(sink, table, data, named, row, text, explain(why));
                    return None;
                }
            },
        };
        if !rises {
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
        sink.error(
            Code::S021,
            table.id.as_deref(),
            Some(&named.path),
            named.span,
            || format!("{} has no rows.", data.place),
        );
        return None;
    }
    Some(match form {
        Some(form) => XColumn::Times { form, at },
        None => XColumn::Numbers(numbers),
    })
}
