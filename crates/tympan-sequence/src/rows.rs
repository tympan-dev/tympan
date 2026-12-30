//! What is found before anything is painted: the height of every step's row, how far every bar
//! runs, the extent of every frame and note, and what breaks the lifelines.

mod headers;
mod heights;
mod place;
mod sides;

use crate::measure::Words;
use crate::space::Spaced;
use crate::{add, bars, even_up, half, near, sub};
use tympan_model::geom::Rect;

pub(crate) use place::lay;
pub(crate) use sides::crowded;

/// Horizontal padding inside a frame's `ALT`/`ELSE`/`OPT`/`LOOP` corner badge.
pub(crate) const BADGE_PAD_X: i32 = 6 * 1024;

/// Vertical padding inside a frame's `ALT`/`ELSE`/`OPT`/`LOOP` corner badge.
pub(crate) const BADGE_PAD_Y: i32 = 3 * 1024;

/// Vertical breathing room between a badge and its frame border or branch rule.
const BADGE_MARGIN_Y: i32 = 4 * 1024;

/// Between a frame's side and its words, and between its badge and the words beside it.
pub(crate) const HEADER_GAP: i32 = 8 * 1024;

/// How far a lifeline or a bar stops from what sits on it.
pub(crate) const BREAK: i32 = 4 * 1024;

/// Where a step stands.
#[derive(Clone, Copy, Default)]
pub(crate) struct Row {
    /// The top of its words, or of its frame or note.
    pub top: i32,
    /// Its arrow, the upper leg of a loop, or the line over a branch.
    pub y: i32,
    /// The lower leg of a loop, or the bottom of a note, a gap or a frame.
    pub bottom: i32,
}

/// A group's frame.
pub(crate) struct Frame {
    /// The steps that open and end it.
    pub open: usize,
    pub end: usize,
    /// The frame around it.
    pub parent: Option<usize>,
    /// The leftmost and rightmost lifelines held by the frame, if any.
    pub lanes: Option<(usize, usize)>,
    pub rect: Rect,
}

/// One bar, as far as it runs.
#[derive(Clone, Copy)]
pub(crate) struct Run {
    pub who: usize,
    pub level: usize,
    pub top: i32,
    pub bottom: i32,
}

pub(crate) struct Laid {
    /// Where each lifeline is.
    pub at: Vec<i32>,
    pub rows: Vec<Row>,
    /// In the order of the steps that open them, so that one around another comes first.
    pub frames: Vec<Frame>,
    /// For each step, the innermost frame it stands in; a step that opens or ends one stands in
    /// it.
    pub inside: Vec<Option<usize>>,
    /// For each step that is a note, its rectangle.
    pub notes: Vec<Option<Rect>>,
    pub runs: Vec<Run>,
    /// For each step with words at the top of a frame or a branch, where they begin.
    pub headers: Vec<Option<i32>>,
    /// The ends of the lifelines.
    pub bottom: i32,
    /// The rows of `gap`s, where the lifelines are dotted.
    pub dotted: Vec<(i32, i32)>,
    /// The words at the top of frames and branches: lifelines and bars are broken for them.
    pub blockers: Vec<Rect>,
    /// The leftmost and rightmost of everything under the title.
    pub left: i32,
    pub right: i32,
}

fn height_of(words: Option<&Words>) -> i32 {
    words.map_or(0, |w| w.height)
}

fn width_of(words: Option<&Words>) -> i32 {
    words.map_or(0, |w| w.width)
}

/// Width of a framed `ALT`/`ELSE`/`OPT`/`LOOP` corner badge, rounded up to even whole units.
pub(crate) fn badge_width(kind: Option<&Words>) -> i32 {
    kind.map_or(0, |k| even_up(add(k.width, BADGE_PAD_X * 2)))
}

/// Height of a framed `ALT`/`ELSE`/`OPT`/`LOOP` corner badge, rounded up to even whole units.
pub(crate) fn badge_height(kind: Option<&Words>) -> i32 {
    kind.map_or(0, |k| even_up(add(k.height, BADGE_PAD_Y * 2)))
}

impl Laid {
    pub(crate) fn x(&self, lane: usize) -> i32 {
        self.at.get(lane).copied().unwrap_or(0)
    }

    pub(crate) fn row(&self, step: usize) -> Row {
        self.rows.get(step).copied().unwrap_or_default()
    }
}

/// Where the words of a `gap` are centred: in the gap chosen for them, or right of a single
/// lifeline.
pub(crate) fn gap_centre(laid: &Laid, spaced: &Spaced, step: usize) -> i32 {
    let gap = spaced.words.get(step).copied().unwrap_or(0);
    match laid.at.get(gap.saturating_add(1)) {
        Some(&next) => half(add(laid.x(gap), next)),
        None => laid.x(gap),
    }
}

/// The horizontal bounds of an activation bar run.
pub(crate) fn bar_span(laid: &Laid, run: &Run, width: i32) -> (i32, i32) {
    let x = laid.x(run.who);
    let right = bars::reach(run.level, width).1;
    let x1 = add(x, right);
    (sub(x1, width), x1)
}

/// The stretches of `top..bottom` at `x0..x1` that nothing of `blockers` sits on: up to `room`
/// from each.
pub(crate) fn clear(
    blockers: &[Rect],
    (x0, x1): (i32, i32),
    top: i32,
    bottom: i32,
    room: i32,
) -> Vec<(i32, i32)> {
    let mut cuts: Vec<(i32, i32)> = blockers
        .iter()
        .filter(|r| sub(r.x0, room) < x1 && add(r.x1, room) > x0)
        .map(|r| (near(sub(r.y0, room)), near(add(r.y1, room))))
        .collect();
    cuts.sort_unstable();
    let mut stretches = Vec::new();
    let mut from = top;
    for (start, stop) in cuts {
        if start > from && from < bottom {
            stretches.push((from, start.min(bottom)));
        }
        from = from.max(stop);
    }
    if from < bottom {
        stretches.push((from, bottom));
    }
    stretches
}
