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

/// Subtracts sorted/unsorted `blocked` intervals from `usable`, returning non-empty clear spans
/// that contain at least one whole unit.
pub(crate) fn clear_intervals(usable: (i64, i64), blocked: &[(i64, i64)]) -> Vec<(i64, i64)> {
    if usable.0 > usable.1 {
        return Vec::new();
    }
    if blocked.is_empty() {
        return vec![usable];
    }
    let mut intervals: Vec<(i64, i64)> = blocked
        .iter()
        .copied()
        .filter(|&(a, b)| a <= b && b >= usable.0 && a <= usable.1)
        .collect();
    intervals.sort_unstable();
    let mut clear = Vec::new();
    let mut cur = usable.0;
    for (b0, b1) in intervals {
        if b0 >= cur {
            let hi = b0.min(usable.1);
            if cur <= hi {
                clear.push((cur, hi));
            }
        }
        cur = cur.max(b1);
        if cur > usable.1 {
            break;
        }
    }
    if cur <= usable.1 {
        clear.push((cur, usable.1));
    }
    clear
}

/// The extra gap wanted between an incoming group and an outgoing group on the same side:
/// `1.5 * apart`, rounded up to a whole unit.
fn group_gap(apart: i64) -> i64 {
    add(apart, half(add(apart, 1)))
}

/// Places `count` evenly spaced points inside `(low, high)`, keeping at least `group_gap` across
/// `split` (index of the first port in the second group, if within `1..count`) when room allows.
fn place_in_span(
    (low, high): (i64, i64),
    count: usize,
    apart: i64,
    split: Option<usize>,
    edge_pad: bool,
) -> Vec<i64> {
    if count == 0 {
        return Vec::new();
    }
    if count == 1 {
        return vec![floor_whole(half(add(low, high)))];
    }
    let room = sub(high, low).max(0);
    let n = i64::try_from(count).unwrap_or(i64::MAX);
    let has_split = split.is_some_and(|s| s > 0 && s < count);
    if has_split && let Some(s) = split {
        let ggap = group_gap(apart);
        let min_inner = apart
            .saturating_mul(i64::try_from(count.saturating_sub(2)).unwrap_or(0))
            .saturating_add(ggap);
        if room >= min_inner {
            // Distribute spare room evenly: outer margins (when edge_pad), intra-group gaps,
            // and the inter-group gap (keeping at least ggap across the split).
            let intra = count.saturating_sub(2);
            let margins = if edge_pad { 2_usize } else { 0_usize };
            // Weight each intra gap and margin as 2 units, and the group gap as 3 units (1.5x).
            let total_weight = i64::try_from(intra.saturating_add(margins))
                .unwrap_or(0)
                .saturating_mul(2)
                .saturating_add(3);
            let unit = quotient(room, total_weight.max(1));
            let use_pad =
                edge_pad && unit.saturating_mul(2) >= apart && unit.saturating_mul(3) >= ggap;
            let (step, mid_step, start) = if use_pad {
                let s_step = unit.saturating_mul(2);
                let m_step = unit.saturating_mul(3);
                let span = s_step
                    .saturating_mul(i64::try_from(intra).unwrap_or(0))
                    .saturating_add(m_step);
                let spare = sub(room, span);
                (s_step, m_step, add(low, half(spare)))
            } else {
                // Fit tightly inside [low, high] with at least ggap at the split.
                let extra = sub(room, min_inner);
                let gaps = i64::try_from(count.saturating_sub(1)).unwrap_or(1);
                let bump = quotient(extra, gaps);
                (add(apart, bump), add(ggap, bump), low)
            };
            let mut out = Vec::with_capacity(count);
            let mut cur = start;
            for i in 0..count {
                out.push(floor_whole(cur.clamp(low, high)));
                if i.saturating_add(1) == s {
                    cur = add(cur, mid_step);
                } else {
                    cur = add(cur, step);
                }
            }
            return out;
        }
    }
    let slots = add(n, 1);
    let crowded = !edge_pad || quotient(room, slots) < apart;
    (0..count)
        .map(|idx| {
            let i = i64::try_from(idx).unwrap_or(0);
            let at = if crowded {
                add(low, quotient(room.saturating_mul(i), sub(n, 1)))
            } else {
                add(low, quotient(room.saturating_mul(add(i, 1)), slots))
            };
            floor_whole(at)
        })
        .collect()
}

