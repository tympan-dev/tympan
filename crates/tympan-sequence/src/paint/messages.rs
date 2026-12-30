//! The arrows of the messages, and their words.

use tympan_model::drawing::{Dash, Op, OpKind};
use tympan_model::geom::Point;
use tympan_model::head::{HeadKind, HeadSize};
use tympan_model::id::ItemRef;
use tympan_model::kit::Rgb8;
use tympan_model::sequence::{Message, Sequence};

use super::sheet::{At, Sheet};
use crate::bars::{self, At as Bars};
use crate::measure::Words;
use crate::rows::Laid;
use crate::space::LOOP_WORDS;
use crate::{add, half, near, sub};

/// A head of a kit whose edges have none.
const PLAIN_HEAD: (i32, i32) = (9 * 1024, 10 * 1024);
/// The dash of a reply in a kit that states none.
const PLAIN_DASH: (i32, i32) = (5 * 1024, 4 * 1024);

/// What a message is set with.
pub(super) struct Said<'a> {
    pub(super) step: usize,
    pub(super) message: &'a Message,
    pub(super) words: Option<Words>,
    /// The gap its words stand in.
    pub(super) gap: usize,
    pub(super) holder: usize,
}

/// The messages of a laid out sequence, set on a sheet.
pub(super) struct Messages<'s, 'k> {
    pub(super) sheet: &'s mut Sheet<'k>,
    pub(super) sequence: &'s Sequence,
    pub(super) laid: &'s Laid,
}

impl Messages<'_, '_> {
    /// One message in its row; its arrow ends on the faces of the bars there.
    pub(super) fn message(&mut self, said: Said<'_>) {
        // Sequence messages without explicit colour default to calm neutral `slate`.
        let look = (
            self.sheet.kit.palette.neutral.line,
            self.sheet.kit.palette.neutral.text,
        );
        if said.message.from == said.message.to {
            self.own_loop(said, look);
        } else {
            self.across(said, look);
        }
    }

    /// How far a bar of `lane` reaches to each side at `step`.
    fn reach(&self, lane: usize, step: usize, which: Bars) -> (i32, i32) {
        let width = self.sheet.kit.sequence.bar_width;
        bars::at(&self.sequence.bars, lane, step, which, width)
    }

    /// A loop from a lifeline back to it, its words beside.
    fn own_loop(&mut self, said: Said<'_>, (line, text): (Rgb8, Rgb8)) {
        let Said {
            step,
            message,
            words,
            holder,
            ..
        } = said;
        let dash = self.dash(message.reply);
        let row = self.laid.row(step);
        let item = ItemRef::Step(step);
        let style = self.sheet.kit.sequence;
        let x = self.laid.x(message.from);
        // It leaves the bar it was on and comes back to the one it is on then.
        let left = add(x, self.reach(message.from, step, Bars::Before).1);
        let back = add(x, self.reach(message.from, step, Bars::After).1);
        let out = add(
            add(x, self.reach(message.from, step, Bars::All).1),
            style.loop_width,
        );
        let (top, bottom) = (row.y, row.bottom);
        let middle = near(half(add(top, bottom)));
        let tip = Point { x: back, y: bottom };
        let stop = self.stop(back, -1, message.reply);
        let radius = self
            .sheet
            .kit
            .edges
            .default
            .corner
            .min(half(style.loop_height));
        let point = |x, y| Point { x, y };
        // Two routes, so that each has one bend and one head follows its own line.
        self.sheet.route(
            holder,
            vec![point(left, top), point(out, top), point(out, middle)],
            radius,
            line,
            dash,
        );
        self.sheet.route(
            holder,
            vec![point(out, middle), point(out, bottom), point(stop, bottom)],
            radius,
            line,
            dash,
        );
        self.arrow_head(holder, tip, -1, message.reply, line);
        if let Some(words) = words {
            let above = sub(middle, half(words.height));
            let at = At::Left(add(out, LOOP_WORDS));
            self.sheet
                .text(words, at, above, text, Some(holder), None, item);
        }
    }

    /// An arrow from one lifeline to another, its words over it.
    fn across(&mut self, said: Said<'_>, (line, text): (Rgb8, Rgb8)) {
        let Said {
            step,
            message,
            words,
            gap,
            holder,
        } = said;
        let dash = self.dash(message.reply);
        let row = self.laid.row(step);
        let item = ItemRef::Step(step);
        let laid = self.laid;
        if let Some(words) = words {
            // Between the faces of the two bars beside the words.
            let next = gap.saturating_add(1);
            let low = add(laid.x(gap), self.reach(gap, step, Bars::All).1);
            let high = sub(laid.x(next), self.reach(next, step, Bars::All).0);
            let centre = add(low, half(sub(high, low)));
            let at = At::Centre(centre);
            self.sheet
                .text(words, at, row.top, text, Some(holder), None, item);
        }
        let y = row.y;
        let forward = message.to > message.from;
        let face = |lane: usize, rightward: bool| {
            let (left, right) = self.reach(lane, step, Bars::All);
            if rightward {
                add(laid.x(lane), right)
            } else {
                sub(laid.x(lane), left)
            }
        };
        let from = face(message.from, forward);
        let to = face(message.to, !forward);
        let direction = if forward { 1 } else { -1 };
        let stop = self.stop(to, direction, message.reply);
        self.sheet.route(
            holder,
            vec![Point { x: from, y }, Point { x: stop, y }],
            0,
            line,
            dash,
        );
        self.arrow_head(holder, Point { x: to, y }, direction, message.reply, line);
    }

    fn head_size(&self) -> HeadSize {
        let (length, width) = self
            .sheet
            .kit
            .edges
            .default
            .head
            .map_or(PLAIN_HEAD, |h| (h.length, h.width));
        HeadSize {
            length,
            width,
            stroke: self.sheet.kit.edges.default.stroke,
        }
    }

    /// The head of an arrow that arrives at `tip`, towards `direction` along the x axis.
    fn arrow_head(&mut self, holder: usize, tip: Point, direction: i32, reply: bool, color: Rgb8) {
        let size = self.head_size();
        let kind = if reply {
            OpKind::Head {
                kind: HeadKind::Open,
                tip,
                direction: (direction, 0),
                size,
                color,
            }
        } else {
            let back = sub(tip.x, size.length.saturating_mul(direction));
            let wing = |y: i32| Point { x: back, y };
            OpKind::Polygon {
                points: vec![
                    tip,
                    wing(sub(tip.y, half(size.width))),
                    wing(add(tip.y, half(size.width))),
                ],
                fill: color,
            }
        };
        self.sheet.ops.push(Op {
            item: holder,
            parts: false,
            kind,
        });
    }

    /// Where the line of an arrow stops short of its tip.
    fn stop(&self, tip: i32, direction: i32, reply: bool) -> i32 {
        let kind = if reply {
            HeadKind::Open
        } else {
            HeadKind::Triangle
        };
        sub(tip, kind.inset(self.head_size()).saturating_mul(direction))
    }

    fn dash(&self, reply: bool) -> Option<Dash> {
        let stated = self
            .sheet
            .kit
            .edges
            .named
            .iter()
            .find(|(name, _)| name.as_str() == "dashed")
            .and_then(|(_, style)| style.dash)
            .or(self.sheet.kit.edges.default.dash);
        let (on, off) = stated.unwrap_or(PLAIN_DASH);
        reply.then_some(Dash { on, off, grid: 1 })
    }
}
