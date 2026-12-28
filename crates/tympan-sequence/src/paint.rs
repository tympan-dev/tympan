//! The rows, the scene and the drawing.

use tympan_kernel::{CANVAS_LIMIT_UNITS, Item, Role, Scene};
use tympan_model::diag::{Code, Diagnostic, Subject};
use tympan_model::drawing::{Dash, Drawing, Op, OpKind};
use tympan_model::figure::Figure;
use tympan_model::geom::{Point, Rect};
use tympan_model::head::{HeadKind, HeadSize};
use tympan_model::id::{ItemRef, ItemTable};
use tympan_model::kit::{ColorRole, Kit, Rgb8, Stroke};
use tympan_model::placed::Placed;
use tympan_model::sequence::{Message, Sequence, StepKind};
use tympan_model::text::whole;

use crate::bars::{self, At as Bars};
use crate::measure::{Head, Measured, Words};
use crate::rows::{
    BREAK, HEADER_GAP, Laid, badge_height, badge_width, bar_span, clear, crowded, gap_centre, lay,
};
use crate::space::{LOOP_WORDS, Spaced};
use crate::stroke::{stroke_groups, strokes};
use crate::{add, even_up, half, internal, near, sub};

/// A head of a kit whose edges have none.
const PLAIN_HEAD: (i32, i32) = (9 * 1024, 10 * 1024);
/// The dash of a reply in a kit that states none.
const PLAIN_DASH: (i32, i32) = (5 * 1024, 4 * 1024);

/// How much wider the area of the sequence is than what it holds, on each side.
const SLACK: i32 = 2 * 1024;
/// Between the line over a branch and the sides of its frame: on whole pixels too, the line stays
/// inside the border.
const ELSE_INSET: i32 = 3 * 1024;
/// How often the gaps are widened for the sides of frames and notes.
const ROUNDS: usize = 16;
/// How far a bar is drawn past where it is cut: its end line and round corners.
const OPEN: i32 = 3 * 1024;
/// How far about a bar the paper breaks an arrow that passes it.
const PASS: i32 = 3 * 1024;
/// How much of the muted colour a frame's line has, in percent.
const FRAME_TINT: i32 = 45;
/// How much of its line colour a note's border has, in percent.
const NOTE_TINT: i32 = 55;

/// The area of the sequence, which holds every box, word and line under the title.
const AREA: usize = 0;
const CANVAS_LIMIT: i32 = CANVAS_LIMIT_UNITS.saturating_mul(1024);

struct Sheet<'a> {
    kit: &'a Kit,
    items: Vec<Item>,
    table: ItemTable,
    ops: Vec<Op>,
}

/// Where a line of text starts: at the left it is the ink that starts there, not the side
/// bearing.
#[derive(Clone, Copy)]
enum At {
    Left(i32),
    Centre(i32),
}

