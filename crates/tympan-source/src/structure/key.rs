//! The `[key]` of the figure and the exceptions `[[allow]]` states.

use std::collections::BTreeMap;

use toml::de::DeValue;
use tympan_model::chart::Kind;
use tympan_model::diag::Code;
use tympan_model::figure::{
    AllowDecl, BoxRole, EdgeDecl, FigureParts, KeyDecl, Target, WarningAllow,
};
use tympan_model::id::edge_ids;
use tympan_model::near;
use tympan_model::outline::BoxShape;
use tympan_model::span::{Located, Span};

use super::declare::Charts;
use super::tables;
use crate::boxes;
use crate::edges;
use crate::read::{Field, Node, Table};
use crate::sink::Sink;

/// Both the legacy `[[key]]` array of tables and the `[key]` card table (#426).
pub(super) fn read(sink: &mut Sink, node: Node<'_, '_>, parts: &mut FigureParts) {
    if let Some(card_tbl) = node.value.as_table() {
        let kt = Table::new(
            card_tbl,
            "key".to_owned(),
            Some("key".to_owned()),
            node.span,
        );
        card(sink, &kt, parts);
        return;
    }
    for (n, table, span) in tables(sink, "key", node) {
        let path = format!("key[{n}]");
        let table = Table::new(table, path.clone(), Some(path), span);
        if let Some(entry) = key_entry(sink, &table, span) {
            parts.key.push(entry);
        }
    }
}

/// The `[key]` card: its heading, its look and its entries.
fn card(sink: &mut Sink, kt: &Table<'_, '_>, parts: &mut FigureParts) {
    kt.known_keys(
        sink,
        &["title", "surface", "columns", "entries", "entry"],
        |_, _| None,
    );
    parts.key_card.title = kt.string(sink, "title");
    parts.key_card.surface = boxes::surface_word(sink, kt, "surface");
    if let Some(cf) = kt.get("columns") {
        columns(sink, kt, cf, parts);
    }
    for key_list in ["entries", "entry"] {
        if let Some(ef) = kt.get(key_list)
            && let Some(arr) = kt.array(sink, &ef, "an array of key entry tables")
        {
            listed(sink, kt, key_list, &arr, parts);
        }
    }
}

fn columns(sink: &mut Sink, kt: &Table<'_, '_>, cf: Field<'_, '_>, parts: &mut FigureParts) {
    let DeValue::Integer(n) = cf.node.value else {
        kt.wrong_type(sink, &cf, "an integer from 1 to 4");
        return;
    };
    match n.as_str().parse::<usize>() {
        Ok(c) if (1..=4).contains(&c) => {
            parts.key_card.columns = Some(Located::new(c, cf.node.span, cf.path));
        }
        _ => kt.error(sink, Code::S013, &cf, || {
            "key.columns must be an integer from 1 to 4.".to_owned()
        }),
    }
}

/// The entries of `key.entries` or `key.entry`.
fn listed(
    sink: &mut Sink,
    kt: &Table<'_, '_>,
    key_list: &str,
    arr: &[Field<'_, '_>],
    parts: &mut FigureParts,
) {
    for (n, el) in arr.iter().enumerate() {
        let Some(etbl) = el.node.value.as_table() else {
            kt.wrong_type(sink, el, "a key entry table");
            continue;
        };
        let path = format!("key.{key_list}[{n}]");
        let tbl = Table::new(etbl, path.clone(), Some(path), el.node.span);
        if let Some(entry) = key_entry(sink, &tbl, el.node.span) {
            parts.key.push(entry);
        }
    }
}

