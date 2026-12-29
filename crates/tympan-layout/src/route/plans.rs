//! Per-edge routing plans, container-hierarchy lookup, waypoint steering and advancement.
//!
//! - **Inputs:** [`Measured`] figure and kit, detected [`Fork`]s, stem exclusions and (for
//!   steering) the current [`Arrangement`].
//! - **Outputs:** [`Plan`] list with ranked candidate [`Way`]s, steered waypoint endpoints,
//!   single-line side conflicts and next-way advancement.
//! - **Preconditions:** grid areas and box outlines are resolved in [`Measured`]; candidate ways
//!   and loop corners come from [`super::ways`] and [`super::loops`].

use std::collections::{BTreeMap, BTreeSet};

use tympan_model::diag::{Code, Diagnostic};
use tympan_model::figure::{Area, EdgeColor, EdgeDecl, Lane, Port, Side};
use tympan_model::geom::Point;
use tympan_model::head::HeadKind;
use tympan_model::id::{ItemRef, Name};
use tympan_model::kit::ColorRole;
use tympan_model::near;

use crate::block::{sub, up_whole};
use crate::fork::Fork;
use crate::outline;
use crate::overrides;
use crate::place::{Arrangement, Measured, needed, there};
use crate::ports::{border, extent, opposite, side_key, sideways};

use super::loops::{allows_loop, corner_key, free_corners, loop_corners};
use super::refused::{diagnostic, no_place, no_route, shut_sides};
use super::types::{Pen, Plan, Reciprocal, Shape, Trunk, UNIT, Way, end_name, frame};
use super::ways::{
    detour_ways, facing, has_gap, lane_ways, near_lane, own_area, row_ways, stands_between, ways,
};

/// Whether an edge has no manual port, lane, waypoint, trunk, or row override and connects two
/// distinct boxes, making it eligible for reciprocal pairing.
pub(super) fn is_bare_reciprocal_candidate(decl: &EdgeDecl) -> bool {
    decl.from.value != decl.to.value
        && decl.from_port.is_none()
        && decl.to_port.is_none()
        && decl.lane.is_none()
        && decl.via.is_none()
        && decl.trunk.is_none()
        && decl.row(false).is_none()
        && decl.row(true).is_none()
}

/// Edge numbers that belong to a paired reciprocal whose facing sides accept two ports.
pub(super) fn paired_reciprocal_edges(measured: &Measured<'_>) -> BTreeSet<usize> {
    let edges = &measured.figure.edges;
    let mut used = BTreeSet::new();
    let mut paired = BTreeSet::new();
    for (i, a) in edges.iter().enumerate() {
        if used.contains(&i) || !is_bare_reciprocal_candidate(a) {
            continue;
        }
        let Some((j, _)) = edges
            .iter()
            .enumerate()
            .skip(i.saturating_add(1))
            .find(|(j, b)| {
                !used.contains(j)
                    && is_bare_reciprocal_candidate(b)
                    && b.from.value == a.to.value
                    && b.to.value == a.from.value
            })
        else {
            continue;
        };
        used.insert(i);
        used.insert(j);
        if let Some((_, area_a, area_b)) = common(measured, a) {
            let single_facing = match facing(area_a, area_b) {
                (Some(side), None) | (None, Some(side)) => {
                    outline::single(measured, &a.from.value, side)
                        || outline::single(measured, &a.to.value, opposite(side))
                }
                _ => false,
            };
            if !single_facing {
                paired.insert(i);
                paired.insert(j);
            }
        }
    }
    paired
}

/// The box and everything that holds it, inside out.
pub(super) fn chain<'a>(measured: &Measured<'a>, name: &'a Name) -> Vec<&'a Name> {
    std::iter::successors(Some(name), |n| measured.figure.parent_of(n)).collect()
}

