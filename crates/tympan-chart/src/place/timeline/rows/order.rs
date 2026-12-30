//! The order items are first placed in.

use super::LaneItem;

/// Topological order over `same_edges`, breaking ties by arrow involvement, start date, and index.
pub(super) fn topological_order(items: &[LaneItem], same_edges: &[(usize, usize)]) -> Vec<usize> {
    let count = items.len();
    let mut indeg = vec![0_usize; count];
    let mut has_same = vec![false; count];
    for &(u, v) in same_edges {
        if u < count && v < count && u != v {
            if let Some(slot) = indeg.get_mut(v) {
                *slot = slot.saturating_add(1);
            }
            if let Some(slot) = has_same.get_mut(u) {
                *slot = true;
            }
            if let Some(slot) = has_same.get_mut(v) {
                *slot = true;
            }
        }
    }
    let key = |i: usize| {
        let (involved, begins) = items.get(i).map_or((false, 0_i128), |item| {
            let same = has_same.get(i).copied().unwrap_or(false);
            (item.up > 0 || item.down > 0 || same, item.begins)
        });
        (!involved, begins, i)
    };
    let mut ready: Vec<usize> = (0..count)
        .filter(|&i| indeg.get(i).copied() == Some(0))
        .collect();
    let mut order = Vec::with_capacity(count);
    let mut seen = vec![false; count];
    while !ready.is_empty() {
        ready.sort_by_key(|&i| key(i));
        let next = ready.remove(0);
        if seen.get(next).copied().unwrap_or(true) {
            continue;
        }
        if let Some(slot) = seen.get_mut(next) {
            *slot = true;
        }
        order.push(next);
        for &(u, v) in same_edges {
            if u == next
                && !seen.get(v).copied().unwrap_or(true)
                && let Some(slot) = indeg.get_mut(v)
            {
                *slot = slot.saturating_sub(1);
                if *slot == 0 {
                    ready.push(v);
                }
            }
        }
    }
    for (i, &was_seen) in seen.iter().enumerate() {
        if !was_seen {
            order.push(i);
        }
    }
    order
}
