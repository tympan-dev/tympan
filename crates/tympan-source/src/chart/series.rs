//! Which columns are drawn, and how the data file is written.

use crate::read::{Field, Table};
use crate::sink::{Sink, quote};
use toml::de::DeValue;
use tympan_model::chart::MAX_PANELS;
use tympan_model::diag::Code;
use tympan_model::id::Name;
use tympan_model::span::Located;

pub(super) type Asked = (
    Option<Located<String>>,
    Option<Located<Name>>,
    Located<String>,
    bool,
);

/// `columns`, which only small multiples have.
pub(super) fn columns(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    panels: bool,
) -> Option<Located<usize>> {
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
        field.error(sink, Code::S013, || message);
        return None;
    }
    found.map(|n| Located::new(n, field.node.span, field.path))
}

/// How one series of data with `by` is written: the entry that names it by its value.
pub(super) struct ByValue {
    pub(super) value: Located<String>,
    pub(super) label: Option<Located<String>>,
    pub(super) color: Option<Located<Name>>,
    pub(super) end_label: Option<bool>,
}

/// The entries of `series` that name a column, and those that name a value of `by`.
pub(super) fn series(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    most: usize,
) -> Option<(Vec<Asked>, Vec<ByValue>)> {
    let field = table.require(sink, "series", "the columns to draw, in order")?;
    let elements = field.array(sink, "an array of { column = \"...\" }")?;
    let named = |e: &&Field<'_, '_>| {
        e.node
            .value
            .as_table()
            .is_some_and(|t| t.get("value").is_some())
    };
    let values = elements.iter().filter(named).count();
    let columns = elements.len().saturating_sub(values);
    if elements.is_empty() || columns > most || values > most {
        field.error(sink, Code::S013, || {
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
            element.wrong_type(sink, "a table such as { column = \"visits\" }");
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
        let color = inner.color_key(sink, "color");
        let mut end_label = None;
        if let Some(field) = inner.get("end_label") {
            match field.node.value {
                DeValue::Boolean(shown) => end_label = Some(*shown),
                DeValue::String(_)
                | DeValue::Integer(_)
                | DeValue::Float(_)
                | DeValue::Datetime(_)
                | DeValue::Array(_)
                | DeValue::Table(_) => field.wrong_type(sink, "true or false"),
            }
        }
        if let Some(field) = inner.get("value") {
            if inner.get("column").is_some() {
                field.error(sink, Code::S013, || {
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
pub(super) fn written(value: &DeValue<'_>) -> Option<String> {
    match value {
        DeValue::Integer(n) => (n.radix() == 10).then(|| n.as_str().to_owned()),
        DeValue::Float(n) => Some(n.as_str().to_owned()),
        DeValue::String(s) => Some(s.to_string()),
        DeValue::Datetime(d) => Some(d.to_string()),
        DeValue::Boolean(_) | DeValue::Array(_) | DeValue::Table(_) => None,
    }
}

/// `separator` and `decimal`, which say how a .csv file is written.
pub(super) struct Dialect {
    pub(super) separator: Option<char>,
    pub(super) comma: bool,
}

pub(super) fn dialect(sink: &mut Sink, table: &Table<'_, '_>) -> Dialect {
    let mut dialect = Dialect {
        separator: None,
        comma: false,
    };
    let mut one_of = |key: &str, all: &[(&str, char)], written: &str| {
        let field = table.get(key)?;
        let text = field.text(sink)?;
        let found = all.iter().find(|(name, _)| *name == text).map(|(_, c)| *c);
        if found.is_none() {
            let message = format!("{} = {} must be {written}.", field.path, quote(text));
            field.error(sink, Code::S013, || message);
        }
        found
    };
    let separators = [(",", ','), (";", ';'), ("\t", '\t')];
    dialect.separator = one_of("separator", &separators, "\",\", \";\" or \"\\t\" (a tab)");
    dialect.comma = one_of("decimal", &[(".", '.'), (",", ',')], "\".\" or \",\"") == Some(',');
    dialect
}
