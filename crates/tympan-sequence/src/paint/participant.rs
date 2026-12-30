//! A participant's box, at the head of its lifeline.

use tympan_kernel::Role;
use tympan_model::drawing::{Op, OpKind};
use tympan_model::geom::{Point, Rect};
use tympan_model::id::ItemRef;
use tympan_model::kit::Stroke;

use super::AREA;
use super::sheet::{At, Sheet};
use crate::measure::Head;
use crate::{add, half, near, sub};

impl Sheet<'_> {
    /// A participant's box with its bottom at `bottom`, centred on `x`.
    pub(super) fn head(&mut self, head: Head<'_>, x: i32, bottom: i32, height: i32) -> usize {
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
            let shapes = symbol.painted(head.color, self.kit.palette.paper, self.kit.palette.ink);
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
}