impl Sheet<'_> {
    fn item(
        &mut self,
        role: Role,
        rect: Rect,
        slot: Rect,
        parent: Option<usize>,
        what: ItemRef,
    ) -> usize {
        let item = self.table.push(what);
        self.items.push(Item {
            role,
            rect,
            slot,
            parent,
            edge: None,
        });
        item
    }

    /// Sets the lines of one text from `top` down, as one item. `room` is what holds it, where
    /// it is not just its own ink.
    #[expect(
        clippy::too_many_arguments,
        reason = "a text is words, a place, a colour, a parent and a name"
    )]
    fn text(
        &mut self,
        words: Words,
        at: At,
        top: i32,
        color: Rgb8,
        parent: Option<usize>,
        room: Option<Rect>,
        what: ItemRef,
    ) -> Option<Rect> {
        let mut all: Option<Rect> = None;
        let mut set = Vec::new();
        let mut y = top;
        for (line, tall) in words.lines {
            let ascent = sub(line.ascent, line.over);
            let descent = sub(line.descent, line.under);
            let leading = sub(words.line_height, ascent);
            let baseline = add(add(y, half(sub(leading, descent))), add(ascent, line.over));
            let x = match at {
                At::Left(x) => sub(x, line.ink.x0),
                At::Centre(x) => near(sub(x, half(line.advance))),
            };
            let origin = Point {
                x,
                y: whole(baseline),
            };
            y = add(y, tall);
            let ink = line.unfitted;
            if ink.x0 >= ink.x1 || ink.y0 >= ink.y1 {
                continue;
            }
            let rect = Rect {
                x0: add(origin.x, ink.x0),
                y0: add(origin.y, ink.y0),
                x1: add(origin.x, ink.x1),
                y1: add(origin.y, ink.y1),
            };
            all = Some(all.map_or(rect, |a: Rect| Rect {
                x0: a.x0.min(rect.x0),
                y0: a.y0.min(rect.y0),
                x1: a.x1.max(rect.x1),
                y1: a.y1.max(rect.y1),
            }));
            set.push((line, origin));
        }
        let rect = all?;
        let item = self.item(Role::Label, rect, room.unwrap_or(rect), parent, what);
        for (line, origin) in set {
            self.ops.push(Op {
                item,
                parts: false,
                kind: OpKind::Glyphs {
                    line,
                    origin,
                    color,
                },
            });
        }
        all
    }

    /// A participant's box with its bottom at `bottom`, centred on `x`.
    fn head(&mut self, head: Head<'_>, x: i32, bottom: i32, height: i32) -> usize {
        let name = head.decl.name.value.clone();
        let tall = if head.shape.stretches() {
            height
        } else {
            head.height
        };
        let rect = Rect {
            x0: sub(x, half(head.width)),
            y0: sub(bottom, tall),
            x1: add(x, half(head.width)),
            y1: bottom,
        };
        let border = head.style.stroke;
        let inner = Rect {
            x0: add(rect.x0, border),
            y0: add(rect.y0, border),
            x1: sub(rect.x1, border),
            y1: sub(rect.y1, border),
        };
        let item = self.item(
            Role::Box,
            rect,
            inner,
            Some(AREA),
            ItemRef::Box(name.clone()),
        );
        self.ops.push(Op {
            item,
            parts: false,
            kind: OpKind::Rect {
                rect,
                radius: head.style.radius,
                fill: Some(head.color.fill),
                stroke: (border > 0).then_some(Stroke {
                    color: head.color.border,
                    width: border,
                }),
                dash: None,
                gaps: Vec::new(),
            },
        });
        let padding = head.style.padding;
        let (words, lines) = head.caption();
        let content = add(add(head.symbol_size.0, head.symbol_gap), words);
        // The room the padding leaves, and what is set at its middle.
        let across = half(add(
            add(inner.x0, padding.left),
            sub(inner.x1, padding.right),
        ));
        let down = half(add(
            add(inner.y0, padding.top),
            sub(inner.y1, padding.bottom),
        ));
        let start = sub(across, half(content));
        if let Some(symbol) = head.symbol {
            let middle = half(add(symbol.bounds.y0, symbol.bounds.y1));
            let origin = Point {
                x: near(sub(start, symbol.bounds.x0)),
                y: near(sub(down, middle)),
            };
            let drawn = Rect {
                x0: add(origin.x, symbol.bounds.x0),
                y0: add(origin.y, symbol.bounds.y0),
                x1: add(origin.x, symbol.bounds.x1),
                y1: add(origin.y, symbol.bounds.y1),
            };
            let what = ItemRef::Box(name.clone());
            let mark = self.item(Role::Label, drawn, drawn, Some(item), what);
            let shapes = symbol.painted(head.color, self.kit.paper, self.kit.ink);
            self.ops.push(Op {
                item: mark,
                parts: false,
                kind: OpKind::Symbol { origin, shapes },
            });
        }
        let middle = add(
            start,
            add(add(head.symbol_size.0, head.symbol_gap), half(words)),
        );
        let top = sub(down, half(lines));
        let below = add(top, head.label.height);
        // Each text has its own part of the box: right of the symbol, the label over the note.
        // The room ends well above the border, where the lifeline begins.
        let room = Rect {
            x0: if head.symbol.is_some() {
                add(start, head.symbol_size.0)
            } else {
                inner.x0
            },
            y0: inner.y0,
            x1: inner.x1,
            y1: sub(inner.y1, half(padding.bottom).max(1024)),
        };
        let over_note = !head.note.lines.is_empty();
        let label_room = Rect {
            y1: if over_note { below } else { room.y1 },
            ..room
        };
        let note_room = Rect { y0: below, ..room };
        let label = ItemRef::BoxLabel(name.clone());
        let (color, quiet) = (head.color.text, head.quiet);
        self.text(
            head.label,
            At::Centre(middle),
            top,
            color,
            Some(item),
            Some(label_room),
            label,
        );
        let note = ItemRef::BoxNote(name);
        self.text(
            head.note,
            At::Centre(middle),
            below,
            quiet,
            Some(item),
            Some(note_room),
            note,
        );
        item
    }

    fn route(
        &mut self,
        holder: usize,
        points: Vec<Point>,
        radius: i32,
        color: Rgb8,
        dash: Option<Dash>,
    ) {
        let width = self.kit.edge.stroke;
        self.ops.push(Op {
            item: holder,
            parts: false,
            kind: OpKind::Route {
                points,
                radius,
                width,
                color,
                dash,
                stem: None,
                gaps: Vec::new(),
            },
        });
    }

    fn head_size(&self) -> HeadSize {
        let (length, width) = self
            .kit
            .edge
            .head
            .map_or(PLAIN_HEAD, |h| (h.length, h.width));
        HeadSize {
            length,
            width,
            stroke: self.kit.edge.stroke,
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
        self.ops.push(Op {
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
            .kit
            .edge_styles
            .iter()
            .find(|(name, _)| name.as_str() == "dashed")
            .and_then(|(_, style)| style.dash)
            .or(self.kit.edge.dash);
        let (on, off) = stated.unwrap_or(PLAIN_DASH);
        reply.then_some(Dash { on, off, grid: 1 })
    }
}

fn color_of(colors: &[Rgb8], place: usize, ink: Rgb8) -> Rgb8 {
    colors.get(place).copied().unwrap_or(ink)
}

/// `percent` of the way from `from` to `to`, channel by channel.
fn mix(from: Rgb8, to: Rgb8, percent: i32) -> Rgb8 {
    let percent = u32::try_from(percent).unwrap_or(0).min(100);
    let channel = |a: u8, b: u8| {
        let near = u32::from(a).saturating_mul(100_u32.saturating_sub(percent));
        let sum = near.saturating_add(u32::from(b).saturating_mul(percent));
        u8::try_from(sum.saturating_add(50).div_euclid(100)).unwrap_or(u8::MAX)
    };
    Rgb8 {
        r: channel(from.r, to.r),
        g: channel(from.g, to.g),
        b: channel(from.b, to.b),
    }
}

struct Lanes {
    lines: Vec<Rgb8>,
    fills: Vec<Rgb8>,
}

/// What a message is set with.
struct Said<'a> {
    step: usize,
    message: &'a Message,
    words: Option<Words>,
    /// The gap its words stand in.
    gap: usize,
    holder: usize,
}

impl Sheet<'_> {
    /// One message in its row; its arrow ends on the faces of the bars there.
    fn message(&mut self, sequence: &Sequence, said: Said<'_>, laid: &Laid) {
        let Said {
            step,
            message,
            words,
            gap,
            holder,
        } = said;
        // Sequence messages without explicit colour default to calm neutral `slate`.
        let (line, text) = (self.kit.neutral.line, self.kit.neutral.text);
        let dash = self.dash(message.reply);
        let row = laid.row(step);
        let item = ItemRef::Step(step);
        let style = self.kit.sequence;
        let reach =
            |lane: usize, which: Bars| bars::at(&sequence.bars, lane, step, which, style.bar_width);
        if message.from == message.to {
            let x = laid.x(message.from);
            // It leaves the bar it was on and comes back to the one it is on then.
            let left = add(x, reach(message.from, Bars::Before).1);
            let back = add(x, reach(message.from, Bars::After).1);
            let out = add(add(x, reach(message.from, Bars::All).1), style.loop_width);
            let (top, bottom) = (row.y, row.bottom);
            let middle = near(half(add(top, bottom)));
            let tip = Point { x: back, y: bottom };
            let stop = self.stop(back, -1, message.reply);
            let radius = self.kit.edge.corner.min(half(style.loop_height));
            let point = |x, y| Point { x, y };
            // Two routes, so that each has one bend and one head follows its own line.
            self.route(
                holder,
                vec![point(left, top), point(out, top), point(out, middle)],
                radius,
                line,
                dash,
            );
            self.route(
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
                self.text(words, at, above, text, Some(holder), None, item);
            }
            return;
        }
        if let Some(words) = words {
            // Between the faces of the two bars beside the words.
            let next = gap.saturating_add(1);
            let low = add(laid.x(gap), reach(gap, Bars::All).1);
            let high = sub(laid.x(next), reach(next, Bars::All).0);
            let centre = add(low, half(sub(high, low)));
            let at = At::Centre(centre);
            self.text(words, at, row.top, text, Some(holder), None, item);
        }
        let y = row.y;
        let forward = message.to > message.from;
        let face = |lane: usize, rightward: bool| {
            let (left, right) = reach(lane, Bars::All);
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
        self.route(
            holder,
            vec![Point { x: from, y }, Point { x: stop, y }],
            0,
            line,
            dash,
        );
        self.arrow_head(holder, Point { x: to, y }, direction, message.reply, line);
    }

    fn rule(
        &mut self,
        item: usize,
        from: Point,
        to: Point,
        color: Rgb8,
        group: usize,
        dash: Option<Dash>,
    ) {
        self.ops.push(Op {
            item,
            parts: false,
            kind: OpKind::Rule {
                from,
                to,
                width: 1024,
                color,
                group,
                dash,
            },
        });
    }

    /// A lifeline from `top` down, dotted where time passes and broken under words.
    fn lifeline(&mut self, group: usize, top: i32, laid: &Laid, color: Rgb8) {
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
                self.rule(AREA, point(from), point(to), color, group, dash);
            }
        }
    }

    /// The bars, each with the paper about it where an arrow or a frame's horizontal border
    /// passes: the line is broken there.
    fn bars(&mut self, sequence: &Sequence, laid: &Laid, lanes: &Lanes, heads: &[usize]) {
        let width = self.kit.sequence.bar_width;
        let passing: Vec<(usize, usize, i32)> = sequence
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
            .collect();
        // Every passing cutout before any bar is painted, so a bar never cuts a lower bar on the
        // same lifeline.
        for run in &laid.runs {
            let (x0, x1) = bar_span(laid, run, width);
            let item = heads.get(run.who).copied().unwrap_or(AREA);
            for &(low, high, y) in &passing {
                if low < run.who && run.who < high && run.top <= y && y <= run.bottom {
                    let rect = Rect {
                        x0: sub(x0, PASS),
                        y0: sub(y, PASS),
                        x1: add(x1, PASS),
                        y1: add(y, PASS),
                    };
                    self.part(item, rect);
                }
            }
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
                        self.part(item, rect);
                    }
                }
            }
        }
        for run in &laid.runs {
            let (x0, x1) = bar_span(laid, run, width);
            let item = heads.get(run.who).copied().unwrap_or(AREA);
            // A bar runs on behind a note, and stops short of a frame's words. Where it is cut it
            // is drawn a little further, under the note or under paper, so that its end is open:
            // only where it begins and ends is there a line across it.
            let notes: Vec<Rect> = laid.notes.iter().flatten().copied().collect();
            let paper: Vec<(i32, i32)> =
                clear(&laid.blockers, (x0, x1), run.top, run.bottom, BREAK);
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
                    let fill = color_of(&lanes.fills, run.who, self.kit.paper);
                    let line = color_of(&lanes.lines, run.who, self.kit.ink);
                    let stroke = Stroke {
                        color: line,
                        width: 1024,
                    };
                    self.rect(item, rect, 2048, Some(fill), Some(stroke));
                    // At words there is no note to go under.
                    let paper = |y0, y1| Rect { x0, y0, x1, y1 };
                    if open_top && top == above {
                        let over = paper(rect.y0, top);
                        self.part(item, over);
                    }
                    if open_bottom && bottom == below {
                        let over = paper(bottom, rect.y1);
                        self.part(item, over);
                    }
                }
            }
        }
    }

    fn rect(
        &mut self,
        item: usize,
        rect: Rect,
        radius: i32,
        fill: Option<Rgb8>,
        stroke: Option<Stroke<Rgb8>>,
    ) {
        self.ops.push(Op {
            item,
            parts: false,
            kind: OpKind::Rect {
                rect,
                radius,
                fill,
                stroke,
                dash: None,
                gaps: Vec::new(),
            },
        });
    }

    /// Paper that parts what is under it from what is drawn next.
    fn part(&mut self, item: usize, rect: Rect) {
        self.ops.push(Op {
            item,
            parts: true,
            kind: OpKind::Rect {
                rect,
                radius: 0,
                fill: Some(self.kit.paper),
                stroke: None,
                dash: None,
                gaps: Vec::new(),
            },
        });
    }

    /// A crisp framed corner badge for `ALT`/`ELSE`/`OPT`/`LOOP`, checked as a child box of its
    /// frame, returning its width.
    fn badge(
        &mut self,
        x: i32,
        middle: i32,
        kind: Words,
        holder: usize,
        what: ItemRef,
        border_color: Rgb8,
    ) -> i32 {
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
        let badge_item = self.item(Role::Box, rect, inner, Some(holder), what.clone());
        let fill = self.kit.panel_depths[0].fill;
        let stroke = Stroke {
            color: border_color,
            width: 1024,
        };
        self.rect(badge_item, rect, 3 * 1024, Some(fill), Some(stroke));
        let up = sub(middle, half(kind.height));
        let centre = At::Centre(half(add(rect.x0, rect.x1)));
        self.text(
            kind,
            centre,
            up,
            self.kit.muted,
            Some(badge_item),
            Some(inner),
            what,
        );
        bw
    }

    /// A box that is not a participant's: a frame or a note.
    fn boxed(
        &mut self,
        rect: Rect,
        holder: usize,
        what: ItemRef,
        fill: Option<Rgb8>,
        line: Rgb8,
    ) -> usize {
        let inner = Rect {
            x0: add(rect.x0, 1024),
            y0: add(rect.y0, 1024),
            x1: sub(rect.x1, 1024),
            y1: sub(rect.y1, 1024),
        };
        let item = self.item(Role::Box, rect, inner, Some(holder), what);
        let stroke = Stroke {
            color: line,
            width: 1024,
        };
        self.rect(item, rect, 6 * 1024, fill, Some(stroke));
        item
    }
}