/// The grid an edge is routed in and the two boxes of it that are or hold its ends; `None`
/// when one end holds the other or they are one box.
pub(super) fn common<'a>(
    measured: &Measured<'a>,
    decl: &'a EdgeDecl,
) -> Option<(Option<&'a Name>, &'a Area, &'a Area)> {
    let (from, to) = (&decl.from.value, &decl.to.value);
    let (a, b) = (chain(measured, from), chain(measured, to));
    if a.contains(&to) || b.contains(&from) {
        return None;
    }
    for &outer_a in &a {
        let grid = measured.figure.parent_of(outer_a);
        if let Some(&outer_b) = b.iter().find(|n| measured.figure.parent_of(n) == grid) {
            let &(_, areas) = measured.grids.iter().find(|(c, _)| *c == grid)?;
            let area = |name: &Name| areas.areas.value.areas().iter().find(|a| &a.name == name);
            return Some((grid, area(outer_a)?, area(outer_b)?));
        }
    }
    None
}

/// The colour of an edge: the one it names, else `[figure].edge_color` (neutral by default);
/// `None` when it names a colour the kit does not have.
pub(super) fn edge_color(measured: &Measured<'_>, decl: &EdgeDecl) -> Option<ColorRole> {
    let kit = measured.kit;
    match &decl.color {
        Some(name) => kit.colors.get(&name.value).copied(),
        None => {
            let mode = measured
                .figure
                .edge_color
                .as_ref()
                .map_or(EdgeColor::Neutral, |c| c.value);
            let end = match mode {
                EdgeColor::Neutral => return Some(kit.neutral),
                EdgeColor::Target => &decl.to.value,
                EdgeColor::Source => &decl.from.value,
            };
            // A container's quiet style colour is for its border, so only one the figure names
            // counts.
            Some(measured.boxes.get(end).map_or(kit.neutral, |b| {
                let own = b.decl.color.is_some() || (b.decl.container.is_none() && b.coloured);
                if own { b.color } else { kit.neutral }
            }))
        }
    }
}

