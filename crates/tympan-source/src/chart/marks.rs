//! Marked points: what `marks` asks and the row each one is.

use super::axis::each;
use super::data::Data;
use super::series::written;
use super::time::{Unix, on_the_axis};
use crate::boxes::located_point;
use crate::read::Table;
use crate::sink::{Sink, list, meant, quote};
use tympan_model::chart::{Kind, Mark, Number, Series, XColumn};
use tympan_model::diag::Code;
use tympan_model::geom::Point;
use tympan_model::span::Located;

/// A mark as written, before its row is found.
pub(super) struct AskedMark {
    pub(super) x: Located<String>,
    /// `x` is the name of a row.
    pub(super) named: bool,
    pub(super) series: Option<Located<String>>,
    pub(super) label: Located<String>,
    pub(super) note: Option<Located<String>>,
    pub(super) offset: Option<Located<Point>>,
}

pub(super) fn marks(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    chart: Option<Kind>,
) -> Option<Vec<AskedMark>> {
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
            name.error(sink, Code::S013, || message);
            return None;
        }
        let field = match name {
            Some(name) => name,
            None => inner.require(sink, "x", "a value of the x column, \"max\" or \"min\"")?,
        };
        let Some(text) = written(field.node.value) else {
            field.wrong_type(sink, "a number, a date, \"max\" or \"min\"");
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
pub(super) fn placed_marks(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    data: &Data,
    (x, unix, names): (&XColumn, Option<Unix>, Option<&[Option<String>]>),
    drawn: &[Series],
    asked: Vec<AskedMark>,
) -> Option<Vec<Mark>> {
    let placing = Placing {
        table,
        data,
        x,
        unix,
        names,
        drawn,
    };
    let mut all = Vec::new();
    for mark in asked {
        let series = placing.series_of(sink, &mark)?;
        let values = &drawn.get(series)?.values;
        let row = placing.row_of(sink, &mark, values)?;
        placing.named_at(sink, &mark, row)?;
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

/// The chart a mark is looked up in.
struct Placing<'a, 't, 'i> {
    table: &'a Table<'t, 'i>,
    data: &'a Data,
    x: &'a XColumn,
    unix: Option<Unix>,
    /// The name of each row, when the chart says which column holds them.
    names: Option<&'a [Option<String>]>,
    drawn: &'a [Series],
}

impl Placing<'_, '_, '_> {
    fn refuse(&self, sink: &mut Sink, code: Code, at: &Located<String>, message: String) {
        sink.error(
            code,
            self.table.id.as_deref(),
            Some(&at.path),
            at.span,
            || message,
        );
    }

    /// The series the mark names, or the only one there is.
    fn series_of(&self, sink: &mut Sink, mark: &AskedMark) -> Option<usize> {
        let columns = || list(self.drawn.iter().map(|s| s.column.value.as_str()));
        match &mark.series {
            Some(named) => {
                let found = self
                    .drawn
                    .iter()
                    .position(|s| s.column.value == named.value);
                if found.is_none() {
                    let message = format!(
                        "{} is {}; the chart draws {}.",
                        named.path,
                        quote(&named.value),
                        columns()
                    );
                    self.refuse(sink, Code::S022, named, message);
                }
                found
            }
            None if self.drawn.len() == 1 => Some(0),
            None => {
                let message = format!(
                    "{}: the chart has several series; say which with `series`, one of {}.",
                    mark.x.path,
                    columns()
                );
                self.refuse(sink, Code::S022, &mark.x, message);
                None
            }
        }
    }

    /// The row of the point the mark names: the one row that has it and a value of the series.
    fn row_of(
        &self,
        sink: &mut Sink,
        mark: &AskedMark,
        values: &[Option<Number>],
    ) -> Option<usize> {
        let held = values
            .iter()
            .enumerate()
            .filter_map(|(row, v)| Some((row, (*v)?)));
        // Every row that is asked for: more than one is no answer.
        let mut rows = Vec::new();
        let row = match mark.x.value.as_str() {
            text if mark.named => {
                rows = self.rows_named(sink, mark, text)?;
                let has = |row: usize| values.get(row).copied().flatten().is_some();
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
                rows = self.rows_at(text);
                rows.retain(|&row| values.get(row).copied().flatten().is_some());
                rows.first().copied()
            }
        };
        if let [one, two, ..] = *rows.as_slice() {
            self.ambiguous(sink, mark, (one, two));
            return None;
        }
        let Some(row) = row else {
            let message = format!(
                "{} = {}: {} has no value of that series there.",
                mark.x.path,
                quote(&mark.x.value),
                self.data.place
            );
            self.refuse(sink, Code::S021, &mark.x, message);
            return None;
        };
        Some(row)
    }

    /// The rows whose name is `text`: one at least.
    fn rows_named(&self, sink: &mut Sink, mark: &AskedMark, text: &str) -> Option<Vec<usize>> {
        let Some(names) = self.names else {
            let message = format!(
                "{}: the chart does not say which column holds the names of its rows. \
                 Give it `names`.",
                mark.x.path
            );
            self.refuse(sink, Code::S013, &mark.x, message);
            return None;
        };
        let all = names.iter().enumerate();
        let same = all.filter(|(_, name)| name.as_deref() == Some(text.trim()));
        let rows: Vec<usize> = same.map(|(row, _)| row).collect();
        if rows.is_empty() {
            let known = names.iter().flatten().map(String::as_str);
            let message = format!(
                "{} = {}: {} has no row of that name{}.",
                mark.x.path,
                quote(text),
                self.data.place,
                meant(text, known)
            );
            self.refuse(sink, Code::S021, &mark.x, message);
            return None;
        }
        Some(rows)
    }

    /// The rows where the x column says `text`.
    fn rows_at(&self, text: &str) -> Vec<usize> {
        let mut rows = Vec::new();
        match self.x {
            XColumn::Numbers(all) => {
                if let Ok(n) = Number::parse(text) {
                    rows.extend(places_of(all, &n));
                }
            }
            XColumn::Names(all) => rows.extend(all.iter().position(|v| v == text)),
            XColumn::Times { form, offset, at } => {
                if let Some(p) = on_the_axis(text, *form, *offset, self.unix) {
                    rows.extend(places_of(at, &p));
                }
            }
        }
        rows
    }

    fn ambiguous(&self, sink: &mut Sink, mark: &AskedMark, (one, two): (usize, usize)) {
        let message = format!(
            "{} = {}: rows {} and {} of {} both have it. {}",
            mark.x.path,
            quote(&mark.x.value),
            self.data.row_number(one),
            self.data.row_number(two),
            self.data.place,
            if mark.named {
                "Find the point by its `x`, or give the rows names of their own."
            } else {
                "Give the chart `names`, and find the point by its `name`."
            }
        );
        self.refuse(sink, Code::S021, &mark.x, message);
    }

    /// A text that says `{name}` needs the row to have one.
    fn named_at(&self, sink: &mut Sink, mark: &AskedMark, row: usize) -> Option<()> {
        let names = self.names;
        let texts = [Some(&mark.label), mark.note.as_ref()];
        for text in texts.into_iter().flatten() {
            let asks = names.is_some() && text.value.contains("{name}");
            let name = names.and_then(|n| n.get(row)).and_then(Option::as_deref);
            if asks && name.is_none() {
                let message = format!(
                    "{} says {{name}}, and row {} of {} has none.",
                    text.path,
                    self.data.row_number(row),
                    self.data.place
                );
                self.refuse(sink, Code::S021, text, message);
                return None;
            }
        }
        Some(())
    }
}

/// The places in a column that hold `value`.
fn places_of<T: PartialEq>(all: &[T], value: &T) -> impl Iterator<Item = usize> {
    let held = all.iter().enumerate();
    held.filter(move |(_, v)| *v == value).map(|(row, _)| row)
}
