//! A channel is one gap of one grid with the routes that turn in it: which track each takes.
//!
//! **Order.** Routes are taken in edge order; each goes to the place among those already there
//! that makes the fewest crossings, the later place on a tie. So edge order decides wherever
//! crossings do not.
//!
//! **Tracks.** A route takes the first track after every earlier route (in that order) that it
//! would run into. Routes whose runs do not overlap share a track, so the two halves of a fork
//! turn on one line.
//!
//! **Rows.** Lines at the rows of tables cannot make way for one another by moving their ends, so
//! in a channel with one the order is the best there is, found over all sets of them. Past
//! [`EXACT`] routes it is mended instead: a route or two are taken out and put where they cost
//! less, for as long as that helps.

use crate::block::{add, sub};
use crate::route::count;

/// The most routes of a channel whose best order is found over all sets of them.
const EXACT: usize = 12;
/// The most routes of a channel whose order is mended, which takes the square of them and more.
const MENDED: usize = 24;

/// Where a route meets its track from one side of the gap.
#[derive(Clone, Copy)]
pub(crate) struct Leg {
    /// Where it is, measured along the gap.
    pub at: i64,
    /// Whether it is on the high side of the track (right or below).
    pub high: bool,
}

/// One route in a channel, or several that turn on one line, by their legs. Most have one leg on
/// each side; a line that goes back to the side it comes from has both on one.
#[derive(Clone)]
pub(crate) struct Run {
    pub legs: Vec<Leg>,
}

impl Run {
    /// A route that enters on the low side of the gap (left or above) and leaves on the high side.
    #[cfg(test)]
    fn through(low: i64, high: i64) -> Run {
        let leg = |at, high| Leg { at, high };
        Run {
            legs: vec![leg(low, false), leg(high, true)],
        }
    }

    fn on(&self, high: bool) -> impl Iterator<Item = i64> {
        self.legs
            .iter()
            .filter(move |leg| leg.high == high)
            .map(|leg| leg.at)
    }

    fn span(&self) -> (i64, i64) {
        let ats = || self.legs.iter().map(|leg| leg.at);
        (ats().min().unwrap_or(0), ats().max().unwrap_or(0))
    }

    fn holds(&self, at: i64) -> bool {
        let (from, to) = self.span();
        from <= at && at <= to
    }

    /// Whether a leg of this one on the high side is level with one of `other` on the low side.
    fn meets(&self, other: &Run, near: i64) -> bool {
        self.on(true)
            .any(|a| other.on(false).any(|b| sub(a, b).saturating_abs() < near))
    }
}

/// How bad it is to have `first` on a track nearer the low side than `second`: the crossings,
/// and a great deal for two legs that would lie along each other.
fn cost(first: &Run, second: &Run, near: i64) -> u64 {
    let over = second.on(false).filter(|&at| first.holds(at)).count();
    let under = first.on(true).filter(|&at| second.holds(at)).count();
    let crossings = count(over.saturating_add(under));
    let along = first.meets(second, near);
    crossings.saturating_add(if along { 1000 } else { 0 })
}

/// Whether two routes cannot turn on one track.
fn collide(first: &Run, second: &Run, near: i64) -> bool {
    let (a, b) = (first.span(), second.span());
    let overlap = a.0 < add(b.1, near) && b.0 < add(a.1, near);
    overlap || first.meets(second, near) || second.meets(first, near)
}

/// The place among `others`, in their order, where `run` costs least, the later on a tie, and
/// what it costs there.
fn best_place(run: &Run, others: &[&Run], near: i64) -> (u64, usize) {
    // The cost of each place, from the cost of the first by moving one route at a time.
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
    best
}

/// What an order costs.
fn cost_of(order: &[usize], runs: &[Run], near: i64) -> u64 {
    let ordered: Vec<&Run> = order.iter().filter_map(|&i| runs.get(i)).collect();
    let pairs = ordered.iter().enumerate().flat_map(|(n, &first)| {
        let after = ordered.iter().skip(n.saturating_add(1));
        after.map(move |&second| cost(first, second, near))
    });
    pairs.sum()
}

/// The order that costs least of all orders, or the one given where it costs no more. The best
/// order of a set ends in some run of it, after the best order of the others.
fn best_order(order: &mut Vec<usize>, runs: &[Run], near: i64) {
    let before: Vec<Vec<u64>> = runs
        .iter()
        .map(|last| runs.iter().map(|first| cost(first, last, near)).collect())
        .collect();
    let now = cost_of(order, runs, near);
    let sets = 1_usize << runs.len();
    let has = |set: usize, i: usize| (set >> i) & 1 == 1;
    // For each set the least cost, and the run that is last in an order that has it.
    let mut least: Vec<(u64, usize)> = Vec::with_capacity(sets);
    least.push((0, 0));
    for set in 1..sets {
        let mut best = (u64::MAX, 0);
        for (last, costs) in before.iter().enumerate().filter(|(i, _)| has(set, *i)) {
            let others = set & !(1 << last);
            let own = costs.iter().enumerate().filter(|(i, _)| has(others, *i));
            let rest = least.get(others).map_or(u64::MAX, |l| l.0);
            best = best.min((own.map(|(_, &c)| c).fold(rest, u64::saturating_add), last));
        }
        least.push(best);
    }
    let mut set = sets.saturating_sub(1);
    if least.get(set).is_none_or(|l| l.0 >= now) {
        return;
    }
    order.clear();
    while let Some(&(_, last)) = least.get(set).filter(|_| set > 0) {
        order.push(last);
        set &= !(1 << last);
    }
    order.reverse();
}