/// The kit roles and the ways of every edge.
pub(super) fn plans<'a>(
    measured: &Measured<'a>,
    plain: bool,
    forks: &[Fork],
    apart: &BTreeSet<usize>,
) -> Result<Vec<Plan<'a>>, Vec<Diagnostic>> {
    let kit = measured.kit;
    let edges = &measured.figure.edges;
    let mut degree: BTreeMap<&Name, usize> = BTreeMap::new();
    for edge in edges {
        for end in [&edge.from.value, &edge.to.value] {
            let n = degree.entry(end).or_insert(0);
            *n = n.saturating_add(1);
        }
    }
    // The sides of every box that face the other end of one of its edges head on.
    let mut straight: BTreeSet<(&Name, u8)> = BTreeSet::new();
    for edge in edges.iter().filter(|e| e.via.is_none()) {
        if let Some((_, a, b)) = common(measured, edge)
            && let (Some(side), None) | (None, Some(side)) = facing(a, b)
        {
            straight.insert((&edge.from.value, side_key(side)));
            straight.insert((&edge.to.value, side_key(opposite(side))));
        }
    }
    // How many edges run through or into a gap between columns of a grid.
    let lines = |grid: Option<&Name>, gap: usize| {
        let over = |edge: &&EdgeDecl| {
            common(measured, edge).is_some_and(|(g, a, b)| {
                let reach = |x: &Area| (x.column, x.column.saturating_add(x.columns));
                let (a, b) = (reach(a), reach(b));
                g == grid && a.0.min(b.0) <= gap && gap.saturating_add(1) < a.1.max(b.1)
            })
        };
        edges.iter().filter(over).count()
    };
    // How many rows refer to one row by one head: more than one run as one line at that end.
    let to_row = |edge: &EdgeDecl| {
        let none = edge
            .to_head
            .as_ref()
            .is_some_and(|h| h.value == Some(HeadKind::One));
        let row = edge.row(true).filter(|_| edge.by_row)?;
        Some(Trunk::Row(edge.to.value.clone(), row.to_owned(), none))
    };
    let mut joined: BTreeMap<Trunk, usize> = BTreeMap::new();
    for trunk in edges.iter().filter_map(to_row) {
        let n = joined.entry(trunk).or_insert(0);
        *n = n.saturating_add(1);
    }
    let (lane_loops, mut taken) = loop_corners(measured);
    let mut found = Vec::new();
    let mut plans = Vec::new();
    for (number, decl) in edges.iter().enumerate() {
        let (from, to) = (&decl.from.value, &decl.to.value);
        let mut unknown = |kind: &str, name: &Name, ending: String, path: &str, span| {
            let mut d = Diagnostic::new(
                Code::K003,
                format!("The kit '{}' has no {kind} '{name}'{ending}", kit.name),
            );
            let item = ItemRef::Edge(number);
            d.subjects
                .push(measured.figure.subject(Some(&item), path, span));
            found.push(d);
        };
        let style = match &decl.style {
            Some(name) => kit.edge_style(name.value.as_str()).or_else(|| {
                let ending = near::ending(name.value.as_str(), kit.edge_style_names());
                unknown("edge style", &name.value, ending, &name.path, name.span);
                None
            }),
            None => Some(&kit.edge),
        };
        let color = edge_color(measured, decl);
        if color.is_none()
            && let Some(name) = &decl.color
        {
            let ending = kit.color_ending(name.value.as_str());
            unknown("colour", &name.value, ending, &name.path, name.span);
        }
        let (Some(style), Some(color)) = (style, color) else {
            continue;
        };
        let lane = decl.lane.as_ref().map(|l| l.value);
        let ends = if from == to {
            own_area(measured, from).map(|(grid, area)| (grid, area, area))
        } else {
            common(measured, decl)
        };
        let Some((grid, a, b)) = ends else {
            let message = format!(
                "No route from '{from}' to '{to}': one holds the other. Join '{to}' to a box \
                 beside '{from}' instead."
            );
            found.push(diagnostic(measured, number, decl, Code::G012, message));
            continue;
        };
        if let Some(l) = &decl.lane
            && !has_gap(measured, grid, l.value)
        {
            let mut d = Diagnostic::new(
                Code::S013,
                format!(
                    "{} names a gap the grid that holds '{from}' and '{to}' does not have.",
                    l.path
                ),
            );
            let item = ItemRef::Edge(number);
            d.subjects
                .push(measured.figure.subject(Some(&item), &l.path, l.span));
            found.push(d);
            continue;
        }
        let fork = degree.get(from) > degree.get(to);
        let fits = |port: &Option<tympan_model::span::Located<Port>>, side: Side| {
            port.as_ref().is_none_or(|p| p.value.side == side)
        };
        let claimed = |leave: Side, enter: Side| {
            usize::from(straight.contains(&(from, side_key(leave))))
                .saturating_add(usize::from(straight.contains(&(to, side_key(enter)))))
        };
        if let (Some(via), Some(l)) = (&decl.via, &decl.lane) {
            let message = format!(
                "{} has no effect: {} already says where the edge runs. Remove one.",
                l.path, via.path
            );
            let at = (l.path.as_str(), l.span);
            found.push(overrides::on_edge(
                measured.figure,
                number,
                Code::S013,
                at,
                message,
            ));
            continue;
        }
        // A row takes a line at its left and its right side.
        let rows = [false, true].map(|target| {
            let end = if target { to } else { from };
            measured.row_of(end, decl.row(target)?)
        });
        let at_rows = rows.iter().any(Option::is_some);
        let level = |row: Option<i64>, side: Side| row.is_none() || sideways(side);
        let asked = |w: &Way| {
            fits(&decl.from_port, w.leave)
                && fits(&decl.to_port, w.enter)
                && level(rows[0], w.leave)
                && level(rows[1], w.enter)
        };
        let fork_of = forks.iter().find(|f| f.edges.contains(&number));
        let ways: Vec<Way> = if decl.via.is_some() {
            // The sides follow from where the boxes are; see `steer`.
            vec![Way {
                shape: Shape::Via,
                leave: Side::N,
                enter: Side::N,
            }]
        } else if at_rows && (from == to || lane.is_none() && facing(a, b).0.is_none()) {
            let mut ways = row_ways(measured, grid, (a, b), &|gap| lines(grid, gap));
            match lane {
                Some(Lane::Left) => ways.retain(|w| w.leave == Side::W),
                Some(Lane::Right) => ways.retain(|w| w.leave == Side::E),
                Some(_) => ways.clear(),
                None => ways.extend(detour_ways(a, b)),
            }
            ways.into_iter().filter(asked).collect()
        } else if from == to {
            match lane {
                Some(_) => lane_loops.get(&number).copied().into_iter().collect(),
                None => {
                    let held =
                        |leave, enter| taken.contains(&(from, (side_key(leave), side_key(enter))));
                    let found = free_corners(measured, from, claimed, held, asked);
                    // The next loop of this box takes another.
                    if let Some(&way) = found.first() {
                        taken.insert((from, corner_key(way)));
                    }
                    found
                }
            }
        } else if let Some(lane) = lane {
            near_lane(measured, grid, [a, b], lane)
                .filter(|_| !plain)
                .into_iter()
                .chain([lane])
                .flat_map(|lane| lane_ways(a, b, lane))
                .filter(asked)
                .collect()
        } else {
            let mut ways = ways(a, b, fork, &claimed);
            // Two boxes in line with something between them: round it as a lane would, below
            // or to the right first, with room made for the line and its label.
            let round: &[Lane] = match facing(a, b) {
                _ if plain || !stands_between(measured, grid, [a, b]) => &[],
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
                        .find(|w| !at_rows || asked(w))
                }));
            }
            // Cross-container edges may connect child boxes that stand diagonally even when their
            // enclosing containers are purely side-by-side or stacked; try 1-bend elbows before
            // multi-bend detours.
            if !at_rows && (from != &a.name || to != &b.name) {
                let cross_elbows: &[(Side, Side)] = match facing(a, b) {
                    (Some(x), None) => &[
                        (x, Side::N),
                        (x, Side::S),
                        (Side::N, opposite(x)),
                        (Side::S, opposite(x)),
                    ],
                    (None, Some(y)) => &[
                        (y, Side::E),
                        (y, Side::W),
                        (Side::E, opposite(y)),
                        (Side::W, opposite(y)),
                    ],
                    _ => &[],
                };
                for &(leave, enter) in cross_elbows {
                    ways.push(Way {
                        shape: Shape::Elbow,
                        leave,
                        enter,
                    });
                }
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
            if decl.trunk.is_some() {
                ways.sort_by_key(|w| w.shape == Shape::Elbow);
            }
            ways.into_iter().filter(asked).collect()
        };
        // Only the sides where the outlines take a line; a loop, whose ends stand by a
        // corner, only those that take one anywhere along them.
        let mut ways = ways;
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
            if decl.via.is_some() {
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
            && decl.via.is_none()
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
        let shut = shut || had_loop_shut;
        let plan = Plan {
            plain,
            hugs: false,
            tight: false,
            met: None,
            reciprocal: None,
            number,
            decl,
            trunk: match (&decl.trunk, fork_of) {
                _ if apart.contains(&number) => None,
                (Some(t), _) => Some(Trunk::Named(t.value.clone())),
                (None, Some(fork)) => Some(Trunk::Fork(fork.from.clone(), fork.row.clone())),
                (None, None) => to_row(decl).filter(|t| joined.get(t).is_some_and(|&n| n > 1)),
            },
            grid,
            outer: (a, b),
            pen: Pen::new(style, kit.spacing.lane_pitch, decl, &kit.edge),
            color,
            rows,
            ways,
            chosen: 0,
        };
        if shut {
            let why = shut_sides(measured, from, to, &tried);
            found.push(no_place(measured, &plan, &why));
        } else if plan.ways.is_empty() {
            found.push(no_route(measured, &plan, false));
        }
        plans.push(plan);
    }
    if found.is_empty() {
        pair_reciprocals(measured, &mut plans);
        Ok(plans)
    } else {
        Err(found)
    }
}

