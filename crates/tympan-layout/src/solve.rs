//! Deterministic 1D separation-constraint and quadratic-objective solver
//! ([alignment-by-relation RFC]).
//!
//! Solves a coupled convex quadratic program over 1D positions `x[0..n]`:
//!
//! - **Hard separation inequalities:** `x[left] + min_gap <= x[right]`.
//! - **Hard equalities:** `x[left] + offset == x[right]` (fixed widths/gaps, symmetric
//!   `align_with`, table row-to-row joins).
//! - **Hard pins:** `x[var] == value` (e.g., canvas origin = 0).
//! - **Soft quadratic objectives:**
//!   - Desired positions: `weight * (x[v] - desired)^2`.
//!   - Pairwise alignment springs: `weight * (x[a] + offset - x[b])^2`.
//!   - Multi-variable centering springs: `weight * (k * x[parent] - sum(x[children]))^2`.
//!
//! All arithmetic is exact integer / fixed-point `i128` with zero floating-point operations and
//! zero external dependencies, so results are byte-for-byte identical across platforms.
//!
//! [alignment-by-relation RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-alignment-by-relation.md

use tympan_kernel::SUBUNITS_PER_UNIT;

mod active_set;
mod blocks;
mod exact;
mod feasible;
mod forest;
mod linear;
mod reduce;
mod round;
#[cfg(test)]
mod tests;

use exact::{add_i128, clamp_i128_to_i64, mul_i128, round_div_i128};
use reduce::ReducedSystem;

/// One whole scene unit in sub-units (`1024`).
pub(crate) const WHOLE_UNIT: i64 = 1024;
/// One even scene unit in sub-units (`2048`), keeping box centres on whole units.
#[cfg(test)]
pub(crate) const EVEN_UNIT: i64 = 2048;

const _: () = assert!(SUBUNITS_PER_UNIT == 1024);

/// Fractional bits for fixed-point positions during quadratic solving (`1 / 65536` sub-unit).
const FRAC_BITS: u32 = 16;
const FRAC_SCALE: i128 = 1i128 << FRAC_BITS;

/// Fractional bits for exact `LDL^T` factors (`L` and `D`).
const FACTOR_BITS: u32 = 30;
const FACTOR_SCALE: i128 = 1i128 << FACTOR_BITS;

/// Minimum negative Lagrange multiplier magnitude (in Q16) required to split an active edge.
const DUAL_TOL: i128 = 2;

/// Handle for one 1D variable in a [`Solver`].
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) struct Var(pub usize);

/// A hard separation or equality constraint between two variables:
/// `x[left] + min_gap <= x[right]` (or `==` when `exact` is `true`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Constraint {
    pub left: Var,
    pub right: Var,
    pub min_gap: i64,
    pub exact: bool,
}

/// Why a constraint system could not be solved or quantized.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum SolveError {
    /// Hard constraints form a positive-weight contradiction cycle. The indices identify the exact
    /// conflicting hard constraints (separations, equalities, and pins) in canonical cycle order.
    Infeasible(Vec<usize>),
    /// A constraint or objective referenced a variable index not created by this solver.
    InvalidVar(usize),
    /// Quantizing to a grid step `quantum` was impossible because an exact equality or pin at the
    /// given constraint index has an offset/value not divisible by `quantum`.
    UnalignedConstraint { index: usize, quantum: i64 },
    /// Quantization step must be strictly positive.
    InvalidQuantum(i64),
}

#[derive(Clone, Copy, Debug)]
enum HardConstraint {
    Sep(Constraint),
    Pin { var: Var, value: i64 },
}

#[derive(Clone, Copy, Debug)]
struct DesiredTerm {
    var: Var,
    desired: i64,
    weight: u64,
}

#[derive(Clone, Copy, Debug)]
struct SpringTerm {
    a: Var,
    b: Var,
    offset: i64,
    weight: u64,
}

#[derive(Clone, Debug)]
struct CenterSpringTerm {
    parent: Var,
    children: Vec<Var>,
    weight: u64,
}

/// Builder and solver for a 1D separation-constraint + quadratic-objective system.
#[derive(Clone, Debug, Default)]
pub(crate) struct Solver {
    var_count: usize,
    hard: Vec<HardConstraint>,
    /// The soft preferences, weighed against one another.
    pub(crate) objective: Objective,
}

/// The soft preferences of a [`Solver`]: what it pulls towards once every hard constraint holds.
#[derive(Clone, Debug, Default)]
pub(crate) struct Objective {
    desired: Vec<DesiredTerm>,
    springs: Vec<SpringTerm>,
    centers: Vec<CenterSpringTerm>,
}

impl Objective {
    /// Adds a soft desired-position objective term `weight * (x[var] - desired)^2`.
    /// A zero weight is ignored.
    pub(crate) fn add_desired(&mut self, var: Var, desired: i64, weight: u64) {
        if weight > 0 {
            self.desired.push(DesiredTerm {
                var,
                desired,
                weight,
            });
        }
    }

    /// Adds a soft pairwise alignment spring `weight * (x[a] + offset - x[b])^2`.
    /// A zero weight is ignored.
    pub(crate) fn add_spring(&mut self, a: Var, b: Var, offset: i64, weight: u64) {
        if weight > 0 {
            self.springs.push(SpringTerm {
                a,
                b,
                offset,
                weight,
            });
        }
    }

