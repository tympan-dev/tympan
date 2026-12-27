//! `[chart.<id>]` and its data ([charts RFC]): TOML columns or a CSV file beside the figure,
//! both read cell by cell from the written digits.
//!
//! [charts RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-charts.md#source

use std::collections::BTreeMap;

use toml::de::{DeTable, DeValue};
use tympan_model::chart::{
    Band, Bars, Chart, DataFiles, Kind, Level, MAX_DATA_BYTES, MAX_NESTED, MAX_PANELS, MAX_POINTS,
    MAX_SERIES, MAX_VALUES, Mark, Number, NumberError, Ranged, Series, Stretch, TimeForm,
    ValueAxis, XColumn, civil_from_days, days_from_civil,
};
use tympan_model::diag::Code;
use tympan_model::geom::Point;
use tympan_model::id::{ChartPart, Drawn, ItemRef, Name};
use tympan_model::span::{Located, Span};

use crate::boxes::located_point;
use crate::read::{Field, Least, Table, bad_name, entries, kind};
use crate::sink::{Sink, list, meant, quote};
use crate::{csv, json};

/// The most reference lines, bands or marks of one chart.
const MOST_OF_A_KIND: usize = 16;

/// The columns of the data, in order: a name and one cell of text a row, `None` where empty.
pub(crate) struct Data {
    columns: Vec<csv::Column>,
    /// How a message names the place of the data.
    pub(crate) place: String,
    /// `decimal = ","`: a number's decimals follow a comma.
    comma: bool,
    /// The row of the file each row here came from, where `by` gathered them; else empty.
    rows: Vec<usize>,
}

impl Data {
    /// The row of the file that row `n` here is, counted from 1 without the header.
    pub(crate) fn row_number(&self, n: usize) -> usize {
        self.rows.get(n).copied().unwrap_or(n).saturating_add(1)
    }

    /// A number as a cell of this data writes it, or why it is none.
    fn number(&self, text: &str) -> Result<Number, &'static str> {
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

    fn column(&self, name: &str) -> Option<&[Option<String>]> {
        let (_, cells) = self.columns.iter().find(|(n, _)| n == name)?;
        Some(cells)
    }

