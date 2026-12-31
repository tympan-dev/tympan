//! `[chart.<id>]` and its data ([charts RFC]): TOML columns or a CSV file beside the figure,
//! both read cell by cell from the written digits.
//!
//! [charts RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-charts.md#source

mod axis;
mod bands;
mod data;
mod marks;
mod rules;
mod series;
mod subjects;
mod tables;
mod time;
mod values;
mod xvalues;

use self::bands::Bands;
use self::marks::AskedMark;
use self::series::{Asked, ByValue};
use self::time::Unix;
use tympan_model::chart::{Level, ValueAxis};

use self::axis::{XKey, lines, row_names, value_axis, x_column};
pub(crate) use self::axis::{number, size};
use self::bands::{bands, placed_ranges, placed_spans};
pub(crate) use self::data::{Data, bad_cell, column, data};
use self::marks::{marks, placed_marks};
use self::series::{columns, series};
pub(crate) use self::subjects::named_in_a_chart;
pub(crate) use self::tables::{each_chart, only};
use self::time::unix_times;
pub(crate) use self::time::{DAY, date, why_no_date};
use self::values::gathered;
pub(crate) use self::values::y_values;
pub(crate) use self::xvalues::no_rows;
use self::xvalues::{categories, x_values};
use crate::read::Table;
use crate::sink::{Sink, quote};
use toml::de::DeValue;
use tympan_model::chart::{
    Bars, Chart, DataFiles, Kind, Layout, MAX_PANELS, MAX_SERIES, Overlays, Series, XAxis, XColumn,
};
use tympan_model::diag::Code;
use tympan_model::id::Name;
use tympan_model::span::Located;

/// The most reference lines, bands or marks of one chart.
const MOST_OF_A_KIND: usize = 16;

/// Reads the one `[chart.<id>]` of a figure that is a chart. `None` when it cannot be read;
/// the reasons are in the sink.
pub(crate) fn chart(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    named: Located<Name>,
    files: &dyn DataFiles,
) -> Option<Chart> {
    let kind = chart_kind(sink, table);
    match kind {
        Some(Kind::Heatmap) => return crate::cells::heatmap(sink, table, named, files),
        Some(Kind::Waffle) => return crate::cells::waffle(sink, table, named),
        Some(Kind::Line | Kind::Area | Kind::Bar | Kind::Scatter) | None => {}
    }
    known_keys(sink, table, kind);
    let stated = stated(sink, table, kind, files)?;
    plot(sink, table, named, stated)
}

