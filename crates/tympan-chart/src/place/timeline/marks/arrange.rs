//! Which place and row each name of a timeline gets.

use tympan_model::id::ChartPart;

use super::{APART, Cost, Label, Marks, PAST, PLACES, TURNS};
use crate::place::geometry::up;

/// A place for every name, what that costs and the row each name then has.
struct Arrangement {
    cost: Cost,
    chosen: Vec<usize>,
    rows: Vec<Option<usize>>,
}

impl Marks {
    /// Gives every name its place and row, or says which names find none.
    pub(super) fn arrange(&mut self) -> Result<(), Vec<ChartPart>> {
        let mut best: Option<Arrangement> = None;
        for place in 0..PLACES {
            let found = self.bettered(self.start(place));
            let good = found.cost.0 == 0 && found.cost.1 <= 1;
            if best.as_ref().is_none_or(|least| found.cost < least.cost) {
                best = Some(found);
            }
            if good {
                break;
            }
        }
        let Some(Arrangement { chosen, rows, .. }) = best else {
            return Ok(());
        };
        // Each is in the way of another, so all are named: a fix may have to break more than one.
        let left: Vec<ChartPart> = self
            .labels
            .iter()
            .zip(&rows)
            .filter(|(_, row)| row.is_none())
            .map(|(one, _)| one.what)
            .collect();
        if !left.is_empty() {
            return Err(left);
        }
        for ((one, place), row) in self.labels.iter_mut().zip(chosen).zip(rows) {
            let row = row.unwrap_or(0);
            one.at = (place, row);
            if self.rows.len() <= row {
                self.rows.resize(row.saturating_add(1), 0);
            }
            if let Some(high) = self.rows.get_mut(row) {
                *high = (*high).max(up(one.tall));
            }
        }
        Ok(())
    }

    /// All centred, all right of their lines, all left; a name with no room at one side of its
    /// line stands at the other.
    fn start(&self, place: usize) -> Vec<usize> {
        let tried = [place, PLACES.saturating_sub(place), 0, 1, 2];
        let has = |one: &Label, p: usize| one.places.get(p).copied().flatten().is_some();
        let first = |one: &Label| tried.into_iter().find(|&p| has(one, p));
        self.labels
            .iter()
            .map(|one| first(one).unwrap_or(0))
            .collect()
    }

    /// `chosen` with each name in turn moved to where the whole costs least, while that gains.
    fn bettered(&self, chosen: Vec<usize>) -> Arrangement {
        let (cost, rows) = self.stacked(&chosen);
        let mut at = Arrangement { cost, chosen, rows };
        for _ in 0..TURNS {
            // One row with every name centred cannot be bettered.
            if at.cost.0 == 0 && at.cost.1 <= 1 && at.cost.2 == 0 {
                break;
            }
            let before = at.cost;
            for n in 0..self.labels.len() {
                self.move_name(&mut at, n);
            }
            if at.cost == before {
                break;
            }
        }
        at
    }

    /// Tries name `n` at each of its other places.
    fn move_name(&self, at: &mut Arrangement, n: usize) {
        let had = at.chosen.get(n).copied().unwrap_or(0);
        let mut kept = had;
        for other in (0..PLACES).filter(|&p| p != had) {
            let has = self.labels.get(n).and_then(|one| *one.places.get(other)?);
            if has.is_none() {
                continue;
            }
            if let Some(slot) = at.chosen.get_mut(n) {
                *slot = other;
            }
            let (now, stand) = self.stacked(&at.chosen);
            if now < at.cost {
                (at.cost, at.rows, kept) = (now, stand, other);
            }
        }
        if let Some(slot) = at.chosen.get_mut(n) {
            *slot = kept;
        }
    }

    /// The row of each name with every name at its place in `chosen`. From the lanes up, a row
    /// takes from the left each name that is clear of those in it, once every line that would
    /// run through that name ends below it.
    fn stacked(&self, chosen: &[usize]) -> (Cost, Vec<Option<usize>>) {
        let spans: Vec<(i32, i32)> = self
            .labels
            .iter()
            .zip(chosen)
            .map(|(one, &place)| {
                let x = one.places.get(place).copied().flatten().unwrap_or(0);
                (x, x.saturating_add(one.wide))
            })
            .collect();
        // Whether the line of `b` would run through the name of `a` if `b` stood higher.
        let through = |a: usize, b: usize| {
            let line = self.labels.get(b).and_then(|one| one.line);
            let span = spans.get(a);
            line.zip(span).is_some_and(|(x, &(from, to))| {
                x > from.saturating_sub(PAST) && x < to.saturating_add(PAST)
            })
        };
        let meet = |a: usize, b: usize| {
            let near = spans.get(a).zip(spans.get(b)).is_some_and(|(a, b)| {
                a.0 < b.1.saturating_add(APART) && b.0 < a.1.saturating_add(APART)
            });
            near || through(a, b) || through(b, a)
        };
        let mut order: Vec<usize> = (0..spans.len()).collect();
        order.sort_by_key(|&n| (spans.get(n).copied(), n));
        let mut rows: Vec<Option<usize>> = vec![None; spans.len()];
        let mut left = order;
        let mut row = 0;
        while !left.is_empty() {
            let mut taken: Vec<usize> = Vec::new();
            for &n in &left {
                let free = left.iter().all(|&b| b == n || !through(n, b));
                if free && taken.iter().all(|&m| !meet(n, m)) {
                    taken.push(n);
                }
            }
            if taken.is_empty() {
                break;
            }
            for &n in &taken {
                if let Some(slot) = rows.get_mut(n) {
                    *slot = Some(row);
                }
            }
            left.retain(|n| !taken.contains(n));
            row = row.saturating_add(1);
        }
        let aside = chosen.iter().filter(|&&place| place > 0).count();
        let high = rows.iter().flatten().sum();
        ((left.len(), row, aside, high), rows)
    }
}
