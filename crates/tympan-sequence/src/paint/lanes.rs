//! What runs down the lifelines: the lines themselves and the bars on them.

use tympan_model::drawing::Dash;
use tympan_model::geom::{Point, Rect};
use tympan_model::kit::{Rgb8, Stroke};
use tympan_model::sequence::{Sequence, StepKind};

use super::AREA;
use super::sheet::Sheet;
use crate::rows::{BREAK, Laid, Run, bar_span, clear};
use crate::{add, sub};

/// How far a bar is drawn past where it is cut: its end line and round corners.
const OPEN: i32 = 3 * 1024;
/// How far about a bar the paper breaks an arrow that passes it.
pub(super) const PASS: i32 = 3 * 1024;

pub(super) struct Lanes {
    pub(super) lines: Vec<Rgb8>,
    pub(super) fills: Vec<Rgb8>,
}

/// The lifelines of a laid out sequence, set on a sheet.
pub(super) struct Rails<'s, 'k> {
    pub(super) sheet: &'s mut Sheet<'k>,
    pub(super) laid: &'s Laid,
}

impl Rails<'_, '_> {
    /// A lifeline from `top` down, dotted where time passes and broken under words.
    pub(super) fn lifeline(&mut self, group: usize, top: i32, color: Rgb8) {
        let laid = self.laid;
        let x = laid.x(group);
        let mut stretches: Vec<(i32, i32, bool)> = Vec::new();
        let mut from = top;
        for &(start, stop) in &laid.dotted {
            stretches.push((from, start, false));
            stretches.push((start, stop, true));
            from = stop;
        }
        stretches.push((from, laid.bottom, false));
        let dots = Dash {
            on: 3 * 1024,
            off: 5 * 1024,
            grid: 1,
        };
        for (from, to, dotted) in stretches {
            let breaks: Vec<Rect> = laid
                .blockers
                .iter()
                .chain(laid.notes.iter().flatten())
                .copied()
                .collect();
            for (from, to) in clear(&breaks, (x, x), from, to, BREAK) {
                let point = |y| Point { x, y };
                let dash = dotted.then_some(dots);
                self.sheet
                    .rule(AREA, point(from), point(to), color, group, dash);
            }
        }
    }

    /// The bars, each with the paper about it where an arrow or a frame's horizontal border
    /// passes: the line is broken there.
    pub(super) fn bars(&mut self, sequence: &Sequence, lanes: &Lanes, heads: &[usize]) {
        let laid = self.laid;
        let width = self.sheet.kit.sequence.bar_width;
        let item_of = |run: &Run| heads.get(run.who).copied().unwrap_or(AREA);
        let passing = passing(sequence, laid);
        // Every passing cutout before any bar is painted, so a bar never cuts a lower bar on the
        // same lifeline.
        for run in &laid.runs {
            let across = bar_span(laid, run, width);
            self.part_arrows(run, item_of(run), across, &passing);
            self.part_frames(run, item_of(run), across);
        }
        for run in &laid.runs {
            self.bar(run, item_of(run), bar_span(laid, run, width), lanes);
        }
    }

    /// Paper about a bar where an arrow passes it.
    fn part_arrows(
        &mut self,
        run: &Run,
        item: usize,
        (x0, x1): (i32, i32),
        passing: &[(usize, usize, i32)],
    ) {
        for &(low, high, y) in passing {
            if low < run.who && run.who < high && run.top <= y && y <= run.bottom {
                let rect = Rect {
                    x0: sub(x0, PASS),
                    y0: sub(y, PASS),
                    x1: add(x1, PASS),
                    y1: add(y, PASS),
                };
                self.sheet.part(item, rect);
            }
        }
    }

