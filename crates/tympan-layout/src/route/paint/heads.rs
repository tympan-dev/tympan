//! The head at the end of a line: where it points, what it covers and what draws it.

use tympan_model::drawing::OpKind;
use tympan_model::figure::Side;
use tympan_model::head::{HeadKind, HeadSize};
use tympan_model::kit::Rgb8;

use crate::block::{add, sub};

use super::point;

/// One end of a line: its head, the tip of that head, and the direction the line arrives in,
/// one unit long.
#[derive(Clone, Copy)]
pub(super) struct End {
    pub(super) head: Option<HeadKind>,
    pub(super) tip: Option<(i64, i64)>,
    pub(super) direction: (i32, i32),
}

/// The direction a line arrives in at a side.
pub(super) fn arrival(side: Side) -> (i32, i32) {
    match side {
        Side::N => (0, 1),
        Side::E => (-1, 0),
        Side::S => (0, -1),
        Side::W => (1, 0),
    }
}

/// The point `length` back along the line from the tip of a head.
pub(super) fn back(tip: (i64, i64), length: i64, (dx, dy): (i32, i32)) -> (i64, i64) {
    (
        sub(tip.0, length.saturating_mul(i64::from(dx))),
        sub(tip.1, length.saturating_mul(i64::from(dy))),
    )
}

/// The two corners of a head behind its tip, `length` back and `reach` to either hand.
pub(super) fn wings(
    tip: (i64, i64),
    (length, reach): (i64, i64),
    direction: (i32, i32),
) -> ((i64, i64), (i64, i64)) {
    let (dx, dy) = direction;
    let back = back(tip, length, direction);
    let wing = |p: (i64, i64), sign: i64| {
        (
            add(
                p.0,
                reach.saturating_mul(sign).saturating_mul(i64::from(dy)),
            ),
            add(
                p.1,
                reach.saturating_mul(sign).saturating_mul(i64::from(dx)),
            ),
        )
    };
    (wing(back, 1), wing(back, -1))
}

/// What draws a head: a triangle is its own three corners.
pub(super) fn head_op(
    kind: HeadKind,
    (tip, one, two): ((i64, i64), (i64, i64), (i64, i64)),
    direction: (i32, i32),
    size: HeadSize,
    color: Rgb8,
) -> OpKind {
    if kind == HeadKind::Triangle {
        OpKind::Polygon {
            points: vec![point(tip), point(one), point(two)],
            fill: color,
        }
    } else {
        OpKind::Head {
            kind,
            tip: point(tip),
            direction,
            size,
            color,
        }
    }
}
