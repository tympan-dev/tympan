//! The lines a label must keep clear of.

use tympan_model::drawing::Op;
use tympan_model::geom::Rect;

use crate::place::geometry::U;
use crate::stroke;
use crate::stroke::Stroke;

/// The width of a bin of [`Obstacles`].
pub(in crate::place) const BIN: i32 = 64 * U;

/// The lines of a drawing, binned along x so that a place is tried against those near it.
pub(in crate::place) struct Obstacles {
    bins: Vec<Vec<Stroke>>,
}

impl Obstacles {
    pub(in crate::place) fn of(ops: &[Op], width: i32) -> Obstacles {
        let count = Obstacles::bin(width).saturating_add(1);
        let mut bins = vec![Vec::new(); count];
        for s in stroke::strokes_of(ops) {
            let reach = s.half.saturating_add(2 * U);
            let first = Obstacles::bin(s.a.x.min(s.b.x).saturating_sub(reach));
            let last = Obstacles::bin(s.a.x.max(s.b.x).saturating_add(reach));
            for bin in bins.iter_mut().take(last.saturating_add(1)).skip(first) {
                bin.push(s);
            }
        }
        Obstacles { bins }
    }

    pub(in crate::place) fn bin(x: i32) -> usize {
        usize::try_from(x.max(0).checked_div(BIN).unwrap_or(0)).unwrap_or(0)
    }

    pub(in crate::place) fn meet(&self, room: Rect) -> bool {
        let first = Obstacles::bin(room.x0);
        let last = Obstacles::bin(room.x1);
        let near = self.bins.iter().take(last.saturating_add(1)).skip(first);
        near.flatten().any(|&s| stroke::meets(s, room))
    }
}
