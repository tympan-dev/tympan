//! The keys of the axes, the size and the level lines.

use super::MOST_OF_A_KIND;
use super::data::explain;
use super::series::written;
use super::time::Unix;
use crate::boxes::located_point;
use crate::read::{Field, Least, Table};
use crate::sink::{Sink, quote};
use tympan_model::chart::{Kind, Level, Number, ValueAxis};
use tympan_model::diag::Code;
use tympan_model::span::Located;

/// What `x` says.
pub(super) struct XKey {
    pub(super) column: Option<Located<String>>,
    pub(super) title: Option<Located<String>>,
    pub(super) unit: Option<Located<String>>,
    pub(super) time: Option<Unix>,
    pub(super) log: Option<Located<()>>,
}

/// `x = "month"`, or `x = { column = "month", title = "Month" }`.
pub(super) fn x_column(sink: &mut Sink, table: &Table<'_, '_>, chart: Option<Kind>) -> XKey {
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
            && let Some(text) = field.text(sink)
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
                    field.error(sink, Code::S013, || message);
                    None
                }
            };
        }
        return x;
    }
    x.column = field
        .text(sink)
        .map(|text| Located::new(text.to_owned(), field.node.span, field.path));
    x
}

/// Where an axis says `scale = "log"`.
fn log_scale(sink: &mut Sink, axis: &Table<'_, '_>) -> Option<Located<()>> {
    let field = axis.get("scale")?;
    match field.text(sink)? {
        "log" => Some(Located::new((), field.node.span, field.path)),
        "linear" => None,
        other => {
            let message = format!(
                "{} is {}; it is \"linear\" or \"log\".",
                field.path,
                quote(other)
            );
            field.error(sink, Code::S013, || message);
            None
        }
    }
}

/// What each row is called; an empty cell is no name.
pub(super) fn row_names(cells: &[Option<String>]) -> Vec<Option<String>> {
    let name = |cell: &Option<String>| {
        let text = cell.as_deref().map(str::trim)?;
        (!text.is_empty()).then(|| text.to_owned())
    };
    cells.iter().map(name).collect()
}

pub(super) fn value_axis(sink: &mut Sink, table: &Table<'_, '_>) -> ValueAxis {
    let mut axis = ValueAxis::default();
    let Some(field) = table.get("y") else {
        return axis;
    };
    let Some(inner) = field.node.value.as_table() else {
        field.wrong_type(sink, "a table such as { from = 0, to = 100 }");
        return axis;
    };
    let inner = Table::new(inner, field.path.clone(), table.id.clone(), field.node.span);
    inner.known_keys(sink, &["title", "unit", "from", "to", "scale"], |_, _| None);
    axis.log = log_scale(sink, &inner).is_some();
    axis.title = inner.string(sink, "title");
    axis.unit = inner.string(sink, "unit");
    let mut bound = |key: &str| {
        let field = inner.get(key)?;
        number(sink, &field)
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
    let elements = field.array(sink, "[width, height]")?;
    let [width, height] = elements.as_slice() else {
        field.error(sink, Code::S013, || {
            format!("{} must be [width, height].", field.path)
        });
        return None;
    };
    let width = width.length(sink, Least::Above0);
    let height = height.length(sink, Least::Above0);
    Some(Located::new((width?, height?), field.node.span, field.path))
}

/// One number of the figure, exact.
pub(crate) fn number(sink: &mut Sink, field: &Field<'_, '_>) -> Option<Located<Number>> {
    let Some(text) = written(field.node.value) else {
        field.wrong_type(sink, "a number");
        return None;
    };
    match Number::parse(&text) {
        Ok(n) => Some(Located::new(n, field.node.span, field.path.clone())),
        Err(why) => {
            let message = format!("{} = {} {}.", field.path, quote(&text), explain(why));
            field.error(sink, Code::S021, || message);
            None
        }
    }
}

/// The tables of an array such as `lines`; empty when the key is absent.
pub(super) fn each<'a, 'i>(
    sink: &mut Sink,
    table: &Table<'a, 'i>,
    key: &str,
    keys: &[&str],
) -> Option<Vec<Table<'a, 'i>>> {
    let Some(field) = table.get(key) else {
        return Some(Vec::new());
    };
    let elements = field.array(sink, "an array of tables")?;
    if elements.len() > MOST_OF_A_KIND {
        field.error(sink, Code::S013, || {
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
                element.wrong_type(sink, "a table");
                whole = false;
            }
        }
    }
    whole.then_some(all)
}

/// The label of a line or a band: it has a y and no x.
pub(super) fn level_label(sink: &mut Sink, inner: &Table<'_, '_>) -> Option<Located<String>> {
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

pub(super) fn lines(sink: &mut Sink, table: &Table<'_, '_>) -> Option<Vec<Level>> {
    let mut all = Vec::new();
    for inner in each(
        sink,
        table,
        "lines",
        &["y", "label", "color", "label_offset"],
    )? {
        let label = level_label(sink, &inner);
        let color = inner.color_key(sink, "color");
        let field = inner.require(sink, "y", "the level on the y axis")?;
        let y = number(sink, &field)?;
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
