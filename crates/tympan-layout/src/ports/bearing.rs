//! The order of the ends along a side, by where each route heads.

use tympan_kernel::Rect;
use tympan_model::figure::Side;

use crate::block::{add, half, sub};

/// Where the other box lies as seen from one side: how far out, and how far along. Ports are
/// sorted by the angle these make.
#[derive(Clone, Copy)]
pub(crate) struct Bearing {
    out: i64,
    along: i64,
}

impl Bearing {
    pub(crate) fn new(from: Rect, side: Side, to: Rect) -> Bearing {
        let centre = |r: Rect| {
            (
                half(add(i64::from(r.x0), i64::from(r.x1))),
                half(add(i64::from(r.y0), i64::from(r.y1))),
            )
        };
        let ((fx, fy), (tx, ty)) = (centre(from), centre(to));
        let (out, along) = match side {
            Side::E => (sub(tx, fx), sub(ty, fy)),
            Side::W => (sub(fx, tx), sub(ty, fy)),
            Side::S => (sub(ty, fy), sub(tx, fx)),
            Side::N => (sub(fy, ty), sub(tx, fx)),
        };
        Bearing {
            out: out.max(1),
            along,
        }
    }

    /// The order of an end whose route goes out to a lane: after the others when the other
    /// box lies further along the side, before them when not, the outer tracks outermost.
    pub(crate) fn around(self, past: bool, track: usize) -> Bearing {
        let far = sub(
            1 << 50,
            i64::try_from(track).unwrap_or(0).saturating_mul(1 << 30),
        );
        Bearing {
            out: 1,
            along: if past { far } else { sub(0, far) },
        }
    }

    /// The order of an end of a self-loop: last on its side, or first.
    pub(crate) fn cornered(self, last: bool) -> Bearing {
        Bearing {
            out: 1,
            along: if last { 1 << 52 } else { -(1 << 52) },
        }
    }

    /// The order of the two ends of a same-side U-loop, kept together after other ports on the
    /// side with `from` just before `to`.
    pub(crate) fn loop_pair(self, target: bool) -> Bearing {
        Bearing {
            out: 1,
            along: if target { 1 << 52 } else { (1 << 52) - 1 },
        }
    }

    pub(crate) fn order(self, other: Bearing) -> std::cmp::Ordering {
        let wide = |a: i64, b: i64| i128::from(a).saturating_mul(i128::from(b));
        wide(self.along, other.out).cmp(&wide(other.along, self.out))
    }
}
