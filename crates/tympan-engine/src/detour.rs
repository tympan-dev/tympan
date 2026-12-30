//! Tried lane/waypoint cures for `W029` (`long-way-round`, formerly `W004`) ([reading rules RFC]).
//!
//! [reading rules RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-reading-rules.md

use tympan_model::diag::{Edit, Size, Units};
use tympan_model::figure::{EdgeDecl, Figure};
use tympan_model::placed::Placed;

use crate::changes::crossed;
use crate::fixes::{assign, edge_end, unassign};
use crate::pipeline::{canvas_of, routes};
use crate::taste::Tries;

/// The least a route must exceed the Manhattan distance between its ends, in sub-units.
pub(crate) const EXCESS: i64 = 100 * 1024;

/// The legs of a route added up.
pub(crate) fn length(points: &[[Units; 2]]) -> i64 {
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

/// Across and down together (Manhattan distance).
pub(crate) fn distance(a: &[Units; 2], b: &[Units; 2]) -> i64 {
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
    let lane = edge
        .routing
        .lane
        .as_ref()
        .and_then(|l| without("lane", l.span));
    let via = edge
        .routing
        .via
        .as_ref()
        .and_then(|v| without("via", v.span));
    if edge.routing.lane.is_some() || edge.routing.via.is_some() {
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

/// Tries changing or removing `lane`/`via` on `edge_idx` to cure `W029` without making anything
/// else worse. Returns `(title, edits, new_length, new_canvas)`.
pub(crate) fn cure(
    figure: &Figure,
    placed: &Placed,
    edge_idx: usize,
    points: &[[Units; 2]],
    tries: &mut Tries<'_>,
) -> Option<(String, Vec<Edit>, i64, Size)> {
    let edge = figure.edges.get(edge_idx)?;
    let was = length(points);
    let (_, total) = measured(placed, edge_idx)?;
    let (old, crossings) = (canvas_of(placed), crossed(placed).len());
    candidates(tries.source, edge_idx, edge)
        .into_iter()
        .find_map(|(what, edit)| {
            let edits = vec![edit];
            let after = tries.run(&edits)?;
            let (route, all) = measured(&after, edge_idx)?;
            let now = length(&route);
            let new_direct = route
                .first()
                .zip(route.last())
                .map_or(now, |(a, b)| distance(a, b));
            let cured = !(now.saturating_mul(2) > new_direct.saturating_mul(3)
                && now.saturating_sub(new_direct) > EXCESS);
            let new = canvas_of(&after);
            let no_worse = route.len() <= points.len()
                && all < total
                && new.width.0 <= old.width.0
                && new.height.0 <= old.height.0
                && crossed(&after).len() <= crossings;
            (now < was && cured && no_worse).then_some((what, edits, now, new))
        })
}
