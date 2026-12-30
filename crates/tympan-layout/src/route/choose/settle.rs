//! One search for the ways of a figure: arrange, draw, find what is in the way, move one plan
//! on, and again until nothing is.

use std::collections::BTreeSet;

use tympan_kernel::{Edge, Rule, admit, check};
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::figure::Side;
use tympan_model::id::Name;
use tympan_model::placed::Placed;

use crate::fork::Fork;
use crate::grid::Demand;
use crate::of_file;
use crate::place::{Arrangement, Measured};
use crate::ports::sideways;
use crate::scene::{self, Out};

use super::super::coords::geometry;
use super::super::paint::draw;
use super::super::plans::{advance, crowded, plans, steer};
use super::super::refused::{Full, misfit, no_place, no_progress, over_limit};
use super::super::types::{Geometry, Plan, ROUTING_LIMIT, Shape, Way, frame};
use super::finish::{finish_placed, rebalance};
use super::{Kind, passes};

/// How often the figure is arranged again before the demand is taken as settled.
pub(super) const ROUNDS: usize = 8;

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
    let neutral = measured.kit.neutral.line;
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

/// A line that was to run straight between two boxes which are level no longer, one well
/// above the other, turns once instead: it leaves sideways and enters from below or above.
fn turn_up(baseline: &Arrangement, arrangement: &Arrangement, plans: &mut [Plan<'_>]) {
    // A row takes no line from above or below.
    for plan in plans.iter_mut().filter(|plan| plan.rows[1].is_none()) {
        let straight = plan
            .ways
            .iter()
            .find(|w| w.shape == Shape::Straight && sideways(w.leave));
        let Some(&way) = straight else { continue };
        let was_from = frame(baseline, &plan.decl.from.value);
        let was_to = frame(baseline, &plan.decl.to.value);
        if was_to.y1 < was_from.y0 || was_to.y0 > was_from.y1 {
            continue;
        }
        let from = frame(arrangement, &plan.decl.from.value);
        let to = frame(arrangement, &plan.decl.to.value);
        let enter = if to.y1 < from.y0 {
            Side::S
        } else if to.y0 > from.y1 {
            Side::N
        } else {
            continue;
        };
        plan.ways.insert(
            0,
            Way {
                leave: way.leave,
                enter,
                shape: Shape::Elbow,
            },
        );
    }
}

/// One arrangement and the routes it gives the chosen ways.
struct Attempt {
    arrangement: Arrangement,
    found: Geometry,
    demand: Demand,
    /// The pinned sizes that are smaller than what the ways ask.
    short: Vec<Diagnostic>,
}

/// The ways of a figure while they are chosen.
struct Search<'a, 'm, 'p> {
    measured: &'a Measured<'m>,
    plans: Vec<Plan<'p>>,
    /// Why the edges that were given up have no route.
    lost: Vec<Diagnostic>,
    work: &'a mut u64,
}

