//! What the file declares: its packs, its boxes and the charts that are boxes.

use std::collections::BTreeSet;

use toml::de::DeTable;
use tympan_model::chart::{Chart, DataFiles};
use tympan_model::diag::Code;
use tympan_model::figure::{BoxDecl, FigureParts};
use tympan_model::id::Name;
use tympan_model::pack::Pack;
use tympan_model::span::{Located, Span};

use super::{Input, Places, Top};
use crate::boxes::{self, Grids};
use crate::pack;
use crate::read::{Node, Table, bad_name, entries, kind};
use crate::sink::{Sink, quote};

/// Resolves the local and imported packs (`[preset.*]`, `[component.*]`, `[shape.*]`,
/// `[figure].imports`).
pub(super) fn packs(
    sink: &mut Sink,
    input: &Input<'_, '_>,
    top: &Top<'_, '_>,
    parts: &mut FigureParts,
) -> Pack {
    let mut active_pack = pack::parse_pack_table(sink, input.root.get_ref(), input.file);
    if let Some(fig_tbl) = top.section("figure").and_then(|n| n.value.as_table()) {
        let fig_table = Table::new(fig_tbl, "figure".to_owned(), None, Span::default());
        parts.imports.specs = boxes::imports(sink, &fig_table);
    }
    if !parts.imports.specs.is_empty() {
        let imported = pack::load_imports(sink, &parts.imports.specs, input.packs);
        parts.imports.digest = imported.digest;
        for (k, v) in imported.shapes {
            active_pack.shapes.entry(k).or_insert(v);
        }
        for (k, v) in imported.presets {
            active_pack.presets.entry(k).or_insert(v);
        }
        for (k, v) in imported.components {
            active_pack.components.entry(k).or_insert(v);
        }
    }
    parts.imports.shapes = active_pack.shapes.clone();
    active_pack
}

/// The `[box.<id>]` tables, read as far as their ids.
pub(super) struct Boxes<'a, 'i> {
    /// Those with a usable id and a table, still to be read.
    pub(super) boxes: Vec<(Name, &'a DeTable<'i>, Span)>,
    /// Every usable id, also of a box that is not a table.
    pub(super) names: BTreeSet<Name>,
    /// Whether a grid may be among what could not be read.
    pub(super) hidden: bool,
    /// Whether the boxes as a whole could not be read.
    pub(super) none: bool,
}

pub(super) fn boxes<'a, 'i>(
    sink: &mut Sink,
    node: Option<Node<'a, 'i>>,
    bad: &mut BTreeSet<String>,
    parts: &mut FigureParts,
) -> Boxes<'a, 'i> {
    let mut hidden = false;
    let mut none = false;
    let mut declared = Vec::new();
    if let Some(node) = node {
        if let Some(table) = node.value.as_table() {
            declared = entries(table);
        } else {
            sink.error(Code::S004, None, Some("box"), node.span, || {
                format!(
                    "box must be a table of [box.<id>] tables, not {}.",
                    kind(node.value)
                )
            });
            hidden = true;
            none = true;
        }
    }
    let mut boxes = Vec::new();
    let mut box_names = BTreeSet::new();
    for (key, span, node) in declared {
        let path = format!("box.{key}");
        let name = Name::new(key);
        if name.is_none() {
            sink.error(Code::S005, Some(key), Some(&path), span, || {
                bad_name(&path, key)
            });
            bad.insert(key.to_owned());
        }
        let inner = node.value.as_table();
        if inner.is_none() {
            sink.error(Code::S004, Some(key), Some(&path), node.span, || {
                format!("{path} must be a table, not {}.", kind(node.value))
            });
        }
        match (name, inner) {
            (Some(name), Some(inner)) => {
                box_names.insert(name.clone());
                boxes.push((name, inner, node.span));
            }
            // Kept, so that nothing that names it is reported too.
            (Some(name), None) => {
                box_names.insert(name.clone());
                let label = Located::new(String::new(), node.span, path.clone());
                let decl =
                    tympan_model::figure::BoxDecl::new(Located::new(name, node.span, path), label);
                parts.boxes.push(decl);
            }
            (None, inner) => {
                hidden |= inner.is_some_and(|t| t.iter().any(|(k, _)| k.get_ref() == "areas"))
            }
        }
    }
    Boxes {
        boxes,
        names: box_names,
        hidden,
        none,
    }
}

