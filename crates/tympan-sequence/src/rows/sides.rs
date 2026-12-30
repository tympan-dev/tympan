//! The sides of frames and notes, and the lifelines near them.

use super::Laid;
use crate::bars::At;
use crate::{add, bars, near, sub};
use tympan_model::kit::Kit;
use tympan_model::sequence::Sequence;

/// A lifeline and the bars on it, across.
pub(super) struct Column {
    pub(super) x: i32,
    pub(super) low: i32,
    pub(super) high: i32,
}

/// Every lifeline with its bars over `steps`.
pub(super) fn columns(
    laid: &Laid,
    sequence: &Sequence,
    bar: i32,
    (from, to): (usize, usize),
) -> Vec<Column> {
    laid.at
        .iter()
        .enumerate()
        .map(|(lane, &x)| {
            // The lifeline itself, and every bar that runs on it.
            let (left, right) = (from..=to).fold((0, 0), |(left, right), step| {
                let reach = bars::at(&sequence.bars, lane, step, At::All, bar);
                (left.max(reach.0), right.max(reach.1))
            });
            Column {
                x,
                low: sub(x, left),
                high: add(x, right),
            }
        })
        .collect()
}

/// The sides of a frame or a note, moved out until every lifeline strictly between them stands
/// `margin` inside: with [`crowded`], which sees to those on a side or beyond it, no lifeline is
/// left near a side. The right side moves out over the lifelines from the left and the left side
/// from the right, so that one a moved side has passed is still looked at.
pub(super) fn grown(columns: &[Column], (mut x0, mut x1): (i32, i32), margin: i32) -> (i32, i32) {
    for column in columns {
        if column.x > x0 && column.x < x1 {
            x1 = x1.max(near(add(column.high, margin)));
        }
    }
    for column in columns.iter().rev() {
        if column.x > x0 && column.x < x1 {
            x0 = x0.min(near(sub(column.low, margin)));
        }
    }
    (x0, x1)
}

/// For each gap between lifelines, how much wider it must be for every side of every frame and
/// note to stand `margin` from the lifelines it does not hold: a side on a lifeline reads as one
/// line with it.
pub(crate) fn crowded(laid: &Laid, sequence: &Sequence, kit: &Kit) -> Vec<i32> {
    let style = kit.sequence;
    let mut more = vec![0; laid.at.len().saturating_sub(1)];
    // Inner frames first, so an outer frame does not widen a gap left of itself while a gap
    // inside it is still widening for an inner frame that grew left.
    for frame in laid.frames.iter().rev() {
        let rect = frame.rect;
        let lanes = columns(laid, sequence, style.bar_width, (frame.open, frame.end));
        let growing_inside = frame
            .lanes
            .is_some_and(|(f, l)| more.get(f..l).is_some_and(|s| s.iter().any(|&m| m > 0)));
        let first = frame.lanes.map(|(f, _)| f);
        for (lane, column) in lanes.iter().enumerate() {
            let (gap, short) = if column.x >= rect.x1 {
                let have = sub(column.low, rect.x1);
                (lane.checked_sub(1), sub(style.margin, have))
            } else if first.is_some_and(|f| lane.saturating_add(1) == f) {
                if growing_inside {
                    continue;
                }
                let have = sub(rect.x0, column.high);
                (Some(lane), sub(style.margin, have))
            } else if column.x <= rect.x0 && first.is_none_or(|f| lane < f) {
                let have = sub(rect.x0, column.high);
                (Some(lane), sub(style.margin, have))
            } else {
                continue;
            };
            if let Some(slot) = gap.and_then(|g| more.get_mut(g)) {
                *slot = (*slot).max(short);
            }
        }
    }
    for (step, note) in laid.notes.iter().enumerate() {
        let Some(rect) = note else {
            continue;
        };
        let lanes = columns(laid, sequence, style.bar_width, (step, step));
        for (lane, column) in lanes.iter().enumerate() {
            let (gap, short) = if column.x >= rect.x1 {
                let have = sub(column.low, rect.x1);
                (lane.checked_sub(1), sub(style.margin, have))
            } else if column.x <= rect.x0 {
                let have = sub(rect.x0, column.high);
                (Some(lane), sub(style.margin, have))
            } else {
                continue;
            };
            if let Some(slot) = gap.and_then(|g| more.get_mut(g)) {
                *slot = (*slot).max(short);
            }
        }
    }
    more
}

#[cfg(test)]
mod tests {
    use super::{Column, grown};

    fn column(x: i32) -> Column {
        Column {
            x: x * 1024,
            low: x * 1024,
            high: x * 1024,
        }
    }

    #[test]
    fn a_side_just_past_a_lifeline_moves_on() {
        let lanes = [column(100), column(112), column(300)];
        // Past the first by a unit, which takes it past the second by too little as well.
        assert_eq!(
            grown(&lanes, (20 * 1024, 101 * 1024), 14 * 1024),
            (20 * 1024, 126 * 1024)
        );
        // And to the left, past two in turn.
        assert_eq!(
            grown(&lanes, (111 * 1024, 200 * 1024), 14 * 1024),
            (86 * 1024, 200 * 1024)
        );
        // One on a side is for the gaps to move.
        assert_eq!(
            grown(&lanes, (20 * 1024, 100 * 1024), 14 * 1024),
            (20 * 1024, 100 * 1024)
        );
    }
}