fn too_large(figure: &Figure) -> Vec<Diagnostic> {
    let mut diagnostic = Diagnostic::new(
        Code::G001,
        "The sequence does not fit the largest canvas, 65536 units a side.".to_owned(),
    );
    diagnostic.subjects.push(Subject {
        id: None,
        path: None,
        file: figure.file.clone(),
        location: None,
    });
    vec![diagnostic]
}

/// Lays out with `lay`, which also says how much wider each gap must be, until none has to,
/// widening at most `rounds` times. Widening a gap moves everything right of it, so this settles
/// in a few; `None` if it has not, and then nothing may be drawn.
fn settle<T>(
    spaced: &mut Spaced,
    rounds: usize,
    mut lay: impl FnMut(&Spaced) -> (T, Vec<i32>),
) -> Option<T> {
    for round in 0..=rounds {
        let (laid, more) = lay(spaced);
        if more.iter().all(|&by| by <= 0) {
            return Some(laid);
        }
        if round < rounds {
            for (gap, by) in spaced.gaps.iter_mut().zip(more) {
                *gap = even_up(add(*gap, by.max(0)));
            }
        }
    }
    None
}

pub(crate) fn paint(
    figure: &Figure,
    sequence: &Sequence,
    kit: &Kit,
    mut measured: Measured<'_>,
    mut spaced: Spaced,
) -> Result<Placed, Vec<Diagnostic>> {
    let margin = kit.spacing.margin;
    let mut sheet = Sheet {
        kit,
        items: Vec::new(),
        table: ItemTable::default(),
        ops: Vec::new(),
    };
    let nowhere = Rect {
        x0: 0,
        y0: 0,
        x1: 0,
        y1: 0,
    };
    sheet.item(Role::Box, nowhere, nowhere, None, ItemRef::Sequence);

    let mut top = margin.top;
    let mut titled = margin.left;
    if !measured.title.lines.is_empty() {
        let height = measured.title.height;
        let title = std::mem::take(&mut measured.title);
        let set = sheet.text(
            title,
            At::Left(margin.left),
            top,
            kit.ink,
            None,
            None,
            ItemRef::Figure,
        );
        titled = set.map_or(titled, |r| r.x1);
        top = add(add(top, height), kit.spacing.title_gap);
    }
    let tallest = measured.heads.iter().map(|h| h.height).max().unwrap_or(0);
    let below = near(add(top, tallest));
    let settled = settle(&mut spaced, ROUNDS, |spaced| {
        let laid = lay(sequence, &measured, kit, spaced, below);
        let more = crowded(&laid, sequence, kit);
        (laid, more)
    });
    let Some(mut laid) = settled else {
        // The checker has no rule between a lifeline and a frame it does not belong to.
        return Err(internal(
            figure,
            "A side of a frame or a note stays by a lifeline it does not hold.".to_owned(),
        ));
    };
    let across = near(sub(margin.left, laid.left));
    shift(&mut laid, across);
    let far = laid.right.max(titled);
    if far > CANVAS_LIMIT || laid.bottom > CANVAS_LIMIT {
        return Err(too_large(figure));
    }

    let colors: Vec<ColorRole> = measured.heads.iter().map(|h| h.color).collect();
    let lanes = Lanes {
        lines: colors.iter().map(|c| c.line).collect(),
        fills: colors.iter().map(|c| c.fill).collect(),
    };
    let mut heads = Vec::with_capacity(measured.heads.len());
    for (at, head) in std::mem::take(&mut measured.heads).into_iter().enumerate() {
        heads.push(sheet.head(head, laid.x(at), below, tallest));
    }

    // The frames first: whatever stands in one names it.
    let quiet = mix(kit.paper, kit.muted, FRAME_TINT);
    let mut frames: Vec<usize> = Vec::with_capacity(laid.frames.len());
    for frame in &laid.frames {
        let holder = frame
            .parent
            .and_then(|p| frames.get(p).copied())
            .unwrap_or(AREA);
        let item = sheet.boxed(frame.rect, holder, ItemRef::Step(frame.open), None, quiet);
        frames.push(item);
    }
    let holder = |at: usize| {
        laid.inside
            .get(at)
            .copied()
            .flatten()
            .and_then(|f| frames.get(f).copied())
            .unwrap_or(AREA)
    };

    // Sequence lifelines default to calm neutral `slate`; participant headers keep their own hue.
    let lifeline_color = mix(kit.paper, kit.neutral.line, kit.sequence.lifeline);
    for group in 0..lanes.lines.len() {
        sheet.lifeline(group, below, &laid, lifeline_color);
    }

    let mut notes = Vec::new();
    let words = std::mem::take(&mut measured.words);
    let mut kinds = std::mem::take(&mut measured.kinds).into_iter();
    for (at, (step, words)) in sequence.steps.iter().zip(words).enumerate() {
        let kind = kinds.next().flatten();
        let row = laid.row(at);
        let item = holder(at);
        match &step.kind {
            StepKind::Message(message) => {
                let gap = spaced.words.get(at).copied().unwrap_or(0);
                let said = Said {
                    step: at,
                    message,
                    words,
                    gap,
                    holder: item,
                };
                sheet.message(sequence, said, &laid);
            }
            StepKind::Open { .. } => {
                let middle = half(add(row.top, row.bottom));
                let mut x = laid.headers.get(at).copied().flatten().unwrap_or(0);
                if let Some(kind) = kind {
                    let bw = sheet.badge(x, middle, kind, item, ItemRef::Step(at), quiet);
                    x = add(x, add(bw, HEADER_GAP));
                }
                if let Some(words) = words {
                    let up = sub(middle, half(words.height));
                    let what = ItemRef::Step(at);
                    sheet.text(words, At::Left(x), up, kit.ink, Some(item), None, what);
                }
            }
            StepKind::Else { .. } => {
                let Some(frame) = laid
                    .inside
                    .get(at)
                    .copied()
                    .flatten()
                    .and_then(|f| laid.frames.get(f))
                else {
                    continue;
                };
                let point = |x| Point { x, y: row.y };
                let dash = Dash {
                    on: 6 * 1024,
                    off: 4 * 1024,
                    grid: 1,
                };
                let from = add(frame.rect.x0, ELSE_INSET);
                let to = sub(frame.rect.x1, ELSE_INSET);
                for (start, stop) in clear_x(&laid, kit.sequence.bar_width, row.y, from, to, PASS) {
                    sheet.rule(item, point(start), point(stop), quiet, at, Some(dash));
                }
                let middle = half(add(row.y, row.bottom));
                let mut x = laid.headers.get(at).copied().flatten().unwrap_or(0);
                if let Some(kind) = kind {
                    let bw = sheet.badge(x, middle, kind, item, ItemRef::Step(at), quiet);
                    x = add(x, add(bw, HEADER_GAP));
                }
                if let Some(words) = words {
                    let up = sub(middle, half(words.height));
                    let what = ItemRef::Step(at);
                    sheet.text(words, At::Left(x), up, kit.ink, Some(item), None, what);
                }
            }
            StepKind::Note { first, last, .. } => {
                if let (Some(Some(rect)), Some(words)) = (laid.notes.get(at), words) {
                    // Over one lifeline it is that one's colour; over several, neutral.
                    let color = if first == last {
                        colors.get(*first).copied().unwrap_or(kit.neutral)
                    } else {
                        kit.neutral
                    };
                    notes.push((at, *rect, words, color, item));
                }
            }
            StepKind::Gap { .. } => {
                if let Some(words) = words {
                    let centre = At::Centre(gap_centre(&laid, &spaced, at));
                    let tall = sub(row.bottom, row.top);
                    let up = add(row.top, half(sub(tall, words.height)));
                    let what = ItemRef::Step(at);
                    sheet.text(words, centre, up, kit.muted, Some(item), None, what);
                }
            }
            StepKind::End => {}
        }
    }
    sheet.bars(sequence, &laid, &lanes, &heads);
    for (at, rect, words, color, holder) in notes {
        let line = mix(kit.paper, color.line, NOTE_TINT);
        let what = ItemRef::Step(at);
        let item = sheet.boxed(rect, holder, what.clone(), Some(color.fill), line);
        let centre = At::Centre(half(add(rect.x0, rect.x1)));
        let up = add(rect.y0, half(sub(sub(rect.y1, rect.y0), words.height)));
        sheet.text(words, centre, up, color.text, Some(item), None, what);
    }

    // A line's ink reaches half its width past its end.
    let end = add(laid.bottom, 1024);
    let canvas = Rect {
        x0: 0,
        y0: 0,
        x1: up_to(add(far, margin.right)),
        y1: up_to(add(end, margin.bottom)),
    };
    // The area is a little larger than what is in it, within the canvas, so that words and lines
    // at its sides stay in it on whole pixels.
    let area = Rect {
        x0: sub(margin.left, SLACK).max(0),
        y0: top,
        x1: add(laid.right, SLACK).min(canvas.x1),
        y1: add(end, SLACK).min(canvas.y1),
    };
    if let Some(item) = sheet.items.get_mut(AREA) {
        item.rect = area;
        item.slot = area;
    }
    if canvas.x1 > CANVAS_LIMIT || canvas.y1 > CANVAS_LIMIT {
        return Err(too_large(figure));
    }
    let drawing = Drawing {
        width: canvas.x1,
        height: canvas.y1,
        background: kit.paper,
        ops: sheet.ops,
    };
    let mut scene = Scene {
        canvas,
        clearance: kit.spacing.clearance,
        items: sheet.items,
        edges: Vec::new(),
        allows: Vec::new(),
        strokes: Vec::new(),
        groups: stroke_groups(sequence, kit.sequence.bar_width),
    };
    scene.strokes = strokes(&drawing);
    Placed::new(scene, sheet.table, drawing).map_err(|why| {
        internal(
            figure,
            format!("The sequence's scene and drawing do not fit: {why:?}."),
        )
    })
}

