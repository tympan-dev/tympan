//! W022 (`duplicate-edge`): "Same edge twice" ([reading rules RFC]).
//!
//! Two edges with the same ends (including row references), heads, style and label; promoted at
//! once (`blocks = true`). Removing the duplicate edge is offered as a tried fix.
//!
//! [reading rules RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-reading-rules.md

use std::collections::BTreeMap;

use tympan_kernel::SUBUNITS_PER_UNIT;
use tympan_model::diag::{Code, Diagnostic, Edit, EditOp, Fix, Units};
use tympan_model::figure::{EdgeDecl, Figure};
use tympan_model::id::{ItemRef, Name};
use tympan_model::placed::Placed;
use tympan_model::span::{LineIndex, Located, Span};

use crate::fixes::edge_end;
use crate::pipeline::{canvas_of, routes};
use crate::route_facts;
use crate::taste::Tries;

/// Maximum allowed copies of an identical edge (1 copy).
const LIMIT: i32 = SUBUNITS_PER_UNIT;

/// Removes a single element at `item_span` from a comma-separated TOML array literal.
fn remove_array_item(source: &str, path: &str, item_span: Span) -> Option<Edit> {
    let before = source.get(..item_span.start())?;
    let after = source.get(item_span.end()..)?;
    let (from, to) = if let Some(prefix) = before.trim_end().strip_suffix(',') {
        (prefix.len(), item_span.end())
    } else {
        let comma = after.find(',')?;
        let rest = after.get(comma.saturating_add(1)..)?;
        let ws = rest.len().saturating_sub(rest.trim_start().len());
        (
            item_span.start(),
            item_span
                .end()
                .saturating_add(comma)
                .saturating_add(1)
                .saturating_add(ws),
        )
    };
    let span = Span::new(from, to);
    let line = LineIndex::new(source).position(item_span.start()).line;
    Some(Edit {
        path: path.to_owned(),
        op: EditOp::Remove,
        old: source
            .get(item_span.start()..item_span.end())
            .map(str::to_owned),
        value: None,
        line,
        span,
        text: String::new(),
        file: None,
    })
}

/// Removes an `[[edge]]` table, inline edge entry, or duplicate list-edge entry.
fn remove_edge_edit(source: &str, edge: &EdgeDecl, path: &str) -> Option<Edit> {
    if edge.by_row {
        return None;
    }
    if edge.list_entry().is_some() {
        let item_span = if edge.to.path.ends_with(']') {
            edge.to.span
        } else {
            edge.from.span
        };
        return remove_array_item(source, path, item_span);
    }
    if source
        .get(edge.span.start()..edge.span.end())?
        .starts_with('{')
    {
        return remove_array_item(source, path, edge.span);
    }
    let mut start = source
        .get(..edge.span.start())?
        .rfind('\n')
        .map_or(0, |at| at.saturating_add(1));
    let tail_from = edge_end(source, edge).max(edge.span.end());
    let rest = source.get(tail_from..)?;
    let end = match rest.find("\n[") {
        Some(at) => tail_from.saturating_add(at).saturating_add(1),
        None => {
            if start >= 2 && source.get(..start).is_some_and(|s| s.ends_with("\n\n")) {
                start = start.saturating_sub(1);
            }
            source.len()
        }
    };
    let span = Span::new(start, end);
    let line = LineIndex::new(source).position(edge.span.start()).line;
    Some(Edit {
        path: path.to_owned(),
        op: EditOp::Remove,
        old: source.get(span.start()..span.end()).map(str::to_owned),
        value: None,
        line,
        span,
        text: String::new(),
        file: None,
    })
}

fn non_empty(v: &Option<Located<String>>) -> Option<&str> {
    v.as_ref()
        .map(|s| s.value.as_str())
        .filter(|s| !s.is_empty())
}

/// W022: each edge that says again what an earlier edge already says.
pub(crate) fn findings(figure: &Figure, placed: &Placed, tries: &mut Tries<'_>) -> Vec<Diagnostic> {
    if figure.edges.len() < 2 {
        return Vec::new();
    }
    let route_map: BTreeMap<usize, Vec<[Units; 2]>> = routes(placed).into_iter().collect();
    #[derive(PartialEq, Eq, PartialOrd, Ord)]
    struct Key<'a> {
        from: &'a Name,
        from_row: Option<&'a str>,
        to: &'a Name,
        to_row: Option<&'a str>,
        heads: [String; 2],
        style: &'a str,
        label: Option<&'a str>,
        from_label: Option<&'a str>,
        to_label: Option<&'a str>,
    }
    let mut groups: BTreeMap<Key<'_>, Vec<usize>> = BTreeMap::new();
    for (n, edge) in figure.edges.iter().enumerate() {
        let heads = route_map.get(&n).map_or_else(
            || ["none".to_owned(), "none".to_owned()],
            |pts| route_facts::heads_of(placed, n, pts),
        );
        let key = Key {
            from: &edge.from.value,
            from_row: edge.row(false),
            to: &edge.to.value,
            to_row: edge.row(true),
            heads,
            style: edge
                .look
                .style
                .as_ref()
                .map_or("default", |s| s.value.as_str()),
            label: non_empty(&edge.labels.main),
            from_label: non_empty(&edge.labels.from),
            to_label: non_empty(&edge.labels.to),
        };
        groups.entry(key).or_default().push(n);
    }

    let mut duplicates: Vec<(usize, usize, usize)> = Vec::new();
    for members in groups.values() {
        let Some(&first) = members.first() else {
            continue;
        };
        let copies = members.len();
        for &dup in members.iter().skip(1) {
            duplicates.push((dup, first, copies));
        }
    }
    duplicates.sort_by_key(|&(dup, _, _)| dup);

    let mut found = Vec::new();
    for (n, first, copies) in duplicates {
        let Some(edge) = figure.edges.get(n) else {
            continue;
        };
        let first_id = figure.report_id(&ItemRef::Edge(first));
        let second_item = ItemRef::Edge(n);
        let second_id = figure.report_id(&second_item);
        let path = figure.edge_path(n);
        let span = if edge.list_entry().is_some() {
            if edge.to.path.ends_with(']') {
                edge.to.span
            } else {
                edge.from.span
            }
        } else {
            edge.span
        };
        let mut diagnostic = Diagnostic::new(
            Code::W022,
            format!(
                "'{second_id}' says again what '{first_id}' says: the same ends, heads, style \
                 and label."
            ),
        );
        diagnostic
            .subjects
            .push(figure.subject(Some(&second_item), &path, span));
        let copies_units = i32::try_from(copies)
            .unwrap_or(i32::MAX)
            .saturating_mul(SUBUNITS_PER_UNIT);
        diagnostic.measurements.set("copies", Units(copies_units));
        diagnostic.measurements.set("limit", Units(LIMIT));
        if let Some(edit) = remove_edge_edit(tries.source, edge, &path) {
            let edits = vec![edit];
            if let Some(after) = tries.run(&edits) {
                diagnostic.fixes.push(Fix::tried(
                    format!("Remove duplicate edge '{second_id}'"),
                    edits,
                    0,
                    Some(canvas_of(&after)),
                ));
            }
        }
        found.push(diagnostic);
    }
    found
}
