//! `[chart.<id>]` with `kind = "timeline"` ([timelines RFC]).
//!
//! [timelines RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-25-timelines.md#source

mod axis;
mod dates;
mod items;

use self::axis::{axis, bands, inside, lines};
use self::dates::Dates;
use self::items::items;
use crate::read::Table;
use crate::sink::{Sink, quote};
use std::collections::BTreeSet;
use toml::de::DeValue;
use tympan_model::diag::Code;
use tympan_model::id::Name;
use tympan_model::span::Located;
use tympan_model::timeline::{Lane, MAX_LANES, Timeline};

/// The most reference lines or bands.
const MOST_OF_A_KIND: usize = 16;

/// The keys of a timeline.
const KEYS: [&str; 10] = [
    "kind", "subtitle", "source", "lanes", "spans", "points", "x", "lines", "bands", "size",
];

/// Whether a chart's table says it is a timeline.
pub(crate) fn is_one(table: &Table<'_, '_>) -> bool {
    table
        .get("kind")
        .is_some_and(|kind| kind.node.value.as_str() == Some("timeline"))
}

/// Reads a timeline. `None` when it cannot be read; the reasons are in the sink.
pub(crate) fn timeline(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    name: Located<Name>,
) -> Option<Timeline> {
    table.known_keys(sink, &KEYS, |key, _| {
        matches!(
            key,
            "series" | "data" | "y" | "marks" | "stack" | "panels" | "horizontal" | "names"
        )
        .then(|| ": a timeline takes none; take this out.".to_owned())
    });
    let mut dates = Dates::default();
    let subtitle = table.string(sink, "subtitle");
    let source = table.string(sink, "source");
    let size = crate::chart::size(sink, table);
    let lanes = lanes(sink, table);
    let axis = axis(sink, table, &mut dates);
    let items = items(sink, table, lanes.as_deref(), &mut dates);
    let lines = lines(sink, table, &mut dates);
    let bands = bands(sink, table, &mut dates);
    let (lanes, axis, items, lines, bands) = (lanes?, axis?, items?, lines?, bands?);
    if items.is_empty() {
        sink.error(
            Code::S004,
            table.id.as_deref(),
            Some(&table.path),
            table.span,
            || {
                format!(
                    "{} needs `spans` or `points`: what stands in its lanes.",
                    table.path
                )
            },
        );
        return None;
    }
    inside(sink, table, &axis, &items, &lines, &bands);
    Some(Timeline {
        name,
        span: table.span,
        subtitle,
        source,
        lanes,
        items,
        dated: dates.first.is_some_and(|(dated, _)| dated),
        finest: dates.finest,
        axis,
        lines,
        bands,
        size,
    })
}

/// `lanes = ["Bakers", { name = "Shop", color = "iris" }]`.
fn lanes(sink: &mut Sink, table: &Table<'_, '_>) -> Option<Vec<Lane>> {
    let field = table.require(sink, "lanes", "their names, top to bottom")?;
    let elements = field.array(sink, "an array of names or of { name, color }")?;
    if elements.is_empty() || elements.len() > MAX_LANES {
        let code = if elements.is_empty() {
            Code::S013
        } else {
            Code::S016
        };
        field.error(sink, code, || {
            format!(
                "{} has {} lanes; a timeline takes 1 to {MAX_LANES}.",
                field.path,
                elements.len()
            )
        });
        return None;
    }
    let mut seen = BTreeSet::new();
    let mut all = Vec::new();
    let mut whole = true;
    for element in elements {
        let lane = match element.node.value {
            DeValue::String(text) => Some(Lane {
                name: Located::new(text.to_string(), element.node.span, element.path.clone()),
                color: None,
            }),
            DeValue::Table(inner) => {
                let inner = Table::new(
                    inner,
                    element.path.clone(),
                    table.id.clone(),
                    element.node.span,
                );
                inner.known_keys(sink, &["name", "color"], |_, _| None);
                let color = inner.color_key(sink, "color");
                inner
                    .require(sink, "name", "the words of the lane")
                    .and_then(|_| inner.string(sink, "name"))
                    .map(|name| Lane { name, color })
            }
            DeValue::Integer(_)
            | DeValue::Float(_)
            | DeValue::Boolean(_)
            | DeValue::Datetime(_)
            | DeValue::Array(_) => {
                element.wrong_type(sink, "a name or { name, color }");
                None
            }
        };
        let Some(lane) = lane else {
            whole = false;
            continue;
        };
        let (name, at) = (&lane.name.value, &lane.name);
        let refused = if name.trim().is_empty() {
            Some((Code::S013, format!("{} is empty.", at.path)))
        } else if seen.insert(name.clone()) {
            None
        } else {
            Some((
                Code::S006,
                format!("{}: the lane {} is named twice.", at.path, quote(name)),
            ))
        };
        if let Some((code, message)) = refused {
            sink.error(code, table.id.as_deref(), Some(&at.path), at.span, || {
                message
            });
            whole = false;
        }
        all.push(lane);
    }
    whole.then_some(all)
}

/// Words of an item or a line: not empty.
fn words(sink: &mut Sink, table: &Table<'_, '_>, what: &str) -> Option<Located<String>> {
    let field = table.require(sink, "label", what)?;
    let text = field.text(sink)?;
    if text.trim().is_empty() {
        field.error(sink, Code::S013, || format!("{} is empty.", field.path));
        return None;
    }
    Some(Located::new(text.to_owned(), field.node.span, field.path))
}

/// The tables of the array under `key`, none when it is absent.
fn tables<'a, 'i>(
    sink: &mut Sink,
    table: &Table<'a, 'i>,
    key: &str,
    keys: &[&str],
) -> Option<Vec<Table<'a, 'i>>> {
    let Some(field) = table.get(key) else {
        return Some(Vec::new());
    };
    let elements = field.array(sink, "an array of tables")?;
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
