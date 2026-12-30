//! Top-level routing search: way selection, conflict resolution, stem fallback and settling.
//!
//! - **Inputs:** a [`Measured`] figure and a mutable routing work counter.
//! - **Outputs:** a kernel-checked [`Placed`] figure (scene + drawing) or routing [`Diagnostic`]s.
//! - **Preconditions:** orchestrates [`super::plans`], [`super::coords`], [`super::paint`] and
//!   [`super::refused`] up to [`ROUTING_LIMIT`].

mod finish;
mod meeting;
mod settle;
mod sketch;

use std::collections::BTreeSet;

use tympan_kernel::{admit, check};
use tympan_model::diag::Diagnostic;
use tympan_model::id::ItemRef;
use tympan_model::placed::Placed;

use crate::fork::{self, Fork};
use crate::place::Measured;

use super::assign::side_fanouts;
use super::plans::paired_reciprocal_edges;
use super::types::ROUTING_LIMIT;

use meeting::meeting_again;
use settle::place_as;

/// Places the figure with its edges. Return lines go round the nearest way and bends are
/// dear; where that leaves a figure the checker refuses and going without does not, the
/// figure is placed without. Then boxes with room in their rows are moved level with what
/// they are joined to, when that costs no crossing and no bend.
pub(crate) fn place(measured: &Measured<'_>, work: &mut u64) -> Result<Placed, Vec<Diagnostic>> {
    let placed = with_stems(measured, &BTreeSet::new(), work);
    // The checker excuses a stem only as far as its lines run together from their port: where
    // they part and meet again it refuses the figure. Drawing them apart is better than a
    // refusal, and so is it where one runs into another's head, so both are looked for, and the
    // drawing apart is taken if it draws clean.
    let apart = placed.as_ref().map(meeting_again).unwrap_or_default();
    if apart.is_empty() || *work > ROUTING_LIMIT {
        return placed;
    }
    let mut spent = *work;
    match with_stems(measured, &apart, &mut spent) {
        Ok(other) if passes(&other) && meeting_again(&other).is_empty() => {
            *work = spent;
            Ok(other)
        }
        _ => placed,
    }
}

/// The layout, with the edges of `apart` in no stem.
fn with_stems(
    measured: &Measured<'_>,
    apart: &BTreeSet<usize>,
    work: &mut u64,
) -> Result<Placed, Vec<Diagnostic>> {
    let grids: Vec<_> = measured
        .grids
        .iter()
        .map(|&(container, grid)| (container, grid.areas.value.areas()))
        .collect();
    let reciprocals = paired_reciprocal_edges(measured);
    let mut forks = fork::find(measured.figure, &grids);
    forks.retain(|fork| fork.edges.is_disjoint(apart) && fork.edges.is_disjoint(&reciprocals));
    let mut extra = side_fanouts(measured, &grids, &forks, &reciprocals);
    extra.retain(|fork| fork.edges.is_disjoint(apart));
    forks.extend(extra);
    // Where a box covers every target of its fork and straight lines reach them all without
    // the stem, they stay as they are.
    if forks.iter().any(|f| f.beside) {
        let mut spent = *work;
        let apart = choose(measured, &[], apart, &mut spent);
        if let Ok(apart) = &apart
            && passes(apart)
        {
            forks.retain(|f| !(f.beside && straight(apart, &f.edges)));
        }
        if forks.is_empty() {
            *work = spent;
            return apart;
        }
    }
    // A fork shares its stem or does not: where the checker refuses the figure with all of
    // them, one is given up as a whole, and then all.
    for given_up in std::iter::once(None).chain((0..forks.len()).map(Some)) {
        if forks.is_empty() || (forks.len() == 1 && given_up.is_some()) {
            break;
        }
        let out = given_up.map(|i| forks.remove(i));
        // What a refused attempt took is not held against the next.
        let mut spent = *work;
        let placed = choose(measured, &forks, apart, &mut spent);
        if let (Some(i), Some(out)) = (given_up, out) {
            forks.insert(i, out);
        }
        if placed.as_ref().is_ok_and(passes) {
            *work = spent;
            return placed;
        }
    }
    choose(measured, &[], apart, work)
}

/// Whether each of these edges is one straight line.
fn straight(placed: &Placed, edges: &BTreeSet<usize>) -> bool {
    let lines = placed.scene().edges.iter().filter(|edge| {
        edge.count == 1
            && matches!(
                placed.items().get(edge.first),
                Some(ItemRef::Edge(number)) if edges.contains(number)
            )
    });
    lines.count() == edges.len()
}

/// The layout of a figure with these forks.
fn choose(
    measured: &Measured<'_>,
    forks: &[Fork],
    apart: &BTreeSet<usize>,
    work: &mut u64,
) -> Result<Placed, Vec<Diagnostic>> {
    // Each way of choosing is tried with room and care for labels (air beside upright ones, the
    // padding kept, one side for the three of a line) and, where the checker refuses that,
    // without: none of these refuses a figure.
    let mut placed = place_as(measured, forks, apart, Kind::default(), work);
    let labelled = measured
        .figure
        .edges
        .iter()
        .any(|e| e.labels.main.is_some() || e.labels.from.is_some() || e.labels.to.is_some());
    for (plain, hugs) in [(false, false), (false, true), (true, true)] {
        for tight in [false, true] {
            if placed.as_ref().is_ok_and(passes) || *work > ROUTING_LIMIT {
                break;
            }
            let other = Kind { plain, hugs, tight };
            if other == Kind::default() || (tight && !labelled) {
                continue;
            }
            if let Ok(found) = place_as(measured, forks, apart, other, work)
                && passes(&found)
            {
                placed = Ok(found);
            }
        }
    }
    placed
}

/// How the ways of a figure are chosen.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
struct Kind {
    /// Without the preference for the side a line comes from.
    plain: bool,
    /// Straight lines may come as near a corner as a port may.
    hugs: bool,
    /// Labels get what keeps them clear, and no more.
    tight: bool,
}

/// Whether the checker finds nothing in a placed figure.
fn passes(placed: &Placed) -> bool {
    admit(placed.scene().clone()).is_ok_and(|scene| check(&scene).is_empty())
}