/// Identifies bare reciprocal edge pairs (`a -> b` and `b -> a`) before greedy way selection.
/// Where both facing sides accept two ports, marks the pair as linked and synchronizes their
/// candidate ways onto the same corridor; where either facing side takes one point only, gives
/// the second edge the nearest flat-side 2-bend route first so it never fights for the point.
fn pair_reciprocals(measured: &Measured<'_>, plans: &mut [Plan<'_>]) {
    let mut matched = BTreeSet::new();
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    for p in 0..plans.len() {
        if matched.contains(&p) {
            continue;
        }
        let Some(plan_p) = plans.get(p) else { continue };
        if !is_bare_reciprocal_candidate(plan_p.decl) || plan_p.trunk.is_some() {
            continue;
        }
        let found = plans
            .iter()
            .enumerate()
            .skip(p.saturating_add(1))
            .find(|(q, plan_q)| {
                !matched.contains(q)
                    && is_bare_reciprocal_candidate(plan_q.decl)
                    && plan_q.trunk.is_none()
                    && plan_q.decl.from.value == plan_p.decl.to.value
                    && plan_q.decl.to.value == plan_p.decl.from.value
            })
            .map(|(q, _)| q);
        if let Some(q) = found {
            matched.insert(p);
            matched.insert(q);
            pairs.push((p, q));
        }
    }
    for (pair_id, (p, q)) in pairs.into_iter().enumerate() {
        let (Some(plan_p), Some(plan_q)) = (plans.get(p), plans.get(q)) else {
            continue;
        };
        let (from, to) = (&plan_p.decl.from.value, &plan_p.decl.to.value);
        let (a, b) = plan_p.outer;
        let facing_pair = facing(a, b);
        let single_facing = match facing_pair {
            (Some(side), None) | (None, Some(side)) => {
                outline::single(measured, from, side)
                    || outline::single(measured, to, opposite(side))
            }
            _ => false,
        };
        if single_facing {
            // Single-point facing side: `p` takes the point, `q` leaves by the nearest flat side
            // with at most two bends, preferring the flat side matching `q`'s direction.
            let ((Some(side), None) | (None, Some(side))) = facing_pair else {
                continue;
            };
            let q_grid = plan_q.grid;
            let (qa, qb) = plan_q.outer;
            let (q_from, q_to) = (&plan_q.decl.from.value, &plan_q.decl.to.value);
            let single_box = if outline::single(measured, from, side) {
                from
            } else {
                to
            };
            let q_is_out = single_box == q_from;
            let perp: [(Side, Lane); 2] = if sideways(side) {
                [(Side::N, Lane::Above), (Side::S, Lane::Below)]
            } else {
                [(Side::W, Lane::Left), (Side::E, Lane::Right)]
            };
            // Score each perpendicular flat side: prefer the side whose other edges on
            // `single_box` already share `q`'s direction (so we avoid mixed directions).
            let mut scored: Vec<(i32, Side, Lane)> = perp
                .into_iter()
                .filter(|&(s, _)| {
                    outline::open(measured, q_from, s) && outline::open(measured, q_to, s)
                })
                .map(|(s, lane)| {
                    let mut same = 0_i32;
                    let mut other = 0_i32;
                    for (idx, plan) in plans.iter().enumerate() {
                        if idx == p || idx == q {
                            continue;
                        }
                        if let Some(w) = plan.ways.first() {
                            if &plan.decl.from.value == single_box && w.leave == s {
                                if q_is_out {
                                    same = same.saturating_add(1);
                                } else {
                                    other = other.saturating_add(1);
                                }
                            }
                            if &plan.decl.to.value == single_box && w.enter == s {
                                if !q_is_out {
                                    same = same.saturating_add(1);
                                } else {
                                    other = other.saturating_add(1);
                                }
                            }
                        }
                    }
                    // Lower score is tried first: avoid mixing with opposite direction, prefer same.
                    let score = other.saturating_mul(10).saturating_sub(same);
                    (score, s, lane)
                })
                .collect();
            scored.sort_by_key(|&(score, _, _)| score);
            let mut preferred = Vec::new();
            for (_, s, lane) in scored {
                let target_lane = near_lane(measured, q_grid, [qa, qb], lane).unwrap_or(lane);
                let shape = match target_lane {
                    Lane::Row(n) | Lane::Column(n) => Shape::Channel(n.get().saturating_sub(1)),
                    Lane::Above | Lane::Below | Lane::Left | Lane::Right => {
                        Shape::Lane(target_lane)
                    }
                };
                preferred.push(Way {
                    shape,
                    leave: s,
                    enter: s,
                });
                preferred.push(Way {
                    shape: Shape::Detour,
                    leave: s,
                    enter: s,
                });
            }
            if let Some(plan_q) = plans.get_mut(q) {
                plan_q
                    .ways
                    .retain(|w| !(w.shape == Shape::Straight && w.leave == opposite(side)));
                preferred.extend(plan_q.ways.iter().copied());
                plan_q.ways = preferred;
            }
            continue;
        }
        // Both facing sides accept two ports: synchronize `q`'s ways to mirror `p`'s ways.
        let p_ways: Vec<Way> = plan_p
            .ways
            .iter()
            .copied()
            .filter(|w| {
                outline::open(measured, to, w.enter) && outline::open(measured, from, w.leave)
            })
            .collect();
        let q_ways: Vec<Way> = p_ways
            .iter()
            .map(|w| Way {
                shape: w.shape,
                leave: w.enter,
                enter: w.leave,
            })
            .collect();
        if !p_ways.is_empty() && !q_ways.is_empty() {
            if let Some(plan_p) = plans.get_mut(p) {
                plan_p.ways = p_ways;
                plan_p.reciprocal = Some(Reciprocal {
                    partner: q,
                    pair: pair_id,
                    first: true,
                });
            }
            if let Some(plan_q) = plans.get_mut(q) {
                plan_q.ways = q_ways;
                plan_q.reciprocal = Some(Reciprocal {
                    partner: p,
                    pair: pair_id,
                    first: false,
                });
            }
        }
    }
}

