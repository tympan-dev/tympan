//! Per-side fan-out grouping, crowding evaluation and local side-rebalancing.
//!
//! - **Inputs:** [`Measured`] figure, settled [`Arrangement`], current [`Plan`]s and routed
//!   polylines.
//! - **Outputs:** extra per-side fan-out [`Fork`]s (3+ bare edges leaving one side into a shared
//!   gap), local crowding/bend scores, and candidate single-edge side moves for rebalancing.
//! - **Preconditions:** called from [`super::choose`] after initial way selection settles.

use std::collections::{BTreeMap, BTreeSet};

use tympan_model::figure::{Area, EdgeDecl, Side};
use tympan_model::head::HeadKind;
use tympan_model::id::Name;

use crate::block::{add, half};
use crate::fork::Fork;
use crate::outline;
use crate::place::{Arrangement, Measured};
use crate::ports::{side_key, sideways};

use super::plans::is_bare_reciprocal_candidate;
use super::types::{Plan, Shape, Way, frame};

/// Borrowed key identifying a shared trunk on a side without heap allocation.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum TrunkKey<'a> {
    Named(&'a Name),
    Fork(&'a Name, Option<&'a str>),
    Row(&'a Name, &'a str),
}

/// One outgoing edge candidate grouped by side and target start track.
type FanoutEdge<'a> = (usize, &'a EdgeDecl, &'a Area);
/// One end touching a box side for crowding checks: `(is_in, other_box, trunk_key)`.
type SidePortEntry<'a> = (bool, &'a Name, Option<TrunkKey<'a>>);
/// One end touching a box side for rebalancing: `(plan_idx, is_in, other_box, fixed)`.
type RebalanceEnd<'a> = (usize, bool, &'a Name, bool);

/// The bare outgoing edges of each box that has no fork yet.
fn bare_by_source<'a>(
    measured: &Measured<'a>,
    existing: &[Fork],
    reciprocals: &BTreeSet<usize>,
) -> BTreeMap<&'a Name, Vec<(usize, &'a EdgeDecl)>> {
    let owned: BTreeSet<&Name> = existing.iter().map(|f| &f.from).collect();
    let mut by_source: BTreeMap<&Name, Vec<(usize, &EdgeDecl)>> = BTreeMap::new();
    for (number, edge) in measured.figure.edges.iter().enumerate() {
        if reciprocals.contains(&number) || !is_bare_reciprocal_candidate(edge) {
            continue;
        }
        if owned.contains(&edge.from.value) {
            continue;
        }
        by_source
            .entry(&edge.from.value)
            .or_default()
            .push((number, edge));
    }
    by_source
}

/// What of an edge is drawn alike, that a stem may be shared.
fn drawn(
    edge: &EdgeDecl,
) -> (
    Option<Name>,
    Option<Option<HeadKind>>,
    Option<Option<HeadKind>>,
) {
    (
        edge.look.style.as_ref().map(|s| s.value.clone()),
        edge.from_end.head.as_ref().map(|h| h.value),
        edge.to_end.head.as_ref().map(|h| h.value),
    )
}

/// The side of `a` that the whole of `t` lies beyond, and the row or column it starts in.
fn beyond(a: &Area, t: &Area) -> Option<(u8, usize)> {
    if t.row >= a.row.saturating_add(a.rows) {
        Some((side_key(Side::S), t.row))
    } else if t.row.saturating_add(t.rows) <= a.row {
        Some((side_key(Side::N), t.row))
    } else if t.column >= a.column.saturating_add(a.columns) {
        Some((side_key(Side::E), t.column))
    } else if t.column.saturating_add(t.columns) <= a.column {
        Some((side_key(Side::W), t.column))
    } else {
        None
    }
}

/// The side whose key this is.
fn side_of(key: u8) -> Side {
    match key {
        0 => Side::N,
        1 => Side::E,
        2 => Side::S,
        _ => Side::W,
    }
}

