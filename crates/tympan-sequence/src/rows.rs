//! What is found before anything is painted: the height of every step's row, how far every bar
//! runs, the extent of every frame and note, and what breaks the lifelines.

use tympan_model::geom::Rect;
use tympan_model::kit::Kit;
use tympan_model::sequence::{Sequence, StepKind};

use crate::bars::{self, At};
use crate::measure::{Measured, Words};
use crate::space::{LOOP_WORDS, NOTE_OVER, NOTE_PAD, Spaced};
use crate::{add, even_up, half, near, sub};

/// Above a message's words, or its arrow.
const BEFORE: i32 = 10 * 1024;
/// Between words and the arrow under them.
const OVER_ARROW: i32 = 7 * 1024;
/// Under an arrow.
pub(crate) const AFTER: i32 = 12 * 1024;
/// Between the participants' boxes and the first step.
const UNDER_HEADS: i32 = 10 * 1024;
/// How far a bar runs past the arrow that opens or closes it.
const BAR_OVER: i32 = 8 * 1024;
/// Between a bar and the line of a frame it stops at or starts from.
const BAR_CLEAR: i32 = 5 * 1024;
/// Above and below the words at the top of a frame or a branch.
const HEADER_PAD: i32 = 6 * 1024;
/// Horizontal padding inside a frame's `ALT`/`ELSE`/`OPT`/`LOOP` corner badge.
pub(crate) const BADGE_PAD_X: i32 = 6 * 1024;
/// Vertical padding inside a frame's `ALT`/`ELSE`/`OPT`/`LOOP` corner badge.
pub(crate) const BADGE_PAD_Y: i32 = 3 * 1024;
/// Vertical breathing room between a badge and its frame border or branch rule.
const BADGE_MARGIN_Y: i32 = 4 * 1024;
/// Between a frame's side and its words, and between its badge and the words beside it.
pub(crate) const HEADER_GAP: i32 = 8 * 1024;
/// How much wider a frame is made so that its words stand clear of a lifeline.
const HEADER_GROWTH: i32 = 32 * 1024;
/// Under the last step of a frame.
const FRAME_END: i32 = 6 * 1024;
/// Above and below a note's words.
const NOTE_PAD_Y: i32 = 8 * 1024;
/// The least height of the row of a `gap`.
const GAP_ROW: i32 = 44 * 1024;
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

