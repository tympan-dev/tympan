//! Labels and finishes a routed figure, and tries other sides for the ends of a crowded one.

use tympan_kernel::{Rect, Role};
use tympan_model::diag::Diagnostic;
use tympan_model::placed::Placed;

use crate::block::sub;
use crate::grid::Demand;
use crate::place::{Arrangement, Measured};
use crate::scene;

use super::super::assign::{crowding_faults, rebalance_candidates, total_bends};
use super::super::coords::geometry;
use super::super::paint::{label, short_of_room};
use super::super::plans::{crowded, steer};
use super::super::types::{Geometry, Plan, ROUTING_LIMIT, Shape, Way};
use super::passes;
use super::settle::ROUNDS;
use super::sketch::{Sketch, conflict, sketch};

/// Labels, shifts margins, adds the figure key, and finishes a routed scene.
pub(super) fn finish_placed(
    measured: &Measured<'_>,
    arrangement: &mut Arrangement,
    drawn: Sketch,
    plans: &[Plan<'_>],
    found: &Geometry,
) -> Result<Placed, Vec<Diagnostic>> {
    let Sketch {
        mut out,
        edges,
        edge_plans,
        routed,
    } = drawn;
    label(
        measured,
        arrangement,
        &mut out,
        plans,
        found,
        &routed,
        &edge_plans,
    )?;
    let by = short_of_room(&out, arrangement.border, plans, found);
    if by != (0, 0) {
        scene::moved(arrangement, &mut out, by);
    }
    scene::zones_and_callouts(measured, arrangement, &mut out)?;
    scene::key(measured, arrangement, &mut out)?;
    scene::finish(measured, arrangement, out, edges)
}

/// The crossings of different lines, and the legs of all of them.
fn shape_of(placed: &Placed) -> (usize, usize) {
    let legs: Vec<_> = placed
        .scene()
        .items
        .iter()
        .filter(|i| i.role == Role::Segment)
        .map(|i| (i.edge, i.rect))
        .collect();
    let level = |r: Rect| sub(i64::from(r.x1), r.x0.into()) >= sub(i64::from(r.y1), r.y0.into());
    let crossings = legs
        .iter()
        .enumerate()
        .flat_map(|(n, a)| legs.iter().skip(n.saturating_add(1)).map(move |b| (a, b)))
        .filter(|((edge, a), (other, b))| {
            edge != other
                && level(*a) != level(*b)
                && a.x0 < b.x1
                && b.x0 < a.x1
                && a.y0 < b.y1
                && b.y0 < a.y1
        })
        .count();
    (crossings, legs.len())
}

/// How good the figure that stands is.
struct Score {
    faults: usize,
    bends: usize,
    crossings: usize,
}

/// The ways of a plan as they were before one was tried.
struct Before {
    chosen: usize,
    ways: usize,
    elbow: bool,
}

/// Gives plan `p` the way `way` to try.
fn put(plans: &mut [Plan<'_>], p: usize, way: Way) -> Option<Before> {
    let plan = plans.get_mut(p)?;
    let before = Before {
        chosen: plan.chosen,
        ways: plan.ways.len(),
        elbow: plan.way().is_some_and(|w| w.shape == Shape::Elbow),
    };
    plan.ways.push(way);
    plan.chosen = before.ways;
    Some(before)
}

fn take_back(plans: &mut [Plan<'_>], p: usize, before: &Before) {
    if let Some(plan) = plans.get_mut(p) {
        plan.ways.truncate(before.ways);
        plan.chosen = before.chosen;
    }
}

/// The most rounds of moves, and the most moves tried.
const MAX_ROUNDS: usize = 6;
const MAX_TRIALS: usize = 16;

/// The figure that stands while other sides are tried.
struct Rebalancing<'a, 'm> {
    measured: &'a Measured<'m>,
    least: &'a Demand,
    arrangement: &'a mut Arrangement,
    found: &'a mut Geometry,
    placed: &'a mut Placed,
    score: Score,
    trials: usize,
    work: &'a mut u64,
}

impl Rebalancing<'_, '_> {
    /// Whether no more is to be tried.
    fn spent(&self) -> bool {
        *self.work > ROUTING_LIMIT || self.trials >= MAX_TRIALS
    }

    /// Takes the first of the candidate moves that makes the figure better; false when none
    /// does.
    fn improve(&mut self, plans: &mut [Plan<'_>], candidates: Vec<(usize, Way)>) -> bool {
        for (p, way) in candidates {
            if self.spent() {
                break;
            }
            let Some(before) = put(plans, p, way) else {
                continue;
            };
            if self.try_one(plans, &before) {
                return true;
            }
            take_back(plans, p, &before);
        }
        false
    }

    /// Settles the plans with the move just put, and keeps the figure if it is better.
    fn try_one(&mut self, plans: &mut [Plan<'_>], before: &Before) -> bool {
        let faults = crowding_faults(plans);
        if faults >= self.score.faults || crowded(self.measured, plans).is_some() {
            return false;
        }
        self.trials = self.trials.saturating_add(1);
        let max_bends = if before.elbow {
            self.score.bends
        } else {
            self.score.bends.saturating_add(1)
        };
        let trial = try_plans(self.measured, self.least, plans, max_bends, self.work);
        let Some((arrangement, found, placed)) = trial.filter(|(_, _, placed)| passes(placed))
        else {
            return false;
        };
        let bends = total_bends(&found.points);
        let crossings = shape_of(&placed).0;
        if crossings > self.score.crossings || bends > max_bends {
            return false;
        }
        *self.arrangement = arrangement;
        *self.found = found;
        *self.placed = placed;
        self.score = Score {
            faults,
            bends,
            crossings,
        };
        true
    }
}

/// Runs a bounded local side-rebalancing pass when a flat side mixes directions or crowds `>= 3`
/// ends beside an open neighbour side, accepting only checker-clean moves that do not add
/// crossings or bends and strictly reduce crowding faults or bends.
pub(super) fn rebalance(
    measured: &Measured<'_>,
    least: &Demand,
    plans: &mut [Plan<'_>],
    (arrangement, found, placed): (&mut Arrangement, &mut Geometry, &mut Placed),
    work: &mut u64,
) {
    let faults = crowding_faults(plans);
    if faults == 0 {
        return;
    }
    let score = Score {
        faults,
        bends: total_bends(&found.points),
        crossings: shape_of(placed).0,
    };
    let mut best = Rebalancing {
        measured,
        least,
        arrangement,
        found,
        placed,
        score,
        trials: 0,
        work,
    };
    for _ in 0..MAX_ROUNDS {
        if best.spent() || best.score.faults == 0 {
            break;
        }
        let candidates = rebalance_candidates(measured, best.arrangement, plans);
        if candidates.is_empty() || !best.improve(plans, candidates) {
            break;
        }
    }
}

/// Settles one fixed `plans` selection and builds its finished `Placed` figure, returning `None`
/// if any route fails to draw or fails a check.
fn try_plans(
    measured: &Measured<'_>,
    least: &Demand,
    plans: &mut [Plan<'_>],
    max_bends: usize,
    work: &mut u64,
) -> Option<(Arrangement, Geometry, Placed)> {
    let mut demand = least.clone();
    let mut round = 0_usize;
    let (mut arrangement, found) = loop {
        let (arrangement, short) = measured.arrange_grown(&demand, false).ok()?;
        if !short.is_empty() {
            return None;
        }
        steer(measured, &arrangement, plans, false).ok()?;
        let found = geometry(measured, &arrangement, plans, work);
        if !found.misfits.is_empty() || *work > ROUTING_LIMIT {
            return None;
        }
        let mut more = demand.clone();
        more.cover(&found.need);
        round = round.saturating_add(1);
        if more == demand || round >= ROUNDS {
            break (arrangement, found);
        }
        demand = more;
    };
    if plans
        .iter()
        .enumerate()
        .any(|(p, plan)| plan.way().is_some() && found.points.get(p).is_none_or(Option::is_none))
        || total_bends(&found.points) > max_bends
    {
        return None;
    }
    let drawn = sketch(measured, &arrangement, plans, &found).ok()?;
    let clash = conflict(measured, &arrangement, &drawn, plans).ok()?;
    if clash.is_some() {
        return None;
    }
    let placed = finish_placed(measured, &mut arrangement, drawn, plans, &found).ok()?;
    Some((arrangement, found, placed))
}
