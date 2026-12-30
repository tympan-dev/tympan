//! The port table: every side that has ports, and where each end of each plan stands.

use crate::block::{add, floor_whole, sub};
use crate::ports::SidePorts;

/// The ports of every side that has any, and for each plan the side and place in it of each
/// end.
pub(in crate::route) struct Sides {
    /// For each plan, how many ports its two sides have.
    pub(in crate::route) counts: Vec<[usize; 2]>,
    pub(in crate::route) ports: Vec<SidePorts>,
    pub(in crate::route) ends: Vec<[Option<(usize, usize)>; 2]>,
}

impl Sides {
    pub(in crate::route) fn at(&self, plan: usize, target: bool) -> Option<i64> {
        let (side, i) = (*self.ends.get(plan)?.get(usize::from(target))?)?;
        Some(self.ports.get(side)?.ports.get(i)?.at)
    }

    /// Whether an end is already held where it is.
    pub(in crate::route) fn fixed(&self, plan: usize, target: bool) -> bool {
        self.ends
            .get(plan)
            .and_then(|e| *e.get(usize::from(target))?)
            .and_then(|(side, i)| self.ports.get(side)?.ports.get(i))
            .is_some_and(|port| port.fixed)
    }

    /// Puts one end at `at`, for good.
    pub(in crate::route) fn set(&mut self, plan: usize, target: bool, at: i64) {
        let found = self.ends.get(plan).and_then(|e| e.get(usize::from(target)));
        if let Some(&Some((side, i))) = found
            && let Some(port) = self.ports.get_mut(side).and_then(|s| s.ports.get_mut(i))
        {
            port.at = at;
            port.fixed = true;
        }
    }

    /// Moves one port to `step` from `from`, on either hand, where its side has room.
    pub(in crate::route) fn shift(
        &mut self,
        plan: usize,
        target: bool,
        from: i64,
        step: i64,
    ) -> bool {
        self.shift_within(plan, target, from, step, None)
    }

    /// The same, with its neighbours let as near as `apart`.
    pub(in crate::route) fn shift_within(
        &mut self,
        plan: usize,
        target: bool,
        from: i64,
        step: i64,
        apart: Option<i64>,
    ) -> bool {
        let Some(&Some((side, i))) = self.ends.get(plan).and_then(|e| e.get(usize::from(target)))
        else {
            return false;
        };
        let Some(ports) = self.ports.get_mut(side) else {
            return false;
        };
        let room = apart.map_or_else(|| ports.room(i), |apart| ports.room_within(i, apart));
        let Some((low, high)) = room else {
            return false;
        };
        let to = [add(from, step), sub(from, step)]
            .into_iter()
            .map(floor_whole)
            .find(|&at| low <= at && at <= high);
        match (to, ports.ports.get_mut(i)) {
            (Some(at), Some(port)) => {
                port.at = at;
                port.fixed = true;
                true
            }
            _ => false,
        }
    }

    /// Where an end may be put for a straight line, the whole side of its box, and where the
    /// port stands on it: the side, its index among the ports, and how many there are.
    pub(in crate::route) fn look(&self, plan: usize, target: bool, hugs: bool) -> Option<Look> {
        let (side, i) = (*self.ends.get(plan)?.get(usize::from(target))?)?;
        let ports = self.ports.get(side)?;
        let port = ports.ports.get(i)?;
        let room = if port.fixed || hugs {
            ports.room(i)?
        } else {
            // Not so near a corner that the line seems to leave from it; if a container heading
            // masked the middle away, allow the full clear span.
            let (low, high) = ports.room(i)?;
            let (from, to) = ports.clear();
            let narrowed = (low.max(from), high.min(to));
            if narrowed.0 <= narrowed.1 {
                narrowed
            } else if ports.clear_spans.as_slice() != [ports.usable] {
                (low, high)
            } else {
                narrowed
            }
        };
        Some((room, port.at, ports.ports.len(), ports.side))
    }

    /// The stretch of its side that the outline of the box at one end lets lines end on.
    pub(in crate::route) fn within(&self, plan: usize, target: bool) -> Option<(i64, i64)> {
        let (side, _) = (*self.ends.get(plan)?.get(usize::from(target))?)?;
        Some(self.ports.get(side)?.within)
    }

    /// Re-spreads remaining unfixed ports evenly around fixed ports on every side.
    pub(in crate::route) fn respread_all(&mut self) {
        for side in &mut self.ports {
            side.respread();
        }
    }
}

/// What [`Sides::look`] finds of one end.
pub(in crate::route) type Look = ((i64, i64), i64, usize, (i64, i64));
