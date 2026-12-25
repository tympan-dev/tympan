//! Where the activation bars are at a step, and how far one reaches from its lifeline.

use tympan_model::sequence::Bar;

/// Which bars of a step are asked about.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum At {
    /// Every bar running at the step, those that start or end there with them.
    All,
    /// Without those that start at it: where a message to oneself leaves.
    Before,
    /// Without those that end at it: where a message to oneself comes back.
    After,
}

/// How far a bar at `level` reaches left and right of its lifeline: each level further in
/// stands half a bar to the right. Left is below nothing where it stands right of the lifeline.
pub(crate) fn reach(level: usize, width: i32) -> (i32, i32) {
    let half = width >> 1;
    let over = half.saturating_mul(i32::try_from(level).unwrap_or(i32::MAX));
    (half.saturating_sub(over), half.saturating_add(over))
}

/// How far the bars of `who` at a step reach left and right, as an arrow finds them; nothing
/// where none runs. A bar whose lower ones have ended stands alone, away from the lifeline.
pub(crate) fn at(bars: &[Bar], who: usize, step: usize, which: At, width: i32) -> (i32, i32) {
    bars.iter()
        .filter(|b| b.who == who && b.from <= step && step <= b.to)
        .filter(|b| match which {
            At::All => true,
            At::Before => b.from != step,
            At::After => b.to != step,
        })
        .map(|b| reach(b.level, width))
        .reduce(|a, b| (a.0.max(b.0), a.1.max(b.1)))
        .unwrap_or((0, 0))
}
