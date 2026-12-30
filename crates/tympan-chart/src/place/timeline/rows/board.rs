//! The rows of one lane as they are being chosen.

use super::{LaneItem, Metrics, Taken};

/// The rows: each row's items with the side each takes.
#[derive(Default)]
pub(super) struct Rows {
    pub(super) all: Vec<Vec<(usize, usize)>>,
}

impl Rows {
    pub(super) fn push(&mut self, r: usize, entry: (usize, usize)) {
        if let Some(row) = self.all.get_mut(r) {
            row.push(entry);
        }
    }

    pub(super) fn pop(&mut self, r: usize) {
        if let Some(row) = self.all.get_mut(r) {
            row.pop();
        }
    }

    /// Where `item_idx` stands on row `r`.
    pub(super) fn position(&self, r: usize, item_idx: usize) -> Option<usize> {
        let row = self.all.get(r)?;
        row.iter().position(|&(idx, _)| idx == item_idx)
    }

    pub(super) fn remove(&mut self, r: usize, pos: usize) {
        if let Some(row) = self.all.get_mut(r) {
            row.remove(pos);
        }
    }

    /// Puts `entry` back at `pos` of row `r`.
    pub(super) fn restore(&mut self, r: usize, pos: usize, entry: (usize, usize)) {
        if let Some(row) = self.all.get_mut(r)
            && pos <= row.len()
        {
            row.insert(pos, entry);
        }
    }
}

/// The items on each row, and where each placed item is.
pub(super) struct Board<'a> {
    pub(super) items: &'a [LaneItem],
    pub(super) same_edges: &'a [(usize, usize)],
    pub(super) metrics: Metrics,
    pub(super) rows: Rows,
    pub(super) placed_row: Vec<Option<usize>>,
    pub(super) placed_side: Vec<usize>,
}

impl<'a> Board<'a> {
    pub(super) fn empty(
        items: &'a [LaneItem],
        same_edges: &'a [(usize, usize)],
        metrics: Metrics,
    ) -> Board<'a> {
        Board {
            items,
            same_edges,
            metrics,
            rows: Rows::default(),
            placed_row: vec![None; items.len()],
            placed_side: vec![0; items.len()],
        }
    }

    /// The row and side of each item.
    pub(super) fn into_places(self) -> Vec<(usize, usize)> {
        (0..self.items.len())
            .map(|i| {
                (
                    self.row_of(i).unwrap_or(0),
                    self.placed_side.get(i).copied().unwrap_or(0),
                )
            })
            .collect()
    }

    pub(super) fn row_of(&self, item_idx: usize) -> Option<usize> {
        self.placed_row.get(item_idx).copied().flatten()
    }

    /// Notes that `item_idx` is on `row`, taking `side`.
    pub(super) fn note(&mut self, item_idx: usize, row: usize, side: usize) {
        set(&mut self.placed_row, item_idx, Some(row));
        set(&mut self.placed_side, item_idx, side);
    }

    pub(super) fn forget(&mut self, item_idx: usize) {
        set(&mut self.placed_row, item_idx, None);
    }

    /// Notes where every item on a row is.
    pub(super) fn sync(&mut self) {
        self.placed_row.fill(None);
        for (r, row) in self.rows.all.iter().enumerate() {
            for &(item_idx, side_idx) in row {
                set(&mut self.placed_row, item_idx, Some(r));
                set(&mut self.placed_side, item_idx, side_idx);
            }
        }
    }

    /// Whether `span` is clear of what is on row `r`; no row is not.
    pub(super) fn clear_in(&self, r: usize, span: Taken) -> bool {
        self.rows
            .all
            .get(r)
            .is_some_and(|row| row_clear(self.items, row, span))
    }

    /// Where a new row for `item_idx` may be opened.
    pub(super) fn new_row_positions(&self, item_idx: usize) -> Vec<usize> {
        let num_rows = self.rows.all.len();
        let mut positions = vec![num_rows];
        if num_rows > 0 {
            positions.push(0);
        }
        for &(u, v) in self.same_edges {
            let other = if v == item_idx {
                Some(u)
            } else if u == item_idx {
                Some(v)
            } else {
                None
            };
            if let Some(other) = other
                && let Some(ro) = self.row_of(other)
            {
                positions.push(ro);
                positions.push(ro.saturating_add(1));
            }
        }
        positions.sort_unstable();
        positions.dedup();
        positions
    }
}

fn set<T>(slots: &mut [T], index: usize, value: T) {
    if let Some(slot) = slots.get_mut(index) {
        *slot = value;
    }
}

fn clear_pair(a: Taken, b: Taken) -> bool {
    a.x0 >= b.x1.saturating_add(b.right.max(a.left))
        || b.x0 >= a.x1.saturating_add(a.right.max(b.left))
}

fn row_clear(items: &[LaneItem], row: &[(usize, usize)], span: Taken) -> bool {
    row.iter().all(|&(other_idx, other_side)| {
        items
            .get(other_idx)
            .and_then(|item| item.sides.get(other_side))
            .is_none_or(|&(_, other)| clear_pair(span, other))
    })
}
