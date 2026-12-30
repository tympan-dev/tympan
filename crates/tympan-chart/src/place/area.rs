//! What an area chart draws beside its line: the fill between the line and zero ([charts RFC,
//! "Area"]).
//!
//! [charts RFC, "Area"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-charts.md#area

use crate::place::geometry::mix;
use tympan_model::drawing::{Op, OpKind};
use tympan_model::geom::Point;
use tympan_model::kit::{ColorRole, Kit, Rgb8};

/// How much of a hue an area takes, in percent. Quiet `12px` note text on it clears APCA Lc 80
/// with every hue of the built-in kit in both themes.
pub(super) const TINT: u32 = 18;

/// The fill of an area under a line of this hue.
pub(super) fn tint(kit: &Kit, hue: &ColorRole) -> Rgb8 {
    mix(kit.palette.paper, hue.line, TINT)
}

/// The area between one unbroken run of a line and `zero`; none for a single point.
pub(super) fn under(run: &[Point], zero: i32, fill: Rgb8, group: usize) -> Option<Op> {
    let [first, .., last] = run else {
        return None;
    };
    let foot = |p: &Point| Point { x: p.x, y: zero };
    Some(Op {
        item: 0,
        parts: false,
        kind: OpKind::Area {
            upper: run.to_vec(),
            lower: vec![foot(first), foot(last)],
            fill,
            group,
        },
    })
}
