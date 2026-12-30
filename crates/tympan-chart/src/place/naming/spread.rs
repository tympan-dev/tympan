//! The column of names at the right of a plot.

use crate::place::geometry::U;

/// Between the baselines of two names at line ends, at least.
pub(in crate::place) const NAME_PITCH: i32 = 20 * U;

/// Where the names at line ends stand, `NAME_PITCH` apart and within `[low, high]`, in the
/// order of their lines: names that would collide form a group centred on the ends it names,
/// so that no leader leans further than it must and no two cross.
pub(in crate::place) fn spread(ends: &[i32], low: i32, high: i32) -> Vec<i32> {
    let mut order: Vec<usize> = (0..ends.len()).collect();
    order.sort_by_key(|&i| ends.get(i).copied());
    let pitch = i64::from(NAME_PITCH);
    // Each group: how many names, and the sum of the first position each of them asks for.
    let mut groups: Vec<(i64, i64)> = Vec::new();
    let start = |(count, sum): (i64, i64)| {
        let room = i64::from(high).saturating_sub(count.saturating_sub(1).saturating_mul(pitch));
        let mean = sum.checked_div_euclid(count).unwrap_or(0);
        mean.min(room).max(i64::from(low))
    };
    for &i in &order {
        let mut group = (1, ends.get(i).map_or(0, |&y| i64::from(y)));
        while let Some(&above) = groups.last() {
            let foot = start(above).saturating_add(above.0.saturating_mul(pitch));
            if foot <= start(group) {
                break;
            }
            groups.pop();
            let shift = group.0.saturating_mul(above.0).saturating_mul(pitch);
            group = (
                above.0.saturating_add(group.0),
                above.1.saturating_add(group.1).saturating_sub(shift),
            );
        }
        groups.push(group);
    }
    let mut out = vec![0; ends.len()];
    let mut next = order.iter();
    for group in groups {
        let mut y = start(group);
        for _ in 0..group.0 {
            if let Some(slot) = next.next().and_then(|&i| out.get_mut(i)) {
                *slot = i32::try_from(y).unwrap_or(high);
            }
            y = y.saturating_add(pitch);
        }
    }
    out
}
