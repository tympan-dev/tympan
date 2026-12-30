//! A label's room, ink and lines at a place beside its line.

use tympan_kernel::Rect;
use tympan_model::text::Line;

use super::Wanted;
use super::spot::Spot;
use crate::block::{add, floor_whole, half, rect, sub};

/// How lines of a label line up with one another: by the side of the line the label is on.
#[derive(Clone, Copy)]
enum Flush {
    Left,
    Center,
    Right,
}

/// A label as it would be drawn at a spot: its room, its ink and each line with where it goes.
pub(super) struct Drawn<'a> {
    pub(super) slot: Rect,
    pub(super) ink: Rect,
    pub(super) lines: Vec<(&'a Line, i64, i64)>,
    /// The length of the whole text along the leg.
    pub(super) whole: i64,
}

pub(super) fn drawn<'a>(wanted: &Wanted<'a>, spot: Spot) -> Drawn<'a> {
    let text = wanted.text;
    let slot = wanted.room(spot);
    // Where the whole text goes: the slot, unless the leg is too short for it.
    let (across_from, across_to) = wanted.band(spot.leg, spot.first_side);
    let whole = wanted.along(spot.leg);
    let start = sub(add(spot.start, half(spot.length)), half(whole));
    let full = if spot.leg.level() {
        rect(start, across_from, add(start, whole), across_to)
    } else {
        rect(across_from, start, across_to, add(start, whole))
    };
    let flush = match (spot.leg.level(), spot.first_side) {
        (true, _) => Flush::Center,
        (false, true) => Flush::Left,
        (false, false) => Flush::Right,
    };
    let (left, width) = (
        i64::from(full.x0),
        sub(i64::from(full.x1), i64::from(full.x0)),
    );
    // The baseline keeps to whole units, and toward the line's own side of the box.
    let baseline = floor_whole(add(i64::from(full.y0), text.above));
    let visible_width = sub(width, add(text.overhang.0, text.overhang.1));
    let mut ink: Option<Rect> = None;
    let mut placed = Vec::new();
    for (line, down, visible) in &text.lines {
        let inner = add(left, text.overhang.0);
        let x = match flush {
            Flush::Left => inner,
            Flush::Center => add(inner, half(sub(visible_width, *visible))),
            Flush::Right => add(inner, sub(visible_width, *visible)),
        };
        let y = add(baseline, *down);
        if line.unfitted.x0 < line.unfitted.x1 && line.unfitted.y0 < line.unfitted.y1 {
            let r = rect(
                add(x, i64::from(line.unfitted.x0)),
                add(y, i64::from(line.unfitted.y0)),
                add(x, i64::from(line.unfitted.x1)),
                add(y, i64::from(line.unfitted.y1)),
            );
            ink = Some(ink.map_or(r, |i| {
                rect(
                    i64::from(i.x0.min(r.x0)),
                    i64::from(i.y0.min(r.y0)),
                    i64::from(i.x1.max(r.x1)),
                    i64::from(i.y1.max(r.y1)),
                )
            }));
        }
        placed.push((line, x, y));
    }
    let ink = ink.unwrap_or_else(|| {
        rect(
            i64::from(slot.x0),
            i64::from(slot.y0),
            i64::from(slot.x0),
            i64::from(slot.y0),
        )
    });
    Drawn {
        slot,
        ink,
        lines: placed,
        whole,
    }
}
