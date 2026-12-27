//! W004: an edge that goes a long way round, although a tried change of its hints draws it far
//! shorter and nothing else worse ([diagnostics RFC, "Diagnostic codes"]).
//!
//! [diagnostics RFC, "Diagnostic codes"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#diagnostic-codes

use tympan_model::diag::{Code, Diagnostic, Edit, Fix, Units};
use tympan_model::figure::{EdgeDecl, Figure};
use tympan_model::id::ItemRef;
use tympan_model::placed::Placed;

use crate::changes::crossed;
use crate::findings::number;
use crate::fixes::{assign, edge_end, unassign};
use crate::pipeline::{canvas_of, routes};
use crate::taste::Tries;

/// The least a route must exceed the distance between its ends, in sub-units, to be asked about.
const EXCESS: i64 = 100 * 1024;

/// The legs of a route added up.
fn length(points: &[[Units; 2]]) -> i64 {
    points
        .iter()
        .zip(points.iter().skip(1))
        .map(|(a, b)| distance(a, b))
        .fold(0, i64::saturating_add)
}

/// All routes added up.
pub(crate) fn lengths(all: &[(usize, Vec<[Units; 2]>)]) -> i64 {
    all.iter()
        .map(|(_, p)| length(p))
        .fold(0, i64::saturating_add)
}

/// Across and down together.
fn distance(a: &[Units; 2], b: &[Units; 2]) -> i64 {
    let [x0, y0] = a.map(|u| i64::from(u.0));
    let [x1, y1] = b.map(|u| i64::from(u.0));
    let across = x1.saturating_sub(x0).saturating_abs();
    across.saturating_add(y1.saturating_sub(y0).saturating_abs())
}

/// The route of one edge and the length of all.
fn measured(placed: &Placed, edge: usize) -> Option<(Vec<[Units; 2]>, i64)> {
    let all = routes(placed);
    let total = lengths(&all);
    let (_, points) = all.into_iter().find(|&(n, _)| n == edge)?;
    Some((points, total))
}

/// The changes worth trying: without the edge's `lane` or `via`, or, when it has neither, with
/// each lane.
fn candidates(source: &str, n: usize, edge: &EdgeDecl) -> Vec<(String, Edit)> {
    // A row that states an edge has no key for it.
    if edge.by_row {
        return Vec::new();
    }
    let table = edge
        .table_path()
        .map_or_else(|| format!("edge[{n}]"), str::to_owned);
    let without = |key: &str, span| {
        let edit = unassign(source, &format!("{table}.{key}"), span)?;
        Some((format!("Remove `{key}`"), edit))
    };
    let lane = edge.lane.as_ref().and_then(|l| without("lane", l.span));
    let via = edge.via.as_ref().and_then(|v| without("via", v.span));
    if edge.lane.is_some() || edge.via.is_some() {
        return lane.into_iter().chain(via).collect();
    }
    let after = edge_end(source, edge);
    ["above", "below", "left", "right"]
        .into_iter()
        .filter_map(|side| {
            let path = format!("{table}.lane");
            let value = format!("\"{side}\"");
            let edit = assign(source, &path, None, after, value)?;
            Some((format!("Set lane = \"{side}\""), edit))
        })
        .collect()
}

/// W004 for each edge that a tried change draws in two thirds of its length or less.
pub(crate) fn findings(figure: &Figure, placed: &Placed, tries: &mut Tries<'_>) -> Vec<Diagnostic> {
    let mut found = Vec::new();
    for (n, points) in routes(placed) {
        let Some(edge) = figure.edges.get(n) else {
            continue;
        };
        let was = length(&points);
        let ends = points.first().zip(points.last());
        let direct = ends.map_or(was, |(a, b)| distance(a, b));
        if edge.from.value == edge.to.value
            || was < direct.saturating_mul(2)
            || was.saturating_sub(direct) < EXCESS
        {
            continue;
        }
        let Some((_, total)) = measured(placed, n) else {
            continue;
        };
        let (old, crossings) = (canvas_of(placed), crossed(placed).len());
        let better = candidates(tries.source, n, edge)
            .into_iter()
            .find_map(|(what, edit)| {
                let edits = vec![edit];
                let after = tries.run(&edits)?;
                let (route, all) = measured(&after, n)?;
                let new = canvas_of(&after);
                let shorter = length(&route).saturating_mul(3) <= was.saturating_mul(2);
                let no_worse = route.len() <= points.len()
                    && all < total
                    && new.width.0 <= old.width.0
                    && new.height.0 <= old.height.0
                    && crossed(&after).len() <= crossings;
                (shorter && no_worse).then(|| (what, edits, length(&route), new))
            });
        let Some((what, edits, now, canvas)) = better else {
            continue;
        };
        let item = ItemRef::Edge(n);
        let units = |v: i64| number(i32::try_from(v).unwrap_or(i32::MAX));
        let mut diagnostic = Diagnostic::new(
            Code::W004,
            format!(
                "'{}' is {} units long where {} would do: {what}.",
                figure.report_id(&item),
                units(was),
                units(now)
            ),
        );
        diagnostic
            .subjects
            .push(figure.subject(Some(&item), &figure.edge_path(n), edge.span));
        diagnostic
            .fixes
            .push(Fix::tried(what, edits, 0, Some(canvas)));
        found.push(diagnostic);
    }
    found
}
