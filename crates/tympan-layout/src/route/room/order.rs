//! The order of the ends along one side of a box.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use tympan_model::figure::{PortAt, Side};
use tympan_model::id::Name;

use crate::outline;
use crate::place::Measured;
use crate::ports::PortDir;
use crate::route::types::{Plan, Shape};

use super::sides::End;

/// For each paired reciprocal, how many of these ends are its own.
pub(super) fn pairs_among(plans: &[Plan<'_>], ends: &[End]) -> BTreeMap<usize, usize> {
    let mut counts: BTreeMap<usize, usize> = BTreeMap::new();
    for end in ends {
        if let Some(rec) = plans.get(end.plan).and_then(|p| p.reciprocal) {
            let n = counts.entry(rec.pair).or_insert(0);
            *n = n.saturating_add(1);
        }
    }
    counts
}

/// `In` before the two ends of a pair, and those before `Out`: in reading order.
fn rank(d: PortDir) -> u8 {
    match d {
        PortDir::In => 0,
        PortDir::Reciprocal(_) => 1,
        PortDir::Out => 2,
    }
}

/// What the order of one side's ends is judged by.
struct SideOrder<'a, 'p> {
    plans: &'a [Plan<'p>],
    pairs: BTreeMap<usize, usize>,
}

impl SideOrder<'_, '_> {
    /// Which way an end goes, as one of a pair when both ends of the pair are on this side.
    fn dir_of(&self, end: &End) -> PortDir {
        if let Some(rec) = self.plans.get(end.plan).and_then(|p| p.reciprocal)
            && self.pairs.get(&rec.pair).copied().unwrap_or(0) >= 2
        {
            return PortDir::Reciprocal(rec.pair);
        }
        if end.target {
            PortDir::In
        } else {
            PortDir::Out
        }
    }

    /// The order of the two ends of one pair, which does not follow from their bearings.
    fn compare_pair(&self, a: &End, b: &End) -> Option<Ordering> {
        let (PortDir::Reciprocal(pa), PortDir::Reciprocal(pb)) = (self.dir_of(a), self.dir_of(b))
        else {
            return None;
        };
        if pa != pb {
            return None;
        }
        let ra = self.plans.get(a.plan).and_then(|p| p.reciprocal)?;
        let rb = self.plans.get(b.plan).and_then(|p| p.reciprocal)?;
        if ra.first == rb.first {
            return None;
        }
        let (first_end, first_is_a) = if ra.first { (a, true) } else { (b, false) };
        let first_before =
            reciprocal_first_before_second(self.plans, first_end.plan, first_end.target);
        Some(if first_before == first_is_a {
            Ordering::Less
        } else {
            Ordering::Greater
        })
    }
}

/// Whether `first` (`p`) should precede `second` (`q`) along `side` for a paired reciprocal.
fn reciprocal_first_before_second(plans: &[Plan<'_>], p: usize, target_of_p: bool) -> bool {
    let Some(way) = plans.get(p).and_then(Plan::way) else {
        return true;
    };
    if way.shape != Shape::Elbow {
        return true;
    }
    let out_pos = |s: Side| matches!(s, Side::E | Side::S);
    if !target_of_p {
        !out_pos(way.enter)
    } else {
        !out_pos(way.leave)
    }
}

/// Whether nothing holds an end to a place of its own: no port the figure places, no row, no
/// waypoint and no loop.
fn loose(plans: &[Plan<'_>], end: &End) -> bool {
    let Some(plan) = plans.get(end.plan) else {
        return false;
    };
    let asked = if end.target {
        &plan.decl.to_end.port
    } else {
        &plan.decl.from_end.port
    };
    let fixed = plan.met.is_some()
        || plan.at_rows()
        || asked
            .as_ref()
            .is_some_and(|p| !matches!(p.value.at, PortAt::Auto));
    let is_loop = plan.way().is_some_and(|w| w.shape == Shape::Loop);
    !fixed && !is_loop
}

/// Classifies and sorts `ends` on one side: keeps paired reciprocals adjacent in non-crossing
/// order, partitions unfixed incoming ends before outgoing ends on flat mixed sides (ordered by
/// `Bearing` within each group), and returns the split index when an `In`/`Out` group gap applies.
pub(super) fn order_side_ends(
    measured: &Measured<'_>,
    name: &Name,
    side: Side,
    plans: &[Plan<'_>],
    ends: &mut [End],
) -> Option<usize> {
    // Identify reciprocal pairs that have BOTH ends on this side.
    let order = SideOrder {
        plans,
        pairs: pairs_among(plans, ends),
    };
    let is_plain_side =
        outline::spread(measured, name, side) && ends.iter().all(|end| loose(plans, end));
    let in_count = ends
        .iter()
        .filter(|e| order.dir_of(e) == PortDir::In)
        .count();
    let out_count = ends
        .iter()
        .filter(|e| order.dir_of(e) == PortDir::Out)
        .count();
    let has_recip = ends
        .iter()
        .any(|e| matches!(order.dir_of(e), PortDir::Reciprocal(_)));
    let mixed = is_plain_side && in_count > 0 && out_count > 0;

    // First sort by bearing (keeping reciprocal pairs adjacent in non-crossing canonical order,
    // and breaking identical-bearing ties with `In` before `Out`).
    ends.sort_by(|a, b| {
        if let Some(ord) = order.compare_pair(a, b) {
            return ord;
        }
        a.bearing
            .order(b.bearing)
            .then_with(|| rank(order.dir_of(a)).cmp(&rank(order.dir_of(b))))
            .then_with(|| a.plan.cmp(&b.plan))
    });

    if !mixed {
        return None;
    }

    // Check whether `In` and `Out` are already non-interleaved in bearing order (at most one
    // transition between `In` and `Out`). Never invert a 2-end side or already-grouped side,
    // since doing so adds crossings and breaks straight lines without reducing interleaving.
    let (transitions, split_at) = order.transitions(ends);
    if transitions <= 1 {
        return (!has_recip).then_some(split_at).flatten();
    }

    // Truly interleaved (>= 3 ends): partition into two non-interleaved groups (`In` before `Out`
    // in reading order, or `Out` before `In` if strictly fewer inversions against bearing order
    // when a straight line is involved), preserving bearing order within each group.
    ends.sort_by(|a, b| {
        if let Some(ord) = order.compare_pair(a, b) {
            return ord;
        }
        rank(order.dir_of(a))
            .cmp(&rank(order.dir_of(b)))
            .then_with(|| a.bearing.order(b.bearing))
            .then_with(|| a.plan.cmp(&b.plan))
    });
    (!has_recip).then_some(in_count)
}

impl SideOrder<'_, '_> {
    /// How often the ends change between `In` and `Out`, and where they last do.
    fn transitions(&self, ends: &[End]) -> (usize, Option<usize>) {
        let mut transitions = 0_usize;
        let mut split_at: Option<usize> = None;
        let mut prev_dir: Option<PortDir> = None;
        for (idx, end) in ends.iter().enumerate() {
            let d = self.dir_of(end);
            if !matches!(d, PortDir::In | PortDir::Out) {
                continue;
            }
            if prev_dir.is_some_and(|prev| prev != d) {
                transitions = transitions.saturating_add(1);
                split_at = Some(idx);
            }
            prev_dir = Some(d);
        }
        (transitions, split_at)
    }
}