fn known_keys(sink: &mut Sink, table: &Table<'_, '_>, kind: Option<Kind>) {
    let shared = [
        "kind",
        "subtitle",
        "source",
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
}

/// What the table of a chart says, read key by key and not yet put together.
struct Stated {
    kind: Option<Kind>,
    bars: Bars,
    subtitle: Option<Located<String>>,
    source: Option<Located<String>>,
    data: Option<Data>,
    /// The column that names the series of long data.
    by: Option<Located<String>>,
    names: Option<Located<String>>,
    x: XKey,
    y: ValueAxis,
    size: Option<Located<(i32, i32)>>,
    panels: bool,
    columns: Option<Located<usize>>,
    /// The series and those that name a value of `by`.
    series: Option<(Vec<Asked>, Vec<ByValue>)>,
    notes: Notes,
}

/// What is drawn besides the series, each `None` when it cannot be read.
struct Notes {
    lines: Option<Vec<Level>>,
    bands: Option<Bands>,
    marks: Option<Vec<AskedMark>>,
}

/// The most series: each panel holds one.
fn most_series(panels: bool) -> usize {
    if panels { MAX_PANELS } else { MAX_SERIES }
}

fn bar_flags(sink: &mut Sink, table: &Table<'_, '_>, kind: Option<Kind>) -> Bars {
    let mut bars = Bars::default();
    if kind == Some(Kind::Bar) {
        bars.stack = flag(sink, table, "stack").unwrap_or(bars.stack);
        bars.horizontal = flag(sink, table, "horizontal").unwrap_or(bars.horizontal);
        bars.values = flag(sink, table, "values").unwrap_or(bars.values);
    }
    if kind == Some(Kind::Area) {
        bars.stack = flag(sink, table, "stack").unwrap_or(false);
    }
    bars
}

fn stated(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    kind: Option<Kind>,
    files: &dyn DataFiles,
) -> Option<Stated> {
    let bars = bar_flags(sink, table, kind);
    let subtitle = table.string(sink, "subtitle");
    let source = table.string(sink, "source");
    let data = data(sink, table, files);
    let by = match kind {
        Some(Kind::Line) => table.string(sink, "by"),
        Some(Kind::Bar | Kind::Area | Kind::Scatter | Kind::Heatmap | Kind::Waffle) | None => None,
    };
    let names = table.string(sink, "names");
    let x = x_column(sink, table, kind);
    let y = value_axis(sink, table);
    let size = size(sink, table);
    let panels = kind == Some(Kind::Line) && flag(sink, table, "panels").unwrap_or(false);
    let columns = columns(sink, table, panels);
    let series = series(sink, table, most_series(panels));
    let first_value = series.as_ref().and_then(|(_, by_value)| by_value.first());
    if by.is_none()
        && let Some(entry) = first_value
    {
        let message = format!(
            "{}: `value` names one series of data with `by`; without it, a series is named by \
             its `column`.",
            entry.value.path
        );
        let at = &entry.value;
        sink.error(
            Code::S013,
            Some(table.id.as_deref().unwrap_or_default()),
            Some(&at.path),
            at.span,
            || message,
        );
        return None;
    }
    let notes = Notes {
        lines: lines(sink, table),
        bands: bands(sink, table),
        marks: marks(sink, table, kind),
    };
    Some(Stated {
        kind,
        bars,
        subtitle,
        source,
        data,
        by,
        names,
        x,
        y,
        size,
        panels,
        columns,
        series,
        notes,
    })
}

/// Puts what was stated together with the rows of the data.
fn plot(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    named: Located<Name>,
    stated: Stated,
) -> Option<Chart> {
    let data = stated.data?;
    let XKey {
        column: x_name,
        title: x_title,
        unit: x_unit,
        time,
        log: x_log,
    } = stated.x;
    let x_name = x_name?;
    let kind = stated.kind?;
    let (bars, panels, by) = (stated.bars, stated.panels, stated.by);
    let notes = stated.notes;
    let (data, series) = match &by {
        Some(by) => {
            let asked = stated.series?;
            let most = most_series(panels);
            let (data, series) = gathered(sink, table, &data, (&x_name, by), asked, most)?;
            (data, Some(series))
        }
        None => (data, stated.series.map(|(series, _)| series)),
    };
    let x = x_cells(sink, table, &data, &x_name, (kind, time));
    let (drawn, whole) = drawn_series(sink, table, &data, series?);
    let x = x?;
    let axis = (&x, x_unit.as_ref(), x_log.as_ref());
    if !rules::fits(sink, table, kind, axis, &drawn) {
        return None;
    }
    let names = match &stated.names {
        Some(named) => Some(row_names(column(sink, table, &data, named)?)),
        None => None,
    };
    if kind == Kind::Scatter
        && names.is_none()
        && !rules::names_unasked(sink, table, notes.marks.as_deref())
    {
        return None;
    }
    let marks = if whole {
        let rows = (&x, time, names.as_deref());
        placed_marks(sink, table, &data, rows, &drawn, notes.marks?)
    } else {
        None
    };
    let (lines, (bands, asked, ranges), marks) = (notes.lines?, notes.bands?, marks?);
    if !rules::range_alone(sink, table, ranges.first(), (kind, panels, by.is_some())) {
        return None;
    }
    let ranges = placed_ranges(sink, table, &data, ranges)?;
    let spans = placed_spans(sink, table, &data, (&x, time), asked)?;
    if kind == Kind::Area {
        if !rules::alone(
            sink,
            table,
            (&drawn, bars.stack),
            bands.first(),
            spans.first(),
        ) {
            return None;
        }
        if bars.stack && whole && !rules::piled(sink, table, &data, &drawn, marks.first()) {
            return None;
        }
    }
    whole.then(|| Chart {
        kind,
        bars,
        name: named,
        span: table.span,
        subtitle: stated.subtitle,
        source: stated.source,
        x: XAxis {
            values: x,
            log: x_log.is_some(),
            column: x_name,
            title: x_title,
            unit: x_unit,
        },
        names,
        y: stated.y,
        series: drawn,
        overlays: Overlays {
            lines,
            bands,
            spans,
            ranges,
            marks,
        },
        layout: Layout {
            panels,
            columns: stated.columns,
            size: stated.size,
        },
        heatmap: None,
        waffle: None,
    })
}

/// The x column, read as the kind of chart and the form of its values ask.
fn x_cells(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    data: &Data,
    x_name: &Located<String>,
    (kind, time): (Kind, Option<Unix>),
) -> Option<XColumn> {
    let cells = column(sink, table, data, x_name)?;
    match kind {
        Kind::Line | Kind::Area | Kind::Scatter => {
            let rising = kind != Kind::Scatter;
            match time {
                Some(unix) => unix_times(sink, table, data, x_name, (cells, rising), unix),
                None => x_values(sink, table, data, x_name, (cells, rising)),
            }
        }
        Kind::Bar => {
            if time.is_some() {
                let key = table.id.as_deref().unwrap_or_default();
                let message = format!(
                    "chart.{key}.x.time is for a line chart: a bar chart's x is categories."
                );
                sink.error(Code::S013, Some(key), Some(&table.path), table.span, || {
                    message
                });
                return None;
            }
            categories(sink, table, data, x_name, cells)
        }
        Kind::Heatmap | Kind::Waffle => None,
    }
}

/// The series whose columns could be read, and whether that is all of them.
fn drawn_series(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    data: &Data,
    series: Vec<Asked>,
) -> (Vec<Series>, bool) {
    let mut drawn = Vec::new();
    let mut whole = true;
    for (label, color, named, end_label) in series {
        let values = column(sink, table, data, &named)
            .and_then(|cells| y_values(sink, table, data, &named, cells));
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
    (drawn, whole)
}

/// `kind = "line"`, the default, `"bar"`, `"area"`, `"scatter"`, `"heatmap"` or `"waffle"`.
fn chart_kind(sink: &mut Sink, table: &Table<'_, '_>) -> Option<Kind> {
    let Some(field) = table.get("kind") else {
        return Some(Kind::Line);
    };
    match field.text(sink)? {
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
            field.error(sink, Code::S013, || message);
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
            field.wrong_type(sink, "true or false");
            None
        }
    }
}
