//! The steps in their rows: what each sets besides the lifelines and bars.

use tympan_kernel::Role;
use tympan_model::drawing::Dash;
use tympan_model::geom::{Point, Rect};
use tympan_model::id::ItemRef;
use tympan_model::kit::{ColorRole, Rgb8, Stroke};
use tympan_model::sequence::{Sequence, Step, StepKind};

use super::lanes::{PASS, clear_x};
use super::messages::{Messages, Said};
use super::sheet::{At, Sheet};
use super::{AREA, mix};
use crate::measure::Words;
use crate::rows::{HEADER_GAP, Laid, badge_height, badge_width, gap_centre};
use crate::space::Spaced;
use crate::{add, half, near, sub};

/// Between the line over a branch and the sides of its frame: on whole pixels too, the line stays
/// inside the border.
const ELSE_INSET: i32 = 3 * 1024;
/// How much of its line colour a note's border has, in percent.
const NOTE_TINT: i32 = 55;

/// A note, set after the bars so that they run on behind it.
struct Note {
    step: usize,
    rect: Rect,
    words: Words,
    color: ColorRole,
    holder: usize,
}

/// The steps of a laid out sequence, set on a sheet.
pub(super) struct Steps<'s, 'k> {
    pub(super) sheet: &'s mut Sheet<'k>,
    pub(super) laid: &'s Laid,
    pub(super) spaced: &'s Spaced,
    /// The line colour of frames.
    pub(super) quiet: Rgb8,
    /// The item of each frame, once [`Steps::frames`] has set them.
    pub(super) frames: Vec<usize>,
}

/// The notes of a sequence, waiting for the bars.
pub(super) struct Notes(Vec<Note>);

impl Steps<'_, '_> {
    /// The frames first: whatever stands in one names it.
    pub(super) fn frames(&mut self) {
        let laid = self.laid;
        for frame in &laid.frames {
            let holder = frame
                .parent
                .and_then(|p| self.frames.get(p).copied())
                .unwrap_or(AREA);
            let what = ItemRef::Step(frame.open);
            let item = self.sheet.boxed(frame.rect, holder, what, None, self.quiet);
            self.frames.push(item);
        }
    }

    /// The item that holds what the step at `at` sets.
    fn holder(&self, at: usize) -> usize {
        self.laid
            .inside
            .get(at)
            .copied()
            .flatten()
            .and_then(|f| self.frames.get(f).copied())
            .unwrap_or(AREA)
    }

    /// Every step but the notes' boxes, which are returned.
    pub(super) fn all(
        &mut self,
        sequence: &Sequence,
        words: Vec<Option<Words>>,
        kinds: Vec<Option<Words>>,
        colors: &[ColorRole],
    ) -> Notes {
        let mut notes = Vec::new();
        let mut kinds = kinds.into_iter();
        for (at, (step, words)) in sequence.steps.iter().zip(words).enumerate() {
            let kind = kinds.next().flatten();
            match &step.kind {
                StepKind::Note { first, last, .. } => {
                    if let (Some(Some(rect)), Some(words)) = (self.laid.notes.get(at), words) {
                        // Over one lifeline it is that one's colour; over several, neutral.
                        let neutral = self.sheet.kit.palette.neutral;
                        let color = if first == last {
                            colors.get(*first).copied().unwrap_or(neutral)
                        } else {
                            neutral
                        };
                        notes.push(Note {
                            step: at,
                            rect: *rect,
                            words,
                            color,
                            holder: self.holder(at),
                        });
                    }
                }
                _ => self.one(sequence, at, step, words, kind),
            }
        }
        Notes(notes)
    }

    fn one(
        &mut self,
        sequence: &Sequence,
        at: usize,
        step: &Step,
        words: Option<Words>,
        kind: Option<Words>,
    ) {
        let row = self.laid.row(at);
        let item = self.holder(at);
        match &step.kind {
            StepKind::Message(message) => {
                let gap = self.spaced.words.get(at).copied().unwrap_or(0);
                let said = Said {
                    step: at,
                    message,
                    words,
                    gap,
                    holder: item,
                };
                let mut messages = Messages {
                    sheet: self.sheet,
                    sequence,
                    laid: self.laid,
                };
                messages.message(said);
            }
            StepKind::Open { .. } => {
                let middle = half(add(row.top, row.bottom));
                self.header(at, middle, kind, words);
            }
            StepKind::Else { .. } => {
                if self.branch_line(at, row.y) {
                    let middle = half(add(row.y, row.bottom));
                    self.header(at, middle, kind, words);
                }
            }
            StepKind::Gap { .. } => {
                if let Some(words) = words {
                    let centre = At::Centre(gap_centre(self.laid, self.spaced, at));
                    let tall = sub(row.bottom, row.top);
                    let up = add(row.top, half(sub(tall, words.height)));
                    let what = ItemRef::Step(at);
                    let muted = self.sheet.kit.palette.muted;
                    self.sheet
                        .text(words, centre, up, muted, Some(item), None, what);
                }
            }
            StepKind::Note { .. } | StepKind::End => {}
        }
    }