    /// Paper about a bar where a frame's horizontal border passes it.
    fn part_frames(&mut self, run: &Run, item: usize, (x0, x1): (i32, i32)) {
        let laid = self.laid;
        for frame in &laid.frames {
            if sub(x0, PASS) >= frame.rect.x1 || add(x1, PASS) <= frame.rect.x0 {
                continue;
            }
            for (y0, y1) in [
                (frame.rect.y0, add(frame.rect.y0, 1024)),
                (sub(frame.rect.y1, 1024), frame.rect.y1),
            ] {
                if sub(run.top, PASS) < y1 && add(run.bottom, PASS) > y0 {
                    let rect = Rect {
                        x0: sub(x0, PASS),
                        y0: sub(y0, PASS),
                        x1: add(x1, PASS),
                        y1: add(y1, PASS),
                    };
                    self.sheet.part(item, rect);
                }
            }
        }
    }

    /// One stretch of activity on a lifeline.
    fn bar(&mut self, run: &Run, item: usize, (x0, x1): (i32, i32), lanes: &Lanes) {
        let laid = self.laid;
        // A bar runs on behind a note, and stops short of a frame's words. Where it is cut it
        // is drawn a little further, under the note or under paper, so that its end is open:
        // only where it begins and ends is there a line across it.
        let notes: Vec<Rect> = laid.notes.iter().flatten().copied().collect();
        let paper: Vec<(i32, i32)> = clear(&laid.blockers, (x0, x1), run.top, run.bottom, BREAK);
        for (above, below) in paper {
            for (top, bottom) in clear(&notes, (x0, x1), above, below, 0) {
                if sub(bottom, top) < OPEN {
                    continue;
                }
                let open_top = top != run.top;
                let open_bottom = bottom != run.bottom;
                let rect = Rect {
                    x0,
                    y0: if open_top { sub(top, OPEN) } else { top },
                    x1,
                    y1: if open_bottom {
                        add(bottom, OPEN)
                    } else {
                        bottom
                    },
                };
                let fill = color_of(&lanes.fills, run.who, self.sheet.kit.palette.paper);
                let line = color_of(&lanes.lines, run.who, self.sheet.kit.palette.ink);
                let stroke = Stroke {
                    color: line,
                    width: 1024,
                };
                self.sheet.rect(item, rect, 2048, Some(fill), Some(stroke));
                // At words there is no note to go under.
                let paper = |y0, y1| Rect { x0, y0, x1, y1 };
                if open_top && top == above {
                    let over = paper(rect.y0, top);
                    self.sheet.part(item, over);
                }
                if open_bottom && bottom == below {
                    let over = paper(bottom, rect.y1);
                    self.sheet.part(item, over);
                }
            }
        }
    }
}

/// The arrows as `(low lane, high lane, height)`.
fn passing(sequence: &Sequence, laid: &Laid) -> Vec<(usize, usize, i32)> {
    sequence
        .steps
        .iter()
        .enumerate()
        .filter_map(|(at, step)| match &step.kind {
            StepKind::Message(m) => Some((m.from.min(m.to), m.from.max(m.to), laid.row(at).y)),
            StepKind::Open { .. }
            | StepKind::Else { .. }
            | StepKind::End
            | StepKind::Note { .. }
            | StepKind::Gap { .. } => None,
        })
        .collect()
}

fn color_of(colors: &[Rgb8], place: usize, ink: Rgb8) -> Rgb8 {
    colors.get(place).copied().unwrap_or(ink)
}

/// The horizontal stretches of `from..to` at `y` that clear every activation bar whose rectangle
/// grown by `room` meets the 1-unit rule at `y`.
pub(super) fn clear_x(
    laid: &Laid,
    bar_width: i32,
    y: i32,
    from: i32,
    to: i32,
    room: i32,
) -> Vec<(i32, i32)> {
    let half_rule = 512;
    let mut cuts: Vec<(i32, i32)> = laid
        .runs
        .iter()
        .filter(|run| {
            sub(run.top, room) < add(y, half_rule) && add(run.bottom, room) > sub(y, half_rule)
        })
        .map(|run| {
            let (x0, x1) = bar_span(laid, run, bar_width);
            (sub(x0, room), add(x1, room))
        })
        .collect();
    cuts.sort_unstable();
    let mut stretches = Vec::new();
    let mut start = from;
    for (low, high) in cuts {
        if low > start && start < to {
            stretches.push((start, low.min(to)));
        }
        start = start.max(high);
    }
    if start < to {
        stretches.push((start, to));
    }
    stretches
}
