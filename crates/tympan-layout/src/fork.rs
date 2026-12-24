//! Which edges are a fork: the branches of a tree, drawn as one stem that parts, without being
//! told to.
//!
//! Two or more edges that leave one box are a fork where every target stands wholly on one side
//! of it (all below, above, right or left) and all of them start in one row of that grid (or one
//! column), none of the edges states a port, lane, waypoints or a trunk, and all have one style
//! and the same heads. An edge that states one of those is left out, and the others may still be
//! a fork. A target inside another container, or in another row, leaves the box's edges apart.
//!
//! The stem says that one thing goes to several places, or that one of several ways is taken.
//! Labelled edges in different colours are different things and stay apart, except from a
//! diamond: a decision takes one of its ways.
//!
//! Edges from different rows of a table are different lines and stay apart; those from one row
//! are a fork by the same rule, to the left or right, where a row takes lines.
//!
//! A box that stands beside all of its targets, tall or wide enough to reach each by a straight
//! line, keeps those straight lines: a stem would only bend them. That is known once it is
//! placed, so here such a fork is only marked.

use std::collections::{BTreeMap, BTreeSet};

use tympan_model::figure::{Area, EdgeDecl, Figure, Side};
use tympan_model::id::Name;

/// The edges of one box that leave it as one line.
pub(crate) struct Fork {
    /// The box they leave.
    pub from: Name,
    /// The row they leave, if they leave one.
    pub row: Option<String>,
    /// The side they leave it by; each enters its target by the opposite one.
    pub side: Side,
    /// Whether the box covers a row (or column) of every target, so that straight lines to
    /// all of them may exist.
    pub beside: bool,
    /// Their numbers in the file.
    pub edges: BTreeSet<usize>,
}

/// What edges leave: a box, or one row of it.
type Source<'a> = (&'a Name, Option<&'a str>);

/// The side of `a` that the boxes `b` all stand beyond, starting level with one another.
fn side_of(a: &Area, b: &[&Area]) -> Option<Side> {
    let all = |beyond: &dyn Fn(&Area) -> bool, start: &dyn Fn(&Area) -> usize| {
        let first = b.first().map(|t| start(t));
        b.iter().all(|t| beyond(t) && Some(start(t)) == first)
    };
    let row = |t: &Area| t.row;
    let column = |t: &Area| t.column;
    if all(&|t| t.row >= a.row.saturating_add(a.rows), &row) {
        Some(Side::S)
    } else if all(&|t| t.row.saturating_add(t.rows) <= a.row, &row) {
        Some(Side::N)
    } else if all(&|t| t.column >= a.column.saturating_add(a.columns), &column) {
        Some(Side::E)
    } else if all(&|t| t.column.saturating_add(t.columns) <= a.column, &column) {
        Some(Side::W)
    } else {
        None
    }
}

/// Whether two boxes share a row, for a fork to the left or right, or a column for one above
/// or below.
fn level(a: &Area, b: &Area, side: Side) -> bool {
    let (from, long, start, size) = match side {
        Side::E | Side::W => (a.row, a.rows, b.row, b.rows),
        Side::N | Side::S => (a.column, a.columns, b.column, b.columns),
    };
    from < start.saturating_add(size) && start < from.saturating_add(long)
}

/// The forks of a figure, by the name of the box they leave. `colour` is what an edge's line is
/// drawn in, and `decides` whether a box is one that takes one of its ways.
pub(crate) fn find<'a, C: PartialEq>(
    figure: &'a Figure,
    grids: &[(Option<&'a Name>, &'a [Area])],
    colour: impl Fn(&EdgeDecl) -> C,
    decides: impl Fn(&Name) -> bool,
) -> Vec<Fork> {
    let mut leaving: BTreeMap<Source<'_>, Vec<(usize, &EdgeDecl)>> = BTreeMap::new();
    for (number, edge) in figure.edges.iter().enumerate() {
        let told = edge.from_port.is_some()
            || edge.to_port.is_some()
            || edge.lane.is_some()
            || edge.via.is_some()
            || edge.trunk.is_some();
        if !told && edge.from.value != edge.to.value {
            leaving
                .entry((&edge.from.value, edge.row(false)))
                .or_default()
                .push((number, edge));
        }
    }
    let drawn = |edge: &EdgeDecl| {
        (
            edge.style.as_ref().map(|s| s.value.clone()),
            edge.from_head.as_ref().map(|h| h.value),
            edge.to_head.as_ref().map(|h| h.value),
        )
    };
    let mut forks = Vec::new();
    for ((from, row), edges) in leaving {
        let Some(&(_, first)) = edges.first() else {
            continue;
        };
        let grid = figure.parent_of(from);
        let Some(&(_, areas)) = grids.iter().find(|(c, _)| *c == grid) else {
            continue;
        };
        let area = |name: &Name| areas.iter().find(|a| &a.name == name);
        let targets: BTreeSet<&Name> = edges.iter().map(|(_, e)| &e.to.value).collect();
        if edges.len() < 2
            || targets.len() < edges.len()
            || edges.iter().any(|(_, e)| drawn(e) != drawn(first))
            || targets.iter().any(|t| figure.parent_of(t) != grid)
        {
            continue;
        }
        let Some(a) = area(from) else { continue };
        let found: Vec<&Area> = targets.iter().filter_map(|t| area(t)).collect();
        if found.len() < targets.len() {
            continue;
        }
        let labelled = edges.iter().any(|(_, e)| e.label.is_some());
        if labelled && !decides(from) && edges.iter().any(|(_, e)| colour(e) != colour(first)) {
            continue;
        }
        let at_rows = row.is_some() || edges.iter().any(|(_, e)| e.row(true).is_some());
        let beyond = side_of(a, &found);
        if let Some(side) = beyond.filter(|side| !at_rows || matches!(side, Side::E | Side::W)) {
            forks.push(Fork {
                from: from.clone(),
                row: row.map(str::to_owned),
                side,
                beside: found.iter().all(|t| level(a, t, side)),
                edges: edges.iter().map(|&(number, _)| number).collect(),
            });
        }
    }
    forks
}
