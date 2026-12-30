//! The ports of paired reciprocals: two parallel tracks a pitch apart.

use std::collections::BTreeSet;

use crate::block::{add, floor_whole, half, sub, up_whole};
use crate::ports::SidePorts;
use crate::route::types::{Plan, Shape, Sides};

/// Puts both lines of every paired reciprocal on their tracks. Returns the plans that are
/// placed by their pair, and by nothing else.
pub(super) fn align_pairs(plans: &[Plan<'_>], sides: &mut Sides) -> BTreeSet<usize> {
    let mut paired_aligned = BTreeSet::new();
    for (p, plan) in plans.iter().enumerate() {
        let Some(rec) = plan.reciprocal.filter(|r| r.first) else {
            continue;
        };
        let q = rec.partner;
        let (Some(wp), Some(wq)) = (plan.way(), plans.get(q).and_then(Plan::way)) else {
            continue;
        };
        if wp.leave != wq.enter || wp.enter != wq.leave || wp.shape != wq.shape {
            continue;
        }
        let pitch = plan
            .pen
            .pitch
            .max(plans.get(q).map_or(0, |other| other.pen.pitch));
        match wp.shape {
            Shape::Straight => {
                if align_straight(sides, p, q, pitch, plan.hugs) {
                    paired_aligned.insert(p);
                    paired_aligned.insert(q);
                }
            }
            Shape::Elbow => {
                align_elbow(sides, p, q, pitch);
                paired_aligned.insert(p);
                paired_aligned.insert(q);
            }
            Shape::Channel(_) | Shape::Lane(_) | Shape::Loop | Shape::Detour | Shape::Via => {}
        }
    }
    paired_aligned
}

/// Where the first of two neighbouring ports of a side may be and the second, for two lines
/// `pitch` apart to run straight from them.
fn span_for(ports: &SidePorts, i0: usize, i1: usize, pitch: i64, hugs: bool) -> Option<(i64, i64)> {
    let (first, second) = (i0.min(i1), i0.max(i1));
    if second != first.saturating_add(1) {
        return None;
    }
    let (lo, _) = ports.room(first)?;
    let (_, hi) = ports.room(second)?;
    let (lo, hi) = if hugs || ports.clear_spans.as_slice() != [ports.usable] {
        (lo, hi)
    } else {
        let (c0, c1) = ports.clear();
        let n = (lo.max(c0), hi.min(c1));
        if sub(n.1, n.0) >= pitch { n } else { (lo, hi) }
    };
    (sub(hi, lo) >= pitch).then_some((lo, hi))
}

/// Holds port `i_p` of a side at the first of the two places and `i_q` at the second, or the
/// other way round, whichever keeps their order.
fn set_pair(ports: &mut SidePorts, i_p: usize, i_q: usize, (at_first, at_second): (i64, i64)) {
    let (p_at, q_at) = if i_p < i_q {
        (at_first, at_second)
    } else {
        (at_second, at_first)
    };
    if let Some(port) = ports.ports.get_mut(i_p) {
        port.at = p_at;
        port.fixed = true;
    }
    if let Some(port) = ports.ports.get_mut(i_q) {
        port.at = q_at;
        port.fixed = true;
    }
}

/// Places a straight paired reciprocal `(p, q)` on two parallel tracks `pitch` apart, centred
/// in the shared room of their facing sides. Returns true if both lines stay straight.
fn align_straight(sides: &mut Sides, p: usize, q: usize, pitch: i64, hugs: bool) -> bool {
    let (Some(&[Some(pa), Some(pb)]), Some(&[Some(qa), Some(qb)])) =
        (sides.ends.get(p), sides.ends.get(q))
    else {
        return false;
    };
    // `p` goes `a -> b`, `q` goes `b -> a`: `pa` shares a side with `qb`, `pb` with `qa`.
    if pa.0 != qb.0 || pb.0 != qa.0 {
        return false;
    }
    let span = |side_idx: usize, i0: usize, i1: usize| {
        span_for(sides.ports.get(side_idx)?, i0, i1, pitch, hugs)
    };
    let (Some((la, ha)), Some((lb, hb))) = (span(pa.0, pa.1, qb.1), span(pb.0, pb.1, qa.1)) else {
        return false;
    };
    let low = up_whole(la.max(lb));
    let high = floor_whole(sub(ha.min(hb), pitch));
    if low > high {
        return false;
    }
    let side_a = sides.ports.get(pa.0).map_or((low, high), |s| s.side);
    let side_b = sides.ports.get(pb.0).map_or((low, high), |s| s.side);
    let centre = |(s, e): (i64, i64)| half(add(s, e));
    let mid = if sub(side_b.1, side_b.0) < sub(side_a.1, side_a.0) {
        centre(side_b)
    } else {
        centre(side_a)
    };
    let at_first = floor_whole(sub(mid, half(pitch))).clamp(low, high);
    let places = (at_first, add(at_first, pitch));
    for (side_idx, i_p, i_q) in [(pa.0, pa.1, qb.1), (pb.0, pb.1, qa.1)] {
        if let Some(ports) = sides.ports.get_mut(side_idx) {
            set_pair(ports, i_p, i_q, places);
        }
    }
    true
}

/// Places the two ends of an elbow paired reciprocal `(p, q)` `pitch` apart on each shared
/// side, keeping the outer/inner order established in `sides()`.
fn align_elbow(sides: &mut Sides, p: usize, q: usize, pitch: i64) {
    let (Some(&[Some(pa), Some(pb)]), Some(&[Some(qa), Some(qb)])) =
        (sides.ends.get(p), sides.ends.get(q))
    else {
        return;
    };
    for (side_idx, i_p, i_q) in [(pa.0, pa.1, qb.1), (pb.0, pb.1, qa.1)] {
        if side_idx != (if side_idx == pa.0 { qb.0 } else { qa.0 }) {
            continue;
        }
        let (first, second) = (i_p.min(i_q), i_p.max(i_q));
        if second != first.saturating_add(1) {
            continue;
        }
        let Some(ports) = sides.ports.get_mut(side_idx) else {
            continue;
        };
        let (Some((lo, _)), Some((_, hi))) = (ports.room(first), ports.room(second)) else {
            continue;
        };
        let low = up_whole(lo);
        let high = floor_whole(sub(hi, pitch));
        if low > high {
            continue;
        }
        let mid = ports
            .ports
            .get(first)
            .zip(ports.ports.get(second))
            .map_or_else(|| half(add(lo, hi)), |(a, b)| half(add(a.at, b.at)));
        let at_first = floor_whole(sub(mid, half(pitch))).clamp(low, high);
        let at_second = add(at_first, pitch);
        if let Some(port) = ports.ports.get_mut(first) {
            port.at = at_first;
            port.fixed = true;
        }
        if let Some(port) = ports.ports.get_mut(second) {
            port.at = at_second;
            port.fixed = true;
        }
    }
}