/// The embedded `[chart.<id>]` tables.
pub(super) struct Charts {
    /// Those that were read, in the order of the source.
    pub(super) embedded: Vec<Chart>,
    /// The id of every chart box, also of one that was not read.
    pub(super) names: Vec<Name>,
}

/// Each embedded `[chart.<id>]` becomes a chart box in the grid.
pub(super) fn charts(
    sink: &mut Sink,
    node: Option<Node<'_, '_>>,
    box_names: &BTreeSet<Name>,
    bad: &mut BTreeSet<String>,
    data: &dyn DataFiles,
    parts: &mut FigureParts,
) -> Charts {
    let mut embedded_charts: Vec<Chart> = Vec::new();
    let mut chart_names: Vec<Name> = Vec::new();
    if let Some(node) = node {
        let tables = crate::chart::each_chart(sink, node.value, node.span, bad);
        for (table, named) in tables {
            let id = named.value.clone();
            if box_names.contains(&id) {
                sink.error(
                    Code::S006,
                    Some(id.as_str()),
                    Some(&named.path),
                    named.span,
                    || {
                        format!(
                            "The id {} of {} is already the id of a box; ids are shared between \
                             boxes, charts and edges.",
                            quote(id.as_str()),
                            named.path
                        )
                    },
                );
                continue;
            }
            chart_names.push(id.clone());
            // Register a chart box so `areas` and edges naming it do not trigger S009/S012.
            let mut decl = BoxDecl::new(
                named.clone(),
                Located::new(String::new(), named.span, named.path.clone()),
            );
            decl.is_chart = true;
            parts.boxes.push(decl);

            if crate::timeline::is_one(&table) {
                let at = table.get("kind").map_or(named.span, |f| f.node.span);
                let path = table
                    .get("kind")
                    .map_or_else(|| named.path.clone(), |f| f.path);
                sink.error(Code::S003, Some(id.as_str()), Some(&path), at, || {
                    format!(
                        "{}: a timeline cannot be placed inside a diagram or beside other charts: \
                         a timeline's bars have their own clearance. Put it in a figure of its \
                         own.",
                        named.path
                    )
                });
                continue;
            }
            if let Some(chart) = crate::chart::chart(sink, &table, named, data) {
                embedded_charts.push(chart);
            }
        }
    }
    embedded_charts.sort_by_key(|c| c.name.span);
    Charts {
        embedded: embedded_charts,
        names: chart_names,
    }
}

/// Reads each `[box.<id>]` table and places what is in its picture. True when a picture cannot
/// be read.
pub(super) fn bodies(
    sink: &mut Sink,
    grids: &mut Grids<'_>,
    boxes: Vec<(Name, &DeTable<'_>, Span)>,
    active_pack: &Pack,
    places: &mut Places,
    parts: &mut FigureParts,
) -> bool {
    let mut hidden = false;
    for (name, inner, span) in boxes {
        let path = format!("box.{name}");
        let table = Table::new(inner, path, Some(name.as_str().to_owned()), span);
        let (decl, picture) = boxes::declared(
            sink,
            grids,
            &table,
            name,
            &active_pack.presets,
            &active_pack.shapes,
        );
        if let Some(picture) = picture {
            hidden |= picture.unreadable();
            places.add(Some(&decl.name.value), &picture);
        }
        parts.boxes.push(decl);
    }
    hidden
}

/// If `key` appears in `figure.areas` and no `[box.key]` was declared, adds a placeable legend
/// card box (`is_key = true`) so `key` lays out inside that grid cell (#426).
pub(super) fn key_card(box_names: &BTreeSet<Name>, places: &Places, parts: &mut FigureParts) {
    if let Some(key_name) = Name::new("key")
        && places.of.contains_key(&key_name)
        && !box_names.contains(&key_name)
    {
        let key_span = places
            .of
            .get(&key_name)
            .and_then(|v| v.first())
            .map_or(Span::default(), |(_, s)| *s);
        let mut decl = BoxDecl::new(
            Located::new(key_name, key_span, "key".to_owned()),
            Located::new(String::new(), key_span, "key".to_owned()),
        );
        decl.is_key = true;
        parts.decor.key_card.in_grid = true;
        parts.boxes.push(decl);
    }
}
