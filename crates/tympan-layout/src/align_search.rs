//! Bounded L1 spine-straightening objective & budget guard (`#434`, `spec/AlignmentSearch.tla`).
//!
//! Tracks the strict lexicographic `(bent_spines, l1_displacement)` incumbent under the hard
//! `MAX_VPSC_SOLVES = 128` solve budget verified by TLC in `spec/AlignmentSearch.tla`.

/// Maximum number of VPSC refinement solves per layout pass (`spec/AlignmentSearch.tla`).
pub const MAX_VPSC_SOLVES: usize = 128;

/// Lexicographic alignment quality metric `(bent_spines, l1_displacement)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct AlignmentScore {
    /// Count of candidate straight spines with nonzero transverse offset.
    pub bent_spines: usize,
    /// Sum of absolute transverse displacements across all candidate spines (sub-units).
    pub l1_displacement: i64,
}

/// Bounded branch-and-bound incumbent state matching `spec/AlignmentSearch.tla`.
pub struct SearchBudget<T> {
    solves: usize,
    best_score: AlignmentScore,
    best_state: T,
}

impl<T> SearchBudget<T> {
    /// Starts a bounded search from the feasible baseline solution.
    #[must_use]
    pub fn new(baseline_score: AlignmentScore, baseline: T) -> Self {
        Self {
            solves: 0,
            best_score: baseline_score,
            best_state: baseline,
        }
    }

    /// True iff another VPSC solve is permitted under `MAX_VPSC_SOLVES` and bends remain.
    #[must_use]
    pub fn can_solve(&self) -> bool {
        self.solves < MAX_VPSC_SOLVES && self.best_score.bent_spines > 0
    }

    /// Records one VPSC solve and updates the incumbent strictly on lexicographic descent.
    pub fn record_candidate(&mut self, score: AlignmentScore, candidate: T) {
        self.solves = self.solves.saturating_add(1);
        if score < self.best_score {
            self.best_score = score;
            self.best_state = candidate;
        }
    }

    /// Consumes the search state and returns the best feasible incumbent.
    #[must_use]
    pub fn into_best(self) -> T {
        self.best_state
    }
}

/// Evaluates `(bent_spines, l1_displacement)` for a list of `(from_coord, to_coord)` pairs.
#[must_use]
pub fn score_spines(pairs: &[(i64, i64)]) -> AlignmentScore {
    let mut bent = 0_usize;
    let mut l1 = 0_i64;
    for &(a, b) in pairs {
        let d = a.saturating_sub(b).saturating_abs();
        if d > 0 {
            bent = bent.saturating_add(1);
            l1 = l1.saturating_add(d);
        }
    }
    AlignmentScore {
        bent_spines: bent,
        l1_displacement: l1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn budget_enforces_strict_descent_and_cap() {
        let mut b = SearchBudget::new(score_spines(&[(0, 100), (0, 200)]), "base");
        assert!(b.can_solve());
        b.record_candidate(score_spines(&[(0, 100), (0, 200)]), "equal_ignored");
        assert_eq!(b.best_state, "base");
        b.record_candidate(score_spines(&[(0, 0), (0, 200)]), "better");
        assert_eq!(b.best_state, "better");
        b.record_candidate(score_spines(&[(0, 0), (0, 0)]), "zero_bends");
        assert!(!b.can_solve());
        assert_eq!(b.into_best(), "zero_bends");
    }
}
