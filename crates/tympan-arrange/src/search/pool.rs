//! The grids tried for one container, each scored once and no more of them than the budget.

use std::collections::BTreeSet;

use tympan_model::figure::Areas;

use super::cells::{Cells, trim_empty_tracks};
use crate::score::{GridScore, Scoring};

pub(super) struct Pool<'a> {
    scoring: Scoring<'a>,
    budget: usize,
    seen: BTreeSet<Cells>,
    candidates: Vec<(Areas, GridScore)>,
    scored: usize,
}

impl<'a> Pool<'a> {
    pub(super) fn new(scoring: Scoring<'a>, budget: usize) -> Self {
        Self {
            scoring,
            budget,
            seen: BTreeSet::new(),
            candidates: Vec::new(),
            scored: 0,
        }
    }

    /// Scores `cells`, unless the budget is spent, they were seen or they are no grid.
    pub(super) fn consider(&mut self, cells: Cells) {
        if self.scored >= self.budget {
            return;
        }
        let trimmed = trim_empty_tracks(cells);
        if !self.seen.insert(trimmed.clone()) {
            return;
        }
        if let Ok(areas) = Areas::new(trimmed) {
            let s = self.scoring.score(&areas);
            self.scored = self.scored.saturating_add(1);
            self.candidates.push((areas, s));
        }
    }

    /// The best `count` grids so far, the best first.
    pub(super) fn best(&mut self, count: usize) -> Vec<Areas> {
        self.candidates.sort_by_key(|(_, s)| *s);
        self.candidates
            .iter()
            .take(count)
            .map(|(a, _)| a.clone())
            .collect()
    }

    /// How many grids were scored, and those kept.
    pub(super) fn all(self) -> (usize, Vec<(Areas, GridScore)>) {
        (self.scored, self.candidates)
    }

    /// How many grids were scored, and the best `count` of them.
    pub(super) fn finalists(mut self, count: usize) -> (usize, Vec<(Areas, GridScore)>) {
        self.candidates.sort_by_key(|(_, s)| *s);
        self.candidates.truncate(count);
        (self.scored, self.candidates)
    }
}
