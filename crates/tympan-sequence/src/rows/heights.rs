//! How far down: the row of every step, and how far every bar runs.

use super::{BADGE_MARGIN_Y, Row, Run, badge_height, height_of};
use crate::measure::Measured;
use crate::{add, half, near, sub};
use tympan_model::kit::Kit;
use tympan_model::sequence::{Sequence, StepKind};

/// Above a message's words, or its arrow.
const BEFORE: i32 = 10 * 1024;

/// Between words and the arrow under them.
const OVER_ARROW: i32 = 7 * 1024;

/// Under an arrow.
pub(super) const AFTER: i32 = 12 * 1024;

/// Between the participants' boxes and the first step.
const UNDER_HEADS: i32 = 10 * 1024;

/// How far a bar runs past the arrow that opens or closes it.
const BAR_OVER: i32 = 8 * 1024;

/// Between a bar and the line of a frame it stops at or starts from.
const BAR_CLEAR: i32 = 5 * 1024;

/// Above and below the words at the top of a frame or a branch.
const HEADER_PAD: i32 = 6 * 1024;

/// Under the last step of a frame.
const FRAME_END: i32 = 6 * 1024;

/// Above and below a note's words.
const NOTE_PAD_Y: i32 = 8 * 1024;

/// The least height of the row of a `gap`.
const GAP_ROW: i32 = 44 * 1024;

/// The rows, from `below`, where the participants' boxes end; and the end of the lifelines.
pub(super) fn rows(
    sequence: &Sequence,
    measured: &Measured<'_>,
    kit: &Kit,
    below: i32,
) -> (Vec<Row>, i32) {
    let style = kit.sequence;
    // Between a frame or a note and what is beside it.
    let apart = add(kit.spacing.clearance.max(10 * 1024), 2048);
    let mut y = add(below, UNDER_HEADS);
    let mut rows = Vec::with_capacity(sequence.steps.len());
    let mut prev_badge = false;
    for (at, step) in sequence.steps.iter().enumerate() {
        let words = measured.words_of(at);
        let kind = measured.kind_of(at);
        let header =
            add(height_of(words), HEADER_PAD * 2).max(add(badge_height(kind), BADGE_MARGIN_Y * 2));
        let row = match &step.kind {
            StepKind::Message(message) if message.from == message.to => {
                prev_badge = false;
                let tall = height_of(words);
                let extra = half(sub(tall, style.loop_height).max(0));
                let top = near(add(add(y, BEFORE), extra));
                let leg = near(add(top, style.loop_height));
                let middle = half(add(top, leg));
                y = add(leg.max(add(sub(middle, half(tall)), tall)), AFTER);
                Row {
                    top: sub(top, extra),
                    y: top,
                    bottom: leg,
                }
            }
            StepKind::Message(_) => {
                prev_badge = false;
                let top = add(y, BEFORE);
                let arrow = near(add(add(top, height_of(words)), OVER_ARROW));
                y = add(arrow, AFTER);
                Row {
                    top,
                    y: arrow,
                    bottom: arrow,
                }
            }
            StepKind::Open { .. } => {
                prev_badge = true;
                let top = near(add(y, apart));
                y = near(add(top, header));
                Row {
                    top,
                    y: top,
                    bottom: y,
                }
            }
            StepKind::Else { .. } => {
                let gap = if prev_badge { apart } else { FRAME_END };
                prev_badge = true;
                let line = near(add(y, gap));
                y = near(add(line, header));
                Row {
                    top: line,
                    y: line,
                    bottom: y,
                }
            }
            StepKind::End => {
                prev_badge = false;
                let bottom = near(add(y, FRAME_END));
                y = add(bottom, apart);
                Row {
                    top: bottom,
                    y: bottom,
                    bottom,
                }
            }
            StepKind::Note { .. } => {
                prev_badge = false;
                let top = near(add(y, apart));
                let bottom = near(add(top, add(height_of(words), NOTE_PAD_Y * 2)));
                y = add(bottom, apart);
                Row {
                    top,
                    y: top,
                    bottom,
                }
            }
            StepKind::Gap { .. } => {
                prev_badge = false;
                let top = near(add(y, BEFORE));
                let tall = add(height_of(words), HEADER_PAD * 2).max(GAP_ROW);
                let bottom = near(add(top, tall));
                y = bottom;
                Row {
                    top,
                    y: top,
                    bottom,
                }
            }
        };
        rows.push(row);
    }
    (rows, near(add(y, sub(style.margin, AFTER).max(0))))
}

/// How far each bar runs: a little past the arrow that opens it and the one that closes it, and
/// clear of the lines of a frame where it stops or starts at one.
pub(super) fn runs(sequence: &Sequence, rows: &[Row]) -> Vec<Run> {
    let row = |at: usize| rows.get(at).copied().unwrap_or_default();
    let kind = |at: usize| sequence.steps.get(at).map(|s| &s.kind);
    sequence
        .bars
        .iter()
        .map(|bar| {
            let from = row(bar.from);
            let top = match kind(bar.from) {
                // Where a message to oneself comes back onto its own new bar.
                Some(StepKind::Message(m)) if m.from == m.to => sub(from.bottom, BAR_OVER),
                Some(StepKind::Message(_)) => sub(from.y, BAR_OVER),
                // In a later branch, from the line over it: its words stand beside the bar.
                Some(StepKind::Else { .. }) => add(from.y, BAR_CLEAR),
                _ => add(from.bottom, BAR_CLEAR),
            };
            let to = row(bar.to);
            let bottom = match kind(bar.to) {
                // Where a message to oneself leaves the bar it closes.
                Some(StepKind::Message(_)) => add(to.y, BAR_OVER),
                _ => sub(to.y, BAR_CLEAR),
            };
            Run {
                who: bar.who,
                level: bar.level,
                top,
                bottom,
            }
        })
        .collect()
}
