//! Where routes meet a box. The ports of one side are kept in the order their routes head, so
//! that they need not cross on the way out, spread evenly along the side, and then moved, in
//! that order, wherever that makes a line straight.

mod bearing;
mod spread;

use tympan_kernel::Rect;
use tympan_model::figure::Side;

use crate::block::{add, floor_whole, half, quotient, sub};

pub(crate) use bearing::Bearing;
pub(crate) use spread::clear_intervals;
use spread::place_in_span;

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

/// The direction role of one port on a box side.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum PortDir {
    /// Entering this box.
    In,
    /// Leaving this box.
    Out,
    /// One end of a paired reciprocal link (`a -> b` and `b -> a`), identified by pair id.
    Reciprocal(usize),
}

/// One port while it is being placed.
#[derive(Clone, Copy)]
pub(crate) struct Port {
    pub at: i64,
    /// The author chose the place, or a straight line / reciprocal pair has taken it.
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
    /// Clear sub-spans of `usable` after subtracting any container heading projections.
    pub clear_spans: Vec<(i64, i64)>,
    /// Index of the first outgoing port when a flat side partitions unfixed `In` before `Out`.
    group_split: Option<usize>,
    pub ports: Vec<Port>,
    /// The least distance between two ports.
    apart: i64,
}

/// The extra gap wanted between an incoming group and an outgoing group on the same side:
/// `1.5 * apart`, rounded up to a whole unit.
fn group_gap(apart: i64) -> i64 {
    add(apart, half(add(apart, 1)))
}