/// The rows, from `below`, where the participants' boxes end; and the end of the lifelines.
fn rows(sequence: &Sequence, measured: &Measured<'_>, kit: &Kit, below: i32) -> (Vec<Row>, i32) {
    let style = kit.sequence;
    // Between a frame or a note and what is beside it.
    let apart = add(kit.spacing.clearance.max(10 * 1024), 2048);
    let mut y = add(below, UNDER_HEADS);
    let mut rows = Vec::with_capacity(sequence.steps.len());
    let mut prev_badge = false;
    for (at, step) in sequence.steps.iter().enumerate() {
        let words = measured.words.get(at).and_then(Option::as_ref);
        let kind = measured.kinds.get(at).and_then(Option::as_ref);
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
fn runs(sequence: &Sequence, rows: &[Row]) -> Vec<Run> {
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

/// Down to a whole unit.
fn floor_unit(a: i32) -> i32 {
    a.div_euclid(1024).saturating_mul(1024)
}

/// Lays out a sequence whose lifelines are `spaced` apart, the first at 0, below `below`.
pub(crate) fn lay(
    sequence: &Sequence,
    measured: &Measured<'_>,
    kit: &Kit,
    spaced: &Spaced,
    below: i32,
) -> Laid {
    let style = kit.sequence;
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
    let mut open: Vec<Opened> = Vec::new();
    let lanes = laid.at.len().saturating_sub(1);
    for (step, decl) in sequence.steps.iter().enumerate() {
        let words = measured.words.get(step).and_then(Option::as_ref);
        let kind = measured.kinds.get(step).and_then(Option::as_ref);
        let row = laid.row(step);
        let reach = |lane: usize| bars::at(&sequence.bars, lane, step, At::All, style.bar_width);
        // What the step takes across, which the frame around it holds.
        let mut across = Extent::NONE;
        let mut step_lanes: Option<(usize, usize)> = None;
        match &decl.kind {
            StepKind::Message(message) if message.from == message.to => {
                let x = laid.x(message.from);
                let (left, right) = reach(message.from);
                let mut end = add(add(x, right), style.loop_width);
                if width_of(words) > 0 {
                    end = add(end, add(LOOP_WORDS, width_of(words)));
                }
                across.add(sub(x, left), end);
                step_lanes = Some((message.from, message.from));
            }
            StepKind::Message(message) => {
                let (low, high) = (message.from.min(message.to), message.from.max(message.to));
                across.add(
                    sub(laid.x(low), reach(low).0),
                    add(laid.x(high), reach(high).1),
                );
                step_lanes = Some((low, high));
            }
            StepKind::Note { first, last, .. } => {
                let need = add(width_of(words), NOTE_PAD * 2);
                let (mut low, mut high) = (laid.x(*first), laid.x(*last));
                if first != last {
                    low = sub(low, NOTE_OVER);
                    high = add(high, NOTE_OVER);
                }
                let short = sub(need, sub(high, low)).max(0);
                let sides = (
                    near(sub(low, half(short))),
                    near(add(high, sub(short, half(short)))),
                );
                let lanes_at = columns(&laid, sequence, style.bar_width, (step, step));
                let (low, high) = grown(&lanes_at, sides, style.margin);
                if let Some(note) = laid.notes.get_mut(step) {
                    *note = Some(Rect {
                        x0: low,
                        y0: row.top,
                        x1: high,
                        y1: row.bottom,
                    });
                }
                across.add(low, high);
                step_lanes = Some((*first, *last));
            }
            StepKind::Gap { .. } => {
                laid.dotted.push((row.top, row.bottom));
                let width = width_of(words);
                if width > 0 {
                    let centre = gap_centre(&laid, spaced, step);
                    let low = sub(centre, half(width));
                    let high = add(low, width);
                    let tall = height_of(words);
                    let top = add(row.top, half(sub(sub(row.bottom, row.top), tall)));
                    laid.blockers.push(Rect {
                        x0: low,
                        y0: top,
                        x1: high,
                        y1: add(top, tall),
                    });
                    across.add(low, high);
                }
            }
            StepKind::Open { .. } => {
                let frame = laid.frames.len();
                laid.frames.push(Frame {
                    open: step,
                    end: step,
                    parent: open.last().map(|o| o.frame),
                    lanes: None,
                    rect: Rect {
                        x0: 0,
                        y0: row.top,
                        x1: 0,
                        y1: row.top,
                    },
                });
                let mut width = badge_width(kind);
                if width_of(words) > 0 {
                    width = add(width, add(HEADER_GAP, width_of(words)));
                }
                open.push(Opened {
                    frame,
                    extent: Extent::NONE,
                    lanes: None,
                    headers: vec![(step, width)],
                });
            }
            StepKind::Else { .. } => {
                let mut width = badge_width(kind);
                if width_of(words) > 0 {
                    width = add(width, add(HEADER_GAP, width_of(words)));
                }
                if let Some(opened) = open.last_mut()
                    && width > 0
                {
                    opened.headers.push((step, width));
                }
            }
            StepKind::End => {}
        }
        laid.inside.push(open.last().map(|o| o.frame));
        if across.low <= across.high {
            laid.left = laid.left.min(across.low);
            laid.right = laid.right.max(across.high);
            if let Some(opened) = open.last_mut() {
                opened.extent.add(across.low, across.high);
                opened.lanes = join_lanes(opened.lanes, step_lanes);
            }
        }
        if matches!(decl.kind, StepKind::End)
            && let Some(opened) = open.pop()
        {
            let mut extent = opened.extent;
            let mut held_lanes = opened.lanes;
            if extent.low > extent.high {
                extent.add(laid.x(0), laid.x(lanes));
                held_lanes = Some((0, lanes));
            }
            let x0 = near(sub(extent.low, style.frame_inset));
            let x1 = add(extent.high, style.frame_inset);
            let first = held_lanes
                .map(|(f, _)| f)
                .or_else(|| laid.at.iter().position(|&x| x > x0 && x < x1));
            let (header_x, x0, x1) =
                headers_place(&laid, style.bar_width, &opened.headers, first, (x0, x1));
            for &(header, _) in &opened.headers {
                if let Some(slot) = laid.headers.get_mut(header) {
                    *slot = Some(header_x);
                }
            }
            let steps = (laid.frames.get(opened.frame).map_or(step, |f| f.open), step);
            let lanes_at = columns(&laid, sequence, style.bar_width, steps);
            let inside_lanes = match first {
                Some(f) => lanes_at.get(f..).unwrap_or(&[]),
                None => &lanes_at,
            };
            let (x0, x1) = grown(inside_lanes, (x0, x1), style.margin);
            // Lifelines stand on even units, so this passes none.
            let x1 = even_up(x1);
            if let Some(frame) = laid.frames.get_mut(opened.frame) {
                frame.end = step;
                frame.lanes = held_lanes;
                frame.rect.x0 = x0;
                frame.rect.x1 = x1;
                frame.rect.y1 = row.bottom;
            }
            laid.left = laid.left.min(x0);
            laid.right = laid.right.max(x1);
            if let Some(around) = open.last_mut() {
                around.extent.add(x0, x1);
                around.lanes = join_lanes(around.lanes, held_lanes);
            }
        }
    }
    words_of_frames(&mut laid, sequence, measured);
    laid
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

/// A lifeline and the bars on it, across.
struct Column {
    x: i32,
    low: i32,
    high: i32,
}

/// Every lifeline with its bars over `steps`.
fn columns(laid: &Laid, sequence: &Sequence, bar: i32, (from, to): (usize, usize)) -> Vec<Column> {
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
fn grown(columns: &[Column], (mut x0, mut x1): (i32, i32), margin: i32) -> (i32, i32) {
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

/// The horizontal bounds of an activation bar run.
pub(crate) fn bar_span(laid: &Laid, run: &Run, width: i32) -> (i32, i32) {
    let x = laid.x(run.who);
    let right = bars::reach(run.level, width).1;
    let x1 = add(x, right);
    (sub(x1, width), x1)
}

/// The bars whose vertical extent meets a header step's badge or words (within [`BREAK`]).
fn bars_at_header(laid: &Laid, bar: i32, step: usize) -> Vec<(usize, i32, i32)> {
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
fn headers_place(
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
fn words_of_frames(laid: &mut Laid, sequence: &Sequence, measured: &Measured<'_>) {
    let mut found = Vec::new();
    for (step, decl) in sequence.steps.iter().enumerate() {
        let Some(x0) = laid.headers.get(step).copied().flatten() else {
            continue;
        };
        let words = measured.words.get(step).and_then(Option::as_ref);
        let kind = measured.kinds.get(step).and_then(Option::as_ref);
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
