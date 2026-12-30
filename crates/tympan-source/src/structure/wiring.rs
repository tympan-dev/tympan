//! The edges: those written as `[[edge]]` or edge lines, and those the rows of tables state.

use std::collections::BTreeSet;

use toml::de::DeValue;
use tympan_model::diag::Code;
use tympan_model::figure::{EdgeDecl, FigureParts};
use tympan_model::id::Name;

use super::names::Declared;
use super::{Top, or_boxes, tables};
use crate::read::{Node, Table, entries, kind};
use crate::refs::{self, Tables};
use crate::sink::{Sink, quote};
use crate::{MAX_ITEMS, edges, edges_block};

/// The written edges, added to `parts`, and the source number of each: `edge[n]` keeps it even
/// when an edge is unreadable.
pub(super) fn written(
    sink: &mut Sink,
    source: &str,
    top: &Top<'_, '_>,
    bad: &BTreeSet<String>,
    parts: &mut FigureParts,
) -> Vec<usize> {
    let mut numbers = Vec::new();
    if let Some(node) = top.section("edge") {
        edge_tables(sink, node, top, bad, &mut numbers, parts);
    }
    // Also the concise span-tracked `edges = '''...'''` at root or inside `[figure]` (#425).
    let block_start = numbers.last().map_or(0, |n: &usize| n.saturating_add(1));
    let mut next = block_start;
    if let Some(node) = top.section("edges") {
        next = lines(sink, source, node, "edges", next, &mut numbers, parts);
    }
    if let Some(fig_tbl) = top.section("figure").and_then(|n| n.value.as_table())
        && let Some((_, _, enode)) = entries(fig_tbl).into_iter().find(|(k, _, _)| *k == "edges")
    {
        lines(
            sink,
            source,
            enode,
            "figure.edges",
            next,
            &mut numbers,
            parts,
        );
    }
    numbers
}

/// The `[[edge]]` tables.
fn edge_tables(
    sink: &mut Sink,
    node: Node<'_, '_>,
    top: &Top<'_, '_>,
    bad: &BTreeSet<String>,
    numbers: &mut Vec<usize>,
    parts: &mut FigureParts,
) {
    let [box_count, chart_count, _, _, allow_count] = top.counts();
    let mut via_budget = MAX_ITEMS;
    let mut edge_budget = MAX_ITEMS
        .saturating_sub(box_count)
        .saturating_sub(chart_count)
        .saturating_sub(allow_count);
    for (n, table, span) in tables(sink, "edge", node) {
        let path = format!("edge[{n}]");
        let id = table
            .iter()
            .find(|(k, _)| k.get_ref() == "id")
            .and_then(|(_, v)| v.get_ref().as_str())
            .and_then(Name::new);
        let item = id.map_or_else(|| path.clone(), |id| id.to_string());
        let table = Table::new(table, path, Some(item), span);
        for edge in edges::edge(sink, &table, bad, &mut via_budget, &mut edge_budget) {
            numbers.push(n);
            parts.edges.push(edge);
        }
    }
}

/// An `edges` string of edge lines, numbered from `next`. Returns the number after the last.
fn lines(
    sink: &mut Sink,
    source: &str,
    node: Node<'_, '_>,
    path: &str,
    mut next: usize,
    numbers: &mut Vec<usize>,
    parts: &mut FigureParts,
) -> usize {
    let DeValue::String(_) = node.value else {
        sink.error(Code::S004, None, Some(path), node.span, || {
            format!(
                "{path} must be a string of edge lines, not {}.",
                kind(node.value)
            )
        });
        return next;
    };
    for (idx, edge) in edges_block::parse_edges_block(sink, source, node.span, path, next) {
        numbers.push(idx);
        parts.edges.push(edge);
        next = idx.saturating_add(1);
    }
    next
}

/// Adds the edges the rows of tables state by `->` and checks every row an edge names. Returns
/// how many edges were written, or `None` when there are too many in all.
pub(super) fn from_rows(
    sink: &mut Sink,
    source: &str,
    numbers: &mut Vec<usize>,
    parts: &mut FigureParts,
) -> Option<usize> {
    let rows: Tables<'_> = parts
        .boxes
        .iter()
        .map(|b| {
            (
                &b.name.value,
                (b.inside.table.as_ref(), b.inside.slots.as_ref()),
            )
        })
        .collect();
    let mut stated: Vec<EdgeDecl> = parts
        .boxes
        .iter()
        .filter_map(|b| Some(refs::stated(&b.name.value, b.inside.table.as_ref()?)))
        .flatten()
        .collect();
    if parts.edges.len().saturating_add(stated.len()) > MAX_ITEMS {
        sink.whole_file(
            Code::S016,
            format!(
                "The figure has {} edges, those its rows state by `->` among them; at most \
                 {MAX_ITEMS} are accepted.",
                parts.edges.len().saturating_add(stated.len())
            ),
        );
        return None;
    }
    let read = numbers.len();
    let next = numbers.last().map_or(0, |n: &usize| n.saturating_add(1));
    numbers.extend(next..next.saturating_add(stated.len()));
    parts.edges.append(&mut stated);
    let numbered: Vec<(usize, &EdgeDecl)> = numbers.iter().copied().zip(&parts.edges).collect();
    refs::check(sink, &mut Vec::new(), source, &rows, &numbered);
    Some(read)
}

/// Checks duplicate edge ids and unknown endpoints of a figure that is not arranged yet.
pub(super) fn unarranged(
    sink: &mut Sink,
    parts: &FigureParts,
    numbers: &[usize],
    declared: Declared<'_>,
) {
    let mut seen_ids: BTreeSet<&Name> = declared.ids.iter().collect();
    for (i, edge) in parts.edges.iter().enumerate() {
        if let Some(id) = &edge.id
            && !seen_ids.insert(&id.value)
        {
            let n = numbers.get(i).copied().unwrap_or(i);
            sink.error(
                Code::S006,
                Some(id.value.as_str()),
                Some(&id.path),
                id.span,
                || {
                    format!(
                        "The id {} of edge[{n}] is already used; ids are shared between \
                             boxes and edges.",
                        quote(id.value.as_str())
                    )
                },
            );
        }
        for end in [&edge.from, &edge.to] {
            if declared.missing(&end.value) {
                sink.error(Code::S012, None, Some(&end.path), end.span, || {
                    format!(
                        "{} is {}, which is not a box{}",
                        end.path,
                        quote(end.value.as_str()),
                        or_boxes(&end.value, declared.ids)
                    )
                });
            }
        }
    }
}