impl Search<'_, '_, '_> {
    /// The ways are chosen, and the gaps and box sizes settled, with no box nudged: arranges
    /// again until the routes ask for no more.
    fn grow(&mut self, least: &Demand) -> Result<Attempt, Vec<Diagnostic>> {
        let measured = self.measured;
        let mut demand = least.clone();
        let mut round = 0_usize;
        loop {
            // What the ways tried here ask for may be more than a pinned size has. They
            // are judged at the size they ask for all the same: a way that is then given
            // up takes its demand with it, and the pinned size is refused only if the ways
            // that stay need more.
            let (arrangement, short) = measured.arrange_grown(&demand, false)?;
            steer(measured, &arrangement, &mut self.plans, false)?;
            let found = geometry(measured, &arrangement, &self.plans, self.work);
            let mut more = demand.clone();
            more.cover(&found.need);
            round = round.saturating_add(1);
            if more == demand || round >= ROUNDS || *self.work > ROUTING_LIMIT {
                return Ok(Attempt {
                    arrangement,
                    found,
                    demand,
                    short,
                });
            }
            demand = more;
        }
    }

    /// Arranges with the sizes held and the offsets applied.
    fn held(&mut self, demand: &Demand) -> Result<Attempt, Vec<Diagnostic>> {
        let measured = self.measured;
        let arrangement = measured.arrange(demand, true)?;
        steer(measured, &arrangement, &mut self.plans, true)?;
        let found = geometry(measured, &arrangement, &self.plans, self.work);
        Ok(Attempt {
            arrangement,
            found,
            demand: demand.clone(),
            short: Vec::new(),
        })
    }

    /// The plans whose way has no route here, or with the sizes held no room.
    fn stuck(&self, attempt: &Attempt, held: bool, waits: bool) -> Vec<usize> {
        let judged = |plan: &Plan<'_>| {
            plan.way()
                .is_some_and(|w| !(waits && w.shape == Shape::Via))
        };
        self.plans
            .iter()
            .enumerate()
            .filter(|(p, plan)| {
                judged(plan)
                    && attempt.found.points.get(*p).is_some_and(|points| {
                        points.as_ref().is_none_or(|points| {
                            held && unroomed(plan, &attempt.arrangement, points)
                        })
                    })
            })
            .map(|(p, _)| p)
            .collect()
    }

    /// Moves every stuck plan on; `short` is the answer where one cannot.
    fn move_stuck(
        &mut self,
        stuck: Vec<usize>,
        short: &[Diagnostic],
    ) -> Result<(), Vec<Diagnostic>> {
        let mut moved_plans = BTreeSet::new();
        for p in stuck {
            if moved_plans.contains(&p) {
                continue;
            }
            if !self.advance_pair(p, &mut moved_plans) {
                return Err(if short.is_empty() {
                    no_progress(self.measured)
                } else {
                    short.to_vec()
                });
            }
        }
        Ok(())
    }

    fn way_is(&self, p: usize, shape: impl Fn(Shape) -> bool) -> bool {
        self.plans
            .get(p)
            .and_then(Plan::way)
            .is_some_and(|w| shape(w.shape))
    }

    /// Two plans end on a side that takes one line: moves one on, or gives the later one up.
    fn uncrowd(
        &mut self,
        (early, late, name, side): (usize, usize, &Name, Side),
    ) -> Result<(), Vec<Diagnostic>> {
        let movable = |p: usize| {
            self.plans
                .get(p)
                .is_some_and(|plan| plan.chosen.saturating_add(1) < plan.ways.len())
        };
        let is_straight = |p: usize| self.way_is(p, |shape| shape == Shape::Straight);
        let which = if is_straight(late) && !is_straight(early) && movable(early) {
            Some(early)
        } else if movable(late) {
            Some(late)
        } else {
            Some(early).filter(|&p| movable(p))
        };
        if let Some(p) = which {
            if !self.advance_pair(p, &mut BTreeSet::new()) {
                return Err(no_progress(self.measured));
            }
        } else {
            let holder = self.plans.get(early).map_or(0, |plan| plan.number);
            if let Some(plan) = self.plans.get_mut(late) {
                plan.chosen = plan.ways.len();
                let why = Full::Held { name, side, holder };
                self.lost.push(no_place(self.measured, plan, &why));
            }
        }
        Ok(())
    }

    /// Moves on one of two plans whose routes clash.
    fn part(&mut self, (a, b): (usize, Option<usize>)) -> Result<(), Vec<Diagnostic>> {
        let movable = |p: usize| {
            // A loop's other corners are for when it cannot be drawn: in a collision
            // the other edge gives way first.
            self.plans.get(p).is_some_and(|plan| {
                plan.chosen.saturating_add(1) < plan.ways.len()
                    && plan.decl.from.value != plan.decl.to.value
            })
        };
        let is_straight = |p: usize| self.way_is(p, |shape| shape == Shape::Straight);
        let is_around =
            |p: usize| self.way_is(p, |shape| matches!(shape, Shape::Detour | Shape::Lane(_)));
        let (early, late) = b.map_or((a, a), |b| (a.min(b), a.max(b)));
        let which = if movable(early) && ((is_straight(late) && is_around(early)) || !movable(late))
        {
            early
        } else {
            late
        };
        if !self.advance_pair(which, &mut BTreeSet::new()) {
            return Err(no_progress(self.measured));
        }
        Ok(())
    }

    /// Advances plan `p`, keeping a synchronized paired reciprocal partner on the same corridor
    /// index when both are still advancing together.
    fn advance_pair(&mut self, p: usize, moved: &mut BTreeSet<usize>) -> bool {
        let (measured, plans, lost) = (self.measured, &mut self.plans, &mut self.lost);
        let partner = plans.get(p).and_then(|plan| {
            let rec = plan.reciprocal?;
            let other = plans.get(rec.partner)?;
            (other.chosen == plan.chosen && other.chosen.saturating_add(1) < other.ways.len())
                .then_some(rec.partner)
        });
        if !advance(measured, plans, p, lost) {
            return false;
        }
        moved.insert(p);
        if let Some(q) = partner
            && !moved.contains(&q)
        {
            let _ = advance(measured, plans, q, lost);
            moved.insert(q);
        }
        true
    }

    /// The figure with every route drawn and nothing in the way, rebalanced where the sizes
    /// were free.
    fn finish(
        &mut self,
        least: &Demand,
        attempt: Attempt,
        sketch: Sketch,
        held: bool,
    ) -> Result<Placed, Vec<Diagnostic>> {
        let measured = self.measured;
        let Attempt {
            mut arrangement,
            mut found,
            ..
        } = attempt;
        let mut best = finish_placed(measured, &mut arrangement, sketch, &self.plans, &found)?;
        if !nudged(measured) && !held && passes(&best) {
            rebalance(
                measured,
                least,
                &mut self.plans,
                (&mut arrangement, &mut found, &mut best),
                self.work,
            );
        }
        Ok(best)
    }
}