/// One `[[key]]` or `[key].entries[n]` table.
fn key_entry(sink: &mut Sink, table: &Table<'_, '_>, span: Span) -> Option<KeyDecl> {
    table.known_keys(
        sink,
        &[
            "label", "color", "style", "border", "shape", "role", "surface",
        ],
        |_, _| None,
    );
    let label = table
        .require(sink, "label", "what this key entry stands for")
        .and_then(|field| {
            let text = table.text(sink, &field)?;
            if text.trim().is_empty() {
                table.error(sink, Code::S013, &field, || {
                    format!("{} must not be empty.", field.path)
                });
                return None;
            }
            Some(Located::new(text.to_owned(), field.node.span, field.path))
        });
    let color = table.color(sink);
    let style = table.optional_name(sink, "style");
    let border = table.optional_name(sink, "border");
    let shape = table.optional_name(sink, "shape").and_then(|name| {
        let field = table.get("shape")?;
        let value = name.value.as_str();
        match BoxShape::from_name(value) {
            None => {
                let names: Vec<&str> = BoxShape::names()
                    .filter(|&n| n != BoxShape::Text.name())
                    .collect();
                table.error(sink, Code::S013, &field, || {
                    let meant = BoxShape::meant_by(value)
                        .filter(|&s| s != BoxShape::Text)
                        .map_or_else(
                            || near::ending(value, names.iter().copied()),
                            |shape| near::its(value, shape.name()),
                        );
                    format!(
                        "`{value}` is not a key shape: write {}{meant}",
                        names.join(", ")
                    )
                });
                None
            }
            Some(BoxShape::Text) => {
                table.error(sink, Code::S013, &field, || {
                    "`shape = \"text\"` is only words and cannot be a key swatch.".to_owned()
                });
                None
            }
            Some(shape) => Some(Located::new(shape, name.span, name.path)),
        }
    });
    let role = table.get("role").and_then(|field| {
        let words = [("primary", BoxRole::Primary), ("quiet", BoxRole::Quiet)];
        let v = table.word(sink, &field, &words)?;
        Some(Located::new(v, field.node.span, field.path))
    });
    let surface = boxes::surface_word(sink, table, "surface");
    let stated = ["color", "style", "border", "shape", "role", "surface"]
        .into_iter()
        .any(|k| table.get(k).is_some());
    if !stated {
        sink.error(
            Code::S013,
            Some(&table.path),
            Some(&table.path),
            span,
            || {
                format!(
                    "{} needs at least one of `color`, `style`, `border` or `shape`.",
                    table.path
                )
            },
        );
        return None;
    }
    if style.is_some() {
        for conflict in ["border", "shape"] {
            if let Some(field) = table.get(conflict) {
                table.error(sink, Code::S013, &field, || {
                    format!(
                        "`{conflict}` does not go with `style` in {}: `style` draws a line \
                         sample.",
                        table.path
                    )
                });
                return None;
            }
        }
    }
    let label = label?;
    // A [[key]] table's span is only its header; extend it through its last key so removing the
    // table takes the whole block cleanly.
    let end = [
        Some(label.span),
        color.as_ref().map(|v| v.span),
        style.as_ref().map(|v| v.span),
        border.as_ref().map(|v| v.span),
        shape.as_ref().map(|v| v.span),
    ]
    .into_iter()
    .flatten()
    .map(Span::end)
    .max()
    .unwrap_or_else(|| span.end());
    let whole = Span::new(span.start(), span.end().max(end));
    Some(KeyDecl {
        span: whole,
        label,
        color,
        style,
        border,
        shape,
        role,
        surface,
    })
}

/// What the exceptions of a diagram may name.
pub(super) struct Written<'a> {
    /// The source number of each edge.
    pub(super) numbers: &'a [usize],
    /// How many of the edges were written, before those the rows state.
    pub(super) read: usize,
    pub(super) edge_tables: usize,
    pub(super) charts: &'a Charts,
}

/// The `[[allow]]` tables of a diagram.
pub(super) fn allows(
    sink: &mut Sink,
    node: Node<'_, '_>,
    written: &Written<'_>,
    parts: &mut FigureParts,
) {
    let edge_names = edge_ids(&parts.edges);
    let edges_read: Vec<&EdgeDecl> = parts.edges.iter().take(written.read).collect();
    let by_number = edges::by_number(
        written.edge_tables,
        written.numbers.get(..written.read).unwrap_or_default(),
        &edges_read,
        &edge_names,
    );
    let places_of: BTreeMap<String, usize> = edge_names
        .iter()
        .enumerate()
        .map(|(n, id)| (id.text.clone(), n))
        .collect();
    let has_scatter = written
        .charts
        .embedded
        .iter()
        .any(|c| c.kind == Kind::Scatter);
    for (n, table, span) in tables(sink, "allow", node) {
        let table = Table::new(table, format!("allow[{n}]"), None, span);
        let named =
            edges::Named::Diagram(&by_number, &places_of, &parts.boxes, &written.charts.names);
        let cannot = |code| cannot_be_accepted(code, parts.target.as_ref(), has_scatter);
        let read = edges::allow(sink, &table, n, named, &cannot);
        take(&mut parts.allows, &mut parts.warning_allows, read);
    }
}

/// Why a warning of `code` cannot be accepted in this figure: it would depend on a size given on
/// the command line, and the exception would be unused at another.
pub(super) fn cannot_be_accepted(
    code: Code,
    target: Option<&Target>,
    scatter: bool,
) -> Option<&'static str> {
    let screen = target.and_then(|t| t.screen.as_ref());
    if code == Code::W009 && !scatter {
        return Some(
            "only the points a scatter chart hides can be accepted, since points that share a \
             column of pixels depend on the width the chart is drawn at",
        );
    }
    if code == Code::W014 && screen.is_some_and(|s| s.min_px.is_some()) {
        return Some(
            "only the W014 of the figure's own page (default or stated without `min_px`) can be \
             accepted: a width given on the command line is that run's own",
        );
    }
    None
}

pub(super) fn take(
    allows: &mut Vec<AllowDecl>,
    warnings: &mut Vec<WarningAllow>,
    read: Option<edges::Allowed>,
) {
    match read {
        Some(edges::Allowed::Geometry(allow)) => allows.push(allow),
        Some(edges::Allowed::Warning(allow)) => warnings.push(allow),
        None => {}
    }
}
