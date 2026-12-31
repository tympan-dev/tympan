//! `kind = "waffle"`: parts of a whole as cells of a grid.

use crate::chart::size;
use crate::read::{Field, Table};
use crate::sink::Sink;
use toml::de::DeValue;
use tympan_model::chart::{
    Bars, Chart, Kind, Layout, MAX_CELLS, Overlays, ValueAxis, WafflePart, WaffleSpec, XAxis,
    XColumn,
};
use tympan_model::diag::Code;
use tympan_model::id::Name;
use tympan_model::span::Located;

/// The most named parts of a waffle chart.
const MAX_WAFFLE_PARTS: usize = 16;

/// The default rows and columns of a waffle chart.
const DEFAULT_WAFFLE_SIDE: usize = 10;

/// Reads a `[chart.<id>]` with `kind = "waffle"`.
pub(crate) fn waffle(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    named: Located<Name>,
) -> Option<Chart> {
    let keys = [
        "kind", "subtitle", "source", "rows", "columns", "parts", "size",
    ];
    table.known_keys(sink, &keys, |_, _| None);

    let subtitle = table.string(sink, "subtitle");
    let source = table.string(sink, "source");
    let size = size(sink, table);
    let rows = grid_side(sink, table, "rows", DEFAULT_WAFFLE_SIDE);
    let columns = grid_side(sink, table, "columns", DEFAULT_WAFFLE_SIDE);
    let parts = waffle_parts(sink, table);

    let (rows, columns, parts) = (rows?, columns?, parts?);
    let total = rows.value.saturating_mul(columns.value);
    if rows.value > MAX_CELLS || columns.value > MAX_CELLS || total > MAX_CELLS {
        sink.error(
            Code::S016,
            table.id.as_deref(),
            Some(&table.path),
            table.span,
            || {
                format!(
                    "{}: the waffle grid is {} rows by {} columns ({total} cells); at most \
                     {MAX_CELLS} cells are drawn.",
                    table.path, rows.value, columns.value
                )
            },
        );
        return None;
    }

    let sum: usize = parts
        .iter()
        .fold(0_usize, |acc, part| acc.saturating_add(part.count.value));
    if sum > total {
        let place = parts.last().map_or(&table.path, |p| &p.count.path);
        let span = parts.last().map_or(table.span, |p| p.count.span);
        sink.error(Code::S012, table.id.as_deref(), Some(place), span, || {
            format!(
                "{}: part counts sum to {sum}, which exceeds the {} x {} grid ({total} cells).",
                table.path, rows.value, columns.value
            )
        });
        return None;
    }

    let spec = WaffleSpec {
        rows,
        columns,
        parts,
    };

    Some(Chart {
        name: named,
        span: table.span,
        subtitle,
        source,
        kind: Kind::Waffle,
        bars: Bars::default(),
        x: XAxis {
            values: XColumn::Names(Vec::new()),
            log: false,
            column: Located::new(String::new(), table.span, table.path.clone()),
            title: None,
            unit: None,
        },
        names: None,
        y: ValueAxis::default(),
        series: Vec::new(),
        overlays: Overlays::default(),
        layout: Layout {
            size,
            ..Layout::default()
        },
        heatmap: None,
        waffle: Some(spec),
    })
}

/// Reads an optional positive grid dimension (`rows` or `columns`).
fn grid_side(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    key: &str,
    default: usize,
) -> Option<Located<usize>> {
    let Some(field) = table.get(key) else {
        return Some(Located::new(default, table.span, table.path_of(key)));
    };
    let parsed = whole_usize(&field).filter(|&n| n >= 1);
    if parsed.is_none() {
        field.error(sink, Code::S013, || {
            format!("{} must be a whole number of at least 1.", field.path)
        });
        return None;
    }
    Some(Located::new(parsed?, field.node.span, field.path))
}

/// Reads `parts = [{ label, count, color }]` of a waffle chart.
fn waffle_parts(sink: &mut Sink, table: &Table<'_, '_>) -> Option<Vec<WafflePart>> {
    let field = table.require(
        sink,
        "parts",
        "an array of { label = \"...\", count = N } entries",
    )?;
    let elements = field.array(sink, "an array of { label, count, color } tables")?;
    if elements.is_empty() || elements.len() > MAX_WAFFLE_PARTS {
        field.error(sink, Code::S013, || {
            format!(
                "{} has {} entries; a waffle chart takes 1 to {MAX_WAFFLE_PARTS} parts.",
                field.path,
                elements.len()
            )
        });
        return None;
    }
    let mut parts = Vec::with_capacity(elements.len());
    let mut whole = true;
    for element in elements {
        let Some(inner) = element.node.value.as_table() else {
            element.wrong_type(sink, "a table such as { label = \"A\", count = 40 }");
            whole = false;
            continue;
        };
        let inner = Table::new(
            inner,
            element.path.clone(),
            table.id.clone(),
            element.node.span,
        );
        inner.known_keys(sink, &["label", "count", "color"], |_, _| None);
        let label = inner
            .require(sink, "label", "the part's label")
            .and_then(|_| inner.string(sink, "label"));
        let label = match label {
            Some(l) if l.value.trim().is_empty() => {
                sink.error(
                    Code::S013,
                    table.id.as_deref(),
                    Some(&l.path),
                    l.span,
                    || format!("{} must not be empty.", l.path),
                );
                None
            }
            other => other,
        };
        let count_field = inner.require(sink, "count", "how many cells this part fills");
        let count = count_field.and_then(|f| {
            let value = whole_usize(&f);
            if value.is_none() {
                f.error(sink, Code::S013, || {
                    format!("{} must be a non-negative whole number.", f.path)
                });
            }
            value.map(|v| Located::new(v, f.node.span, f.path))
        });
        let color = inner.color_key(sink, "color");
        match (label, count) {
            (Some(label), Some(count)) => parts.push(WafflePart {
                label,
                count,
                color,
            }),
            _ => whole = false,
        }
    }
    whole.then_some(parts)
}

/// Reads a base-10 non-negative integer into `usize`.
pub(super) fn whole_usize(field: &Field<'_, '_>) -> Option<usize> {
    match field.node.value {
        DeValue::Integer(n) if n.radix() == 10 => n.as_str().parse::<usize>().ok(),
        DeValue::Integer(_)
        | DeValue::String(_)
        | DeValue::Float(_)
        | DeValue::Boolean(_)
        | DeValue::Datetime(_)
        | DeValue::Array(_)
        | DeValue::Table(_) => None,
    }
}
