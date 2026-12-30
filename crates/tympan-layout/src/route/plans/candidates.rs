//! The ways one edge may take, the best first.

use std::collections::{BTreeMap, BTreeSet};

use tympan_model::figure::{Area, EdgeDecl, Lane, Port, Side};
use tympan_model::head::HeadKind;
use tympan_model::id::Name;
use tympan_model::span::Located;

use crate::fork::Fork;
use crate::outline;
use crate::place::Measured;
use crate::ports::{opposite, side_key, sideways};
use crate::route::loops::{allows_loop, corner_key, free_corners, loop_corners};
use crate::route::types::{Shape, Trunk, Way};
use crate::route::ways::{
    detour_ways, facing, lane_ways, near_lane, row_ways, stands_between, ways,
};

use super::common;

/// What the ways of each edge follow from that the figure as a whole says.
pub(super) struct Survey<'a, 'm> {
    measured: &'a Measured<'m>,
    plain: bool,
    /// How many edges each box has.
    degree: BTreeMap<&'m Name, usize>,
    /// The sides of every box that face the other end of one of its edges head on.
    straight: BTreeSet<(&'m Name, u8)>,
    /// How many rows refer to one row by one head: more than one run as one line at that end.
    joined: BTreeMap<Trunk, usize>,
    /// The corners of the self-loops that name a lane, and the corners already taken.
    lane_loops: BTreeMap<usize, Way>,
    taken: BTreeSet<(&'m Name, (u8, u8))>,
}

/// One edge and the grid it is routed in.
pub(super) struct Routed<'a, 'm> {
    pub(super) number: usize,
    pub(super) decl: &'m EdgeDecl,
    pub(super) grid: Option<&'m Name>,
    /// The boxes of that grid that are or hold the two ends.
    pub(super) outer: (&'a Area, &'a Area),
    /// For an end that names a row, how far below the top of the box its middle is.
    pub(super) rows: [Option<i64>; 2],
}

impl Routed<'_, '_> {
    fn at_rows(&self) -> bool {
        self.rows.iter().any(Option::is_some)
    }

    /// Whether an edge's ports and rows allow a way. A row takes a line at its left and its
    /// right side.
    fn asked(&self, w: &Way) -> bool {
        let fits = |port: &Option<Located<Port>>, side: Side| {
            port.as_ref().is_none_or(|p| p.value.side == side)
        };
        let level = |row: Option<i64>, side: Side| row.is_none() || sideways(side);
        fits(&self.decl.from_end.port, w.leave)
            && fits(&self.decl.to_end.port, w.enter)
            && level(self.rows[0], w.leave)
            && level(self.rows[1], w.enter)
    }
}

/// The ways left to an edge, and what there was before the outlines shut some.
pub(super) struct Ways {
    pub(super) ways: Vec<Way>,
    /// The sides of the ways before any was shut.
    pub(super) tried: Vec<(Side, Side)>,
    /// Whether the outlines shut every way there was.
    pub(super) shut: bool,
}

/// The trunk a row that refers to one row would run in.
fn to_row(edge: &EdgeDecl) -> Option<Trunk> {
    let none = edge
        .to_end
        .head
        .as_ref()
        .is_some_and(|h| h.value == Some(HeadKind::One));
    let row = edge.row(true).filter(|_| edge.by_row)?;
    Some(Trunk::Row(edge.to.value.clone(), row.to_owned(), none))
}

impl<'a, 'm> Survey<'a, 'm> {
    pub(super) fn new(measured: &'a Measured<'m>, plain: bool) -> Self {
        let edges = &measured.figure.edges;
        let mut degree: BTreeMap<&Name, usize> = BTreeMap::new();
        for edge in edges {
            for end in [&edge.from.value, &edge.to.value] {
                let n = degree.entry(end).or_insert(0);
                *n = n.saturating_add(1);
            }
        }
        let mut straight: BTreeSet<(&Name, u8)> = BTreeSet::new();
        for edge in edges.iter().filter(|e| e.routing.via.is_none()) {
            if let Some((_, a, b)) = common(measured, edge)
                && let (Some(side), None) | (None, Some(side)) = facing(a, b)
            {
                straight.insert((&edge.from.value, side_key(side)));
                straight.insert((&edge.to.value, side_key(opposite(side))));
            }
        }
        let mut joined: BTreeMap<Trunk, usize> = BTreeMap::new();
        for trunk in edges.iter().filter_map(to_row) {
            let n = joined.entry(trunk).or_insert(0);
            *n = n.saturating_add(1);
        }
        let (lane_loops, taken) = loop_corners(measured);
        Survey {
            measured,
            plain,
            degree,
            straight,
            joined,
            lane_loops,
            taken,
        }
    }

    /// The line this edge leaves or arrives as.
    pub(super) fn trunk(&self, decl: &EdgeDecl, fork_of: Option<&Fork>) -> Option<Trunk> {
        match (&decl.routing.trunk, fork_of) {
            (Some(t), _) => Some(Trunk::Named(t.value.clone())),
            (None, Some(fork)) => Some(Trunk::Fork(fork.from.clone(), fork.row.clone())),
            (None, None) => to_row(decl).filter(|t| self.joined.get(t).is_some_and(|&n| n > 1)),
        }
    }

    /// The ways of an edge: those its shape in the grid allows, of them those its branch of
    /// a fork and the outlines of its two boxes allow.
    pub(super) fn ways(&mut self, edge: &Routed<'_, 'm>, fork_of: Option<&Fork>) -> Ways {
        let measured = self.measured;
        let decl = edge.decl;
        let (from, to) = (&decl.from.value, &decl.to.value);
        let at_rows = edge.at_rows();
        let mut ways = self.candidates(edge);
        // Only the sides where the outlines take a line; a loop, whose ends stand by a
        // corner, only those that take one anywhere along them.
        // A branch of a fork runs on from the stem, straight or by one turn in the gap.
        if let Some(fork) = fork_of {
            ways.retain(|w| {
                matches!(w.shape, Shape::Straight | Shape::Channel(_))
                    && w.leave == fork.side
                    && w.enter == opposite(fork.side)
            });
        }
        let routed = !ways.is_empty();
        let tried: Vec<(Side, Side)> = ways.iter().map(|w| (w.leave, w.enter)).collect();
        ways.retain(|w| {
            if decl.routing.via.is_some() {
                true
            } else if from == to && !at_rows {
                allows_loop(measured, from, *w)
            } else {
                outline::open(measured, from, w.leave) && outline::open(measured, to, w.enter)
            }
        });
        let shut = routed && ways.is_empty();
        let had_loop_shut = from == to
            && !at_rows
            && decl.routing.via.is_none()
            && !routed
            && tympan_model::outline::BoxShape::Cloud == outline::shape_of(measured, from);
        let tried = if had_loop_shut {
            vec![
                (Side::N, Side::E),
                (Side::N, Side::W),
                (Side::S, Side::E),
                (Side::S, Side::W),
            ]
        } else {
            tried
        };
        Ways {
            ways,
            tried,
            shut: shut || had_loop_shut,
        }
    }

    /// The ways the areas of the two boxes give an edge.
    fn candidates(&mut self, edge: &Routed<'_, 'm>) -> Vec<Way> {
        let decl = edge.decl;
        let (a, b) = edge.outer;
        let lane = decl.routing.lane.as_ref().map(|l| l.value);
        let same = decl.from.value == decl.to.value;
        if decl.routing.via.is_some() {
            // The sides follow from where the boxes are; see `steer`.
            vec![Way {
                shape: Shape::Via,
                leave: Side::N,
                enter: Side::N,
            }]
        } else if edge.at_rows() && (same || lane.is_none() && facing(a, b).0.is_none()) {
            self.row_candidates(edge, lane)
        } else if same {
            self.loop_candidates(edge, lane)
        } else if let Some(lane) = lane {
            near_lane(self.measured, edge.grid, [a, b], lane)
                .filter(|_| !self.plain)
                .into_iter()
                .chain([lane])
                .flat_map(|lane| lane_ways(a, b, lane))
                .filter(|w| edge.asked(w))
                .collect()
        } else {
            self.open_candidates(edge)
        }
    }

    /// How many edges run through or into a gap between columns of a grid.
    fn lines(&self, grid: Option<&Name>, gap: usize) -> usize {
        let over = |edge: &&EdgeDecl| {
            common(self.measured, edge).is_some_and(|(g, a, b)| {
                let reach = |x: &Area| (x.column, x.column.saturating_add(x.columns));
                let (a, b) = (reach(a), reach(b));
                g == grid && a.0.min(b.0) <= gap && gap.saturating_add(1) < a.1.max(b.1)
            })
        };
        self.measured.figure.edges.iter().filter(over).count()
    }

    /// The ways of an edge that names a row and whose boxes do not face each other in a row.
    fn row_candidates(&self, edge: &Routed<'_, 'm>, lane: Option<Lane>) -> Vec<Way> {
        let (a, b) = edge.outer;
        let grid = edge.grid;
        let mut ways = row_ways(self.measured, grid, (a, b), &|gap| self.lines(grid, gap));
        match lane {
            Some(Lane::Left) => ways.retain(|w| w.leave == Side::W),
            Some(Lane::Right) => ways.retain(|w| w.leave == Side::E),
            Some(_) => ways.clear(),
            None => ways.extend(detour_ways(a, b)),
        }
        ways.into_iter().filter(|w| edge.asked(w)).collect()
    }

    /// The corners a self-loop may take.
    fn loop_candidates(&mut self, edge: &Routed<'_, 'm>, lane: Option<Lane>) -> Vec<Way> {
        if lane.is_some() {
            return self
                .lane_loops
                .get(&edge.number)
                .copied()
                .into_iter()
                .collect();
        }
        let (from, to) = (&edge.decl.from.value, &edge.decl.to.value);
        let straight = &self.straight;
        let claimed = |leave: Side, enter: Side| {
            usize::from(straight.contains(&(from, side_key(leave))))
                .saturating_add(usize::from(straight.contains(&(to, side_key(enter)))))
        };
        let taken = &self.taken;
        let held = |leave, enter| taken.contains(&(from, (side_key(leave), side_key(enter))));
        let found = free_corners(self.measured, from, claimed, held, |w| edge.asked(w));
        // The next loop of this box takes another.
        if let Some(&way) = found.first() {
            self.taken.insert((from, corner_key(way)));
        }
        found
    }

    /// The ways of an edge that says nothing about them.
    fn open_candidates(&self, edge: &Routed<'_, 'm>) -> Vec<Way> {
        let measured = self.measured;
        let decl = edge.decl;
        let (from, to) = (&decl.from.value, &decl.to.value);
        let (a, b) = edge.outer;
        let grid = edge.grid;
        let at_rows = edge.at_rows();
        let straight = &self.straight;
        let claimed = |leave: Side, enter: Side| {
            usize::from(straight.contains(&(from, side_key(leave))))
                .saturating_add(usize::from(straight.contains(&(to, side_key(enter)))))
        };
        let fork = self.degree.get(from) > self.degree.get(to);
        let mut ways = ways(a, b, fork, &claimed);
        // Two boxes in line with something between them: round it as a lane would, below
        // or to the right first, with room made for the line and its label.
        let round: &[Lane] = match facing(a, b) {
            _ if self.plain || !stands_between(measured, grid, [a, b]) => &[],
            (Some(_), None) => &[Lane::Below, Lane::Above],
            (None, Some(_)) => &[Lane::Right, Lane::Left],
            _ => &[],
        };
        for &side in round {
            let lanes = near_lane(measured, grid, [a, b], side)
                .into_iter()
                .chain([side]);
            // The first of a lane's ways, or for a row the first that a row allows.
            ways.extend(lanes.filter_map(|lane| {
                lane_ways(a, b, lane)
                    .into_iter()
                    .find(|w| !at_rows || edge.asked(w))
            }));
        }
        // Cross-container edges may connect child boxes that stand diagonally even when their
        // enclosing containers are purely side-by-side or stacked; try 1-bend elbows before
        // multi-bend detours.
        if !at_rows && (from != &a.name || to != &b.name) {
            ways.extend(cross_elbows(a, b));
        }
        // A pinned row port (`box.slot` / `box.row`) facing a neighbour across a column gap
        // may sit above or below the target's band; add the column channel right after
        // `Straight` so Z-routes and curved S-arcs can bridge the vertical step cleanly.
        if at_rows && let (Some(side), None) = facing(a, b) {
            let gap = match side {
                Side::E => a.column.saturating_add(a.columns).saturating_sub(1),
                _ => b.column.saturating_add(b.columns).saturating_sub(1),
            };
            ways.insert(
                1.min(ways.len()),
                Way {
                    shape: Shape::Channel(gap),
                    leave: side,
                    enter: opposite(side),
                },
            );
        }
        ways.extend(detour_ways(a, b));
        // A trunk leaves one side as one line, so it turns in the gap, not at a corner.
        if decl.routing.trunk.is_some() {
            ways.sort_by_key(|w| w.shape == Shape::Elbow);
        }
        ways.into_iter().filter(|w| edge.asked(w)).collect()
    }
}

/// The elbows that leave or enter at a side across the way two boxes face each other.
fn cross_elbows(a: &Area, b: &Area) -> impl Iterator<Item = Way> {
    let sides: Vec<(Side, Side)> = match facing(a, b) {
        (Some(x), None) => vec![
            (x, Side::N),
            (x, Side::S),
            (Side::N, opposite(x)),
            (Side::S, opposite(x)),
        ],
        (None, Some(y)) => vec![
            (y, Side::E),
            (y, Side::W),
            (Side::E, opposite(y)),
            (Side::W, opposite(y)),
        ],
        _ => Vec::new(),
    };
    sides.into_iter().map(|(leave, enter)| Way {
        shape: Shape::Elbow,
        leave,
        enter,
    })
}
