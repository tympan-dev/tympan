//! The distances between lifelines ([sequence RFC, "Design and boundaries", "Spacing"]).
//!
//! [sequence RFC, "Design and boundaries", "Spacing"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-sequence.md#design-and-boundaries

use tympan_model::kit::Kit;
use tympan_model::sequence::{Message, Sequence, StepKind};

use crate::bars::{self, At};
use crate::measure::Measured;
use crate::{add, even_up, half, sub};

/// Between a self message's loop and its words.
pub(crate) const LOOP_WORDS: i32 = 8 * 1024;
/// Between a note's border and its words, at the sides.
pub(crate) const NOTE_PAD: i32 = 12 * 1024;
/// How far a note reaches past the lifelines it is over.
pub(crate) const NOTE_OVER: i32 = 22 * 1024;

pub(crate) struct Spaced {
    /// Between lifeline `n` and the next.
    pub gaps: Vec<i32>,
    /// For each step, the gap its words stand in.
    pub words: Vec<usize>,
}

/// The gap between `low` and `high` for words that need `need(n)` of gap `n`: of those that hold
/// them, the one nearest the middle of the way, the sender's side on a tie; else the nearest of
/// all, which the caller widens.
fn choose(
    gaps: &[i32],
    low: usize,
    high: usize,
    forward: bool,
    need: impl Fn(usize) -> i32,
) -> usize {
    let before = |n: usize| gaps.iter().take(n).fold(0, |sum, &g| add(sum, g));
    let middle = half(add(before(low), before(high)));
    let key = |&n: &usize| {
        let own = add(before(n), half(gaps.get(n).copied().unwrap_or(0)));
        let far = sub(own, middle).saturating_abs();
        // From the sender's side.
        let side = if forward {
            n
        } else {
            usize::MAX.saturating_sub(n)
        };
        (far, side)
    };
    let holds = |n: &usize| gaps.get(*n).is_some_and(|&g| g >= need(*n));
    (low..high)
        .filter(holds)
        .min_by_key(key)
        .or_else(|| (low..high).min_by_key(key))
        .unwrap_or(low)
}

fn widen(gaps: &mut [i32], n: usize, to: i32) {
    if let Some(g) = gaps.get_mut(n) {
        *g = (*g).max(to);
    }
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
    let last = heads.len().saturating_sub(1);
    let width_of = |at: usize| {
        measured
            .words
            .get(at)
            .and_then(Option::as_ref)
            .map_or(0, |w| w.width)
    };
    let margins = style.margin.saturating_mul(2);
    // Words between lifelines `n` and `n + 1` at a step, clear of the bars on both.
    let beside = |at: usize, n: usize| {
        let right = bars::at(&sequence.bars, n, at, At::All, style.bar_width).1;
        let next = n.saturating_add(1);
        let left = bars::at(&sequence.bars, next, at, At::All, style.bar_width).0;
        add(add(width_of(at), margins), add(right, left))
    };
    // What can only stand in one place first: words between neighbours, messages to oneself and
    // notes over one lifeline.
    for (at, step) in sequence.steps.iter().enumerate() {
        match &step.kind {
            StepKind::Message(message) if message.from == message.to => {
                let words = width_of(at);
                let gap = if words == 0 { 0 } else { LOOP_WORDS };
                let out = bars::at(&sequence.bars, message.from, at, At::All, style.bar_width).1;
                let need = add(out, add(style.loop_width, style.margin));
                widen(&mut gaps, message.from, add(need, add(gap, words)));
            }
            StepKind::Message(message) if message.from.abs_diff(message.to) == 1 => {
                let n = message.from.min(message.to);
                widen(&mut gaps, n, beside(at, n));
            }
            StepKind::Note { first, last, .. } if first == last => {
                let need = add(half(add(width_of(at), NOTE_PAD * 2)), style.margin);
                if let Some(n) = first.checked_sub(1) {
                    widen(&mut gaps, n, need);
                }
                widen(&mut gaps, *first, need);
            }
            StepKind::Message(_)
            | StepKind::Note { .. }
            | StepKind::Open { .. }
            | StepKind::Else { .. }
            | StepKind::End
            | StepKind::Gap { .. } => {}
        }
    }
    let mut words = vec![0; sequence.steps.len()];
    for (at, step) in sequence.steps.iter().enumerate() {
        let mut stand = |low: usize, high: usize, forward: bool| {
            let chosen = choose(&gaps, low, high, forward, |n| beside(at, n));
            widen(&mut gaps, chosen, beside(at, chosen));
            if let Some(slot) = words.get_mut(at) {
                *slot = chosen;
            }
        };
        match &step.kind {
            StepKind::Message(Message { from, to, .. }) if from != to => {
                stand(*from.min(to), *from.max(to), from < to);
            }
            StepKind::Gap { .. } if last > 0 => stand(0, last, true),
            StepKind::Note {
                first, last: end, ..
            } if first != end => {
                let need = add(width_of(at), NOTE_PAD * 2);
                let span = gaps
                    .iter()
                    .take(*end)
                    .skip(*first)
                    .fold(NOTE_OVER * 2, |sum, &g| add(sum, g));
                if span < need {
                    let n = first.saturating_add(*end) >> 1;
                    let have = gaps.get(n).copied().unwrap_or(0);
                    widen(&mut gaps, n, add(have, sub(need, span)));
                }
            }
            StepKind::Message(_)
            | StepKind::Note { .. }
            | StepKind::Open { .. }
            | StepKind::Else { .. }
            | StepKind::End
            | StepKind::Gap { .. } => {}
        }
    }
    // Even, so that the middle of a gap is a whole unit.
    for g in &mut gaps {
        *g = even_up(*g);
    }
    Spaced { gaps, words }
}