/// Finds where each route through waypoints meets its boxes in this arrangement, and when
/// `strict`, refuses what cannot be drawn: a waypoint that no straight leg reaches, a port
/// off its side, or a leg too short for what it carries.
pub(super) fn steer(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    plans: &mut [Plan<'_>],
    strict: bool,
) -> Result<(), Vec<Diagnostic>> {
    let mut found = Vec::new();
    let figure = measured.figure;
    for plan in plans {
        let decl = plan.decl;
        let pen = plan.pen;
        let ends = [(&decl.from, &decl.from_port), (&decl.to, &decl.to_port)];
        let inset = |name: &Name| {
            let style = measured.boxes.get(name).map(|b| &b.style);
            up_whole(style.map_or(0, |s| i64::from(s.radius.max(s.stroke)))).max(2 * UNIT)
        };
        // A port the figure places must be on its side, clear of the corners.
        for (end, port) in ends {
            let Some(port) = port.as_ref().filter(|_| strict) else {
                continue;
            };
            let r = frame(arrangement, &end.value);
            let Some(at) = overrides::port_at(extent(r, port.value.side), port.value.at) else {
                continue;
            };
            if let Err(beyond) = overrides::on_side(r, port.value.side, inset(&end.value), at) {
                let message = format!(
                    "{} = \"{}\" puts the port {} units past the part of that side of '{}' \
                     a line may meet; the corners are kept clear.",
                    port.path,
                    overrides::port_text(port.value),
                    needed(beyond),
                    end.value
                );
                let at = (port.path.as_str(), port.span);
                let mut d = overrides::on_edge(figure, plan.number, Code::G009, at, message);
                overrides::measure(&mut d, "beyond", beyond);
                found.push(d);
            }
        }
        let Some(via) = &decl.via else { continue };
        let (Some(first), Some(last)) = (via.value.first(), via.value.last()) else {
            continue;
        };
        let at = (via.path.as_str(), via.span);
        let mut meet = |target: bool, point: &Point| {
            let (end, port) = if target { ends[1] } else { ends[0] };
            let r = frame(arrangement, &end.value);
            let point = (i64::from(point.x), i64::from(point.y));
            let port = port.as_ref().map(|p| p.value);
            let met = match plan.row_on(target, r) {
                Some(row) => overrides::met_row(&end_name(decl, target), r, point, row, port),
                None => overrides::met(&end.value, r, point, port),
            };
            match met {
                Ok(met) => match overrides::on_side(r, met.side, inset(&end.value), met.at) {
                    Ok(()) => Some(met),
                    Err(beyond) => {
                        let message = format!(
                            "{} meets '{}' {} units too near a corner; the corners are kept \
                             clear.",
                            via.path,
                            end.value,
                            needed(beyond)
                        );
                        let mut d =
                            overrides::on_edge(figure, plan.number, Code::G009, at, message);
                        overrides::measure(&mut d, "beyond", beyond);
                        found.push(d);
                        None
                    }
                },
                Err((why, off)) => {
                    let message = format!("{} cannot be drawn: {why}.", via.path);
                    let mut d = overrides::on_edge(figure, plan.number, Code::S017, at, message);
                    overrides::measure(&mut d, "off", off);
                    found.push(d);
                    None
                }
            }
        };
        let (from, to) = (meet(false, first), meet(true, last));
        // Placeholders keep the plan routed while the gaps settle without offsets. A plan
        // that has been given up stays so: only the offsets coming in bring it back.
        let (Some(from), Some(to)) = (from, to) else {
            plan.met = None;
            if let Some(way) = plan.ways.first_mut() {
                way.shape = Shape::Via;
            }
            continue;
        };
        plan.met = Some((from, to));
        if let Some(way) = plan.ways.first_mut() {
            (way.leave, way.enter) = (from.side, to.side);
        }
        if !strict {
            continue;
        }
        let on = |name: &Name, met: overrides::Met| {
            let line = border(frame(arrangement, name), met.side);
            if sideways(met.side) {
                (line, met.at)
            } else {
                (met.at, line)
            }
        };
        let through = via.value.iter().map(|p| (i64::from(p.x), i64::from(p.y)));
        let all: Vec<_> = std::iter::once(on(&decl.from.value, from))
            .chain(through)
            .chain(std::iter::once(on(&decl.to.value, to)))
            .collect();
        let corners = overrides::corners(&all);
        let legs = corners.len().saturating_sub(1);
        let length = |pair: Option<&[(i64, i64)]>| match pair {
            Some([a, b]) => sub(a.0, b.0)
                .saturating_abs()
                .saturating_add(sub(a.1, b.1).saturating_abs()),
            _ => 0,
        };
        let head = (length(corners.windows(2).last()), pen.head_leg(legs));
        let tail = (length(corners.windows(2).next()), pen.tail_leg());
        let tail = (legs > 1).then_some(("first leg, where it turns,", tail));
        for (which, (has, needs)) in
            std::iter::once(("last leg, for the arrowhead,", head)).chain(tail)
        {
            if has < needs {
                let short = sub(needs, has);
                let message = format!(
                    "The {which} of {} is {} units, {} short of the {} it needs.",
                    via.path,
                    there(has),
                    needed(short),
                    needed(needs)
                );
                let mut d = overrides::on_edge(figure, plan.number, Code::G010, at, message);
                overrides::measure(&mut d, "shortfall", short);
                found.push(d);
            }
        }
    }
    // Before the offsets are applied nothing is refused: a waypoint may meet only the nudged
    // box.
    if strict && !found.is_empty() {
        Err(found)
    } else {
        Ok(())
    }
}

/// Two plans that end on a side that takes one line, the earlier first; lines of one trunk are
/// one line where both leave by it or both arrive.
pub(super) fn crowded<'a>(
    measured: &Measured<'_>,
    plans: &[Plan<'a>],
) -> Option<(usize, usize, &'a Name, Side)> {
    let mut taken: BTreeMap<(&Name, u8, Option<i64>), (usize, bool)> = BTreeMap::new();
    for (p, plan) in plans.iter().enumerate() {
        let Some(way) = plan.way().filter(|w| w.shape != Shape::Via) else {
            continue;
        };
        for (name, side, arrives, row) in [
            (&plan.decl.from.value, way.leave, false, plan.rows[0]),
            (&plan.decl.to.value, way.enter, true, plan.rows[1]),
        ] {
            // A row takes one line on each side.
            if row.is_none() && !outline::single(measured, name, side) {
                continue;
            }
            let (first, first_arrives) = *taken
                .entry((name, side_key(side), row))
                .or_insert((p, arrives));
            let trunk = |q: usize| plans.get(q).and_then(|plan| plan.trunk.as_ref());
            let shared = matches!((trunk(first), trunk(p)), (Some(a), Some(b)) if a == b);
            // One end of one edge is no second line; both ends of a self-loop are.
            if (first, first_arrives) != (p, arrives) && !(shared && first_arrives == arrives) {
                return Some((first, p, name, side));
            }
        }
    }
    None
}

/// Moves a plan to its next way, or gives it up: false if it had been given up already, which
/// no caller picks.
pub(super) fn advance(
    measured: &Measured<'_>,
    plans: &mut [Plan<'_>],
    p: usize,
    lost: &mut Vec<Diagnostic>,
) -> bool {
    let Some(plan) = plans.get_mut(p).filter(|plan| plan.way().is_some()) else {
        return false;
    };
    plan.chosen = plan.chosen.saturating_add(1);
    if plan.way().is_none() {
        lost.push(no_route(measured, plan, true));
    }
    true
}
