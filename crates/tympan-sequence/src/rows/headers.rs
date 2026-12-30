//! Where the words at the top of a frame and of its branches begin.

use super::{
    BADGE_MARGIN_Y, BREAK, HEADER_GAP, Laid, badge_height, badge_width, bar_span, height_of,
    width_of,
};
use crate::measure::Measured;
use crate::{add, half, near, sub};
use tympan_model::geom::Rect;
use tympan_model::sequence::{Sequence, StepKind};

/// How much wider a frame is made so that its words stand clear of a lifeline.
const HEADER_GROWTH: i32 = 32 * 1024;

/// The bars whose vertical extent meets a header step's badge or words (within [`BREAK`]).
pub(super) fn bars_at_header(laid: &Laid, bar: i32, step: usize) -> Vec<(usize, i32, i32)> {
    let row = laid.row(step);
    let y0 = near(sub(add(row.top, BADGE_MARGIN_Y), BREAK));
    let y1 = near(add(sub(row.bottom, BADGE_MARGIN_Y), BREAK));
    laid.runs
        .iter()
        .filter(|run| run.bottom > y0 && run.top < y1)
        .map(|run| {
            let (x0, x1) = bar_span(laid, run, bar);
            (run.who, x0, x1)
        })
        .collect()
}

/// Where all headers of a frame (its opening guard and every `else` guard) begin: ONE shared x
/// coordinate suited to the worst/widest of them. Picks the leftmost candidate inside the frame
/// (growing right by [`HEADER_GROWTH`] at most) that crosses no activation bar and breaks the
/// fewest lifelines. Where every such place would cross an activation bar, grows the frame to the
/// left (beyond [`HEADER_GROWTH`] as needed) so the guards stand left of the frame's first
/// lifeline and never cross an activation bar.
pub(super) fn headers_place(
    laid: &Laid,
    bar: i32,
    headers: &[(usize, i32)],
    first: Option<usize>,
    (x0, x1): (i32, i32),
) -> (i32, i32, i32) {
    let max_width = headers.iter().map(|&(_, w)| w).max().unwrap_or(0);
    let per_header: Vec<_> = headers
        .iter()
        .map(|&(step, width)| (width, bars_at_header(laid, bar, step)))
        .collect();
    // Rightmost edge of each lifeline (and any bar on it at any header of this frame).
    let right_edges: Vec<i32> = laid
        .at
        .iter()
        .enumerate()
        .map(|(lane, &lx)| {
            per_header
                .iter()
                .flat_map(|(_, bars)| bars.iter())
                .filter(|&&(who, _, _)| who == lane)
                .map(|&(_, _, rx1)| rx1)
                .fold(lx, i32::max)
        })
        .collect();
    let at_side = add(x0, HEADER_GAP);
    let room = add(max_width, HEADER_GAP);
    let limit = add(x1.max(add(at_side, room)), HEADER_GROWTH);
    let crosses_bar = |x: i32| {
        per_header.iter().any(|(width, bars)| {
            let end = add(x, *width);
            bars.iter()
                .any(|&(_, rx0, rx1)| end > sub(rx0, BREAK) && x < add(rx1, BREAK))
        })
    };
    let lifeline_breaks = |x: i32| {
        per_header
            .iter()
            .map(|(width, _)| {
                let end = add(x, *width);
                laid.at
                    .iter()
                    .filter(|&&lx| end > sub(lx, BREAK) && x < add(lx, BREAK))
                    .count()
            })
            .fold(0_usize, usize::saturating_add)
    };
    let placed = std::iter::once(at_side)
        .chain(right_edges.iter().map(|&high| near(add(high, BREAK * 2))))
        .filter(|&x| x == at_side || (x > at_side && x < x1 && add(x, room) <= limit))
        .filter(|&x| !crosses_bar(x))
        .min_by_key(|&x| (lifeline_breaks(x), x));
    if let Some(x) = placed {
        let x1 = x1.max(add(add(x, max_width), HEADER_GAP));
        return (x, x0, x1);
    }
    // Every place inside the frame crosses an activation bar: grow the frame to the left so all
    // guards stand cleanly left of the frame's first lifeline (and any bar on it).
    let first_lane = first.unwrap_or(0);
    let first_x = laid.x(first_lane);
    let first_edge = per_header
        .iter()
        .flat_map(|(_, bars)| bars.iter())
        .filter(|&&(who, _, _)| who == first_lane)
        .map(|&(_, rx0, _)| rx0)
        .fold(first_x, i32::min);
    let x = floor_unit(sub(sub(first_edge, BREAK * 2), max_width));
    let x0 = x0.min(sub(x, HEADER_GAP));
    let x1 = x1.max(add(add(x, max_width), HEADER_GAP));
    (x, x0, x1)
}

/// The badges and words at the top of a frame and of its branches break what runs under them.
pub(super) fn words_of_frames(laid: &mut Laid, sequence: &Sequence, measured: &Measured<'_>) {
    let mut found = Vec::new();
    for (step, decl) in sequence.steps.iter().enumerate() {
        let Some(x0) = laid.headers.get(step).copied().flatten() else {
            continue;
        };
        let words = measured.words_of(step);
        let kind = measured.kind_of(step);
        let width = match &decl.kind {
            StepKind::Open { .. } | StepKind::Else { .. } if width_of(words) > 0 => {
                add(add(badge_width(kind), HEADER_GAP), width_of(words))
            }
            StepKind::Open { .. } | StepKind::Else { .. } => badge_width(kind),
            StepKind::Message(_) | StepKind::End | StepKind::Note { .. } | StepKind::Gap { .. } => {
                width_of(words)
            }
        };
        let row = laid.row(step);
        let middle = half(add(row.top, row.bottom));
        let tall = badge_height(kind).max(height_of(words));
        let y0 = near(sub(middle, half(tall)));
        found.push(Rect {
            x0,
            y0,
            x1: add(x0, width),
            y1: add(y0, tall),
        });
    }
    laid.blockers.extend(found);
}

/// Down to a whole unit.
pub(super) fn floor_unit(a: i32) -> i32 {
    a.div_euclid(1024).saturating_mul(1024)
}
