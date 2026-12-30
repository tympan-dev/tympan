//! Across: what every step takes, and the sides of the frames and notes.

use super::headers::{headers_place, words_of_frames};
use super::heights::{rows, runs};
use super::sides::{columns, grown};
use super::{Frame, HEADER_GAP, Laid, badge_width, gap_centre, height_of, width_of};
use crate::bars::At;
use crate::measure::Measured;
use crate::space::{LOOP_WORDS, NOTE_OVER, NOTE_PAD, Spaced};
use crate::{add, bars, even_up, half, near, sub};
use tympan_model::geom::Rect;
use tympan_model::kit::Kit;
use tympan_model::sequence::{Message, Sequence, Step, StepKind};

/// What a frame holds so far, across.
#[derive(Clone, Copy)]
struct Extent {
    low: i32,
    high: i32,
}

impl Extent {
    const NONE: Extent = Extent {
        low: i32::MAX,
        high: i32::MIN,
    };

    fn add(&mut self, low: i32, high: i32) {
        self.low = self.low.min(low);
        self.high = self.high.max(high);
    }
}

struct Opened {
    frame: usize,
    extent: Extent,
    /// The leftmost and rightmost lifelines held by the frame, if any.
    lanes: Option<(usize, usize)>,
    /// The steps with words at the top of it and of its branches, and their widths.
    headers: Vec<(usize, i32)>,
}

fn join_lanes(a: Option<(usize, usize)>, b: Option<(usize, usize)>) -> Option<(usize, usize)> {
    match (a, b) {
        (Some((a0, a1)), Some((b0, b1))) => Some((a0.min(b0), a1.max(b1))),
        (some, None) | (None, some) => some,
    }
}

/// What a step takes across, which the frame around it holds, and the lifelines it touches.
struct Held {
    across: Extent,
    lanes: Option<(usize, usize)>,
}

impl Held {
    const NOTHING: Held = Held {
        across: Extent::NONE,
        lanes: None,
    };

    fn between(low: i32, high: i32, lanes: (usize, usize)) -> Held {
        Held {
            across: Extent { low, high },
            lanes: Some(lanes),
        }
    }
}

/// Lays out a sequence one step after another, the frames that are open among them.
struct Layout<'a> {
    sequence: &'a Sequence,
    measured: &'a Measured<'a>,
    kit: &'a Kit,
    spaced: &'a Spaced,
    laid: Laid,
    open: Vec<Opened>,
}

