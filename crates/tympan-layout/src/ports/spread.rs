//! The first places of the ports of a side: what the author asked, else evenly spread.

use tympan_model::figure::PortAt;

use crate::block::{add, floor_whole, half, quotient, sub};

use super::{Port, SidePorts, group_gap};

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

/// Places `count` evenly spaced points inside `(low, high)`, keeping at least `group_gap` across
/// `split` (index of the first port in the second group, if within `1..count`) when room allows.
pub(super) fn place_in_span(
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
}
