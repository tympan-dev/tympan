//! The rows, the scene and the drawing.

use tympan_kernel::{CANVAS_LIMIT_UNITS, Item, Role, Scene};
use tympan_model::diag::{Code, Diagnostic, Subject};
use tympan_model::drawing::{Dash, Drawing, Op, OpKind};
use tympan_model::figure::Figure;
use tympan_model::geom::{Point, Rect};
use tympan_model::head::{HeadKind, HeadSize};
use tympan_model::id::{ItemRef, ItemTable};
use tympan_model::kit::{Kit, Rgb8, Stroke};
use tympan_model::placed::Placed;
use tympan_model::sequence::{Message, Sequence, StepKind};
use tympan_model::text::whole;

use crate::measure::{Head, Measured, Words};
use crate::space::{LOOP_WORDS, Spaced};
use crate::stroke::strokes;
use crate::{add, half, internal, near, sub};

/// Above a step's words, or its arrow.
const BEFORE: i32 = 10 * 1024;
/// Between words and the arrow under them.
const OVER_ARROW: i32 = 7 * 1024;
/// Under an arrow.
const AFTER: i32 = 12 * 1024;
/// Between the participants' boxes and the first step.
const UNDER_HEADS: i32 = 10 * 1024;
/// A head of a kit whose edges have none.
const PLAIN_HEAD: (i32, i32) = (9 * 1024, 10 * 1024);
/// The dash of a reply in a kit that states none.
const PLAIN_DASH: (i32, i32) = (5 * 1024, 4 * 1024);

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
                At::Left(x) => sub(x, line.unfitted.x0),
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
    fn head(&mut self, head: Head<'_>, x: i32, bottom: i32, height: i32) {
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
            kind: OpKind::Rect {
                rect,
                radius: head.style.radius,
                fill: Some(head.color.fill),
                stroke: (border > 0).then_some(Stroke {
                    color: head.color.line,
                    width: border,
                }),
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
    }

    fn route(&mut self, points: Vec<Point>, radius: i32, color: Rgb8, dash: Option<Dash>) {
        let width = self.kit.edge.stroke;
        self.ops.push(Op {
            item: AREA,
            kind: OpKind::Route {
                points,
                radius,
                width,
                color,
                dash,
                stem: None,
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
    fn arrow_head(&mut self, tip: Point, direction: i32, reply: bool, color: Rgb8) {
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
        self.ops.push(Op { item: AREA, kind });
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
    /// Where each lifeline is.
    at: Vec<i32>,
    lines: Vec<Rgb8>,
    words: Vec<Rgb8>,
}

impl Sheet<'_> {
    /// One message from the row that starts at `y`; gives where the next starts.
    #[expect(
        clippy::too_many_arguments,
        reason = "a message is its words, its step, its row and the lanes"
    )]
    fn message(
        &mut self,
        step: usize,
        message: &Message,
        words: Option<Words>,
        gap: usize,
        lanes: &Lanes,
        y: i32,
        far: &mut i32,
    ) -> i32 {
        let at = |n: usize| lanes.at.get(n).copied().unwrap_or(0);
        let ink = self.kit.ink;
        let (line, text) = (
            color_of(&lanes.lines, message.from, ink),
            color_of(&lanes.words, message.from, ink),
        );
        let dash = self.dash(message.reply);
        let y = add(y, BEFORE);
        let item = ItemRef::Step(step);
        let style = self.kit.sequence;
        if message.from == message.to {
            let from = at(message.from);
            let top = near(y);
            let out = add(from, style.loop_width);
            let height = words.as_ref().map_or(0, |w| w.height);
            let bottom = near(add(top, style.loop_height));
            let middle = near(half(add(top, bottom)));
            let tip = Point { x: from, y: bottom };
            let stop = self.stop(from, -1, message.reply);
            let radius = self.kit.edge.corner.min(half(style.loop_height));
            let point = |x, y| Point { x, y };
            // Two routes, so that each has one bend and one head follows its own line.
            self.route(
                vec![point(from, top), point(out, top), point(out, middle)],
                radius,
                line,
                dash,
            );
            self.route(
                vec![point(out, middle), point(out, bottom), point(stop, bottom)],
                radius,
                line,
                dash,
            );
            self.arrow_head(tip, -1, message.reply, line);
            if let Some(words) = words {
                let x = add(out, LOOP_WORDS);
                let above = sub(middle, half(words.height));
                if let Some(set) =
                    self.text(words, At::Left(x), above, text, Some(AREA), None, item)
                {
                    *far = (*far).max(set.x1);
                }
            }
            return add(bottom.max(add(sub(middle, half(height)), height)), AFTER);
        }
        let mut y = y;
        if let Some(words) = words {
            let centre = add(at(gap), half(sub(at(gap.saturating_add(1)), at(gap))));
            let height = words.height;
            self.text(words, At::Centre(centre), y, text, Some(AREA), None, item);
            y = add(y, height);
        }
        let y = near(add(y, OVER_ARROW));
        let (from, to) = (at(message.from), at(message.to));
        let direction = if to > from { 1 } else { -1 };
        let stop = self.stop(to, direction, message.reply);
        self.route(
            vec![Point { x: from, y }, Point { x: stop, y }],
            0,
            line,
            dash,
        );
        self.arrow_head(Point { x: to, y }, direction, message.reply, line);
        add(y, AFTER)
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

pub(crate) fn paint(
    figure: &Figure,
    sequence: &Sequence,
    kit: &Kit,
    measured: Measured<'_>,
    spaced: &Spaced,
) -> Result<Placed, Vec<Diagnostic>> {
    let style = kit.sequence;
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

    // Where the lifelines are.
    let first = near(add(margin.left, spaced.left));
    let mut lanes = Lanes {
        at: vec![first],
        lines: measured.heads.iter().map(|h| h.color.line).collect(),
        words: measured.heads.iter().map(|h| h.color.text).collect(),
    };
    let mut x = first;
    for &gap in &spaced.gaps {
        x = add(x, gap);
        lanes.at.push(x);
    }
    let mut far = add(x, spaced.right);
    if far > CANVAS_LIMIT {
        return Err(too_large(figure));
    }

    let mut top = margin.top;
    if !measured.title.lines.is_empty() {
        let height = measured.title.height;
        let set = sheet.text(
            measured.title,
            At::Left(margin.left),
            top,
            kit.ink,
            None,
            None,
            ItemRef::Figure,
        );
        far = far.max(set.map_or(far, |r| r.x1));
        top = add(add(top, height), kit.spacing.title_gap);
    }

    let tallest = measured.heads.iter().map(|h| h.height).max().unwrap_or(0);
    let bottom = near(add(top, tallest));
    let colors: Vec<Rgb8> = measured.heads.iter().map(|h| h.color.line).collect();
    for (head, &x) in measured.heads.into_iter().zip(&lanes.at) {
        sheet.head(head, x, bottom, tallest);
    }

    // Lines under words: the lifelines go first once their length is known.
    let under = sheet.ops.len();
    let mut y = add(bottom, UNDER_HEADS);
    for (at, (step, words)) in sequence.steps.iter().zip(measured.words).enumerate() {
        let StepKind::Message(message) = &step.kind else {
            continue;
        };
        let gap = spaced.words.get(at).copied().unwrap_or(0);
        y = sheet.message(at, message, words, gap, &lanes, y, &mut far);
        if y > CANVAS_LIMIT {
            return Err(too_large(figure));
        }
    }
    let end = near(add(y, sub(style.margin, AFTER).max(0)));
    let lifelines: Vec<Op> = lanes
        .at
        .iter()
        .zip(&colors)
        .enumerate()
        .map(|(group, (&x, &color))| Op {
            item: AREA,
            kind: OpKind::Rule {
                from: Point { x, y: bottom },
                to: Point { x, y: end },
                width: 1024,
                color: mix(kit.paper, color, style.lifeline),
                group,
                dash: None,
            },
        })
        .collect();
    let after = sheet.ops.split_off(under);
    sheet.ops.extend(lifelines);
    sheet.ops.extend(after);

    let area = Rect {
        x0: margin.left,
        y0: top,
        x1: far,
        // A line's ink reaches half its width past its end.
        y1: add(end, 1024),
    };
    if let Some(item) = sheet.items.get_mut(AREA) {
        item.rect = area;
        item.slot = area;
    }
    let canvas = Rect {
        x0: 0,
        y0: 0,
        x1: near(add(far, margin.right)),
        y1: near(add(area.y1, margin.bottom)),
    };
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
    };
    scene.strokes = strokes(&drawing);
    Placed::new(scene, sheet.table, drawing).map_err(|why| {
        internal(
            figure,
            format!("The sequence's scene and drawing do not fit: {why:?}."),
        )
    })
}
