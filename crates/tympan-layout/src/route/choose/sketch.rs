//! The routes of one arrangement drawn, and the first thing in their way.

use tympan_kernel::{Edge, Rule, admit, check};
use tympan_model::diag::{Code, Diagnostic};

use crate::of_file;
use crate::place::{Arrangement, Measured};
use crate::scene::{self, Out};

use super::super::paint::draw;
use super::super::types::{Geometry, Plan};

/// The routes of one arrangement as drawn, before their labels.
pub(super) struct Sketch {
    pub(super) out: Out,
    pub(super) edges: Vec<Edge>,
    /// The plan of each edge.
    pub(super) edge_plans: Vec<usize>,
    /// The plans with a way.
    pub(super) routed: Vec<usize>,
}

/// Draws the boxes and the routes of an arrangement.
pub(super) fn sketch(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    plans: &[Plan<'_>],
    found: &Geometry,
) -> Result<Sketch, Vec<Diagnostic>> {
    let routed: Vec<usize> = plans
        .iter()
        .enumerate()
        .filter(|(_, plan)| plan.way().is_some())
        .map(|(p, _)| p)
        .collect();
    let (mut out, indexes) = scene::boxes(measured, arrangement)?;
    let neutral = measured.kit.palette.neutral.line;
    let (edges, edge_plans) = draw(&mut out, &indexes, plans, found, neutral);
    if out.items.len() > tympan_kernel::scene::ITEM_LIMIT {
        return Err(vec![of_file(
            measured.figure,
            Code::S016,
            format!(
                "The figure draws {} items; the most is {}.",
                out.items.len(),
                tympan_kernel::scene::ITEM_LIMIT
            ),
        )]);
    }
    Ok(Sketch {
        out,
        edges,
        edge_plans,
        routed,
    })
}

/// The first two plans (as indexes) whose routes break a rule of the checker; the second is
/// absent when one route breaks it against a box or a label.
pub(super) fn conflict(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    sketch: &Sketch,
    plans: &[Plan<'_>],
) -> Result<Option<(usize, Option<usize>)>, Vec<Diagnostic>> {
    let out = &sketch.out;
    let scene = scene::scene(
        measured,
        arrangement,
        out.items.clone(),
        sketch.edges.clone(),
    );
    let admitted = admit(scene).map_err(|refusal| {
        vec![of_file(
            measured.figure,
            Code::I001,
            format!("Routing built a scene that is not well formed: {refusal:?}."),
        )]
    })?;
    let plan_of = |item: usize| {
        let edge = out.items.get(item)?.edge?;
        sketch.edge_plans.get(edge).copied()
    };
    let found = check(&admitted)
        .into_iter()
        .filter(|f| {
            matches!(
                f.rule,
                Rule::EdgeThroughBox | Rule::EdgeOverlap | Rule::EdgeOverLabel | Rule::RouteBroken
            )
        })
        .find_map(|f| {
            let a = plan_of(f.a);
            let b = f.b.and_then(plan_of).filter(|&b| Some(b) != a);
            let a = a?;
            // A route through waypoints stays as written: another moves out of its way if it
            // can, and the checker judges the rest.
            let written = |p: usize| plans.get(p).is_some_and(|plan| plan.met.is_some());
            let other = |p: usize| {
                plans.get(p).is_some_and(|plan| {
                    plan.met.is_none() && plan.chosen.saturating_add(1) < plan.ways.len()
                })
            };
            if written(a) || b.is_some_and(written) {
                let moved = [Some(a), b].into_iter().flatten().find(|&p| other(p));
                moved.map(|p| (p, None))
            } else {
                Some((a, b))
            }
        });
    Ok(found)
}
