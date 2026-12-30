//! A block of text as one label item and the glyphs of its lines.

use tympan_kernel::{Item, Rect, Role};
use tympan_model::id::ItemRef;
use tympan_model::kit::Rgb8;
use tympan_model::text::whole;

use super::{Out, Side, Spot};
use crate::block::{Block, Line, add, rect, sub, to_i32, up_whole};
use crate::draw;

impl Out {
    /// One label item for the lines of a block, and their glyphs.
    ///
    /// Every baseline goes to the whole unit nearest where `spot.top` puts it ([type RFC,
    /// "Where a line stands"]). Should the ink then leave its slot above or below, the block
    /// moves back by whole units; and where no whole baseline holds it, because its ink fills
    /// its room, it stands where the room is, as it did before baselines were whole.
    ///
    /// [type RFC, "Where a line stands"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-type-on-the-grid.md#where-a-line-stands
    pub(crate) fn text(
        &mut self,
        block: &Block,
        spot: Spot,
        slot: Rect,
        parent: Option<usize>,
        what: ItemRef,
        color: Rgb8,
    ) {
        let x_of = |line: &Line| match spot.edge {
            Some(Side::Left(edge)) if inked(line) => sub(edge, i64::from(line.shaped.ink.x0)),
            Some(Side::Right(edge)) if inked(line) => sub(edge, i64::from(line.shaped.ink.x1)),
            _ => add(spot.anchor, line.x),
        };
        let (back, held) = settled(block, spot, slot);
        let y_of = |line: &Line| {
            if held {
                add(nearest(spot, line), back)
            } else {
                add(spot.room, line.baseline)
            }
        };

        let mut ink: Option<(i64, i64, i64, i64)> = None;
        for line in block.lines.iter().filter(|line| inked(line)) {
            let run = line.shaped.unfitted;
            let (x, y) = (x_of(line), y_of(line));
            let (x0, y0) = (add(x, i64::from(run.x0)), add(y, i64::from(run.y0)));
            let (x1, y1) = (add(x, i64::from(run.x1)), add(y, i64::from(run.y1)));
            ink = Some(ink.map_or((x0, y0, x1, y1), |(a, b, c, d)| {
                (a.min(x0), b.min(y0), c.max(x1), d.max(y1))
            }));
        }
        let ink = ink.map_or_else(
            || rect(spot.anchor, spot.room, spot.anchor, spot.room),
            |(x0, y0, x1, y1)| rect(x0, y0, x1, y1),
        );
        let item = Item {
            role: Role::Label,
            rect: ink,
            slot,
            parent,
            edge: None,
        };
        let index = self.push(item, what);
        for line in &block.lines {
            if !line.shaped.is_blank() {
                let (x, y) = (x_of(line), y_of(line));
                self.ops
                    .push(draw::glyphs(index, &line.shaped, x, y, color));
            }
        }
    }
}

/// Whether a line paints anything.
fn inked(line: &Line) -> bool {
    let run = line.shaped.unfitted;
    run.x0 < run.x1 && run.y0 < run.y1
}

/// The baseline on the whole unit nearest where `spot.top` puts it.
fn nearest(spot: Spot, line: &Line) -> i64 {
    i64::from(whole(to_i32(add(spot.top, line.baseline))))
}

/// How far the block moves off the nearest whole units to keep its ink in `slot`, and whether
/// whole units hold it there at all.
fn settled(block: &Block, spot: Spot, slot: Rect) -> (i64, bool) {
    // The ink from top to bottom, with the baselines `y_of` gives.
    let reach = |y_of: &dyn Fn(&Line) -> i64| {
        let lines = block.lines.iter().filter(|line| inked(line));
        lines.fold(None, |reach: Option<(i64, i64)>, line| {
            let (run, y) = (line.shaped.unfitted, y_of(line));
            let (y0, y1) = (add(y, i64::from(run.y0)), add(y, i64::from(run.y1)));
            Some(reach.map_or((y0, y1), |(a, b)| (a.min(y0), b.max(y1))))
        })
    };
    let (low, high) = (i64::from(slot.y0), i64::from(slot.y1));
    let held = |reach: Option<(i64, i64)>| reach.is_none_or(|(y0, y1)| y0 >= low && y1 <= high);
    let back = reach(&|line| nearest(spot, line)).map_or(0, |(y0, y1)| {
        if y0 < low {
            up_whole(sub(low, y0))
        } else if y1 > high {
            sub(0, up_whole(sub(y1, high)))
        } else {
            0
        }
    });
    let moved = |line: &Line| add(nearest(spot, line), back);
    (back, held(reach(&moved)))
}
