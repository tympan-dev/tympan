//! The distances between lifelines ([sequence RFC, "Design and boundaries", "Spacing"]).
//!
//! [sequence RFC, "Design and boundaries", "Spacing"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-sequence.md#design-and-boundaries

use tympan_model::kit::Kit;
use tympan_model::sequence::{Message, Sequence, StepKind};

use crate::measure::Measured;
use crate::{add, even_up, half, sub};

/// Between a self message's loop and its words.
pub(crate) const LOOP_WORDS: i32 = 8 * 1024;

pub(crate) struct Spaced {
    /// Between lifeline `n` and the next.
    pub gaps: Vec<i32>,
    /// What stands left of the first lifeline, and right of the last.
    pub left: i32,
    pub right: i32,
    /// For each step, the gap its words stand in.
    pub words: Vec<usize>,
}

/// The gap between `low` and `high` for words `width` wide: of those that hold them, the one
/// nearest the arrow's middle, the sender's side on a tie; else the nearest of all, which the
/// caller widens.
fn choose(gaps: &[i32], message: &Message, width: i32) -> usize {
    let (low, high) = (message.from.min(message.to), message.from.max(message.to));
    let before = |n: usize| gaps.iter().take(n).fold(0, |sum, &g| add(sum, g));
    let middle = half(add(before(low), before(high)));
    let key = |&n: &usize| {
        let own = add(before(n), half(gaps.get(n).copied().unwrap_or(0)));
        let far = sub(own, middle).saturating_abs();
        // From the sender's side.
        let side = if message.from < message.to {
            n
        } else {
            usize::MAX.saturating_sub(n)
        };
        (far, side)
    };
    let holds = |n: &usize| gaps.get(*n).is_some_and(|&g| g >= width);
    (low..high)
        .filter(holds)
        .min_by_key(key)
        .or_else(|| (low..high).min_by_key(key))
        .unwrap_or(low)
}

pub(crate) fn space(measured: &Measured<'_>, sequence: &Sequence, kit: &Kit) -> Spaced {
    let style = kit.sequence;
    let heads = &measured.heads;
    let apart = style.box_gap.max(kit.spacing.clearance);
    // Boxes stand beside each other.
    let mut gaps: Vec<i32> = heads
        .iter()
        .zip(heads.iter().skip(1))
        .map(|(a, b)| style.gap.max(add(half(add(a.width, b.width)), apart)))
        .collect();
    let left = heads.first().map_or(0, |h| half(h.width));
    let mut right = heads.last().map_or(0, |h| half(h.width));
    let width_of = |at: usize| {
        measured
            .words
            .get(at)
            .and_then(Option::as_ref)
            .map_or(0, |w| w.width)
    };
    let beside = |at: usize| add(width_of(at), style.margin.saturating_mul(2));
    // What can only stand in one place first: words between neighbours, and self messages.
    for (at, step) in sequence.steps.iter().enumerate() {
        let StepKind::Message(message) = &step.kind else {
            continue;
        };
        if message.from == message.to {
            let words = width_of(at);
            let gap = if words == 0 { 0 } else { LOOP_WORDS };
            let need = add(add(style.loop_width, style.margin), add(gap, words));
            match gaps.get_mut(message.from) {
                Some(g) => *g = (*g).max(need),
                None => right = right.max(need),
            }
        } else if message.from.abs_diff(message.to) == 1
            && let Some(g) = gaps.get_mut(message.from.min(message.to))
        {
            *g = (*g).max(beside(at));
        }
    }
    let mut words = vec![0; sequence.steps.len()];
    for (at, step) in sequence.steps.iter().enumerate() {
        let StepKind::Message(message) = &step.kind else {
            continue;
        };
        if message.from == message.to {
            continue;
        }
        let need = beside(at);
        let chosen = choose(&gaps, message, need);
        if let Some(g) = gaps.get_mut(chosen) {
            *g = (*g).max(need);
        }
        if let Some(slot) = words.get_mut(at) {
            *slot = chosen;
        }
    }
    // Even, so that the middle of a gap is a whole unit.
    for g in &mut gaps {
        *g = even_up(*g);
    }
    Spaced {
        gaps,
        left,
        right: even_up(right),
        words,
    }
}