    fn names(&self) -> impl Iterator<Item = &str> {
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

/// Every `[chart.<id>]` of a figure holding charts in `areas`: each table and its checked id.
/// Invalid names are added to `bad` so `areas` does not report them again.
pub(crate) fn each_chart<'a, 'i>(
    sink: &mut Sink,
    section: &'a DeValue<'i>,
    at: Span,
    bad: &mut std::collections::BTreeSet<String>,
) -> Vec<(Table<'a, 'i>, Located<Name>)> {
    let Some(charts) = section.as_table() else {
        sink.error(Code::S004, None, Some("chart"), at, || {
            format!(
                "chart must be a table of [chart.<id>] tables, not {}.",
                kind(section)
            )
        });
        return Vec::new();
    };
    let mut found = Vec::new();
    for (key, key_span, node) in entries(charts) {
        let path = format!("chart.{key}");
        let name = Name::new(key);
        if name.is_none() {
            sink.error(Code::S005, Some(key), Some(&path), key_span, || {
                bad_name(&path, key)
            });
            bad.insert(key.to_owned());
        }
        let inner = node.value.as_table();
        if inner.is_none() {
            sink.error(Code::S004, Some(key), Some(&path), node.span, || {
                format!("{path} must be a table, not {}.", kind(node.value))
            });
        }
        if let (Some(name), Some(inner)) = (name, inner) {
            let table = Table::new(inner, path.clone(), Some(key.to_owned()), node.span);
            found.push((table, Located::new(name, key_span, path)));
        }
    }
    found
}

/// The one `[chart.<id>]` of a figure, its id checked: the table, the id and where the id is
/// written. `None` when there is none to read; the reasons are in the sink.
pub(crate) fn only<'a, 'i>(
    sink: &mut Sink,
    section: &'a DeValue<'i>,
    at: Span,
) -> Option<(Table<'a, 'i>, Located<Name>)> {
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
    Some((table, Located::new(name, key_span, path)))
}

/// Reads the one `[chart.<id>]` of a figure that is a chart. `None` when it cannot be read;
/// the reasons are in the sink.
pub(crate) fn chart(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    named: Located<Name>,
    files: &dyn DataFiles,
) -> Option<Chart> {
    let key = table.id.clone().unwrap_or_default();
    let key = key.as_str();
    let path = table.path.clone();
    let at = table.span;
    let kind = chart_kind(sink, table);
    if kind == Some(Kind::Heatmap) {
        return crate::cells::heatmap(sink, table, named, files);
    }
    if kind == Some(Kind::Waffle) {
        return crate::cells::waffle(sink, table, named);
    }
    let shared = [
        "kind",
        "subtitle",
        "data",
        "separator",
        "decimal",
        "x",
        "y",
        "series",
        "size",
        "lines",
        "bands",
        "marks",
    ];
    let mut keys = shared.to_vec();
    if kind == Some(Kind::Bar) {
        keys.extend(["stack", "horizontal", "values"]);
    }
    if kind == Some(Kind::Area) {
        keys.push("stack");
    }
    if kind == Some(Kind::Line) {
        keys.extend(["by", "panels", "columns"]);
    }
    if kind == Some(Kind::Scatter) {
        keys.push("names");
    }
    table.known_keys(sink, &keys, |_, _| None);
    let mut bars = Bars::default();
    if kind == Some(Kind::Bar) {
        bars.stack = flag(sink, table, "stack").unwrap_or(bars.stack);
        bars.horizontal = flag(sink, table, "horizontal").unwrap_or(bars.horizontal);
        bars.values = flag(sink, table, "values").unwrap_or(bars.values);
    }
    if kind == Some(Kind::Area) {
        bars.stack = flag(sink, table, "stack").unwrap_or(false);
    }
    let subtitle = table.string(sink, "subtitle");
    let data = data(sink, table, files);
    let by = match kind {
        Some(Kind::Line) => table.string(sink, "by"),
        Some(Kind::Bar | Kind::Area | Kind::Scatter | Kind::Heatmap | Kind::Waffle) | None => None,
    };
    let names = table.string(sink, "names");
    let XKey {
        column: x_name,
        title: x_title,
        unit: x_unit,
        time,
        log: x_log,
    } = x_column(sink, table, kind);
    let y = value_axis(sink, table);
    let size = size(sink, table);
    let panels = kind == Some(Kind::Line) && flag(sink, table, "panels").unwrap_or(false);
    let columns = columns(sink, table, panels);
    let series = series(sink, table, if panels { MAX_PANELS } else { MAX_SERIES });
    let (series, by_value) = series.map_or((None, Vec::new()), |(a, b)| (Some(a), b));
    if by.is_none()
        && let Some(entry) = by_value.first()
    {
        let message = format!(
            "{}: `value` names one series of data with `by`; without it, a series is named by \
             its `column`.",
            entry.value.path
        );
        let at = &entry.value;
        sink.error(Code::S013, Some(key), Some(&at.path), at.span, || message);
        return None;
    }
    let lines = lines(sink, table);
    let bands = bands(sink, table);
    let marks = marks(sink, table, kind);
    let data = data?;
    let x_name = x_name?;
    let kind = kind?;
    let most = if panels { MAX_PANELS } else { MAX_SERIES };
    let (data, series) = match &by {
        Some(by) => {
            let asked = (series?, by_value);
            let (data, series) = gathered(sink, table, &data, (&x_name, by), asked, most)?;
            (data, Some(series))
        }
        None => (data, series),
    };
    let x = column(sink, table, &data, &x_name).and_then(|cells| match kind {
        Kind::Line | Kind::Area | Kind::Scatter => {
            let rising = kind != Kind::Scatter;
            match time {
                Some(unix) => unix_times(sink, table, &data, &x_name, (cells, rising), unix),
                None => x_values(sink, table, &data, &x_name, (cells, rising)),
            }
        }
        Kind::Bar => {
            if time.is_some() {
                let message = format!(
                    "chart.{}.x.time is for a line chart: a bar chart's x is categories.",
                    table.id.as_deref().unwrap_or_default()
                );
                sink.error(Code::S013, Some(key), Some(&path), at, || message);
                return None;
            }
            categories(sink, table, &data, &x_name, cells)
        }
        Kind::Heatmap | Kind::Waffle => None,
    });
    let mut drawn = Vec::new();
    let mut whole = true;
    for (label, color, named, end_label) in series? {
        let values = column(sink, table, &data, &named)
            .and_then(|cells| y_values(sink, table, &data, &named, cells));
        match values {
            Some(values) => drawn.push(Series {
                column: named,
                label,
                color,
                values,
                end_label,
            }),
            None => whole = false,
        }
    }
    let x = x?;
    if let Some(unit) = &x_unit
        && !matches!(x, XColumn::Numbers(_))
    {
        let message = format!(
            "{} is for an x of numbers: a date or a name takes no unit. Put the unit in \
             x.title if it says what the axis is.",
            unit.path
        );
        sink.error(Code::S013, Some(key), Some(&unit.path), unit.span, || {
            message
        });
        return None;
    }
    let points: usize = drawn
        .iter()
        .map(|s| s.values.iter().flatten().count())
        .sum();
    if kind == Kind::Scatter && points > MAX_POINTS {
        sink.error(Code::S016, Some(key), Some(&path), at, || {
            format!(
                "The chart has {points} points; at most {MAX_POINTS} are drawn, since past that \
                 nearly all lie under others. Draw every n-th row, or count the rows in steps \
                 of x and draw a bar chart."
            )
        });
        return None;
    }
    if drawn.len().saturating_mul(x.len()) > MAX_VALUES {
        sink.error(Code::S016, Some(key), Some(&path), at, || {
            format!(
                "The chart has {} series of {} rows; at most {MAX_VALUES} values are drawn.",
                drawn.len(),
                x.len()
            )
        });
        return None;
    }
    if let Some(scale) = &x_log
        && !matches!(x, XColumn::Numbers(_))
    {
        let message = format!(
            "{} is for an x of numbers: dates and times are on a linear scale.",
            scale.path
        );
        sink.error(Code::S013, Some(key), Some(&scale.path), scale.span, || {
            message
        });
        return None;
    }
    let names = match &names {
        Some(named) => Some(row_names(column(sink, table, &data, named)?)),
        None => None,
    };
    if kind == Kind::Scatter && names.is_none() {
        let asked = marks
            .iter()
            .flatten()
            .flat_map(|m| [Some(&m.label), m.note.as_ref()]);
        if let Some(text) = asked.flatten().find(|t| t.value.contains("{name}")) {
            let message = format!(
                "{} says {{name}}, and the chart does not say which column holds the names of \
                 its rows. Give it `names`.",
                text.path
            );
            sink.error(Code::S013, Some(key), Some(&text.path), text.span, || {
                message
            });
            return None;
        }
    }
    let marks = if whole {
        let rows = (&x, time, names.as_deref());
        placed_marks(sink, table, &data, rows, &drawn, marks?)
    } else {
        None
    };
    let (lines, (bands, asked, ranges), marks) = (lines?, bands?, marks?);
    if let Some(range) = ranges.first()
        && (kind != Kind::Line || panels || by.is_some())
    {
        let place = &range.low;
        let message = format!(
            "{}: a range between two columns is drawn in a line chart without `panels` or `by`.",
            place.path
        );
        sink.error(Code::S013, Some(key), Some(&place.path), place.span, || {
            message
        });
        return None;
    }
    let ranges = placed_ranges(sink, table, &data, ranges)?;
    let spans = placed_spans(sink, table, &data, (&x, time), asked)?;
    if kind == Kind::Area {
        if !alone(
            sink,
            table,
            (&drawn, bars.stack),
            bands.first(),
            spans.first(),
        ) {
            return None;
        }
        if bars.stack && whole && !piled(sink, table, &data, &drawn, marks.first()) {
            return None;
        }
    }
    whole.then(|| Chart {
        panels,
        columns,
        kind,
        bars,
        name: named,
        x_column: x_name,
        span: at,
        subtitle,
        x,
        x_log: x_log.is_some(),
        names,
        x_title,
        x_unit,
        y,
        series: drawn,
        lines,
        bands,
        spans,
        ranges,
        marks,
        size,
        heatmap: None,
        waffle: None,
    })
}

/// Whether the series can be piled into a stack: two rows at least, a value of zero or more in
/// each of them, and no point to mark, since the top of a layer is a sum and not its value.
fn piled(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    data: &Data,
    series: &[Series],
    mark: Option<&Mark>,
) -> bool {
    if let Some(mark) = mark {
        let (path, at) = (&mark.label.path, mark.label.span);
        sink.error(Code::S013, table.id.as_deref(), Some(path), at, || {
            format!(
                "{path}: a stack has no marks: the top of a layer is a sum, not the value of its \
                 series."
            )
        });
        return false;
    }
    for one in series {
        let named = &one.column;
        if one.values.len() < 2 {
            let message = format!(
                "{}: a stack of areas runs from row to row, and {} has one. Use kind = \"bar\".",
                named.path, data.place
            );
            sink.error(
                Code::S013,
                table.id.as_deref(),
                Some(&named.path),
                named.span,
                || message,
            );
            return false;
        }
        for (row, value) in one.values.iter().enumerate() {
            let (text, why) = match value {
                None => (
                    String::new(),
                    "is missing, and a stack needs every value: write 0 if there was none, or \
                     take the row or the column out",
                ),
                Some(v) if v.parts() < 0 => (
                    v.written(v.places()),
                    "is below zero, which a stack has no place for: draw lines, or stacked bars",
                ),
                Some(_) => continue,
            };
            bad_cell(sink, table, data, named, row, &text, why);
            return false;
        }
    }
    true
}

/// Whether an area has the chart to itself: one series, and no tint that its fill would hide.
fn alone(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    (series, stack): (&[Series], bool),
    band: Option<&Band>,
    span: Option<&Stretch>,
) -> bool {
    let mut refuse = |path: &str, at: Span, message: String| {
        sink.error(Code::S013, table.id.as_deref(), Some(path), at, || message);
        false
    };
    if let Some(second) = series.get(1).filter(|_| !stack) {
        let (path, at) = (&second.column.path, second.column.span);
        let message = format!(
            "{path}: areas of several series hide one another, so kind = \"area\" draws one. \
             Set `stack = true` if they add up to a whole, or take `kind` out to draw lines."
        );
        return refuse(path, at, message);
    }
    let tint = band
        .map(|b| (b.y.path.as_str(), b.y.span))
        .or_else(|| span.map(|s| (s.x.path.as_str(), s.x.span)));
    tint.is_none_or(|(path, at)| {
        let message = format!(
            "{path}: an area's fill would hide a band. Take the band out, or take `kind` out to \
             draw a line."
        );
        refuse(path, at, message)
    })
}

/// `kind = "line"`, the default, `"bar"`, `"area"`, `"scatter"`, `"heatmap"` or `"waffle"`.
fn chart_kind(sink: &mut Sink, table: &Table<'_, '_>) -> Option<Kind> {
    let Some(field) = table.get("kind") else {
        return Some(Kind::Line);
    };
    match table.text(sink, &field)? {
        "line" => Some(Kind::Line),
        "bar" => Some(Kind::Bar),
        "area" => Some(Kind::Area),
        "scatter" => Some(Kind::Scatter),
        "heatmap" => Some(Kind::Heatmap),
        "waffle" => Some(Kind::Waffle),
        other => {
            let message = format!(
                "{} is {}; it is \"line\", \"bar\", \"area\", \"scatter\", \"heatmap\", \
                 \"waffle\" or \"timeline\".",
                field.path,
                quote(other)
            );
            table.error(sink, Code::S013, &field, || message);
            None
        }
    }
}

/// A `true` or `false` of the chart.
pub(crate) fn flag(sink: &mut Sink, table: &Table<'_, '_>, key: &str) -> Option<bool> {
    let field = table.get(key)?;
    match field.node.value {
        DeValue::Boolean(value) => Some(*value),
        DeValue::String(_)
        | DeValue::Integer(_)
        | DeValue::Float(_)
        | DeValue::Datetime(_)
        | DeValue::Array(_)
        | DeValue::Table(_) => {
            table.wrong_type(sink, &field, "true or false");
            None
        }
    }
}

/// The categories of a bar chart: any text, each once, in the order written.
fn categories(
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

/// The unit of Unix time a column counts.
#[derive(Clone, Copy)]
enum Unix {
    Seconds,
    Millis,
}

impl Unix {
    /// The time a number stands for, in microseconds from 1970.
    fn micros(self, n: Number) -> Result<i64, &'static str> {
        // A number counts 10^-12, so a microsecond is 10^6 of a second and 10^9 of a millisecond.
        let per: i128 = match self {
            Unix::Seconds => 1_000_000,
            Unix::Millis => 1_000_000_000,
        };
        if n.parts().rem_euclid(per) != 0 {
            return Err("is finer than a microsecond, the finest step a chart holds");
        }
        // The years 1 to 9999.
        i64::try_from(n.parts().div_euclid(per))
            .ok()
            .filter(|micro| (-62_135_596_800 * SECOND..253_402_300_800 * SECOND).contains(micro))
            .ok_or(match self {
                Unix::Seconds => {
                    "is past the year 9999 as seconds; milliseconds are time = \"unix-ms\""
                }
                Unix::Millis => "is past the year 9999 as milliseconds",
            })
    }
}

/// What `x` says.
struct XKey {
    column: Option<Located<String>>,
    title: Option<Located<String>>,
    unit: Option<Located<String>>,
    time: Option<Unix>,
    log: Option<Located<()>>,
}

/// `x = "month"`, or `x = { column = "month", title = "Month" }`.
fn x_column(sink: &mut Sink, table: &Table<'_, '_>, chart: Option<Kind>) -> XKey {
    let mut x = XKey {
        column: None,
        title: None,
        unit: None,
        time: None,
        log: None,
    };
    let Some(field) = table.require(sink, "x", "the column along the x axis") else {
        return x;
    };
    if let Some(inner) = field.node.value.as_table() {
        let inner = Table::new(inner, field.path.clone(), table.id.clone(), field.node.span);
        let mut keys = vec!["column", "title", "unit", "time"];
        if chart == Some(Kind::Scatter) {
            keys.push("scale");
            x.log = log_scale(sink, &inner);
        }
        inner.known_keys(sink, &keys, |_, _| None);
        x.column = inner
            .require(sink, "column", "the column's name")
            .and_then(|_| inner.string(sink, "column"));
        x.title = inner.string(sink, "title");
        x.unit = inner.string(sink, "unit");
        if let Some(field) = inner.get("time")
            && let Some(text) = inner.text(sink, &field)
        {
            x.time = match text {
                "unix" => Some(Unix::Seconds),
                "unix-ms" => Some(Unix::Millis),
                other => {
                    let message = format!(
                        "{} = {} is not a kind of time; write \"unix\" or \"unix-ms\". Dates \
                         and times written as such need no key.",
                        field.path,
                        quote(other)
                    );
                    inner.error(sink, Code::S013, &field, || message);
                    None
                }
            };
        }
        return x;
    }
    x.column = table
        .text(sink, &field)
        .map(|text| Located::new(text.to_owned(), field.node.span, field.path));
    x
}

/// Where an axis says `scale = "log"`.
fn log_scale(sink: &mut Sink, axis: &Table<'_, '_>) -> Option<Located<()>> {
    let field = axis.get("scale")?;
    match axis.text(sink, &field)? {
        "log" => Some(Located::new((), field.node.span, field.path)),
        "linear" => None,
        other => {
            let message = format!(
                "{} is {}; it is \"linear\" or \"log\".",
                field.path,
                quote(other)
            );
            axis.error(sink, Code::S013, &field, || message);
            None
        }
    }
}

/// What each row is called; an empty cell is no name.
fn row_names(cells: &[Option<String>]) -> Vec<Option<String>> {
    let name = |cell: &Option<String>| {
        let text = cell.as_deref().map(str::trim)?;
        (!text.is_empty()).then(|| text.to_owned())
    };
    cells.iter().map(name).collect()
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
    inner.known_keys(sink, &["title", "unit", "from", "to", "scale"], |_, _| None);
    axis.log = log_scale(sink, &inner).is_some();
    axis.title = inner.string(sink, "title");
    axis.unit = inner.string(sink, "unit");
    let mut bound = |key: &str| {
        let field = inner.get(key)?;
        number(sink, &inner, &field)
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

pub(crate) fn size(sink: &mut Sink, table: &Table<'_, '_>) -> Option<Located<(i32, i32)>> {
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

/// One number of the figure, exact.
pub(crate) fn number(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    field: &Field<'_, '_>,
) -> Option<Located<Number>> {
    let Some(text) = written(field.node.value) else {
        table.wrong_type(sink, field, "a number");
        return None;
    };
    match Number::parse(&text) {
        Ok(n) => Some(Located::new(n, field.node.span, field.path.clone())),
        Err(why) => {
            let message = format!("{} = {} {}.", field.path, quote(&text), explain(why));
            table.error(sink, Code::S021, field, || message);
            None
        }
    }
}

/// The tables of an array such as `lines`; empty when the key is absent.
fn each<'a, 'i>(
    sink: &mut Sink,
    table: &Table<'a, 'i>,
    key: &str,
    keys: &[&str],
) -> Option<Vec<Table<'a, 'i>>> {
    let Some(field) = table.get(key) else {
        return Some(Vec::new());
    };
    let elements = table.array(sink, &field, "an array of tables")?;
    if elements.len() > MOST_OF_A_KIND {
        table.error(sink, Code::S013, &field, || {
            format!(
                "{} has {} entries; a chart takes at most {MOST_OF_A_KIND}.",
                field.path,
                elements.len()
            )
        });
        return None;
    }
    let mut all = Vec::new();
    let mut whole = true;
    for element in elements {
        match element.node.value.as_table() {
            Some(inner) => {
                let inner = Table::new(inner, element.path, table.id.clone(), element.node.span);
                inner.known_keys(sink, keys, |_, _| None);
                all.push(inner);
            }
            None => {
                table.wrong_type(sink, &element, "a table");
                whole = false;
            }
        }
    }
    whole.then_some(all)
}

/// The label of a line or a band: it has a y and no x.
fn level_label(sink: &mut Sink, inner: &Table<'_, '_>) -> Option<Located<String>> {
    let label = inner.string(sink, "label")?;
    if label.value.contains("{x}") {
        let id = inner.id.as_deref();
        sink.error(Code::S013, id, Some(&label.path), label.span, || {
            format!(
                "{}: a level or a range has no x; only {{y}} stands for a value here.",
                label.path
            )
        });
        return None;
    }
    Some(label)
}

fn lines(sink: &mut Sink, table: &Table<'_, '_>) -> Option<Vec<Level>> {
    let mut all = Vec::new();
    for inner in each(
        sink,
        table,
        "lines",
        &["y", "label", "color", "label_offset"],
    )? {
        let label = level_label(sink, &inner);
        let color = inner.color(sink);
        let field = inner.require(sink, "y", "the level on the y axis")?;
        let y = number(sink, &inner, &field)?;
        let offset = located_point(sink, &inner, "label_offset");
        all.push(Level {
            y,
            label,
            color,
            offset,
        });
    }
    Some(all)
}

/// A span of x as written, before its ends are found on the axis.
struct AskedSpan {
    ends: [Located<String>; 2],
    path: String,
    at: Span,
    label: Option<Located<String>>,
    color: Option<Located<Name>>,
}

/// A range between two columns as written, before its values are read.
struct AskedRange {
    low: Located<String>,
    high: Located<String>,
    label: Option<Located<String>>,
    color: Option<Located<Name>>,
}

/// The two columns a band's `y` names, and none where it gives numbers, in quotes or not.
fn two_columns(ends: &[Field<'_, '_>]) -> Option<(Located<String>, Located<String>)> {
    let [low, high] = ends else { return None };
    let text = |e: &Field<'_, '_>| {
        let text = e.node.value.as_str()?;
        Some(Located::new(text.to_owned(), e.node.span, e.path.clone()))
    };
    let (low, high) = (text(low)?, text(high)?);
    let number = |t: &Located<String>| Number::parse(&t.value).is_ok();
    (!(number(&low) && number(&high))).then_some((low, high))
}

/// The bands of a chart: ranges of y, spans of x, and ranges between columns.
type Bands = (Vec<Band>, Vec<AskedSpan>, Vec<AskedRange>);

fn bands(sink: &mut Sink, table: &Table<'_, '_>) -> Option<Bands> {
    let mut all = Vec::new();
    let mut ranges = Vec::new();
    let mut spans = Vec::new();
    for inner in each(
        sink,
        table,
        "bands",
        &["y", "x", "label", "color", "label_offset"],
    )? {
        let label = level_label(sink, &inner);
        let color = inner.color(sink);
        if let Some(field) = inner.get("x") {
            if inner.get("y").is_some() {
                inner.error(sink, Code::S013, &field, || {
                    format!("{}: a band spans x or y, not both.", field.path)
                });
                return None;
            }
            if let Some(moved) = inner.get("label_offset") {
                inner.error(sink, Code::S013, &moved, || {
                    format!(
                        "{}: a span of x names itself above the plot and is not moved.",
                        moved.path
                    )
                });
                return None;
            }
            let ends = inner.array(sink, &field, "[from, to]")?;
            let text = |e: &Field<'_, '_>| {
                let text = written(e.node.value)?;
                Some(Located::new(text, e.node.span, e.path.clone()))
            };
            let [from, to] = ends.as_slice() else {
                inner.error(sink, Code::S013, &field, || {
                    format!("{} must be [from, to].", field.path)
                });
                return None;
            };
            let (Some(from), Some(to)) = (text(from), text(to)) else {
                inner.wrong_type(sink, &field, "two numbers, dates or categories");
                return None;
            };
            spans.push(AskedSpan {
                ends: [from, to],
                path: field.path,
                at: field.node.span,
                label,
                color,
            });
            continue;
        }
        let field = inner.require(sink, "y", "the range, as y = [low, high] or x = [from, to]")?;
        let ends = inner.array(sink, &field, "[low, high]")?;
        if let Some((low, high)) = two_columns(&ends) {
            let asks = label.as_ref().filter(|l| l.value.contains("{y}"));
            let why = "a range between two columns";
            if let Some(label) = asks {
                let message = format!("{}: {why} has no one {{y}} to write.", label.path);
                sink.error(
                    Code::S013,
                    inner.id.as_deref(),
                    Some(&label.path),
                    label.span,
                    || message,
                );
                return None;
            }
            if let Some(moved) = inner.get("label_offset") {
                inner.error(sink, Code::S013, &moved, || {
                    format!("{}: {why} names itself and is not moved.", moved.path)
                });
                return None;
            }
            ranges.push(AskedRange {
                low,
                high,
                label,
                color,
            });
            continue;
        }
        let [low, high] = ends.as_slice() else {
            inner.error(sink, Code::S013, &field, || {
                format!("{} must be [low, high].", field.path)
            });
            return None;
        };
        let low = number(sink, &inner, low);
        let high = number(sink, &inner, high);
        let (low, high) = (low?.value, high?.value);
        if low >= high {
            inner.error(sink, Code::S013, &field, || {
                format!(
                    "{}: the low end comes first and is the smaller.",
                    field.path
                )
            });
            return None;
        }
        let y = Located::new((low, high), field.node.span, field.path);
        let offset = located_point(sink, &inner, "label_offset");
        all.push(Band {
            y,
            label,
            color,
            offset,
        });
    }
    Some((all, spans, ranges))
}

/// Reads the two columns of each range. Its low end is never above its high one, and two
/// ranges lie over one another only where one holds the other at every row.
fn placed_ranges(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    data: &Data,
    asked: Vec<AskedRange>,
) -> Option<Vec<Ranged>> {
    let mut all: Vec<Ranged> = Vec::new();
    for range in asked {
        let mut read = |named: &Located<String>| {
            let cells = column(sink, table, data, named)?;
            y_values(sink, table, data, named, cells)
        };
        let (lows, highs) = (read(&range.low), read(&range.high));
        let rows: Vec<_> = lows?
            .into_iter()
            .zip(highs?)
            .map(|(a, b)| a.zip(b))
            .collect();
        let (low, high) = (&range.low, &range.high);
        let mut refuse = |code: Code, message: String| {
            sink.error(code, table.id.as_deref(), Some(&low.path), low.span, || {
                message
            });
        };
        if rows.iter().all(Option::is_none) {
            let message = format!(
                "{}: no row of {} has both {} and {}.",
                low.path,
                data.place,
                quote(&low.value),
                quote(&high.value)
            );
            refuse(Code::S021, message);
            return None;
        }
        let crossed = rows.iter().enumerate().find_map(|(row, ends)| {
            let (a, b) = (*ends)?;
            (a > b).then_some((row, a, b))
        });
        if let Some((row, a, b)) = crossed {
            let message = format!(
                "Row {} in {}: the low end of a range, {} = {}, is above its high end, {} = {}.",
                data.row_number(row),
                data.place,
                quote(&low.value),
                a.written(a.places()),
                quote(&high.value),
                b.written(b.places())
            );
            refuse(Code::S021, message);
            return None;
        }
        all.push(Ranged {
            low: range.low,
            high: range.high,
            rows,
            inside: None,
            label: range.label,
            color: range.color,
        });
    }
    nested(sink, table, data, all)
}

/// Finds which range each lies inside, and refuses two of which neither holds the other though
/// they lie over one another, two that differ in colour, and more inside one another than can be
/// told apart.
fn nested(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    data: &Data,
    mut all: Vec<Ranged>,
) -> Option<Vec<Ranged>> {
    let mut held = vec![Vec::new(); all.len()];
    for (n, range) in all.iter().enumerate() {
        for (m, other) in all.iter().enumerate().take(n) {
            if !over(&other.rows, &range.rows) {
                continue;
            }
            let (a, b) = (&other.low.path, &range.low.path);
            let (out_of_a, out_of_b) = (
                outside(&range.rows, &other.rows),
                outside(&other.rows, &range.rows),
            );
            let wrong = match (out_of_a, out_of_b) {
                (Some(one), Some(two)) if one == two => format!(
                    "{b} lies over {a}, and at row {} of {} neither is inside the other. Ranges \
                     are drawn over one another only where one holds the other at every row: \
                     draw one of them, or give each its own chart.",
                    data.row_number(one),
                    data.place
                ),
                (Some(one), Some(two)) => format!(
                    "{b} and {a} cross: in {} the first is not inside the second at row {}, nor \
                     the second inside the first at row {}. Ranges are drawn over one another \
                     only where one holds the other at every row: draw one of them, or give each \
                     its own chart.",
                    data.place,
                    data.row_number(one),
                    data.row_number(two)
                ),
                (None, None) => format!("{b} is {a} again, the same at every row. Draw one."),
                (Some(_), None) | (None, Some(_)) => {
                    let color = |r: &Ranged| r.color.as_ref().map(|c| c.value.clone());
                    if color(range) == color(other) {
                        let (inner, outer) = if out_of_a.is_none() { (n, m) } else { (m, n) };
                        if let Some(list) = held.get_mut(inner) {
                            list.push(outer);
                        }
                        continue;
                    }
                    format!(
                        "{b} and {a} lie one inside the other, as steps of one tint: give both \
                         the same `color`, that of their line."
                    )
                }
            };
            sink.error(
                Code::S013,
                table.id.as_deref(),
                Some(b),
                range.low.span,
                || wrong,
            );
            return None;
        }
    }
    // Those that hold a range hold one another too: the narrowest is held by the most.
    let depth: Vec<usize> = held.iter().map(Vec::len).collect();
    for ((range, holders), &deep) in all.iter_mut().zip(&held).zip(&depth) {
        if deep >= MAX_NESTED {
            sink.error(
                Code::S016,
                table.id.as_deref(),
                Some(&range.low.path),
                range.low.span,
                || {
                    format!(
                        "{} is inside {deep} other ranges; at most {MAX_NESTED} are drawn inside \
                         one another, since the tints of more would look alike.",
                        range.low.path
                    )
                },
            );
            return None;
        }
        let deepness = |n: &usize| depth.get(*n).copied();
        range.inside = holders.iter().copied().max_by_key(deepness);
    }
    Some(all)
}

/// The first row at which `one` is not inside `two`.
fn outside(one: &[Option<(Number, Number)>], two: &[Option<(Number, Number)>]) -> Option<usize> {
    one.iter().zip(two).position(|(a, b)| match (a, b) {
        (Some(a), Some(b)) => a.0 < b.0 || a.1 > b.1,
        (Some(_), None) => true,
        (None, _) => false,
    })
}

/// Whether two ranges lie over one another anywhere, at a row or between two.
fn over(one: &[Option<(Number, Number)>], two: &[Option<(Number, Number)>]) -> bool {
    // Which of them is above, as far as the rows since the last gap tell.
    let mut above: Option<bool> = None;
    for (a, b) in one.iter().zip(two) {
        let (Some(a), Some(b)) = (a, b) else {
            above = None;
            continue;
        };
        let now = match (a.0 >= b.1, b.0 >= a.1) {
            (true, true) => continue,
            (true, false) => true,
            (false, true) => false,
            (false, false) => return true,
        };
        if above.is_some_and(|was| was != now) {
            return true;
        }
        above = Some(now);
    }
    false
}

/// Finds both ends of each span on the x axis, and refuses two that lie over one another.
fn placed_spans(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    data: &Data,
    (x, unix): (&XColumn, Option<Unix>),
    asked: Vec<AskedSpan>,
) -> Option<Vec<Stretch>> {
    let point = |text: &str| match x {
        XColumn::Numbers(_) => Number::parse(text).ok().map(|n| n.parts()),
        XColumn::Names(all) => {
            let at = all.iter().position(|v| v == text)?;
            i128::try_from(at).ok()
        }
        XColumn::Times { form, offset, .. } => {
            on_the_axis(text, *form, *offset, unix).map(i128::from)
        }
    };
    let (first, last) = match x {
        XColumn::Numbers(all) => (
            all.iter().min().map(|n| n.parts()),
            all.iter().max().map(|n| n.parts()),
        ),
        XColumn::Times { at, .. } => (
            at.iter().min().map(|&p| i128::from(p)),
            at.iter().max().map(|&p| i128::from(p)),
        ),
        // Every category found is one of them.
        XColumn::Names(_) => (None, None),
    };
    let categories = matches!(x, XColumn::Names(_));
    let mut all: Vec<Stretch> = Vec::new();
    for span in asked {
        let mut refuse = |code: Code, path: &str, at: Span, message: String| {
            sink.error(code, table.id.as_deref(), Some(path), at, || message);
        };
        let mut found = [0; 2];
        for (end, slot) in span.ends.iter().zip(&mut found) {
            let inside = |p: i128| first.is_none_or(|f| p >= f) && last.is_none_or(|l| p <= l);
            let Some(p) = point(&end.value).filter(|&p| inside(p)) else {
                let message = format!(
                    "{} is {}: {} has no such {} on the x axis.",
                    end.path,
                    quote(&end.value),
                    data.place,
                    if categories { "category" } else { "place" }
                );
                refuse(Code::S021, &end.path, end.span, message);
                return None;
            };
            *slot = p;
        }
        let [from, to] = found;
        if from > to || (from == to && !categories) {
            let message = format!("{}: `from` comes before `to` on the x axis.", span.path);
            refuse(Code::S013, &span.path, span.at, message);
            return None;
        }
        // Categories are whole slots; on a line two spans may meet at a point.
        let over = all.iter().find(|s| {
            let (a, b) = s.x.value;
            if categories {
                from <= b && a <= to
            } else {
                from < b && a < to
            }
        });
        if let Some(other) = over {
            let message = format!(
                "{} lies over {}: one would hide the other. Give them ends that do not cross.",
                span.path, other.x.path
            );
            refuse(Code::S013, &span.path, span.at, message);
            return None;
        }
        all.push(Stretch {
            x: Located::new((from, to), span.at, span.path),
            label: span.label,
            color: span.color,
        });
    }
    Some(all)
}

/// A mark as written, before its row is found.
struct AskedMark {
    x: Located<String>,
    /// `x` is the name of a row.
    named: bool,
    series: Option<Located<String>>,
    label: Located<String>,
    note: Option<Located<String>>,
    offset: Option<Located<Point>>,
}

fn marks(sink: &mut Sink, table: &Table<'_, '_>, chart: Option<Kind>) -> Option<Vec<AskedMark>> {
    let mut all = Vec::new();
    let mut keys = vec!["x", "series", "label", "note", "label_offset"];
    if chart == Some(Kind::Scatter) {
        keys.push("name");
    }
    for inner in each(sink, table, "marks", &keys)? {
        let series = inner.string(sink, "series");
        let note = inner.string(sink, "note");
        inner.require(sink, "label", "what the point is called")?;
        let label = inner.string(sink, "label");
        let name = (chart == Some(Kind::Scatter))
            .then(|| inner.get("name"))
            .flatten();
        let named = name.is_some();
        if let (Some(name), Some(_)) = (&name, inner.get("x")) {
            let message = format!(
                "{}: a mark is found by `name` or by `x`, not both.",
                name.path
            );
            inner.error(sink, Code::S013, name, || message);
            return None;
        }
        let field = match name {
            Some(name) => name,
            None => inner.require(sink, "x", "a value of the x column, \"max\" or \"min\"")?,
        };
        let Some(text) = written(field.node.value) else {
            inner.wrong_type(sink, &field, "a number, a date, \"max\" or \"min\"");
            return None;
        };
        all.push(AskedMark {
            x: Located::new(text, field.node.span, field.path),
            named,
            series,
            label: label?,
            note,
            offset: located_point(sink, &inner, "label_offset"),
        });
    }
    Some(all)
}

/// Finds the series and the row of each mark.
fn placed_marks(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    data: &Data,
    (x, unix, names): (&XColumn, Option<Unix>, Option<&[Option<String>]>),
    drawn: &[Series],
    asked: Vec<AskedMark>,
) -> Option<Vec<Mark>> {
    let mut all = Vec::new();
    for mark in asked {
        let mut refuse = |code: Code, at: &Located<String>, message: String| {
            sink.error(code, table.id.as_deref(), Some(&at.path), at.span, || {
                message
            });
        };
        let columns = || list(drawn.iter().map(|s| s.column.value.as_str()));
        let series = match &mark.series {
            Some(named) => {
                let found = drawn.iter().position(|s| s.column.value == named.value);
                if found.is_none() {
                    let message = format!(
                        "{} is {}; the chart draws {}.",
                        named.path,
                        quote(&named.value),
                        columns()
                    );
                    refuse(Code::S022, named, message);
                }
                found?
            }
            None if drawn.len() == 1 => 0,
            None => {
                let message = format!(
                    "{}: the chart has several series; say which with `series`, one of {}.",
                    mark.x.path,
                    columns()
                );
                refuse(Code::S022, &mark.x, message);
                return None;
            }
        };
        let values = &drawn.get(series)?.values;
        let has = |row: usize| values.get(row).copied().flatten().is_some();
        let held = values
            .iter()
            .enumerate()
            .filter_map(|(row, v)| Some((row, (*v)?)));
        // Every row that is asked for: more than one is no answer.
        let mut rows = Vec::new();
        let row = match mark.x.value.as_str() {
            text if mark.named => {
                let Some(names) = names else {
                    let message = format!(
                        "{}: the chart does not say which column holds the names of its rows. \
                         Give it `names`.",
                        mark.x.path
                    );
                    refuse(Code::S013, &mark.x, message);
                    return None;
                };
                let all = names.iter().enumerate();
                let same = all.filter(|(_, name)| name.as_deref() == Some(text.trim()));
                rows.extend(same.map(|(row, _)| row));
                if rows.is_empty() {
                    let known = names.iter().flatten().map(String::as_str);
                    let message = format!(
                        "{} = {}: {} has no row of that name{}.",
                        mark.x.path,
                        quote(text),
                        data.place,
                        meant(text, known)
                    );
                    refuse(Code::S021, &mark.x, message);
                    return None;
                }
                rows.first().copied().filter(|&row| has(row))
            }
            // The first row that has it.
            "max" => held
                .reduce(|a, b| if b.1 > a.1 { b } else { a })
                .map(|p| p.0),
            "min" => held
                .reduce(|a, b| if b.1 < a.1 { b } else { a })
                .map(|p| p.0),
            text => {
                match x {
                    XColumn::Numbers(all) => {
                        if let Ok(n) = Number::parse(text) {
                            rows.extend(places_of(all, &n));
                        }
                    }
                    XColumn::Names(all) => rows.extend(all.iter().position(|v| v == text)),
                    XColumn::Times { form, offset, at } => {
                        if let Some(p) = on_the_axis(text, *form, *offset, unix) {
                            rows.extend(places_of(at, &p));
                        }
                    }
                }
                rows.retain(|&row| has(row));
                rows.first().copied()
            }
        };
        if let [one, two, ..] = *rows.as_slice() {
            let message = format!(
                "{} = {}: rows {} and {} of {} both have it. {}",
                mark.x.path,
                quote(&mark.x.value),
                data.row_number(one),
                data.row_number(two),
                data.place,
                if mark.named {
                    "Find the point by its `x`, or give the rows names of their own."
                } else {
                    "Give the chart `names`, and find the point by its `name`."
                }
            );
            refuse(Code::S021, &mark.x, message);
            return None;
        }
        let Some(row) = row else {
            let message = format!(
                "{} = {}: {} has no value of that series there.",
                mark.x.path,
                quote(&mark.x.value),
                data.place
            );
            refuse(Code::S021, &mark.x, message);
            return None;
        };
        let texts = [Some(&mark.label), mark.note.as_ref()];
        for text in texts.into_iter().flatten() {
            let asks = names.is_some() && text.value.contains("{name}");
            let name = names.and_then(|n| n.get(row)).and_then(Option::as_deref);
            if asks && name.is_none() {
                let message = format!(
                    "{} says {{name}}, and row {} of {} has none.",
                    text.path,
                    data.row_number(row),
                    data.place
                );
                refuse(Code::S021, text, message);
                return None;
            }
        }
        all.push(Mark {
            series,
            row,
            label: mark.label,
            note: mark.note,
            span: mark.x.span,
            offset: mark.offset,
        });
    }
    Some(all)
}

/// The places in a column that hold `value`.
fn places_of<T: PartialEq>(all: &[T], value: &T) -> impl Iterator<Item = usize> {
    let held = all.iter().enumerate();
    held.filter(move |(_, v)| *v == value).map(|(row, _)| row)
}

type Asked = (
    Option<Located<String>>,
    Option<Located<Name>>,
    Located<String>,
    bool,
);

/// `columns`, which only small multiples have.
fn columns(sink: &mut Sink, table: &Table<'_, '_>, panels: bool) -> Option<Located<usize>> {
    let field = table.get("columns")?;
    let found = match field.node.value {
        DeValue::Integer(n) if n.radix() == 10 => n.as_str().parse::<usize>().ok(),
        DeValue::Integer(_)
        | DeValue::String(_)
        | DeValue::Float(_)
        | DeValue::Boolean(_)
        | DeValue::Datetime(_)
        | DeValue::Array(_)
        | DeValue::Table(_) => None,
    };
    let found = found.filter(|n| (1..=MAX_PANELS).contains(n));
    let wrong = if !panels {
        Some(format!("{} is for a chart with panels = true.", field.path))
    } else if found.is_none() {
        Some(format!(
            "{} must be a whole number from 1 to {MAX_PANELS}.",
            field.path
        ))
    } else {
        None
    };
    if let Some(message) = wrong {
        table.error(sink, Code::S013, &field, || message);
        return None;
    }
    found.map(|n| Located::new(n, field.node.span, field.path))
}

/// How one series of data with `by` is written: the entry that names it by its value.
struct ByValue {
    value: Located<String>,
    label: Option<Located<String>>,
    color: Option<Located<Name>>,
    end_label: Option<bool>,
}

/// The entries of `series` that name a column, and those that name a value of `by`.
fn series(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    most: usize,
) -> Option<(Vec<Asked>, Vec<ByValue>)> {
    let field = table.require(sink, "series", "the columns to draw, in order")?;
    let elements = table.array(sink, &field, "an array of { column = \"...\" }")?;
    let named = |e: &&Field<'_, '_>| {
        e.node
            .value
            .as_table()
            .is_some_and(|t| t.get("value").is_some())
    };
    let values = elements.iter().filter(named).count();
    let columns = elements.len().saturating_sub(values);
    if elements.is_empty() || columns > most || values > most {
        table.error(sink, Code::S013, &field, || {
            format!(
                "{} has {} series; this chart draws 1 to {most}, and {MAX_PANELS} with a \
                 panel each.",
                field.path,
                columns.max(values)
            )
        });
        return None;
    }
    let mut all = Vec::new();
    let mut by_value = Vec::new();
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
        let keys = ["column", "value", "label", "color", "end_label"];
        inner.known_keys(sink, &keys, |_, _| None);
        let label = inner.string(sink, "label");
        let color = inner.color(sink);
        let mut end_label = None;
        if let Some(field) = inner.get("end_label") {
            match field.node.value {
                DeValue::Boolean(shown) => end_label = Some(*shown),
                DeValue::String(_)
                | DeValue::Integer(_)
                | DeValue::Float(_)
                | DeValue::Datetime(_)
                | DeValue::Array(_)
                | DeValue::Table(_) => inner.wrong_type(sink, &field, "true or false"),
            }
        }
        if let Some(field) = inner.get("value") {
            if inner.get("column").is_some() {
                inner.error(sink, Code::S013, &field, || {
                    format!(
                        "{}: an entry names a `column` of the data or one `value` of `by`, not \
                         both.",
                        field.path
                    )
                });
            } else if let Some(value) = inner.string(sink, "value") {
                by_value.push(ByValue {
                    value,
                    label,
                    color,
                    end_label,
                });
            }
        } else if inner
            .require(sink, "column", "the column to draw")
            .is_some()
            && let Some(column) = inner.string(sink, "column")
        {
            all.push((label, color, column, end_label.unwrap_or(true)));
        }
    }
    Some((all, by_value))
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

/// `separator` and `decimal`, which say how a .csv file is written.
struct Dialect {
    separator: Option<char>,
    comma: bool,
}

fn dialect(sink: &mut Sink, table: &Table<'_, '_>) -> Dialect {
    let mut dialect = Dialect {
        separator: None,
        comma: false,
    };
    let mut one_of = |key: &str, all: &[(&str, char)], written: &str| {
        let field = table.get(key)?;
        let text = table.text(sink, &field)?;
        let found = all.iter().find(|(name, _)| *name == text).map(|(_, c)| *c);
        if found.is_none() {
            let message = format!("{} = {} must be {written}.", field.path, quote(text));
            table.error(sink, Code::S013, &field, || message);
        }
        found
    };
    let separators = [(",", ','), (";", ';'), ("\t", '\t')];
    dialect.separator = one_of("separator", &separators, "\",\", \";\" or \"\\t\" (a tab)");
    dialect.comma = one_of("decimal", &[(".", '.'), (",", ',')], "\".\" or \",\"") == Some(',');
    dialect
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
            table.error(sink, Code::S013, &said, || message);
            return None;
        }
    }
    match field.node.value {
        DeValue::Table(inner) => inline(sink, table, &field, inner),
        DeValue::Array(_) => inline_rows(sink, table, &field),
        DeValue::String(path) => file(sink, table, &field, path, files, &dialect),
        DeValue::Integer(_) | DeValue::Float(_) | DeValue::Boolean(_) | DeValue::Datetime(_) => {
            table.wrong_type(
                sink,
                &field,
                "a file name, a table of columns, or an array of rows",
            );
            None
        }
    }
}

/// Inline data written as an array of row tables, e.g. `[{ day = "Mon", hour = "06:00", loaves = 18 }]`.
fn inline_rows(sink: &mut Sink, table: &Table<'_, '_>, field: &Field<'_, '_>) -> Option<Data> {
    let elements = table.array(sink, field, "an array of row tables")?;
    if elements.len() > MAX_VALUES {
        table.error(sink, Code::S016, field, || {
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
            table.wrong_type(sink, &element, "a table of one row's fields");
            return None;
        };
        let inner = Table::new(inner, element.path, table.id.clone(), element.node.span);
        let mut record: BTreeMap<String, Option<String>> = BTreeMap::new();
        for (name, cell) in inner.fields() {
            let Some(text) = written(cell.node.value) else {
                inner.wrong_type(sink, &cell, "a number, a date, text or nan");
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
        table.error(sink, Code::S020, field, || message);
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

fn explain(why: NumberError) -> &'static str {
    match why {
        NumberError::NotANumber => "is not a number",
        NumberError::OutOfRange => {
            "cannot be held exactly: at most 15 significant digits, between 10^-12 and 10^13"
        }
    }
}

/// Data in long form, one value a row, as one column of values for each value of `by`: the rows
/// in the order of x, and a gap where a series has no row for an x.
fn gathered(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    data: &Data,
    (x, by): (&Located<String>, &Located<String>),
    (series, by_value): (Vec<Asked>, Vec<ByValue>),
    most: usize,
) -> Option<(Data, Vec<Asked>)> {
    let (first, rest) = series.split_first()?;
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

/// The microseconds of a second and of a day.
pub(crate) const SECOND: i64 = 1_000_000;
pub(crate) const DAY: i64 = 86_400 * SECOND;

/// A date or a time as one cell writes it.
#[derive(Clone, Copy)]
pub(crate) struct Stamp {
    pub(crate) form: TimeForm,
    /// In the unit of the form.
    pub(crate) point: i64,
    /// From UTC, in minutes.
    pub(crate) offset: Option<i16>,
    /// Written finer than a microsecond, so `point` is not all of it.
    pub(crate) finer: bool,
}

fn digits(s: &str, n: usize) -> Option<i64> {
    (s.len() == n && s.bytes().all(|b| b.is_ascii_digit()))
        .then(|| s.parse::<i64>().ok())
        .flatten()
}

/// `Z`, `+02`, `+0200` or `+02:00`, in minutes.
fn offset_of(text: &str) -> Option<i16> {
    if text == "Z" || text == "z" {
        return Some(0);
    }
    let (sign, rest) = match (text.strip_prefix('+'), text.strip_prefix('-')) {
        (Some(rest), _) => (1, rest),
        (_, Some(rest)) => (-1, rest),
        (None, None) => return None,
    };
    let (hours, minutes) = match rest.len() {
        2 => (rest, "00"),
        4 => rest.split_at_checked(2)?,
        5 => rest.split_once(':')?,
        _ => return None,
    };
    let hours = digits(hours, 2).filter(|h| *h < 24)?;
    let minutes = digits(minutes, 2).filter(|m| *m < 60)?;
    let all = hours.saturating_mul(60).saturating_add(minutes);
    i16::try_from(all.saturating_mul(sign)).ok()
}

/// `14:00`, `14:00:30` or `14:00:30.25`, as microseconds of the day, and whether digits past
/// the sixth of a second say more.
fn clock(text: &str) -> Option<(i64, bool)> {
    let mut parts = text.split(':');
    let hour = digits(parts.next()?, 2).filter(|h| *h < 24)?;
    let minute = digits(parts.next()?, 2).filter(|m| *m < 60)?;
    let (second, fraction) = match parts.next() {
        Some(last) => match last.split_once('.') {
            Some((second, fraction)) if !fraction.is_empty() => (second, fraction),
            Some(_) => return None,
            None => (last, ""),
        },
        None => ("00", ""),
    };
    let second = digits(second, 2).filter(|s| *s < 60)?;
    if parts.next().is_some() || !fraction.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let held = fraction.get(..6).unwrap_or(fraction);
    let finer = fraction.bytes().skip(6).any(|b| b != b'0');
    let micro = format!("{held:0<6}").parse::<i64>().ok()?;
    let seconds = hour
        .saturating_mul(3600)
        .saturating_add(minute.saturating_mul(60))
        .saturating_add(second);
    Some((seconds.saturating_mul(SECOND).saturating_add(micro), finer))
}

/// A date or time of ISO 8601, a space allowed for its `T`.
pub(crate) fn date(text: &str) -> Option<Stamp> {
    let (day, time) = match text.split_once(['T', ' ']) {
        Some((day, time)) => (day, Some(time)),
        None => (text, None),
    };
    let stamp = |form, point| Stamp {
        form,
        point,
        offset: None,
        finer: false,
    };
    let mut parts = day.split('-');
    let year = digits(parts.next()?, 4)?;
    let month = parts.next();
    let number = parts.next();
    if parts.next().is_some() {
        return None;
    }
    let Some(month) = month else {
        return (time.is_none() && (1000..3000).contains(&year))
            .then(|| stamp(TimeForm::Year, year));
    };
    let month = digits(month, 2).filter(|m| (1..=12).contains(m))?;
    let Some(number) = number else {
        let months = year
            .saturating_mul(12)
            .saturating_add(month)
            .saturating_sub(1);
        return time.is_none().then(|| stamp(TimeForm::Month, months));
    };
    let number = digits(number, 2).filter(|d| (1..=31).contains(d))?;
    let days = days_from_civil(year, month, number);
    // The 30th of February is no date.
    if civil_from_days(days) != (year, month, number) {
        return None;
    }
    let Some(time) = time else {
        return Some(stamp(TimeForm::Day, days));
    };
    // `+02:00` and `Z` may stand after a space, and UTC and GMT always do.
    let zone = time
        .strip_suffix(" UTC")
        .or_else(|| time.strip_suffix(" GMT"));
    let (time, offset) = match (zone, time.find(['Z', 'z', '+', '-'])) {
        (Some(time), _) => (time, Some(0)),
        (None, Some(at)) => {
            let (time, offset) = time.split_at_checked(at)?;
            let time = time.strip_suffix(' ').unwrap_or(time);
            (time, Some(offset_of(offset)?))
        }
        (None, None) => (time, None),
    };
    let (of_day, finer) = clock(time)?;
    Some(Stamp {
        form: TimeForm::Clock,
        point: days.saturating_mul(DAY).saturating_add(of_day),
        offset,
        finer,
    })
}

/// What to say of a cell that was meant for a date and is written as none is read.
pub(crate) fn why_no_date(text: &str) -> Option<&'static str> {
    let day = text.split([' ', 'T']).next().unwrap_or_default();
    let mut parts = day.split('/');
    let number = |p: &str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
    if parts.clone().count() == 3 && parts.all(number) {
        return Some(
            "is written with slashes, so the order of day and month cannot be known: write it as \
             2026-03-04",
        );
    }
    let (before, zone) = text.rsplit_once(' ')?;
    let named = (2..=5).contains(&zone.len()) && zone.bytes().all(|b| b.is_ascii_alphabetic());
    (named && date(before).is_some_and(|s| s.form == TimeForm::Clock)).then_some(
        "names a time zone, and only UTC and GMT are read, since a name such as CST means more \
         than one: write the offset, such as +02:00, or export in UTC",
    )
}

/// Where a `x` the author writes stands on an axis of times: of the column's form, no finer than
/// it is held, and with the column's offset or none.
fn on_the_axis(text: &str, form: TimeForm, offset: Option<i16>, unix: Option<Unix>) -> Option<i64> {
    // On a column of Unix time, a number is one as the column counts it.
    if let Some(unix) = unix
        && let Ok(n) = Number::parse(text)
    {
        return unix.micros(n).ok();
    }
    date(text)
        .filter(|s| s.form == form && !s.finer)
        .filter(|s| s.offset.is_none() || s.offset == offset)
        .map(|s| s.point)
}

/// Why a time of one row cannot stand with those before it.
fn mixed(data: &Data, column: &str, first: (usize, &str), now: (usize, &str)) -> String {
    format!(
        "Rows {} and {} of column {} in {} give different UTC offsets: {} and {}. The chart \
         shows the clock time as written, so every row has the same offset or none. Export the \
         times in UTC.",
        data.row_number(first.0),
        data.row_number(now.0),
        quote(column),
        data.place,
        quote(first.1),
        quote(now.1)
    )
}

/// The x of a column of Unix time, drawn as UTC.
fn unix_times(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    data: &Data,
    named: &Located<String>,
    (cells, rising): (&[Option<String>], bool),
    unix: Unix,
) -> Option<XColumn> {
    let mut at: Vec<i64> = Vec::with_capacity(cells.len());
    for (row, cell) in cells.iter().enumerate() {
        let text = cell.as_deref().map(str::trim).unwrap_or_default();
        let found = match cell {
            None => Err("is empty, and every row needs an x"),
            Some(_) => data.number(text).and_then(|n| unix.micros(n)),
        };
        let why = match found {
            Ok(micro) if !rising || at.last().is_none_or(|last| *last < micro) => {
                at.push(micro);
                continue;
            }
            Ok(_) => "does not come after the row before it: sort the rows by this column",
            Err(why) => why,
        };
        bad_cell(sink, table, data, named, row, text, why);
        return None;
    }
    if at.is_empty() {
        no_rows(sink, table, data, named);
        return None;
    }
    Some(XColumn::Times {
        form: TimeForm::Clock,
        offset: Some(0),
        at,
    })
}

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

fn x_values(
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

/// What an `[[allow]]` of a chart figure may name: the figure's title, the chart, one of its
/// labels as a report names it, or one of its lines (`c.y` for the gridlines and axes,
/// `c.series[0]`, `c.line[0]`, `c.band[0]`, `c.mark[0]`).
pub(crate) fn named_in_a_chart(text: &str, chart: &Name) -> Option<ItemRef> {
    if text == "figure.title" {
        return Some(ItemRef::Figure);
    }
    let rest = text.strip_prefix(chart.as_str())?;
    if rest.is_empty() {
        return Some(ItemRef::Box(chart.clone()));
    }
    let rest = rest.strip_prefix('.')?;
    let part = match rest {
        "subtitle" => ChartPart::Subtitle,
        "y" => ChartPart::Drawn(Drawn::Grid),
        "x.title" => ChartPart::XTitle,
        "y.title" => ChartPart::YTitle,
        _ => {
            let (kind, rest) = rest.split_once('[')?;
            let (first, rest) = rest.split_once(']')?;
            let n = index(first)?;
            match (kind, rest) {
                ("x", "") => ChartPart::XTick(n),
                ("x", ".period") => ChartPart::XPeriod(n),
                ("x", ".total") => ChartPart::Total(n),
                ("y", "") => ChartPart::YTick(n),
                ("series", "") => ChartPart::Drawn(Drawn::Series(n)),
                ("series", ".label") => ChartPart::SeriesName(n),
                ("series", ".value") => ChartPart::SeriesValue(n),
                ("series", rest) => {
                    let row = rest.strip_prefix(".value[")?.strip_suffix(']')?;
                    ChartPart::Value(n, index(row)?)
                }
                ("line", "") => ChartPart::Drawn(Drawn::Line(n)),
                ("line", ".label") => ChartPart::Line(n),
                ("band", "") => ChartPart::Drawn(Drawn::Band(n)),
                ("band", ".label") => ChartPart::Band(n),
                ("mark", "") => ChartPart::Drawn(Drawn::Mark(n)),
                ("mark", ".label") => ChartPart::Mark(n),
                ("mark", ".note") => ChartPart::MarkNote(n),
                ("cell", "") => ChartPart::Cell(n),
                ("cell", ".value") => ChartPart::CellValue(n),
                ("key", ".swatch") => ChartPart::KeySwatch(n),
                ("key", ".label") => ChartPart::KeyLabel(n),
                _ => return None,
            }
        }
    };
    Some(ItemRef::Chart(chart.clone(), part))
}

/// An index as it is written: digits, no sign and no leading zero.
fn index(text: &str) -> Option<usize> {
    let n = text.parse::<usize>().ok()?;
    (n.to_string() == text).then_some(n)
}