/// Takes `taken` neighbours out of the order at `from` and puts them back where the whole costs
/// less than `now`; whether anywhere did.
fn move_block(
    order: &mut Vec<usize>,
    now: &mut u64,
    runs: &[Run],
    near: i64,
    (from, taken): (usize, usize),
) -> bool {
    let mut rest = order.clone();
    let end = from.saturating_add(taken).min(order.len());
    let block: Vec<usize> = rest.drain(from..end).collect();
    let mut helped = false;
    for to in 0..=rest.len() {
        let mut tried = rest.clone();
        tried.splice(to..to, block.iter().copied());
        let cost = cost_of(&tried, runs, near);
        if cost < *now {
            (*order, *now, helped) = (tried, cost, true);
        }
    }
    helped
}

/// Takes runs out, one or two neighbours at a time, and puts them back where the whole costs
/// less, until nothing helps.
fn mend(order: &mut Vec<usize>, runs: &[Run], near: i64) {
    let mut now = cost_of(order, runs, near);
    let mut helped = now > 0;
    while helped {
        helped = false;
        for taken in 1..=2_usize {
            for from in 0..order.len() {
                helped |= move_block(order, &mut now, runs, near, (from, taken));
                if helped {
                    break;
                }
            }
        }
    }
}

/// The track of each run, counted from 0 on the low side, and the number of tracks. `near` is
/// the distance within which two strokes count as meeting; `rows`, that an end of one is at a row.
pub(crate) fn tracks(runs: &[Run], near: i64, rows: bool) -> (Vec<usize>, usize) {
    let mut order: Vec<usize> = Vec::with_capacity(runs.len());
    for (new, run) in runs.iter().enumerate() {
        let others: Vec<&Run> = order.iter().filter_map(|&i| runs.get(i)).collect();
        let (_, place) = best_place(run, &others, near);
        order.insert(place.min(order.len()), new);
    }
    if rows && runs.len() <= EXACT {
        best_order(&mut order, runs, near);
    } else if rows && runs.len() <= MENDED {
        mend(&mut order, runs, near);
    }
    let mut track = vec![0_usize; runs.len()];
    let mut count = 0;
    for (place, &i) in order.iter().enumerate() {
        let Some(run) = runs.get(i) else { continue };
        let after = order
            .iter()
            .take(place)
            .filter(|&&j| runs.get(j).is_some_and(|other| collide(other, run, near)))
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
        Run::through(low, high)
    }

    #[test]
    fn a_fork_turns_on_shared_tracks_and_does_not_cross() {
        // Ports 30, 40 and 60, 70 on a box, targets above and below.
        let runs = [run(30, -50), run(40, 0), run(60, 100), run(70, 150)];
        assert_eq!(tracks(&runs, 5, false), (vec![0, 1, 1, 0], 2));
    }

    #[test]
    fn legs_that_would_lie_along_each_other_are_ordered_apart() {
        // The first leaves the gap where the second enters it.
        let runs = [run(0, 50), run(50, 100)];
        assert_eq!(tracks(&runs, 5, false), (vec![1, 0], 2));
    }

    #[test]
    fn edge_order_decides_when_nothing_crosses() {
        let runs = [run(0, 20), run(10, 30)];
        assert_eq!(tracks(&runs, 2, false), (vec![1, 0], 2));
    }

    /// Every order of `n` things, one after another.
    fn orders(n: usize) -> Vec<Vec<usize>> {
        let mut all = vec![Vec::new()];
        for new in 0..n {
            all = all
                .iter()
                .flat_map(|order: &Vec<usize>| {
                    (0..=order.len()).map(|at| {
                        let mut order = order.clone();
                        order.insert(at, new);
                        order
                    })
                })
                .collect();
        }
        all
    }

    /// The order that lines at rows get costs no more than the best of all orders, for lines at
    /// rows both ways through a gap, C's on either side and joins among them.
    #[test]
    fn the_order_of_lines_at_rows_crosses_as_little_as_any_order() {
        let mut state = 7_u64;
        let mut next = |n: u64| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 33) % n
        };
        let (mut first, mut sum) = (0, 0);
        for round in 0..200 {
            let n = usize::try_from(5 + next(3)).expect("small");
            let runs: Vec<Run> = (0..n)
                .map(|_| {
                    let kind = next(8);
                    let legs = if kind == 7 { 3 } else { 2 };
                    let leg = |i: usize, at: u64| Leg {
                        at: i64::try_from(at * 26).expect("small"),
                        high: match kind {
                            5 => false,
                            6 => true,
                            _ => i == 1,
                        },
                    };
                    Run {
                        legs: (0..legs).map(|i| leg(i, next(14))).collect(),
                    }
                })
                .collect();
            let near = 10;
            let mut order = Vec::new();
            for (new, run) in runs.iter().enumerate() {
                let others: Vec<&Run> = order.iter().map(|&i: &usize| &runs[i]).collect();
                order.insert(best_place(run, &others, near).1, new);
            }
            first += cost_of(&order, &runs, near) % 1000;
            let mut mended = order.clone();
            mend(&mut mended, &runs, near);
            best_order(&mut order, &runs, near);
            let cost = cost_of(&order, &runs, near);
            assert!(cost <= cost_of(&mended, &runs, near));
            let all = orders(n);
            let least = all.iter().map(|o| cost_of(o, &runs, near)).min();
            assert_eq!(Some(cost), least, "round {round}");
            sum += cost % 1000;
        }
        assert!(
            sum < first,
            "{sum} crossings, {first} before the order is mended"
        );
    }
}
