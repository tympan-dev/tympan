//! Projecting a solved system onto a grid of whole or even units.

#[cfg(test)]
use super::EVEN_UNIT;
use super::exact::{ceil_div_i64, clamp_i128_to_i64, mul_i128, round_div_i128};
use super::{Constraint, FRAC_SCALE, HardConstraint, Solution, SolveError, Solver, WHOLE_UNIT};

impl Solution {
    /// Projects the solved positions onto multiples of `quantum` sub-units while preserving EVERY
    /// hard constraint in `solver` (rounding separation gaps outward when needed).
    ///
    /// # Errors
    ///
    /// Returns [`SolveError::InvalidQuantum`] if `quantum <= 0`,
    /// [`SolveError::UnalignedConstraint`] if a hard equality or pin is not divisible by
    /// `quantum`, or [`SolveError::Infeasible`] if rounding separation gaps outward creates a
    /// contradictory cycle.
    pub(crate) fn round_to(&self, solver: &Solver, quantum: i64) -> Result<Vec<i64>, SolveError> {
        if quantum <= 0 {
            return Err(SolveError::InvalidQuantum(quantum));
        }
        if quantum == 1 {
            return Ok(self.positions.clone());
        }
        let q128 = i128::from(quantum);
        let q_scaled = mul_i128(q128, FRAC_SCALE);

        // Verify all hard equalities and pins are compatible with `quantum`.
        let all_aligned = aligned(&solver.hard, quantum)?;

        // Round each continuous Q16 value to the nearest multiple of `quantum`.
        let mut grid_targets = Vec::with_capacity(self.positions_q16.len());
        let mut rounded = Vec::with_capacity(self.positions_q16.len());
        for &val_q16 in &self.positions_q16 {
            let k = round_div_i128(val_q16, q_scaled);
            let k_i64 = clamp_i128_to_i64(k);
            grid_targets.push(k_i64);
            rounded.push(k_i64.saturating_mul(quantum));
        }

        // Fast path: when all gaps are already multiples of `quantum` (or rounding happened to
        // preserve every hard constraint), verify and return immediately.
        if all_aligned || solver.verify(&rounded) {
            debug_assert!(solver.verify(&rounded));
            return Ok(rounded);
        }

        coarse(solver, &grid_targets, quantum)
    }

    /// Projects the solved positions onto whole scene units (`1024` sub-units) while preserving
    /// every hard constraint.
    pub(crate) fn round_whole(&self, solver: &Solver) -> Result<Vec<i64>, SolveError> {
        self.round_to(solver, WHOLE_UNIT)
    }

    /// Projects the solved positions onto even scene units (`2048` sub-units) while preserving
    /// every hard constraint.
    #[cfg(test)]
    pub(crate) fn round_even(&self, solver: &Solver) -> Result<Vec<i64>, SolveError> {
        self.round_to(solver, EVEN_UNIT)
    }
}

/// Whether every separation gap is already a multiple of `quantum`.
///
/// # Errors
///
/// An exact equality or pin that is not one cannot be rounded at all.
fn aligned(hard: &[HardConstraint], quantum: i64) -> Result<bool, SolveError> {
    let mut all_aligned = true;
    for (index, hc) in hard.iter().enumerate() {
        let (value, exact) = match *hc {
            HardConstraint::Sep(c) => (c.min_gap, c.exact),
            HardConstraint::Pin { value, .. } => (value, true),
        };
        if value.rem_euclid(quantum) != 0 {
            if exact {
                return Err(SolveError::UnalignedConstraint { index, quantum });
            }
            all_aligned = false;
        }
    }
    Ok(all_aligned)
}

/// Outward-rounded quantized projection: solve in units of `quantum` with each separation
/// gap rounded UP (`ceil(min_gap / quantum)`), minimizing squared rounding displacement.
fn coarse(solver: &Solver, grid_targets: &[i64], quantum: i64) -> Result<Vec<i64>, SolveError> {
    let mut q_solver = Solver::new();
    let vars = q_solver.add_vars(solver.var_count);
    for (&v, &target) in vars.iter().zip(grid_targets.iter()) {
        q_solver.objective.add_desired(v, target, 1);
    }
    for hc in &solver.hard {
        match *hc {
            HardConstraint::Sep(c) => {
                let gap_q = if c.exact {
                    c.min_gap.checked_div_euclid(quantum).unwrap_or(0)
                } else {
                    ceil_div_i64(c.min_gap, quantum)
                };
                q_solver.add_constraint(Constraint {
                    left: c.left,
                    right: c.right,
                    min_gap: gap_q,
                    exact: c.exact,
                });
            }
            HardConstraint::Pin { var, value } => {
                let val_q = value.checked_div_euclid(quantum).unwrap_or(0);
                q_solver.pin(var, val_q);
            }
        }
    }
    let q_sol = q_solver.solve()?;
    let out: Vec<i64> = q_sol
        .positions()
        .iter()
        .map(|&k| k.saturating_mul(quantum))
        .collect();
    Ok(out)
}
