//! Bands, ranges and spans: what is shaded behind or between the series.

use super::axis::{each, level_label, number};
use super::data::{Data, column};
use super::series::written;
use super::time::{Unix, on_the_axis};
use super::values::y_values;
use crate::boxes::located_point;
use crate::read::{Field, Table};
use crate::sink::{Sink, quote};
use tympan_model::chart::{Band, MAX_NESTED, Number, Ranged, Stretch, XColumn};
use tympan_model::diag::Code;
use tympan_model::id::Name;
use tympan_model::span::{Located, Span};

/// A span of x as written, before its ends are found on the axis.
pub(super) struct AskedSpan {
    ends: [Located<String>; 2],
    path: String,
    at: Span,
    label: Option<Located<String>>,
    color: Option<Located<Name>>,
}

/// A range between two columns as written, before its values are read.
pub(super) struct AskedRange {
    pub(super) low: Located<String>,
    pub(super) high: Located<String>,
    pub(super) label: Option<Located<String>>,
    pub(super) color: Option<Located<Name>>,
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
pub(super) type Bands = (Vec<Band>, Vec<AskedSpan>, Vec<AskedRange>);

pub(super) fn bands(sink: &mut Sink, table: &Table<'_, '_>) -> Option<Bands> {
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
        let color = inner.color_key(sink, "color");
        if let Some(field) = inner.get("x") {
            if inner.get("y").is_some() {
                field.error(sink, Code::S013, || {
                    format!("{}: a band spans x or y, not both.", field.path)
                });
                return None;
            }
            if let Some(moved) = inner.get("label_offset") {
                moved.error(sink, Code::S013, || {
                    format!(
                        "{}: a span of x names itself above the plot and is not moved.",
                        moved.path
                    )
                });
                return None;
            }
            let ends = field.array(sink, "[from, to]")?;
            let text = |e: &Field<'_, '_>| {
                let text = written(e.node.value)?;
                Some(Located::new(text, e.node.span, e.path.clone()))
            };
            let [from, to] = ends.as_slice() else {
                field.error(sink, Code::S013, || {
                    format!("{} must be [from, to].", field.path)
                });
                return None;
            };
            let (Some(from), Some(to)) = (text(from), text(to)) else {
                field.wrong_type(sink, "two numbers, dates or categories");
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
        let ends = field.array(sink, "[low, high]")?;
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
                moved.error(sink, Code::S013, || {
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
            field.error(sink, Code::S013, || {
                format!("{} must be [low, high].", field.path)
            });
            return None;
        };
        let low = number(sink, low);
        let high = number(sink, high);
        let (low, high) = (low?.value, high?.value);
        if low >= high {
            field.error(sink, Code::S013, || {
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
pub(super) fn placed_ranges(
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
            match overlap(data, range, other) {
                Ok(range_is_inside) => {
                    let (inner, outer) = if range_is_inside { (n, m) } else { (m, n) };
                    if let Some(list) = held.get_mut(inner) {
                        list.push(outer);
                    }
                }
                Err(wrong) => {
                    sink.error(
                        Code::S013,
                        table.id.as_deref(),
                        Some(&range.low.path),
                        range.low.span,
                        || wrong,
                    );
                    return None;
                }
            }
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

/// How two ranges that lie over one another may be drawn: one inside the other at every row, as
/// steps of one tint. Returns whether `range` is the inner one, or why they may not.
fn overlap(data: &Data, range: &Ranged, other: &Ranged) -> Result<bool, String> {
    let (a, b) = (&other.low.path, &range.low.path);
    let (out_of_a, out_of_b) = (
        outside(&range.rows, &other.rows),
        outside(&other.rows, &range.rows),
    );
    Err(match (out_of_a, out_of_b) {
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
                return Ok(out_of_a.is_none());
            }
            format!(
                "{b} and {a} lie one inside the other, as steps of one tint: give both \
                 the same `color`, that of their line."
            )
        }
    })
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
pub(super) fn placed_spans(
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
