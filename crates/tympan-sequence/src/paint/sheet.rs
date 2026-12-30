//! The items and painted entries as they are made, and the few things everything is made of.

use tympan_kernel::{Item, Role};
use tympan_model::drawing::{Dash, Op, OpKind};
use tympan_model::geom::{Point, Rect};
use tympan_model::id::{ItemRef, ItemTable};
use tympan_model::kit::{Kit, Rgb8, Stroke};
use tympan_model::text::whole;

use crate::measure::Words;
use crate::{add, half, near, sub};

pub(super) struct Sheet<'a> {
    pub(super) kit: &'a Kit,
    pub(super) items: Vec<Item>,
    pub(super) table: ItemTable,
    pub(super) ops: Vec<Op>,
}

/// Where a line of text starts: at the left it is the ink that starts there, not the side
/// bearing.
#[derive(Clone, Copy)]
pub(super) enum At {
    Left(i32),
    Centre(i32),
}

impl Sheet<'_> {
    pub(super) fn item(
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
    pub(super) fn text(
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

    pub(super) fn route(
        &mut self,
        holder: usize,
        points: Vec<Point>,
        radius: i32,
        color: Rgb8,
        dash: Option<Dash>,
    ) {
        let width = self.kit.edges.default.stroke;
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

    pub(super) fn rule(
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

    pub(super) fn rect(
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
    pub(super) fn part(&mut self, item: usize, rect: Rect) {
        self.ops.push(Op {
            item,
            parts: true,
            kind: OpKind::Rect {
                rect,
                radius: 0,
                fill: Some(self.kit.palette.paper),
                stroke: None,
                dash: None,
                gaps: Vec::new(),
            },
        });
    }

    /// A box that is not a participant's: a frame or a note.
    pub(super) fn boxed(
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