    /// The badge and the words of a frame or of one of its branches.
    fn header(&mut self, at: usize, middle: i32, kind: Option<Words>, words: Option<Words>) {
        let item = self.holder(at);
        let mut x = self.laid.headers.get(at).copied().flatten().unwrap_or(0);
        if let Some(kind) = kind {
            let bw = self.badge(x, middle, kind, item, ItemRef::Step(at));
            x = add(x, add(bw, HEADER_GAP));
        }
        if let Some(words) = words {
            let up = sub(middle, half(words.height));
            let what = ItemRef::Step(at);
            let ink = self.sheet.kit.palette.ink;
            self.sheet
                .text(words, At::Left(x), up, ink, Some(item), None, what);
        }
    }

    /// The dashed line over a branch at `y`. `false` for a branch in no frame.
    fn branch_line(&mut self, at: usize, y: i32) -> bool {
        let laid = self.laid;
        let Some(frame) = laid
            .inside
            .get(at)
            .copied()
            .flatten()
            .and_then(|f| laid.frames.get(f))
        else {
            return false;
        };
        let item = self.holder(at);
        let point = |x| Point { x, y };
        let dash = Dash {
            on: 6 * 1024,
            off: 4 * 1024,
            grid: 1,
        };
        let from = add(frame.rect.x0, ELSE_INSET);
        let to = sub(frame.rect.x1, ELSE_INSET);
        let width = self.sheet.kit.sequence.bar_width;
        for (start, stop) in clear_x(laid, width, y, from, to, PASS) {
            self.sheet
                .rule(item, point(start), point(stop), self.quiet, at, Some(dash));
        }
        true
    }

    pub(super) fn notes(&mut self, notes: Notes) {
        for note in notes.0 {
            let Note {
                step,
                rect,
                words,
                color,
                holder,
            } = note;
            let line = mix(self.sheet.kit.palette.paper, color.line, NOTE_TINT);
            let what = ItemRef::Step(step);
            let item = self
                .sheet
                .boxed(rect, holder, what.clone(), Some(color.fill), line);
            let centre = At::Centre(half(add(rect.x0, rect.x1)));
            let up = add(rect.y0, half(sub(sub(rect.y1, rect.y0), words.height)));
            self.sheet
                .text(words, centre, up, color.text, Some(item), None, what);
        }
    }

    /// A crisp framed corner badge for `ALT`/`ELSE`/`OPT`/`LOOP`, checked as a child box of its
    /// frame, returning its width.
    fn badge(&mut self, x: i32, middle: i32, kind: Words, holder: usize, what: ItemRef) -> i32 {
        let bw = badge_width(Some(&kind));
        let bh = badge_height(Some(&kind));
        let y0 = near(sub(middle, half(bh)));
        let rect = Rect {
            x0: x,
            y0,
            x1: add(x, bw),
            y1: add(y0, bh),
        };
        let inner = Rect {
            x0: add(rect.x0, 1024),
            y0: add(rect.y0, 1024),
            x1: sub(rect.x1, 1024),
            y1: sub(rect.y1, 1024),
        };
        let badge_item = self
            .sheet
            .item(Role::Box, rect, inner, Some(holder), what.clone());
        let fill = self.sheet.kit.palette.panel_depths[0].fill;
        let stroke = Stroke {
            color: self.quiet,
            width: 1024,
        };
        self.sheet
            .rect(badge_item, rect, 3 * 1024, Some(fill), Some(stroke));
        let up = sub(middle, half(kind.height));
        let centre = At::Centre(half(add(rect.x0, rect.x1)));
        self.sheet.text(
            kind,
            centre,
            up,
            self.sheet.kit.palette.muted,
            Some(badge_item),
            Some(inner),
            what,
        );
        bw
    }
}
