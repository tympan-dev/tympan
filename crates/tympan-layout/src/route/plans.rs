//! Per-edge routing plans, container-hierarchy lookup, waypoint steering and advancement.
//!
//! - **Inputs:** [`Measured`] figure and kit, detected [`Fork`]s, stem exclusions and (for
//!   steering) the current [`Arrangement`].
//! - **Outputs:** [`Plan`] list with ranked candidate [`Way`]s, steered waypoint endpoints,
//!   single-line side conflicts and next-way advancement.
//! - **Preconditions:** grid areas and box outlines are resolved in [`Measured`]; candidate ways
//!   and loop corners come from [`super::ways`] and [`super::loops`].
//!
//! [`Arrangement`]: crate::place::Arrangement
//! [`Way`]: super::types::Way

mod candidates;
mod reciprocal;
mod steer;

use std::collections::{BTreeMap, BTreeSet};

use tympan_model::diag::{Code, Diagnostic};
use tympan_model::figure::{Area, EdgeColor, EdgeDecl, Side};
use tympan_model::id::{ItemRef, Name};
use tympan_model::kit::{ColorRole, EdgeStyle};
use tympan_model::near;

use crate::fork::Fork;
use crate::outline;
use crate::overrides;
use crate::place::Measured;
use crate::ports::side_key;

use super::refused::{diagnostic, no_place, no_route, shut_sides};
use super::types::{Pen, Plan, Shape};
use super::ways::{has_gap, own_area};

use candidates::{Routed, Survey, Ways};

pub(super) use reciprocal::paired_reciprocal_edges;
pub(super) use steer::steer;

/// Whether an edge has no manual port, lane, waypoint, trunk, or row override and connects two
/// distinct boxes, making it eligible for reciprocal pairing.
pub(super) fn is_bare_reciprocal_candidate(decl: &EdgeDecl) -> bool {
    decl.from.value != decl.to.value
        && decl.from_end.port.is_none()
        && decl.to_end.port.is_none()
        && decl.routing.lane.is_none()
        && decl.routing.via.is_none()
        && decl.routing.trunk.is_none()
        && decl.row(false).is_none()
        && decl.row(true).is_none()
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
    match &decl.look.color {
        Some(name) => kit.palette.colors.get(&name.value).copied(),
        None => {
            let mode = measured
                .figure
                .style
                .edge_color
                .as_ref()
                .map_or(EdgeColor::Neutral, |c| c.value);
            let end = match mode {
                EdgeColor::Neutral => return Some(kit.palette.neutral),
                EdgeColor::Target => &decl.to.value,
                EdgeColor::Source => &decl.from.value,
            };
            // A container's quiet style colour is for its border, so only one the figure names
            // counts.
            Some(measured.boxes.get(end).map_or(kit.palette.neutral, |b| {
                let own = b.decl.look.color.is_some()
                    || (b.decl.inside.container.is_none() && b.coloured);
                if own { b.color } else { kit.palette.neutral }
            }))
        }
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

/// The kit's style and colour for an edge; what the kit does not have is added to `found`.
fn roles<'a>(
    measured: &Measured<'a>,
    number: usize,
    decl: &EdgeDecl,
    found: &mut Vec<Diagnostic>,
) -> Option<(&'a EdgeStyle, ColorRole)> {
    let kit = measured.kit;
    let mut unknown = |kind: &str, name: &Name, ending: String, path: &str, span| {
        let mut d = Diagnostic::new(
            Code::K003,
            format!(
                "The kit '{}' has no {kind} '{name}'{ending}",
                kit.identity.name
            ),
        );
        let item = ItemRef::Edge(number);
        d.subjects
            .push(measured.figure.subject(Some(&item), path, span));
        found.push(d);
    };
    let style = match &decl.look.style {
        Some(name) => kit.edge_style(name.value.as_str()).or_else(|| {
            let ending = near::ending(name.value.as_str(), kit.edge_style_names());
            unknown("edge style", &name.value, ending, &name.path, name.span);
            None
        }),
        None => Some(&kit.edges.default),
    };
    let color = edge_color(measured, decl);
    if color.is_none()
        && let Some(name) = &decl.look.color
    {
        let ending = kit.color_ending(name.value.as_str());
        unknown("colour", &name.value, ending, &name.path, name.span);
    }
    Some((style?, color?))
}

/// The grid an edge is routed in and the boxes of it at its ends, for a self-loop its own;
/// why it has none is added to `found`.
fn grid_of<'a>(
    measured: &Measured<'a>,
    number: usize,
    decl: &'a EdgeDecl,
    found: &mut Vec<Diagnostic>,
) -> Option<(Option<&'a Name>, &'a Area, &'a Area)> {
    let (from, to) = (&decl.from.value, &decl.to.value);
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
        return None;
    };
    if let Some(l) = &decl.routing.lane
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
        return None;
    }
    Some((grid, a, b))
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
    let mut survey = Survey::new(measured, plain);
    let mut found = Vec::new();
    let mut plans = Vec::new();
    for (number, decl) in edges.iter().enumerate() {
        let (from, to) = (&decl.from.value, &decl.to.value);
        let Some((style, color)) = roles(measured, number, decl, &mut found) else {
            continue;
        };
        let Some((grid, a, b)) = grid_of(measured, number, decl, &mut found) else {
            continue;
        };
        if let (Some(via), Some(l)) = (&decl.routing.via, &decl.routing.lane) {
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
        let rows = [false, true].map(|target| {
            let end = if target { to } else { from };
            measured.row_of(end, decl.row(target)?)
        });
        let edge = Routed {
            number,
            decl,
            grid,
            outer: (a, b),
            rows,
        };
        let fork_of = forks.iter().find(|f| f.edges.contains(&number));
        let Ways { ways, tried, shut } = survey.ways(&edge, fork_of);
        let plan = Plan {
            plain,
            hugs: false,
            tight: false,
            met: None,
            reciprocal: None,
            number,
            decl,
            trunk: survey
                .trunk(decl, fork_of)
                .filter(|_| !apart.contains(&number)),
            grid,
            outer: (a, b),
            pen: Pen::new(style, kit.spacing.lane_pitch, decl, &kit.edges.default),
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
        reciprocal::pair_reciprocals(measured, &mut plans);
        Ok(plans)
    } else {
        Err(found)
    }
}