pub(super) fn place_as(
    measured: &Measured<'_>,
    forks: &[Fork],
    apart: &BTreeSet<usize>,
    Kind { plain, hugs, tight }: Kind,
    work: &mut u64,
) -> Result<Placed, Vec<Diagnostic>> {
    let mut plans = plans(measured, plain, forks, apart)?;
    for plan in &mut plans {
        plan.hugs = hugs;
        plan.tight = tight;
    }
    let least = Demand::default();
    let (baseline, initial, _) = measured.arrange_pair(&least, false)?;
    turn_up(&baseline, &initial, &mut plans);
    let mut search = Search {
        measured,
        plans,
        lost: Vec::new(),
        work,
    };
    // The ways are chosen, and the gaps and box sizes settled, with no box nudged; then the
    // offsets are applied with those sizes held, so that a nudge moves nothing it does not
    // name. Only an edge that no longer fits takes another way.
    let mut held: Option<Demand> = None;
    // Every turn of the loop returns, moves a plan on to its next way, or holds the sizes; a
    // plan moves only forward until the offsets are applied, which happens once.
    loop {
        let attempt = match &held {
            Some(demand) => search.held(demand)?,
            None => search.grow(&least)?,
        };
        if *search.work > ROUTING_LIMIT {
            return Err(over_limit(measured, search.lost));
        }
        // A waypoint may meet only the nudged box, so those are judged with the offsets.
        let waits = held.is_none() && nudged(measured);
        if !waits && held.is_none() {
            steer(measured, &attempt.arrangement, &mut search.plans, true)?;
        }
        if held.is_none() && !attempt.found.misfits.is_empty() {
            return Err(misfits(measured, &attempt.found));
        }

        let stuck = search.stuck(&attempt, held.is_some(), waits);
        if !stuck.is_empty() {
            search.move_stuck(stuck, &attempt.short)?;
            continue;
        }

        if let Some(crowd) = crowded(measured, &search.plans) {
            search.uncrowd(crowd)?;
            continue;
        }

        let drawn = sketch(
            measured,
            &attempt.arrangement,
            &search.plans,
            &attempt.found,
        )?;
        let clash = conflict(measured, &attempt.arrangement, &drawn, &search.plans)?;
        if clash.is_none() && !attempt.short.is_empty() {
            return Err(attempt.short);
        }
        match clash {
            Some(clash) => search.part(clash)?,
            None if waits => {
                // An offset may open a way that was shut.
                for plan in &mut search.plans {
                    if plan.way().is_none() {
                        plan.chosen = 0;
                    }
                }
                search.lost.clear();
                held = Some(attempt.demand);
            }
            None if search.lost.is_empty() => {
                return search.finish(&least, attempt, drawn, held.is_some());
            }
            None => return without_edges(measured, &attempt.arrangement, search.lost),
        }
    }
}

/// What the pinned gaps lack.
fn misfits(measured: &Measured<'_>, found: &Geometry) -> Vec<Diagnostic> {
    found
        .misfits
        .iter()
        .map(|(grid, columns, gap, size, least)| {
            misfit(measured, grid.as_ref(), *columns, *gap, *size, *least)
        })
        .collect()
}

/// Whether a route takes a lane the figure did not ask for and leaves the canvas: with the
/// sizes held, no room was made for it.
fn unroomed(plan: &Plan<'_>, arrangement: &Arrangement, points: &[(i64, i64)]) -> bool {
    let canvas = arrangement.canvas;
    plan.decl.lane.is_none()
        && plan
            .way()
            .is_some_and(|w| matches!(w.shape, Shape::Lane(_)))
        && points
            .iter()
            .any(|&(x, y)| x < 0 || y < 0 || x >= i64::from(canvas.x1) || y >= i64::from(canvas.y1))
}

/// Whether any box is nudged.
fn nudged(measured: &Measured<'_>) -> bool {
    measured.figure.boxes.iter().any(|b| b.offset.is_some())
}

/// The answer when edges have no route. If nudged boxes overlap or leave their place, that
/// is the fault to report, and the checker finds and measures it: the boxes alone are
/// returned, which cannot pass. Otherwise the lost edges are the answer.
fn without_edges(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    lost: Vec<Diagnostic>,
) -> Result<Placed, Vec<Diagnostic>> {
    if !nudged(measured) || !measured.figure.allows.is_empty() {
        return Err(lost);
    }
    let (out, _) = scene::boxes(measured, arrangement)?;
    let alone = scene::scene(measured, arrangement, out.items.clone(), Vec::new());
    let broken = admit(alone).is_ok_and(|scene| {
        check(&scene).iter().any(|f| {
            matches!(
                f.rule,
                Rule::OutsideCanvas | Rule::OutsideParent | Rule::BoxOverlap
            )
        })
    });
    if broken {
        scene::finish(measured, arrangement, out, Vec::new())
    } else {
        Err(lost)
    }
}
