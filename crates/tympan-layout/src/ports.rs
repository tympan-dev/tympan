//! Where routes meet a box. The ports of one side are kept in the order their routes head, so
//! that they need not cross on the way out, spread evenly along the side, and then moved, in
//! that order, wherever that makes a line straight.

use tympan_kernel::Rect;
use tympan_model::figure::{PortAt, Side};

use crate::block::{add, floor_whole, half, quotient, sub};

/// The side of a box as a number, for keys.
pub(crate) fn side_key(side: Side) -> u8 {
    match side {
        Side::N => 0,
        Side::E => 1,
        Side::S => 2,
        Side::W => 3,
    }
}

pub(crate) fn opposite(side: Side) -> Side {
    match side {
        Side::N => Side::S,
        Side::E => Side::W,
        Side::S => Side::N,
        Side::W => Side::E,
    }
}

/// Whether a route leaving this side runs left or right.
pub(crate) fn sideways(side: Side) -> bool {
    matches!(side, Side::E | Side::W)
}

/// The extent of a side along its own direction: top to bottom, or left to right.
pub(crate) fn extent(rect: Rect, side: Side) -> (i64, i64) {
    if sideways(side) {
        (i64::from(rect.y0), i64::from(rect.y1))
    } else {
        (i64::from(rect.x0), i64::from(rect.x1))
    }
}

/// The coordinate of the side's line: x for a side port, y otherwise.
pub(crate) fn border(rect: Rect, side: Side) -> i64 {
    i64::from(match side {
        Side::N => rect.y0,
        Side::E => rect.x1,
        Side::S => rect.y1,
        Side::W => rect.x0,
    })
}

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

/// One port while it is being placed.
#[derive(Clone, Copy)]
pub(crate) struct Port {
    pub at: i64,
    /// The author chose the place, or a straight line has taken it.
    pub fixed: bool,
}

/// The ports of one side, in order.
pub(crate) struct SidePorts {
    /// The whole side.
    pub side: (i64, i64),
    /// The stretch of it that the box's outline lets lines end on.
    pub within: (i64, i64),
    /// The part ports may use: clear of the rounded corners.
    pub usable: (i64, i64),
    pub ports: Vec<Port>,
    /// The least distance between two ports.
    apart: i64,
}

impl SidePorts {
    /// `wanted` holds what the author asked for each port, in port order.
    pub(crate) fn spread(
        (side, within): ((i64, i64), (i64, i64)),
        inset: i64,
        apart: i64,
        wanted: &[Option<PortAt>],
    ) -> SidePorts {
        let (start, end) = side;
        let length = sub(end, start);
        let middle = floor_whole(add(start, half(length)));
        let (first, across) = (within.0, sub(within.1, within.0));
        let mut usable = (add(within.0, inset), sub(within.1, inset));
        if usable.0 > usable.1 {
            let centre = floor_whole(half(add(within.0, within.1)));
            usable = (centre, centre);
        }
        let count = i64::try_from(wanted.len()).unwrap_or(i64::MAX);
        let slots = add(count, 1);
        let crowded = quotient(across, slots) < apart;
        let ports = wanted
            .iter()
            .zip(0_i64..)
            .map(|(want, i)| {
                let even = if crowded && count > 1 {
                    let room = sub(usable.1, usable.0);
                    add(usable.0, quotient(room.saturating_mul(i), sub(count, 1)))
                } else {
                    add(first, quotient(across.saturating_mul(add(i, 1)), slots))
                };
                // An offset is exact; a share of the side is taken to a whole unit.
                let asked = match want {
                    Some(PortAt::Fraction(f)) => Some(floor_whole(add(
                        start,
                        quotient(
                            length.saturating_mul(i64::from(f.numerator())),
                            i64::from(f.denominator()),
                        ),
                    ))),
                    Some(PortAt::Offset(by)) => Some(add(middle, i64::from(*by))),
                    Some(PortAt::Auto) | None => None,
                };
                Port {
                    at: asked.unwrap_or_else(|| floor_whole(even)),
                    fixed: asked.is_some(),
                }
            })
            .collect();
        SidePorts {
            side,
            within,
            usable,
            ports,
            apart,
        }
    }

    /// Puts the ends at `rows` in among the ports, which are those of the ends without a row in
    /// their order. An end at a row never moves; the others give way to it by `pitch`, that of a
    /// lane, to the nearest place that is free. Returns where each end now is.
    pub(crate) fn with_rows(&mut self, rows: &[Option<i64>], pitch: i64) -> Vec<usize> {
        self.apart = self.apart.max(pitch);
        let far = |a: i64, b: i64, least: i64| sub(a, b).saturating_abs() >= least;
        let mut held: Vec<i64> = rows.iter().copied().flatten().collect();
        let mut free = std::mem::take(&mut self.ports).into_iter();
        let mut placed: Vec<(usize, Port)> = Vec::with_capacity(rows.len());
        for (i, row) in rows.iter().enumerate() {
            if let Some(at) = *row {
                placed.push((i, Port { at, fixed: true }));
                continue;
            }
            let Some(mut port) = free.next() else {
                continue;
            };
            if !port.fixed {
                let (low, high) = self.usable;
                let beside = held
                    .iter()
                    .flat_map(|&at| [sub(at, self.apart), add(at, self.apart)]);
                let place = std::iter::once(port.at)
                    .chain(beside)
                    .filter(|&at| low <= at && at <= high)
                    .filter(|&at| held.iter().all(|&other| far(at, other, self.apart)))
                    .min_by_key(|&at| sub(at, port.at).saturating_abs());
                port.at = place.map_or(port.at, floor_whole);
            }
            held.push(port.at);
            placed.push((i, port));
        }
        placed.sort_by_key(|(i, port)| (port.at, *i));
        let mut places = vec![0; rows.len()];
        for (to, (i, _)) in placed.iter().enumerate() {
            if let Some(place) = places.get_mut(*i) {
                *place = to;
            }
        }
        self.ports = placed.into_iter().map(|(_, port)| port).collect();
        places
    }

    /// The part of the side a line that is made straight may use: as far again from the
    /// corners as a port must be, so that it is seen to leave the side and not the corner.
    pub(crate) fn clear(&self) -> (i64, i64) {
        let again = |usable: i64, side: i64| add(usable, sub(usable, side));
        let (low, high) = (
            again(self.usable.0, self.within.0),
            again(self.usable.1, self.within.1),
        );
        if low > high {
            let middle = floor_whole(half(add(self.within.0, self.within.1)));
            (middle, middle)
        } else {
            (low, high)
        }
    }

    /// Where port `i` may move to without passing or crowding its neighbours.
    pub(crate) fn room(&self, i: usize) -> Option<(i64, i64)> {
        self.room_within(i, self.apart)
    }

    /// The same, keeping only `apart` from the neighbours.
    pub(crate) fn room_within(&self, i: usize, apart: i64) -> Option<(i64, i64)> {
        let spacing = apart;
        let port = self.ports.get(i)?;
        if port.fixed {
            return Some((port.at, port.at));
        }
        let (mut low, mut high) = self.usable;
        if let Some(before) = i.checked_sub(1).and_then(|j| self.ports.get(j)) {
            let apart = spacing.min(sub(port.at, before.at)).max(0);
            low = low.max(add(before.at, apart));
        }
        if let Some(after) = self.ports.get(i.saturating_add(1)) {
            let apart = spacing.min(sub(after.at, port.at)).max(0);
            high = high.min(sub(after.at, apart));
        }
        (low <= high).then_some((low, high))
    }
}