impl SidePorts {
    /// Re-spreads contiguous runs of unfixed ports evenly across the clear room left between
    /// fixed ports (such as straight lines, reciprocal pairs, and author overrides).
    pub(crate) fn respread(&mut self) {
        let len = self.ports.len();
        if len <= 1 || self.ports.iter().all(|p| p.fixed) || self.ports.iter().all(|p| !p.fixed) {
            return;
        }
        let mut i = 0_usize;
        while i < len {
            if self.ports.get(i).is_some_and(|p| p.fixed) {
                i = i.saturating_add(1);
                continue;
            }
            let start = i;
            while i < len && self.ports.get(i).is_some_and(|p| !p.fixed) {
                i = i.saturating_add(1);
            }
            let end = i;
            let count = end.saturating_sub(start);
            let left_port = start.checked_sub(1).and_then(|j| self.ports.get(j));
            let right_port = self.ports.get(end);
            let left_fixed = left_port.map(|p| {
                let gap = if self.group_split == Some(start) {
                    group_gap(self.apart)
                } else {
                    self.apart
                };
                add(p.at, gap)
            });
            let right_fixed = right_port.map(|p| {
                let gap = if self.group_split == Some(end) {
                    group_gap(self.apart)
                } else {
                    self.apart
                };
                sub(p.at, gap)
            });
            let lo = left_fixed.map_or(self.usable.0, |v| self.usable.0.max(v));
            let hi = right_fixed.map_or(self.usable.1, |v| self.usable.1.min(v));
            let min_span = self
                .apart
                .saturating_mul(i64::try_from(count.saturating_sub(1)).unwrap_or(0));
            if sub(hi, lo) < min_span {
                continue;
            }
            // Intersect [lo, hi] with clear_spans to stay clear of container headings.
            let span = self
                .clear_spans
                .iter()
                .filter_map(|&(a, b)| {
                    let x0 = a.max(lo);
                    let x1 = b.min(hi);
                    (sub(x1, x0) >= min_span).then_some((x0, x1))
                })
                .max_by_key(|&(a, b)| sub(b, a))
                .unwrap_or((lo, hi));
            let local_split = self
                .group_split
                .filter(|&s| s > start && s < end)
                .map(|s| s.saturating_sub(start));
            // When unblocked, spread evenly across the full gap between the bounding fixed ports
            // (or box outline ends) and clamp inside [span.0, span.1].
            let unblocked = self.clear_spans.as_slice() == [self.usable];
            let placed = if unblocked {
                let outer_lo = left_port.map_or(self.within.0, |p| p.at);
                let outer_hi = right_port.map_or(self.within.1, |p| p.at);
                let slots = i64::try_from(count.saturating_add(1)).unwrap_or(i64::MAX);
                if local_split.is_none() && quotient(sub(outer_hi, outer_lo), slots) >= self.apart {
                    place_in_span((outer_lo, outer_hi), count, self.apart, None, true)
                        .into_iter()
                        .map(|at| at.clamp(span.0, span.1))
                        .collect()
                } else {
                    place_in_span(span, count, self.apart, local_split, false)
                }
            } else {
                place_in_span(span, count, self.apart, local_split, false)
            };
            for (offset, at) in placed.into_iter().enumerate() {
                if let Some(port) = self.ports.get_mut(start.saturating_add(offset)) {
                    port.at = at;
                }
            }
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

    /// The same, keeping only `apart` from the neighbours and staying inside the port's clear span.
    pub(crate) fn room_within(&self, i: usize, apart: i64) -> Option<(i64, i64)> {
        let spacing = apart;
        let port = self.ports.get(i)?;
        if port.fixed {
            return Some((port.at, port.at));
        }
        let (mut low, mut high) = self
            .clear_spans
            .iter()
            .copied()
            .find(|&(a, b)| a <= port.at && port.at <= b)
            .unwrap_or(self.usable);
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

#[cfg(test)]
mod tests {
    use super::*;

    const U: i64 = 1024;

    #[test]
    fn clear_intervals_masks_nw_n_and_ne_headings() {
        let usable = (73 * U, 185 * U);
        // nw heading covers left portion [32, 165] -> leaves right clear span [165, 185]
        assert_eq!(
            clear_intervals(usable, &[(32 * U, 165 * U)]),
            vec![(165 * U, 185 * U)]
        );
        // ne heading covers right portion [100, 220] -> leaves left clear span [73, 100]
        assert_eq!(
            clear_intervals(usable, &[(100 * U, 220 * U)]),
            vec![(73 * U, 100 * U)]
        );
        // n centered heading splits usable into two clear spans
        assert_eq!(
            clear_intervals(usable, &[(100 * U, 150 * U)]),
            vec![(73 * U, 100 * U), (150 * U, 185 * U)]
        );
        // Full coverage leaves no clear intervals
        assert!(clear_intervals(usable, &[(50 * U, 200 * U)]).is_empty());
    }

    #[test]
    fn spread_with_places_port_in_clear_span_and_respects_group_split() {
        let side = (65 * U, 193 * U);
        let sp = SidePorts::spread_with(
            (side, side),
            8 * U,
            14 * U,
            &[None],
            &[(32 * U, 165 * U)],
            None,
        );
        assert_eq!(sp.ports.len(), 1);
        assert!(sp.ports[0].at >= 165 * U && sp.ports[0].at <= 185 * U);

        // Two In + two Out with group_split = Some(2): inter-group gap >= 1.5 * apart
        let wide = (0, 200 * U);
        let apart = 14 * U;
        let split = SidePorts::spread_with((wide, wide), 8 * U, apart, &[None; 4], &[], Some(2));
        let g01 = split.ports[1].at - split.ports[0].at;
        let g12 = split.ports[2].at - split.ports[1].at;
        let g23 = split.ports[3].at - split.ports[2].at;
        assert!(g01 >= apart && g23 >= apart);
        assert!(
            g12 >= group_gap(apart),
            "g12={g12}, ggap={}",
            group_gap(apart)
        );
        assert!(g12 > g01 && g12 > g23);
    }

    #[test]
    fn respread_distributes_unfixed_ports_around_shifted_fixed_port() {
        let wide = (0, 200 * U);
        let mut sp = SidePorts::spread((wide, wide), 8 * U, 14 * U, &[None; 3]);
        // Simulate middle straight port fixed far left at 40u.
        sp.ports[1].at = 40 * U;
        sp.ports[1].fixed = true;
        sp.respread();
        // Port 0 stays in [8, 26], port 1 stays at 40, port 2 spreads into [54, 192] -> ~123.
        assert_eq!(sp.ports[1].at, 40 * U);
        assert!(sp.ports[0].at >= 8 * U && sp.ports[0].at <= 26 * U);
        assert!(sp.ports[2].at >= 100 * U && sp.ports[2].at <= 150 * U);
    }
}
