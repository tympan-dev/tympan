//! What is drawn across the lanes: the axis, its lines and its bands.

use super::dates::{Dates, when};
use super::{MOST_OF_A_KIND, tables};
use crate::boxes::located_point;
use crate::read::Table;
use crate::sink::Sink;
use tympan_model::diag::Code;
use tympan_model::timeline::{Axis, Day, Extent, Item, Period, When};

/// `x = { from, to, title }`.
pub(super) fn axis(sink: &mut Sink, table: &Table<'_, '_>, dates: &mut Dates) -> Option<Axis> {
    let Some(field) = table.get("x") else {
        return Some(Axis::default());
    };
    let Some(inner) = field.node.value.as_table() else {
        field.wrong_type(sink, "a table { from, to, title }");
        return None;
    };
    let inner = Table::new(inner, field.path, table.id.clone(), field.node.span);
    inner.known_keys(sink, &["from", "to", "title"], |_, _| None);
    let title = inner.string(sink, "title");
    let mut end = |key: &str| match inner.get(key) {
        Some(field) => when(sink, &field, dates).map(Some),
        None => Some(None),
    };
    let (from, to) = (end("from"), end("to"));
    let (from, to) = (from?, to?);
    if let (Some(from), Some(to)) = (&from, &to)
        && to.ends <= from.begins
    {
        let message = format!(
            "{}: the axis runs from {} to {}, which is no stretch of time.",
            to.written.path, from.written.value, to.written.value
        );
        sink.error(
            Code::S013,
            table.id.as_deref(),
            Some(&to.written.path),
            to.written.span,
            || message,
        );
        return None;
    }
    Some(Axis { from, to, title })
}

/// `lines = [{ x, label, color, label_offset }]`.
pub(super) fn lines(sink: &mut Sink, table: &Table<'_, '_>, dates: &mut Dates) -> Option<Vec<Day>> {
    let inner = tables(
        sink,
        table,
        "lines",
        &["x", "label", "color", "label_offset"],
    )?;
    let few = few(sink, table, "lines", inner.len());
    let all: Vec<_> = inner
        .iter()
        .map(|inner| {
            let color = inner.color_key(sink, "color");
            let label = inner.string(sink, "label");
            let offset = located_point(sink, inner, "label_offset");
            let field = inner.require(sink, "x", "its date")?;
            let x = when(sink, &field, dates)?;
            Some(Day {
                x,
                label,
                color,
                offset,
            })
        })
        .collect();
    few?;
    all.into_iter().collect()
}

/// `bands = [{ x = [from, to], label, color }]`.
pub(super) fn bands(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    dates: &mut Dates,
) -> Option<Vec<Period>> {
    let inner = tables(sink, table, "bands", &["x", "label", "color"])?;
    let few = few(sink, table, "bands", inner.len());
    let all: Vec<_> = inner
        .iter()
        .map(|inner| {
            let color = inner.color_key(sink, "color");
            let label = inner.string(sink, "label");
            let field = inner.require(sink, "x", "[from, to], the stretch it covers")?;
            let elements = field.array(sink, "[from, to]")?;
            let [from, to] = elements.as_slice() else {
                field.error(sink, Code::S013, || {
                    format!("{} must be [from, to].", field.path)
                });
                return None;
            };
            let from = when(sink, from, dates);
            let to = when(sink, to, dates);
            let (from, to) = (from?, to?);
            if to.ends <= from.begins {
                field.error(sink, Code::S013, || {
                    format!(
                        "{} runs from {} to {}, which is no stretch of time.",
                        field.path, from.written.value, to.written.value
                    )
                });
                return None;
            }
            Some(Period {
                from,
                to,
                label,
                color,
            })
        })
        .collect();
    few?;
    all.into_iter().collect()
}

/// No more than [`MOST_OF_A_KIND`] lines or bands.
fn few(sink: &mut Sink, table: &Table<'_, '_>, key: &str, count: usize) -> Option<()> {
    if count <= MOST_OF_A_KIND {
        return Some(());
    }
    let field = table.get(key)?;
    field.error(sink, Code::S013, || {
        format!(
            "{} has {count} entries; a chart takes at most {MOST_OF_A_KIND}.",
            field.path
        )
    });
    None
}

/// Nothing is cut off: what a stated axis does not hold is S013.
pub(super) fn inside(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    axis: &Axis,
    items: &[Item],
    lines: &[Day],
    bands: &[Period],
) {
    let mut check = |name: String, begins: Option<&When>, ends: Option<(&When, i128)>| {
        let before = begins
            .zip(axis.from.as_ref())
            .filter(|(one, from)| one.begins < from.begins)
            .map(|(one, from)| (one, "begins before", from, "from"));
        let past = ends
            .zip(axis.to.as_ref())
            .filter(|((_, end), to)| *end > to.ends)
            .map(|((one, _), to)| (one, "ends after", to, "to"));
        for (one, how, stated, key) in [before, past].into_iter().flatten() {
            let message = format!(
                "{name} {how} the axis: {} against x.{key} = {}. Nothing is cut off: change \
                 the date, or x.{key}.",
                one.written.value, stated.written.value
            );
            sink.error(
                Code::S013,
                table.id.as_deref(),
                Some(&one.written.path),
                one.written.span,
                || message,
            );
        }
    };
    for item in items {
        let name = format!("'{}'", item.id);
        match &item.extent {
            Extent::Span { from, to } => check(name, Some(from), Some((to, to.ends))),
            Extent::Point { at } => check(name, Some(at), Some((at, at.begins))),
        }
    }
    for line in lines {
        let x = &line.x;
        check("A line".to_owned(), Some(x), Some((x, x.begins)));
    }
    for band in bands {
        let (from, to) = (&band.from, &band.to);
        check("A band".to_owned(), Some(from), Some((to, to.ends)));
    }
}
