//! Lines that end at a row: the edges that rows state by `->`, and what is refused of an end
//! `box.row` once every table is known ([tables RFC, "Lines at a row"]).
//!
//! [tables RFC, "Lines at a row"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-24-tables-and-classes.md#lines-at-a-row

use std::collections::{BTreeMap, BTreeSet};

use tympan_model::diag::Code;
use tympan_model::figure::{EdgeDecl, SlotsCard};
use tympan_model::head::HeadKind;
use tympan_model::id::{Name, edge_ids};
use tympan_model::near::closest;
use tympan_model::span::{Located, Span};
use tympan_model::table::{Row, Table};

use crate::inside::Repair;
use crate::sink::{Sink, list, quote};

/// The table or slots card of each box, for one that has either.
pub(crate) type Tables<'a> = BTreeMap<&'a Name, (Option<&'a Table>, Option<&'a SlotsCard>)>;

/// The crow's feet of a reference: at the row that refers and at the one referred to.
fn feet(table: &Table, row: &Row) -> (HeadKind, HeadKind) {
    let only_key = row.primary && table.rows().filter(|r| r.primary).count() == 1;
    let from = if row.unique || only_key {
        HeadKind::One
    } else {
        HeadKind::Many
    };
    let to = if row.kind.value.ends_with('?') {
        HeadKind::One
    } else {
        HeadKind::OneRequired
    };
    (from, to)
}

/// The edges that the rows of a box state, in the order of the rows.
pub(crate) fn stated(id: &Name, table: &Table) -> Vec<EdgeDecl> {
    let edge = |row: &Row| {
        let refers = row.refers.as_ref()?;
        let place = |name: &Name| Located::new(name.clone(), row.name.span, row.name.path.clone());
        let mut edge = EdgeDecl::new(row.name.span, place(id), refers.to.clone());
        edge.from_end.row = Some(row.name.clone());
        edge.to_end.row = Some(refers.row.clone());
        edge.by_row = true;
        let (tail, head) = feet(table, row);
        let foot = |kind| Located::new(Some(kind), row.name.span, row.name.path.clone());
        (edge.from_end.head, edge.to_end.head) = (Some(foot(tail)), Some(foot(head)));
        Some(edge)
    };
    table.rows().filter_map(edge).collect()
}

/// Whether an end names a row of a box that is there. A box that is not there is reported
/// itself, and of a table that is refused nothing is known.
fn missing<'a>(
    sink: &Sink,
    tables: &Tables<'a>,
    end: &Located<Name>,
    row: &str,
) -> Option<Option<&'a Table>> {
    let (table, slots) = *tables.get(&end.value)?;
    let refused = sink.has(&format!("box.{}.table", end.value))
        || sink.has(&format!("box.{}.slots", end.value));
    let in_table = table.is_some_and(|t| t.row(row).is_some());
    let in_slots = slots.is_some_and(|s| s.has_slot(row));
    (!refused && !in_table && !in_slots).then_some(table)
}

/// Reports what only the whole figure shows of its rows: an end at a row that is not there
/// (S028), a reference stated by `->` and again by an edge (S011), and a row joined to itself.
/// `edges` come with the numbers of their tables.
pub(crate) fn check(
    sink: &mut Sink,
    repairs: &mut Vec<Repair>,
    source: &str,
    tables: &Tables<'_>,
    edges: &[(usize, &EdgeDecl)],
) {
    let ids = edge_ids(edges.iter().map(|&(_, edge)| edge));
    let mut seen_unknown = BTreeSet::new();
    let mut seen_twice = BTreeSet::new();
    for (&(_, edge), id) in edges.iter().zip(ids) {
        let id = id.text;
        for (end, row) in [
            (&edge.from, &edge.from_end.row),
            (&edge.to, &edge.to_end.row),
        ] {
            if let Some(row) = row
                && let Some(table) = missing(sink, tables, end, &row.value)
                && seen_unknown.insert(row.span)
            {
                unknown(sink, repairs, &id, (edge, end, row), table);
            }
        }
        let same = edge.from.value == edge.to.value && edge.row(false) == edge.row(true);
        if same && let Some(row) = &edge.to_end.row {
            sink.error(Code::S013, Some(&id), Some(&row.path), row.span, || {
                format!(
                    "The row {} of {} is joined to itself, which no line can show: name another \
                     row.",
                    quote(&row.value),
                    quote(edge.from.value.as_str())
                )
            });
        }
        if !edge.by_row && seen_twice.insert(edge.from.span) {
            twice(sink, repairs, source, tables, &id, edge);
        }
    }
}

