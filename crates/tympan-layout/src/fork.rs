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
//! Two or more edges that arrive at one box are a join by the same rules, read from that end; the
//! diamond has no counterpart there. An edge that could be in both is the fork's.
//!
//! A box that stands beside all of its targets, tall or wide enough to reach each by a straight
//! line, keeps those straight lines: a stem would only bend them. That is known once it is
//! placed, so here such a fork is only marked.

use std::collections::{BTreeMap, BTreeSet};

use tympan_model::figure::{Area, EdgeDecl, Figure, Side};
use tympan_model::id::Name;

/// The edges of one box that leave it, or arrive at it, as one line.
#[derive(Clone)]
pub(crate) struct Fork {
    /// The box they have in common.
    pub at: Name,
    /// The row they leave, if they leave one.
    pub row: Option<String>,
    /// Whether they arrive there: a join, which is a fork read from its other end.
    pub joins: bool,
    /// The side of that box they use; each uses the opposite one of its other box.
    pub side: Side,
    /// Whether the box covers a row (or column) of every other box, so that straight lines to
    /// all of them may exist.
    pub beside: bool,
    /// Their numbers in the file.
    pub edges: BTreeSet<usize>,
}

impl Fork {
    /// The sides its edges leave and enter by.
    pub(crate) fn sides(&self) -> (Side, Side) {
        let other = match self.side {
            Side::N => Side::S,
            Side::E => Side::W,
            Side::S => Side::N,
            Side::W => Side::E,
        };
        if self.joins {
            (other, self.side)
        } else {
            (self.side, other)
        }
    }
}

/// Where edges meet: a box, or one row of it.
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

/// The forks of a figure, by the name of the box they leave, and then its joins, by the name of
/// the box they arrive at. `colour` is what an edge's line is drawn in, and `decides` whether a
/// box is one that takes one of its ways. An edge that could be in a fork and in a join is the
/// fork's.
pub(crate) fn find<'a, C: PartialEq>(
    figure: &'a Figure,
    grids: &[(Option<&'a Name>, &'a [Area])],
    colour: impl Fn(&EdgeDecl) -> C,
    decides: impl Fn(&Name) -> bool,
) -> Vec<Fork> {
    let mut found = shared(figure, grids, &colour, &decides, None);
    let taken: BTreeSet<usize> = found.iter().flat_map(|f| f.edges.clone()).collect();
    found.extend(shared(figure, grids, &colour, &|_| false, Some(&taken)));
    found
}

/// The forks, or, given the edges that are in one, the joins of the others.
fn shared<'a, C: PartialEq>(
    figure: &'a Figure,
    grids: &[(Option<&'a Name>, &'a [Area])],
    colour: &impl Fn(&EdgeDecl) -> C,
    decides: &impl Fn(&Name) -> bool,
    forked: Option<&BTreeSet<usize>>,
) -> Vec<Fork> {
    let joins = forked.is_some();
    let far = |edge: &'a EdgeDecl| {
        if joins {
            &edge.from.value
        } else {
            &edge.to.value
        }
    };
    let mut meeting: BTreeMap<Source<'_>, Vec<(usize, &EdgeDecl)>> = BTreeMap::new();
    for (number, edge) in figure.edges.iter().enumerate() {
        let told = edge.from_port.is_some()
            || edge.to_port.is_some()
            || edge.lane.is_some()
            || edge.via.is_some()
            || edge.trunk.is_some();
        // What arrives at one row is one line wherever it comes from; see `route.rs`.
        let other = joins && edge.row(true).is_some()
            || forked.is_some_and(|forked| forked.contains(&number));
        if !told && !other && edge.from.value != edge.to.value {
            let near = if joins {
                (&edge.to.value, None)
            } else {
                (&edge.from.value, edge.row(false))
            };
            meeting.entry(near).or_default().push((number, edge));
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
    for ((at, row), edges) in meeting {
        let Some(&(_, first)) = edges.first() else {
            continue;
        };
        let grid = figure.parent_of(at);
        let Some(&(_, areas)) = grids.iter().find(|(c, _)| *c == grid) else {
            continue;
        };
        let area = |name: &Name| areas.iter().find(|a| &a.name == name);
        let others: BTreeSet<&Name> = edges.iter().map(|&(_, e)| far(e)).collect();
        if edges.len() < 2
            || others.len() < edges.len()
            || edges.iter().any(|(_, e)| drawn(e) != drawn(first))
            || others.iter().any(|t| figure.parent_of(t) != grid)
        {
            continue;
        }
        let Some(a) = area(at) else { continue };
        let found: Vec<&Area> = others.iter().filter_map(|t| area(t)).collect();
        if found.len() < others.len() {
            continue;
        }
        let labelled = edges.iter().any(|(_, e)| e.label.is_some());
        if labelled && !decides(at) && edges.iter().any(|(_, e)| colour(e) != colour(first)) {
            continue;
        }
        let at_rows = (edges.iter()).any(|(_, e)| e.from_row.is_some() || e.to_row.is_some());
        let beyond = side_of(a, &found);
        if let Some(side) = beyond.filter(|side| !at_rows || matches!(side, Side::E | Side::W)) {
            forks.push(Fork {
                at: at.clone(),
                row: row.map(str::to_owned),
                joins,
                side,
                beside: found.iter().all(|t| level(a, t, side)),
                edges: edges.iter().map(|&(number, _)| number).collect(),
            });
        }
    }
    forks
}
