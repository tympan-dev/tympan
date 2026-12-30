//! The rewrites that might answer what reading refused.

use std::collections::BTreeSet;
use toml::Spanned;

use toml::de::{DeTable, DeValue};
use tympan_model::chart::NoData;
use tympan_model::diag::Code;
use tympan_model::figure::EdgeDecl;
use tympan_model::id::{Name, edge_ids};
use tympan_model::pack::NoPacks;

use super::colors::blank;
use super::{count, figure, is_standalone_chart};
use crate::foreign::Place;
use crate::inside::Repair;
use crate::read::{Table, entries, span_of};
use crate::refs::{self, Tables};
use crate::sequence;
use crate::sink::Sink;
use crate::{MAX_ITEMS, edges};

/// The rewrites a sequence or a figure of boxes might take.
pub(crate) fn repairs(
    sink: Sink,
    source: &str,
    root: &Spanned<DeTable<'_>>,
    file: &str,
) -> Vec<Repair> {
    let top = entries(root.get_ref());
    let section = |key: &str| top.iter().find(|(k, _, _)| *k == key).map(|(_, _, n)| *n);
    if let Some(node) = section("sequence") {
        return blank(source, file).map_or_else(Vec::new, |parts| {
            sequence::read(sink, parts, source, root, node).0.repairs
        });
    }
    let mut repairs = Vec::new();
    let mut sink = sink;
    let boxes = section("box").and_then(|node| node.value.as_table());
    if is_standalone_chart(&top) {
        return repairs;
    }
    if let Some(table) = section("figure").and_then(|node| node.value.as_table()) {
        Place::Figure.repairs(&mut repairs, source, "figure", table);
    }
    let mut read = Vec::new();
    for (id, _, node) in boxes.map(entries).unwrap_or_default() {
        let table = node.value.as_table().and_then(|t| {
            Place::Box.repairs(&mut repairs, source, &format!("box.{id}"), t);
            t.get("table")
        });
        let table = table
            .filter(|t| t.get_ref().as_str().is_some())
            .map(|table| crate::rows::read(&mut sink, &mut repairs, source, span_of(table), id));
        read.extend(Name::new(id).map(|name| (name, table)));
    }
    let tables: Tables<'_> = read
        .iter()
        .map(|(n, table)| (n, (table.as_ref(), None)))
        .collect();
    let mut edges = Vec::new();
    let mut via_budget = MAX_ITEMS;
    let mut edge_budget = MAX_ITEMS;
    for (n, table, span) in section("edge")
        .map(|node| super::tables(&mut sink, "edge", node))
        .unwrap_or_default()
    {
        let path = format!("edge[{n}]");
        let id = table
            .iter()
            .find(|(k, _)| k.get_ref() == "id")
            .and_then(|(_, v)| v.get_ref().as_str())
            .and_then(Name::new);
        let item = id.map_or_else(|| path.clone(), |id| id.to_string());
        Place::Edge.repairs(&mut repairs, source, &path, table);
        edges::label_repair(&mut repairs, source, &path, &item, table, span);
        let table = Table::new(table, path, Some(item), span);
        for edge in edges::edge(
            &mut sink,
            &table,
            &BTreeSet::new(),
            &mut via_budget,
            &mut edge_budget,
        ) {
            edges.push((n, edge));
        }
    }
    let written = edges.len();
    let stated = tables
        .iter()
        .filter_map(|(name, (table, _))| Some(refs::stated(name, (*table)?)));
    edges.extend(stated.flatten().map(|edge| (0, edge)));
    let edges: Vec<(usize, &EdgeDecl)> = edges.iter().map(|(n, edge)| (*n, edge)).collect();
    refs::check(&mut sink, &mut repairs, source, &tables, &edges);
    let ids = edge_ids(edges.iter().map(|&(_, edge)| edge));
    let (numbers, read): (Vec<usize>, Vec<&EdgeDecl>) = edges.iter().take(written).copied().unzip();
    let by_number = edges::by_number(count(section("edge").as_ref()), &numbers, &read, &ids);
    let allows = section("allow").map(|node| super::tables(&mut sink, "allow", node));
    for (n, table, _) in allows.unwrap_or_default() {
        by_position(&mut repairs, &by_number, n, table);
    }
    // What `reveal` asks of one another is known of the whole figure only.
    if source.contains("reveal") {
        let sink = Sink::new(file, source);
        drop(figure(
            sink,
            source,
            root,
            file,
            &NoData,
            &NoPacks,
            &mut repairs,
        ));
    }
    repairs
}

/// The rewrites of the items of `allow[n]` that name an edge by its place.
fn by_position(
    repairs: &mut Vec<Repair>,
    by_number: &[Option<String>],
    n: usize,
    table: &DeTable<'_>,
) {
    let items = entries(table)
        .into_iter()
        .find(|(key, _, _)| *key == "items");
    let Some(DeValue::Array(items)) = items.map(|(_, _, node)| node.value) else {
        return;
    };
    for (i, item) in items.iter().enumerate() {
        let DeValue::String(text) = item.get_ref() else {
            continue;
        };
        let Some((place, part)) = edges::by_position(text) else {
            continue;
        };
        let Some(id) = by_number.get(place).and_then(Option::as_ref) else {
            continue;
        };
        let id = format!("{id}{part}");
        let path = format!("allow[{n}].items[{i}]");
        let written = id.replace('\\', "\\\\").replace('"', "\\\"");
        repairs.push(Repair {
            keys: Vec::new(),
            code: Code::S029,
            title: format!("Set {path} from \"{text}\" to \"{id}\""),
            edits: vec![(span_of(item), format!("\"{written}\""))],
            id,
            path,
        });
    }
}