/// S028, with the rows there are, and the nearest of them as the repair.
fn unknown(
    sink: &mut Sink,
    repairs: &mut Vec<Repair>,
    id: &str,
    (edge, end, row): (&EdgeDecl, &Located<Name>, &Located<String>),
    table: Option<&Table>,
) {
    let owner = end.value.as_str();
    let names = || {
        table
            .into_iter()
            .flat_map(Table::rows)
            .map(|r| r.name.value.as_str())
    };
    let near = closest(&row.value, names());
    let from = if edge.by_row {
        format!(
            "The row {} refers to",
            quote(edge.row(false).unwrap_or_default())
        )
    } else {
        format!("{} names", row.path)
    };
    sink.error(Code::S028, Some(id), Some(&row.path), row.span, || {
        let what = format!("{from} the row {} of {}", quote(&row.value), quote(owner));
        match (table, near) {
            (None, _) if edge.by_row => format!(
                "{what}, a box without rows: give it a `table`, or join the two boxes by an \
                 [[edge]] in place of the `->`."
            ),
            (None, _) => {
                format!("{what}, a box without rows: write `{owner}`, the box alone.")
            }
            (Some(_), Some(near)) => format!(
                "{what}, which is not there; did you mean `{near}`? Its rows are {}.",
                list(names())
            ),
            (Some(_), None) => format!(
                "{what}, which is not there. Its rows are {}.",
                list(names())
            ),
        }
    });
    let to = match (table, near) {
        (Some(_), Some(near)) if edge.by_row => near.to_owned(),
        (Some(_), Some(near)) => format!("\"{owner}.{near}\""),
        (None, _) if !edge.by_row => format!("\"{owner}\""),
        _ => return,
    };
    let title = if table.is_some() {
        format!("Name the row {}", near.unwrap_or_default())
    } else {
        format!("Name the box {owner} alone")
    };
    repairs.push(Repair {
        keys: Vec::new(),
        code: Code::S028,
        id: id.to_owned(),
        path: row.path.clone(),
        title,
        edits: vec![(row.span, to)],
    });
}

/// S011 for an `[[edge]]` from a row that says by `->` what it refers to, with the edge taken
/// out as the repair.
fn twice(
    sink: &mut Sink,
    repairs: &mut Vec<Repair>,
    source: &str,
    tables: &Tables<'_>,
    id: &str,
    edge: &EdgeDecl,
) {
    let table = tables.get(&edge.from.value).and_then(|pair| pair.0);
    let Some(row) = edge.row(false) else { return };
    if table
        .and_then(|t| t.row(row))
        .is_none_or(|row| row.refers.is_none())
    {
        return;
    }
    let path = &edge.from.path;
    sink.error(Code::S011, Some(id), Some(path), edge.from.span, || {
        let row = format!("{}.{row}", edge.from.value);
        format!(
            "{} says by `->` what it refers to, and this edge says it again: take out the edge, \
             or take the `->` off the row to set a port, a colour or a label on the edge.",
            quote(&row)
        )
    });
    repairs.push(Repair {
        keys: Vec::new(),
        code: Code::S011,
        id: id.to_owned(),
        path: path.clone(),
        title: "Take out the edge".to_owned(),
        edits: vec![(whole(source, edge.span), String::new())],
    });
}

/// The lines of the table that starts at `span`, up to the next one or the end of the file.
fn whole(source: &str, span: Span) -> Span {
    let start = source
        .get(..span.start())
        .and_then(|before| before.rfind('\n'))
        .map_or(0, |at| at.saturating_add(1));
    let rest = source.get(span.start()..).unwrap_or_default();
    let next = rest
        .find("\n[")
        .map_or(rest.len(), |at| at.saturating_add(1));
    Span::new(start, span.start().saturating_add(next))
}