    /// Adds a soft multi-variable centering spring
    /// `weight * (k * x[parent] - sum(x[children]))^2`, where `k = children.len()`.
    /// Empty `children` or zero weight is ignored.
    pub(crate) fn add_center_spring(&mut self, parent: Var, children: Vec<Var>, weight: u64) {
        if weight > 0 && !children.is_empty() {
            self.centers.push(CenterSpringTerm {
                parent,
                children,
                weight,
            });
        }
    }
}

/// Solved 1D positions in sub-units.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Solution {
    positions: Vec<i64>,
    positions_q16: Vec<i128>,
}

impl Solution {
    /// Position of `var` in sub-units.
    #[cfg(test)]
    pub(crate) fn get(&self, var: Var) -> i64 {
        self.positions.get(var.0).copied().unwrap_or(0)
    }

    /// All solved positions in variable order.
    pub(crate) fn positions(&self) -> &[i64] {
        &self.positions
    }
}

impl Solver {
    /// Creates an empty 1D constraint system.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Adds one variable and returns its handle.
    pub(crate) fn add_var(&mut self) -> Var {
        let id = self.var_count;
        self.var_count = self.var_count.saturating_add(1);
        Var(id)
    }

    /// Adds `count` variables and returns their handles in order.
    pub(crate) fn add_vars(&mut self, count: usize) -> Vec<Var> {
        let mut out = Vec::with_capacity(count);
        for _ in 0..count {
            out.push(self.add_var());
        }
        out
    }

    /// Number of variables registered so far.
    #[cfg(test)]
    pub(crate) fn var_count(&self) -> usize {
        self.var_count
    }

    /// Adds a hard separation inequality `x[left] + min_gap <= x[right]`.
    /// Returns its hard-constraint index (reported in [`SolveError::Infeasible`]).
    pub(crate) fn add_separation(&mut self, left: Var, right: Var, min_gap: i64) -> usize {
        self.add_constraint(Constraint {
            left,
            right,
            min_gap,
            exact: false,
        })
    }

    /// Adds a hard equality `x[left] + offset == x[right]`.
    /// Returns its hard-constraint index (reported in [`SolveError::Infeasible`]).
    pub(crate) fn add_equality(&mut self, left: Var, right: Var, offset: i64) -> usize {
        self.add_constraint(Constraint {
            left,
            right,
            min_gap: offset,
            exact: true,
        })
    }

    /// Adds a hard [`Constraint`] (separation inequality or exact equality).
    /// Returns its hard-constraint index.
    pub(crate) fn add_constraint(&mut self, constraint: Constraint) -> usize {
        let idx = self.hard.len();
        self.hard.push(HardConstraint::Sep(constraint));
        idx
    }

    /// Pins a variable to an exact value `x[var] == value`.
    /// Returns its hard-constraint index (reported in [`SolveError::Infeasible`]).
    pub(crate) fn pin(&mut self, var: Var, value: i64) -> usize {
        let idx = self.hard.len();
        self.hard.push(HardConstraint::Pin { var, value });
        idx
    }

    /// Checks whether a candidate position slice satisfies EVERY hard constraint in this system.
    pub(crate) fn verify(&self, positions: &[i64]) -> bool {
        if positions.len() != self.var_count {
            return false;
        }
        for hc in &self.hard {
            match *hc {
                HardConstraint::Sep(c) => {
                    let Some(&l) = positions.get(c.left.0) else {
                        return false;
                    };
                    let Some(&r) = positions.get(c.right.0) else {
                        return false;
                    };
                    let lhs = add_i128(i128::from(l), i128::from(c.min_gap));
                    let rhs = i128::from(r);
                    if c.exact {
                        if lhs != rhs {
                            return false;
                        }
                    } else if lhs > rhs {
                        return false;
                    }
                }
                HardConstraint::Pin { var, value } => {
                    let Some(&v) = positions.get(var.0) else {
                        return false;
                    };
                    if v != value {
                        return false;
                    }
                }
            }
        }
        true
    }

    /// Solves the 1D separation-constraint and quadratic-objective system.
    ///
    /// # Errors
    ///
    /// Returns [`SolveError::InvalidVar`] if any variable index is out of range, or
    /// [`SolveError::Infeasible`] with the exact conflicting constraint indices if the hard
    /// constraints form a contradiction cycle.
    pub(crate) fn solve(&self) -> Result<Solution, SolveError> {
        feasible::validate_vars(self)?;
        if self.var_count == 0 {
            return Ok(Solution {
                positions: Vec::new(),
                positions_q16: Vec::new(),
            });
        }

        // Step 1: Bellman-Ford feasibility check & exact positive-cycle extraction.
        let bf_potentials = feasible::potentials(&self.hard, self.var_count)?;

        // Step 2: Contract exact equalities and pins into rigid super-variables.
        let reduced = ReducedSystem::new(self, &bf_potentials);

        // Step 3: Solve the reduced inequality-constrained convex QP via active-set block merging.
        let z_q16 = reduced.solve_qp();

        // Step 4: Expand super-variable positions back to original variables and round cleanly.
        let mut positions_q16 = Vec::with_capacity(self.var_count);
        let mut positions = Vec::with_capacity(self.var_count);
        for v in 0..self.var_count {
            let grp = reduced.var_group.get(v).copied().unwrap_or(0);
            let off = reduced.var_off.get(v).copied().unwrap_or(0);
            let z_val = z_q16.get(grp).copied().unwrap_or(0);
            let x_q16 = add_i128(z_val, mul_i128(off, FRAC_SCALE));
            positions_q16.push(x_q16);
            positions.push(clamp_i128_to_i64(round_div_i128(x_q16, FRAC_SCALE)));
        }

        Ok(Solution {
            positions,
            positions_q16,
        })
    }
}