impl Layout<'_> {
    /// How far the bars of `lane` reach to each side at `step`.
    fn reach(&self, lane: usize, step: usize) -> (i32, i32) {
        let width = self.kit.sequence.bar_width;
        bars::at(&self.sequence.bars, lane, step, At::All, width)
    }

    /// The width of the badge and the words at the top of a frame or a branch.
    fn header_width(&self, step: usize) -> i32 {
        let mut width = badge_width(self.measured.kind_of(step));
        let words = width_of(self.measured.words_of(step));
        if words > 0 {
            width = add(width, add(HEADER_GAP, words));
        }
        width
    }

    fn step(&mut self, step: usize, decl: &Step) {
        let held = match &decl.kind {
            StepKind::Message(message) if message.from == message.to => {
                self.own_loop(step, message)
            }
            StepKind::Message(message) => self.arrow(step, message),
            StepKind::Note { first, last, .. } => self.note(step, *first, *last),
            StepKind::Gap { .. } => self.gap(step),
            StepKind::Open { .. } => {
                self.open_frame(step);
                Held::NOTHING
            }
            StepKind::Else { .. } => {
                self.branch(step);
                Held::NOTHING
            }
            StepKind::End => Held::NOTHING,
        };
        self.laid.inside.push(self.open.last().map(|o| o.frame));
        self.hold(held);
        if matches!(decl.kind, StepKind::End)
            && let Some(opened) = self.open.pop()
        {
            self.close(step, opened);
        }
    }

    /// Keeps what a step takes across within the whole and the frame around it.
    fn hold(&mut self, held: Held) {
        let Held { across, lanes } = held;
        if across.low > across.high {
            return;
        }
        self.laid.left = self.laid.left.min(across.low);
        self.laid.right = self.laid.right.max(across.high);
        if let Some(opened) = self.open.last_mut() {
            opened.extent.add(across.low, across.high);
            opened.lanes = join_lanes(opened.lanes, lanes);
        }
    }

    fn own_loop(&self, step: usize, message: &Message) -> Held {
        let words = self.measured.words_of(step);
        let x = self.laid.x(message.from);
        let (left, right) = self.reach(message.from, step);
        let mut end = add(add(x, right), self.kit.sequence.loop_width);
        if width_of(words) > 0 {
            end = add(end, add(LOOP_WORDS, width_of(words)));
        }
        Held::between(sub(x, left), end, (message.from, message.from))
    }

    fn arrow(&self, step: usize, message: &Message) -> Held {
        let (low, high) = (message.from.min(message.to), message.from.max(message.to));
        Held::between(
            sub(self.laid.x(low), self.reach(low, step).0),
            add(self.laid.x(high), self.reach(high, step).1),
            (low, high),
        )
    }

    fn note(&mut self, step: usize, first: usize, last: usize) -> Held {
        let words = self.measured.words_of(step);
        let row = self.laid.row(step);
        let need = add(width_of(words), NOTE_PAD * 2);
        let (mut low, mut high) = (self.laid.x(first), self.laid.x(last));
        if first != last {
            low = sub(low, NOTE_OVER);
            high = add(high, NOTE_OVER);
        }
        let short = sub(need, sub(high, low)).max(0);
        let sides = (
            near(sub(low, half(short))),
            near(add(high, sub(short, half(short)))),
        );
        let lanes_at = columns(
            &self.laid,
            self.sequence,
            self.kit.sequence.bar_width,
            (step, step),
        );
        let (low, high) = grown(&lanes_at, sides, self.kit.sequence.margin);
        if let Some(note) = self.laid.notes.get_mut(step) {
            *note = Some(Rect {
                x0: low,
                y0: row.top,
                x1: high,
                y1: row.bottom,
            });
        }
        Held::between(low, high, (first, last))
    }

    /// The row where time passes: the lifelines are dotted, and broken under its words.
    fn gap(&mut self, step: usize) -> Held {
        let row = self.laid.row(step);
        let mut held = Held::NOTHING;
        self.laid.dotted.push((row.top, row.bottom));
        let width = width_of(self.measured.words_of(step));
        if width > 0 {
            let centre = gap_centre(&self.laid, self.spaced, step);
            let low = sub(centre, half(width));
            let high = add(low, width);
            let tall = height_of(self.measured.words_of(step));
            let top = add(row.top, half(sub(sub(row.bottom, row.top), tall)));
            self.laid.blockers.push(Rect {
                x0: low,
                y0: top,
                x1: high,
                y1: add(top, tall),
            });
            held.across.add(low, high);
        }
        held
    }

    fn open_frame(&mut self, step: usize) {
        let row = self.laid.row(step);
        let frame = self.laid.frames.len();
        self.laid.frames.push(Frame {
            open: step,
            end: step,
            parent: self.open.last().map(|o| o.frame),
            lanes: None,
            rect: Rect {
                x0: 0,
                y0: row.top,
                x1: 0,
                y1: row.top,
            },
        });
        let width = self.header_width(step);
        self.open.push(Opened {
            frame,
            extent: Extent::NONE,
            lanes: None,
            headers: vec![(step, width)],
        });
    }

    /// The words of an `else`, which its frame's words share their place with.
    fn branch(&mut self, step: usize) {
        let width = self.header_width(step);
        if let Some(opened) = self.open.last_mut()
            && width > 0
        {
            opened.headers.push((step, width));
        }
    }

    /// The sides of the frame that `step` ends.
    fn close(&mut self, step: usize, opened: Opened) {
        let row = self.laid.row(step);
        let lanes = self.laid.at.len().saturating_sub(1);
        let mut extent = opened.extent;
        let mut held_lanes = opened.lanes;
        if extent.low > extent.high {
            extent.add(self.laid.x(0), self.laid.x(lanes));
            held_lanes = Some((0, lanes));
        }
        let x0 = near(sub(extent.low, self.kit.sequence.frame_inset));
        let x1 = add(extent.high, self.kit.sequence.frame_inset);
        let first = held_lanes
            .map(|(f, _)| f)
            .or_else(|| self.laid.at.iter().position(|&x| x > x0 && x < x1));
        let (header_x, x0, x1) = headers_place(
            &self.laid,
            self.kit.sequence.bar_width,
            &opened.headers,
            first,
            (x0, x1),
        );
        for &(header, _) in &opened.headers {
            if let Some(slot) = self.laid.headers.get_mut(header) {
                *slot = Some(header_x);
            }
        }
        let steps = (
            self.laid.frames.get(opened.frame).map_or(step, |f| f.open),
            step,
        );
        let lanes_at = columns(
            &self.laid,
            self.sequence,
            self.kit.sequence.bar_width,
            steps,
        );
        let inside_lanes = match first {
            Some(f) => lanes_at.get(f..).unwrap_or(&[]),
            None => &lanes_at,
        };
        let (x0, x1) = grown(inside_lanes, (x0, x1), self.kit.sequence.margin);
        // Lifelines stand on even units, so this passes none.
        let x1 = even_up(x1);
        if let Some(frame) = self.laid.frames.get_mut(opened.frame) {
            frame.end = step;
            frame.lanes = held_lanes;
            frame.rect.x0 = x0;
            frame.rect.x1 = x1;
            frame.rect.y1 = row.bottom;
        }
        self.laid.left = self.laid.left.min(x0);
        self.laid.right = self.laid.right.max(x1);
        if let Some(around) = self.open.last_mut() {
            around.extent.add(x0, x1);
            around.lanes = join_lanes(around.lanes, held_lanes);
        }
    }
}

/// Lays out a sequence whose lifelines are `spaced` apart, the first at 0, below `below`.
pub(crate) fn lay(
    sequence: &Sequence,
    measured: &Measured<'_>,
    kit: &Kit,
    spaced: &Spaced,
    below: i32,
) -> Laid {
    let mut at = vec![0];
    let mut x = 0;
    for &gap in &spaced.gaps {
        x = add(x, gap);
        at.push(x);
    }
    let (rows, bottom) = rows(sequence, measured, kit, below);
    let runs = runs(sequence, &rows);
    let mut laid = Laid {
        at,
        rows,
        frames: Vec::new(),
        inside: Vec::with_capacity(sequence.steps.len()),
        notes: vec![None; sequence.steps.len()],
        runs,
        headers: vec![None; sequence.steps.len()],
        bottom,
        dotted: Vec::new(),
        blockers: Vec::new(),
        left: 0,
        right: 0,
    };
    for (head, &x) in measured.heads.iter().zip(&laid.at) {
        laid.left = laid.left.min(sub(x, half(head.width)));
        laid.right = laid.right.max(add(x, half(head.width)));
    }
    let mut layout = Layout {
        sequence,
        measured,
        kit,
        spaced,
        laid,
        open: Vec::new(),
    };
    for (step, decl) in sequence.steps.iter().enumerate() {
        layout.step(step, decl);
    }
    words_of_frames(&mut layout.laid, sequence, measured);
    layout.laid
}
