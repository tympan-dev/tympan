//! What the parts of a chart may be together, once each has been read.

use tympan_model::chart::{Band, Stretch};
use tympan_model::chart::{Kind, MAX_POINTS, MAX_VALUES, Mark, Series, XColumn};
use tympan_model::diag::Code;
use tympan_model::span::{Located, Span};

use super::bands::AskedRange;
use super::data::{Data, bad_cell};
use super::marks::AskedMark;
use crate::read::Table;
use crate::sink::Sink;

/// The unit, the number of values and the scale go with the x the chart has.
pub(super) fn fits(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    kind: Kind,
    (x, x_unit, x_log): (&XColumn, Option<&Located<String>>, Option<&Located<()>>),
    drawn: &[Series],
) -> bool {
    let key = table.id.as_deref().unwrap_or_default();
    let (path, at) = (&table.path, table.span);
    if let Some(unit) = x_unit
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
        return false;
    }
    let points: usize = drawn
        .iter()
        .map(|s| s.values.iter().flatten().count())
        .sum();
    if kind == Kind::Scatter && points > MAX_POINTS {
        sink.error(Code::S016, Some(key), Some(path), at, || {
            format!(
                "The chart has {points} points; at most {MAX_POINTS} are drawn, since past that \
                 nearly all lie under others. Draw every n-th row, or count the rows in steps \
                 of x and draw a bar chart."
            )
        });
        return false;
    }
    if drawn.len().saturating_mul(x.len()) > MAX_VALUES {
        sink.error(Code::S016, Some(key), Some(path), at, || {
            format!(
                "The chart has {} series of {} rows; at most {MAX_VALUES} values are drawn.",
                drawn.len(),
                x.len()
            )
        });
        return false;
    }
    if let Some(scale) = x_log
        && !matches!(x, XColumn::Numbers(_))
    {
        let message = format!(
            "{} is for an x of numbers: dates and times are on a linear scale.",
            scale.path
        );
        sink.error(Code::S013, Some(key), Some(&scale.path), scale.span, || {
            message
        });
        return false;
    }
    true
}

/// In a chart without `names`, no mark may say `{name}`.
pub(super) fn names_unasked(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    marks: Option<&[AskedMark]>,
) -> bool {
    let asked = marks
        .iter()
        .copied()
        .flatten()
        .flat_map(|m| [Some(&m.label), m.note.as_ref()]);
    let Some(text) = asked.flatten().find(|t| t.value.contains("{name}")) else {
        return true;
    };
    let message = format!(
        "{} says {{name}}, and the chart does not say which column holds the names of \
         its rows. Give it `names`.",
        text.path
    );
    sink.error(
        Code::S013,
        Some(table.id.as_deref().unwrap_or_default()),
        Some(&text.path),
        text.span,
        || message,
    );
    false
}

/// A range between two columns is only drawn in a plain line chart.
pub(super) fn range_alone(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    first: Option<&AskedRange>,
    (kind, panels, by): (Kind, bool, bool),
) -> bool {
    let Some(range) = first else {
        return true;
    };
    if kind == Kind::Line && !panels && !by {
        return true;
    }
    let place = &range.low;
    let message = format!(
        "{}: a range between two columns is drawn in a line chart without `panels` or `by`.",
        place.path
    );
    sink.error(
        Code::S013,
        Some(table.id.as_deref().unwrap_or_default()),
        Some(&place.path),
        place.span,
        || message,
    );
    false
}

/// Whether the series can be piled into a stack: two rows at least, a value of zero or more in
/// each of them, and no point to mark, since the top of a layer is a sum and not its value.
pub(super) fn piled(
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
pub(super) fn alone(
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