/// The fork of the edges of one box that share a side and a start, if they can share a stem.
fn fork_of(
    measured: &Measured<'_>,
    (from, a): (&Name, &Area),
    key: u8,
    group: &[FanoutEdge<'_>],
) -> Option<Fork> {
    if group.len() < 3 {
        return None;
    }
    let &(_, first, _) = group.first()?;
    let targets: BTreeSet<&Name> = group.iter().map(|(_, e, _)| &e.to.value).collect();
    if targets.len() < group.len() || group.iter().any(|(_, e, _)| drawn(e) != drawn(first)) {
        return None;
    }
    let side = side_of(key);
    if !outline::open(measured, from, side) {
        return None;
    }
    let level = |t: &Area| {
        let (s0, l0, s1, l1) = match side {
            Side::E | Side::W => (a.row, a.rows, t.row, t.rows),
            Side::N | Side::S => (a.column, a.columns, t.column, t.columns),
        };
        s0 < s1.saturating_add(l1) && s1 < s0.saturating_add(l0)
    };
    Some(Fork {
        from: from.clone(),
        row: None,
        side,
        beside: matches!(side, Side::E | Side::W) && group.iter().all(|(_, _, t)| level(t)),
        edges: group.iter().map(|&(n, _, _)| n).collect(),
    })
}

/// Finds subsets of 3 or more bare outgoing edges from one box that all target boxes starting in
/// one row (above/below) or one column (left/right) of the same grid, even when the box also has
/// edges on other sides. Boxes already owning a fork are skipped, and paired reciprocal edges are
/// left out.
pub(super) fn side_fanouts<'a>(
    measured: &Measured<'a>,
    grids: &[(Option<&'a Name>, &'a [Area])],
    existing: &[Fork],
    reciprocals: &BTreeSet<usize>,
) -> Vec<Fork> {
    let figure = measured.figure;
    let mut extra = Vec::new();
    for (from, edges) in bare_by_source(measured, existing, reciprocals) {
        if edges.len() < 3 {
            continue;
        }
        let grid = figure.parent_of(from);
        let Some(&(_, areas)) = grids.iter().find(|(c, _)| *c == grid) else {
            continue;
        };
        let area = |name: &Name| areas.iter().find(|a| &a.name == name);
        let Some(a) = area(from) else { continue };
        // Bucket outgoing edges by (side beyond `a`, shared start row/col of target).
        let mut buckets: BTreeMap<(u8, usize), Vec<FanoutEdge<'_>>> = BTreeMap::new();
        for (number, edge) in edges {
            if figure.parent_of(&edge.to.value) != grid {
                continue;
            }
            let Some(t) = area(&edge.to.value) else {
                continue;
            };
            if let Some(key) = beyond(a, t) {
                buckets.entry(key).or_default().push((number, edge, t));
            }
        }
        // One extra fork per source box keeps stems unambiguous.
        extra.extend(
            buckets
                .into_iter()
                .find_map(|((key, _), group)| fork_of(measured, (from, a), key, &group)),
        );
    }
    extra
}

/// Counts total polyline bends across all routed plans.
pub(super) fn total_bends(points: &[Option<Vec<(i64, i64)>>]) -> usize {
    points
        .iter()
        .flatten()
        .map(|pts| pts.len().saturating_sub(2))
        .sum()
}