/// The horizontal stretches of `from..to` at `y` that clear every activation bar whose rectangle
/// grown by `room` meets the 1-unit rule at `y`.
fn clear_x(laid: &Laid, bar_width: i32, y: i32, from: i32, to: i32, room: i32) -> Vec<(i32, i32)> {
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

/// Moves everything across by `by`.
fn shift(laid: &mut Laid, by: i32) {
    let moved = |r: &mut Rect| {
        r.x0 = add(r.x0, by);
        r.x1 = add(r.x1, by);
    };
    for x in &mut laid.at {
        *x = add(*x, by);
    }
    for frame in &mut laid.frames {
        moved(&mut frame.rect);
    }
    for note in laid.notes.iter_mut().flatten() {
        moved(note);
    }
    for x in laid.headers.iter_mut().flatten() {
        *x = add(*x, by);
    }
    for blocker in &mut laid.blockers {
        moved(blocker);
    }
    laid.left = add(laid.left, by);
    laid.right = add(laid.right, by);
}

/// Up to a whole unit.
fn up_to(a: i32) -> i32 {
    near(add(a, 511))
}

#[cfg(test)]
mod tests {
    use super::{Spaced, settle};

    /// Lifelines that must be 10 sub-units further apart, or forever more.
    #[test]
    fn what_is_still_crowded_after_the_rounds_is_not_drawn() {
        let spaced = || Spaced {
            gaps: vec![0],
            words: Vec::new(),
        };
        let until = |gap: i32| {
            move |spaced: &Spaced| {
                let now = spaced.gaps.first().copied().unwrap_or(0);
                (now, vec![gap.saturating_sub(now)])
            }
        };
        assert_eq!(settle(&mut spaced(), 1, until(10)), Some(2048));
        assert_eq!(settle(&mut spaced(), 0, until(10)), None);
        assert_eq!(settle(&mut spaced(), 16, |_| ((), vec![1])), None);
        assert_eq!(settle(&mut spaced(), 0, until(0)), Some(0));
    }
}
