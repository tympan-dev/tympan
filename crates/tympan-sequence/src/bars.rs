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

/// The level of the topmost bar of `who` at the step.
pub(crate) fn level(bars: &[Bar], who: usize, step: usize, at: At) -> Option<usize> {
    bars.iter()
        .filter(|b| b.who == who && b.from <= step && step <= b.to)
        .filter(|b| match at {
            At::All => true,
            At::Before => b.from != step,
            At::After => b.to != step,
        })
        .map(|b| b.level)
        .max()
}

/// How far the bars at a level reach left and right of their lifeline: each level further in
/// stands half a bar to the right.
pub(crate) fn reach(level: Option<usize>, width: i32) -> (i32, i32) {
    let half = width >> 1;
    match level {
        None => (0, 0),
        Some(level) => {
            let level = i32::try_from(level).unwrap_or(i32::MAX);
            (half, half.saturating_add(half.saturating_mul(level)))
        }
    }
}

/// How far the bars of `who` at a step reach left and right.
pub(crate) fn at(bars: &[Bar], who: usize, step: usize, which: At, width: i32) -> (i32, i32) {
    reach(level(bars, who, step, which), width)
}