/// Counts crowded-side faults (excess ends > 3 and un-paired mixed In/Out sides) over `plans`.
pub(super) fn crowding_faults(plans: &[Plan<'_>]) -> usize {
    // Per (box, side): list of (is_in, other_box, trunk_key).
    let mut by_side: BTreeMap<(&Name, u8), Vec<SidePortEntry<'_>>> = BTreeMap::new();
    for plan in plans {
        let Some(way) = plan.way() else { continue };
        let trunk_key = plan.trunk.as_ref().map(|t| match t {
            super::types::Trunk::Named(n) => TrunkKey::Named(n),
            super::types::Trunk::Fork(b, r) => TrunkKey::Fork(b, r.as_deref()),
            super::types::Trunk::Row(b, r, _) => TrunkKey::Row(b, r.as_str()),
        });
        by_side
            .entry((&plan.decl.from.value, side_key(way.leave)))
            .or_default()
            .push((false, &plan.decl.to.value, trunk_key));
        by_side
            .entry((&plan.decl.to.value, side_key(way.enter)))
            .or_default()
            .push((true, &plan.decl.from.value, trunk_key));
    }
    let mut faults = 0_usize;
    for ends in by_side.values() {
        // Deduplicate shared stems with same direction on the side.
        let mut seen_stems: BTreeSet<(bool, TrunkKey<'_>)> = BTreeSet::new();
        let mut ports: Vec<(bool, &Name)> = Vec::new();
        for &(is_in, other, trunk) in ends {
            if let Some(t) = trunk
                && !seen_stems.insert((is_in, t))
            {
                continue;
            }
            ports.push((is_in, other));
        }
        faults = faults.saturating_add(ports.len().saturating_sub(3));
        let ins: BTreeSet<&Name> = ports
            .iter()
            .filter(|(is_in, _)| *is_in)
            .map(|(_, o)| *o)
            .collect();
        let outs: BTreeSet<&Name> = ports
            .iter()
            .filter(|(is_in, _)| !*is_in)
            .map(|(_, o)| *o)
            .collect();
        if !ins.is_empty() && !outs.is_empty() {
            // If no reciprocal partner bridges the In/Out boundary, at least one mixed pair exists.
            if ins.is_disjoint(&outs) {
                faults = faults.saturating_add(1);
            }
        }
    }
    faults
}

/// The ends on each side of each box.
type SideEnds<'a> = BTreeMap<(&'a Name, u8), Vec<RebalanceEnd<'a>>>;

/// Every end, by box and side, and whether it is held where it is.
fn side_ends<'a>(plans: &[Plan<'a>]) -> SideEnds<'a> {
    let mut by_side = SideEnds::new();
    for (p, plan) in plans.iter().enumerate() {
        let Some(way) = plan.way() else { continue };
        let base_fixed = plan.met.is_some()
            || plan.at_rows()
            || plan.trunk.is_some()
            || plan.reciprocal.is_some()
            || plan.decl.routing.lane.is_some()
            || way.shape == Shape::Loop;
        let from_fixed = base_fixed || plan.decl.from_end.port.is_some();
        let to_fixed = base_fixed || plan.decl.to_end.port.is_some();
        by_side
            .entry((&plan.decl.from.value, side_key(way.leave)))
            .or_default()
            .push((p, false, &plan.decl.to.value, from_fixed));
        by_side
            .entry((&plan.decl.to.value, side_key(way.enter)))
            .or_default()
            .push((p, true, &plan.decl.from.value, to_fixed));
    }
    by_side
}

/// Whether the box `there` lies toward the side `side` of `here`.
fn faces_quadrant(arrangement: &Arrangement, here: &Name, there: &Name, side: Side) -> bool {
    let centre = |name: &Name| {
        let r = frame(arrangement, name);
        (
            half(add(i64::from(r.x0), i64::from(r.x1))),
            half(add(i64::from(r.y0), i64::from(r.y1))),
        )
    };
    let ((hx, hy), (tx, ty)) = (centre(here), centre(there));
    match side {
        Side::N => ty < hy,
        Side::S => ty > hy,
        Side::E => tx > hx,
        Side::W => tx < hx,
    }
}

/// The side moves found so far.
struct Moves<'a, 'm, 'e> {
    measured: &'a Measured<'m>,
    arrangement: &'a Arrangement,
    by_side: &'a SideEnds<'e>,
    moves: Vec<(usize, Way)>,
    seen: BTreeSet<(usize, u8, u8, u8)>,
}

