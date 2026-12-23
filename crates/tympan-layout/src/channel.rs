//! A channel is one gap of one grid with the routes that turn in it: which track each takes.
//!
//! **Order.** Routes are taken in edge order; each goes to the place among those already there
//! that makes the fewest crossings, the later place on a tie. So edge order decides wherever
//! crossings do not.
//!
//! **Tracks.** A route takes the first track after every earlier route (in that order) that it
//! would run into. Routes whose runs do not overlap share a track, so the two halves of a fork
//! turn on one line.

use crate::block::{add, sub};

/// One route in a channel, by where it enters on the low side of the gap (left or above) and
/// leaves on the high side, both measured along the gap.
#[derive(Clone, Copy)]
pub(crate) struct Run {
    pub low: i64,
    pub high: i64,
}

impl Run {
    fn span(self) -> (i64, i64) {
        (self.low.min(self.high), self.low.max(self.high))
    }

    fn holds(self, at: i64) -> bool {
        let (from, to) = self.span();
        from <= at && at <= to
    }
}

/// How bad it is to have `first` on a track nearer the low side than `second`: the crossings,
/// and a great deal for two legs that would lie along each other.
fn cost(first: Run, second: Run, near: i64) -> u64 {
    let crossings =
        u64::from(first.holds(second.low)).saturating_add(u64::from(second.holds(first.high)));
    let along = sub(first.high, second.low).saturating_abs() < near;
    crossings.saturating_add(if along { 1000 } else { 0 })
}

/// Whether two routes cannot turn on one track.
fn collide(first: Run, second: Run, near: i64) -> bool {
    let (a, b) = (first.span(), second.span());
    let overlap = a.0 < add(b.1, near) && b.0 < add(a.1, near);
    overlap
        || sub(first.high, second.low).saturating_abs() < near
        || sub(second.high, first.low).saturating_abs() < near
}

/// The track of each run, counted from 0 on the low side, and the number of tracks. `near` is
/// the distance within which two strokes count as meeting.
pub(crate) fn tracks(runs: &[Run], near: i64) -> (Vec<usize>, usize) {
    let mut order: Vec<usize> = Vec::with_capacity(runs.len());
    for (new, &run) in runs.iter().enumerate() {
        // The cost of each place, from the cost of the first by moving one route at a time.
        let others: Vec<Run> = order.iter().filter_map(|&i| runs.get(i).copied()).collect();
        let mut total: u64 = others.iter().map(|&other| cost(run, other, near)).sum();
        let mut best = (total, 0);
        for (before, &other) in others.iter().enumerate() {
            total = total
                .saturating_sub(cost(run, other, near))
                .saturating_add(cost(other, run, near));
            if total <= best.0 {
                best = (total, before.saturating_add(1));
            }
        }
        order.insert(best.1.min(order.len()), new);
    }
    let mut track = vec![0_usize; runs.len()];
    let mut count = 0;
    for (place, &i) in order.iter().enumerate() {
        let Some(&run) = runs.get(i) else { continue };
        let after = order
            .iter()
            .take(place)
            .filter(|&&j| runs.get(j).is_some_and(|&other| collide(other, run, near)))
            .filter_map(|&j| track.get(j).map(|t| t.saturating_add(1)))
            .max()
            .unwrap_or(0);
        if let Some(t) = track.get_mut(i) {
            *t = after;
        }
        count = count.max(after.saturating_add(1));
    }
    (track, count)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(low: i64, high: i64) -> Run {
        Run { low, high }
    }

    #[test]
    fn a_fork_turns_on_shared_tracks_and_does_not_cross() {
        // Ports 30, 40 and 60, 70 on a box, targets above and below.
        let runs = [run(30, -50), run(40, 0), run(60, 100), run(70, 150)];
        assert_eq!(tracks(&runs, 5), (vec![0, 1, 1, 0], 2));
    }

    #[test]
    fn legs_that_would_lie_along_each_other_are_ordered_apart() {
        // The first leaves the gap where the second enters it.
        let runs = [run(0, 50), run(50, 100)];
        assert_eq!(tracks(&runs, 5), (vec![1, 0], 2));
    }

    #[test]
    fn edge_order_decides_when_nothing_crosses() {
        let runs = [run(0, 20), run(10, 30)];
        assert_eq!(tracks(&runs, 2), (vec![1, 0], 2));
    }
}