impl SidePorts {
    /// `wanted` holds what the author asked for each port, in port order.
    pub(crate) fn spread(
        (side, within): ((i64, i64), (i64, i64)),
        inset: i64,
        apart: i64,
        wanted: &[Option<PortAt>],
    ) -> SidePorts {
        Self::spread_with((side, within), inset, apart, wanted, &[], None)
    }

    /// As [`SidePorts::spread`], subtracting `blocked` heading intervals from `usable` and
    /// optionally separating an incoming group from an outgoing group at `group_split`.
    pub(crate) fn spread_with(
        (side, within): ((i64, i64), (i64, i64)),
        inset: i64,
        apart: i64,
        wanted: &[Option<PortAt>],
        blocked: &[(i64, i64)],
        group_split: Option<usize>,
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
        let clear_spans = clear_intervals(usable, blocked);
        let asked_for = |want: &Option<PortAt>| match want {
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
        let has_blocked = !blocked.is_empty() && !clear_spans.is_empty();
        let valid_split = group_split.filter(|&s| s > 0 && s < wanted.len());

        let ports = if !has_blocked && valid_split.is_none() {
            // Preserve exact original spacing when no heading blocks or direction split apply.
            let count = i64::try_from(wanted.len()).unwrap_or(i64::MAX);
            let slots = add(count, 1);
            let crowded = quotient(across, slots) < apart;
            wanted
                .iter()
                .zip(0_i64..)
                .map(|(want, i)| {
                    let even = if crowded && count > 1 {
                        let room = sub(usable.1, usable.0);
                        add(usable.0, quotient(room.saturating_mul(i), sub(count, 1)))
                    } else {
                        add(first, quotient(across.saturating_mul(add(i, 1)), slots))
                    };
                    let asked = asked_for(want);
                    Port {
                        at: asked.unwrap_or_else(|| floor_whole(even)),
                        fixed: asked.is_some(),
                    }
                })
                .collect()
        } else if !has_blocked {
            // Unblocked side with an In/Out direction split.
            let positions = place_in_span(within, wanted.len(), apart, valid_split, true);
            wanted
                .iter()
                .enumerate()
                .map(|(i, want)| {
                    let asked = asked_for(want);
                    let fallback = positions
                        .get(i)
                        .copied()
                        .unwrap_or(middle)
                        .clamp(usable.0, usable.1);
                    Port {
                        at: asked.unwrap_or(fallback),
                        fixed: asked.is_some(),
                    }
                })
                .collect()
        } else {
            // Heading-masked side: pick the best clear span (widest, tie-break nearest middle)
            // or distribute across clear spans if no single span holds every unfixed port.
            let unfixed_count = wanted.iter().filter(|w| asked_for(w).is_none()).count();
            let needed =
                apart.saturating_mul(i64::try_from(unfixed_count.saturating_sub(1)).unwrap_or(0));
            let chosen = clear_spans
                .iter()
                .copied()
                .filter(|&(a, b)| sub(b, a) >= needed)
                .max_by_key(|&(a, b)| {
                    (
                        sub(b, a),
                        std::cmp::Reverse(sub(half(add(a, b)), middle).saturating_abs()),
                    )
                })
                .or_else(|| {
                    clear_spans.iter().copied().max_by_key(|&(a, b)| {
                        (
                            sub(b, a),
                            std::cmp::Reverse(sub(half(add(a, b)), middle).saturating_abs()),
                        )
                    })
                })
                .unwrap_or(usable);
            let positions = place_in_span(chosen, unfixed_count, apart, valid_split, false);
            let mut free_iter = positions.into_iter();
            wanted
                .iter()
                .map(|want| {
                    let asked = asked_for(want);
                    Port {
                        at: asked.unwrap_or_else(|| free_iter.next().unwrap_or(middle)),
                        fixed: asked.is_some(),
                    }
                })
                .collect()
        };

        SidePorts {
            side,
            within,
            usable,
            clear_spans,
            group_split: valid_split,
            ports,
            apart,
        }
    }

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