impl Moves<'_, '_, '_> {
    /// Adds the moves of one end off the side of box `name` to the sides beside it.
    fn of_end(
        &mut self,
        (name, side, mixed): (&Name, Side, bool),
        (p, is_in, other): (usize, bool, &Name),
        current: Way,
    ) {
        let mut adj_ordered: [Side; 2] = if sideways(side) {
            [Side::N, Side::S]
        } else {
            [Side::W, Side::E]
        };
        adj_ordered.sort_by_key(|&adj| !faces_quadrant(self.arrangement, name, other, adj));
        for adj in adj_ordered {
            if !self.takes(name, adj, (is_in, other), mixed) {
                continue;
            }
            let (new_leave, new_enter) = if is_in {
                (current.leave, adj)
            } else {
                (adj, current.enter)
            };
            // Try an Elbow first when leaving and entering perpendicular sides, then Detour.
            let elbow =
                (sideways(new_leave) != sideways(new_enter)).then_some((0_u8, Shape::Elbow));
            for (tag, shape) in elbow.into_iter().chain([(1_u8, Shape::Detour)]) {
                if self
                    .seen
                    .insert((p, tag, side_key(new_leave), side_key(new_enter)))
                {
                    self.moves.push((
                        p,
                        Way {
                            shape,
                            leave: new_leave,
                            enter: new_enter,
                        },
                    ));
                }
            }
        }
    }

    /// Whether the side `adj` of the box may take an end that leaves a mixed or crowded side.
    fn takes(&self, name: &Name, adj: Side, (is_in, other): (bool, &Name), mixed: bool) -> bool {
        if !outline::open(self.measured, name, adj) {
            return false;
        }
        let facing_q = faces_quadrant(self.arrangement, name, other, adj);
        let adj_ends = self.by_side.get(&(name, side_key(adj)));
        let adj_count = adj_ends.map_or(0, Vec::len);
        let adj_same_dir = adj_ends.is_none_or(|list| list.iter().all(|e| e.1 == is_in));
        // Trigger A (mixed): prefer an adjacent side facing the other box's quadrant
        // (empty or same-direction under limit 3), or fall back to an empty adjacent side.
        // Trigger B (crowded >= 3): require an empty valid neighbour side facing the quadrant.
        if mixed {
            (adj_count == 0)
                || (facing_q
                    && adj_same_dir
                    && adj_count < 3
                    && outline::spread(self.measured, name, adj))
        } else {
            facing_q && adj_count == 0
        }
    }
}

/// Candidate single-edge side moves to resolve mixed-direction flat sides or rebalance crowded
/// sides (`>= 3` ends) into an open adjacent side facing the target's quadrant.
pub(super) fn rebalance_candidates(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    plans: &[Plan<'_>],
) -> Vec<(usize, Way)> {
    let by_side = side_ends(plans);
    let mut found = Moves {
        measured,
        arrangement,
        by_side: &by_side,
        moves: Vec::new(),
        seen: BTreeSet::new(),
    };
    for (&(name, sk), ends) in &by_side {
        let side = side_of(sk);
        if !outline::spread(measured, name, side) {
            continue;
        }
        let ins: BTreeSet<&Name> = ends.iter().filter(|e| e.1).map(|e| e.2).collect();
        let outs: BTreeSet<&Name> = ends.iter().filter(|e| !e.1).map(|e| e.2).collect();
        let mixed = !ins.is_empty() && !outs.is_empty() && ins.is_disjoint(&outs);
        let crowded = ends.len() >= 3;
        if !mixed && !crowded {
            continue;
        }
        for &(p, is_in, other, fixed) in ends {
            if fixed {
                continue;
            }
            let Some(plan) = plans.get(p) else { continue };
            let Some(cur_way) = plan.way() else { continue };
            if cur_way.shape == Shape::Straight {
                continue;
            }
            found.of_end((name, side, mixed), (p, is_in, other), cur_way);
        }
    }
    found.moves
}
