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

use std::collections::BTreeMap;

use tympan_kernel::SUBUNITS_PER_UNIT;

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
    desired: Vec<DesiredTerm>,
    springs: Vec<SpringTerm>,
    centers: Vec<CenterSpringTerm>,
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
        let mut all_aligned = true;
        for (idx, hc) in solver.hard.iter().enumerate() {
            match *hc {
                HardConstraint::Sep(c) => {
                    if c.min_gap.rem_euclid(quantum) != 0 {
                        if c.exact {
                            return Err(SolveError::UnalignedConstraint {
                                index: idx,
                                quantum,
                            });
                        }
                        all_aligned = false;
                    }
                }
                HardConstraint::Pin { value, .. } => {
                    if value.rem_euclid(quantum) != 0 {
                        return Err(SolveError::UnalignedConstraint {
                            index: idx,
                            quantum,
                        });
                    }
                }
            }
        }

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

        // Outward-rounded quantized projection: solve in units of `quantum` with each separation
        // gap rounded UP (`ceil(min_gap / quantum)`), minimizing squared rounding displacement.
        let mut q_solver = Solver::new();
        let vars = q_solver.add_vars(solver.var_count);
        for (&v, &target) in vars.iter().zip(grid_targets.iter()) {
            q_solver.add_desired(v, target, 1);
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
        self.validate_vars()?;
        if self.var_count == 0 {
            return Ok(Solution {
                positions: Vec::new(),
                positions_q16: Vec::new(),
            });
        }

        // Step 1: Bellman-Ford feasibility check & exact positive-cycle extraction.
        let bf_potentials = self.check_feasibility()?;

        // Step 2: Contract exact equalities and pins into rigid super-variables.
        let reduced = self.reduce_equalities(&bf_potentials);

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

    fn validate_vars(&self) -> Result<(), SolveError> {
        let check = |v: Var| {
            if v.0 < self.var_count {
                Ok(())
            } else {
                Err(SolveError::InvalidVar(v.0))
            }
        };
        for hc in &self.hard {
            match *hc {
                HardConstraint::Sep(c) => {
                    check(c.left)?;
                    check(c.right)?;
                }
                HardConstraint::Pin { var, .. } => check(var)?,
            }
        }
        for t in &self.desired {
            check(t.var)?;
        }
        for s in &self.springs {
            check(s.a)?;
            check(s.b)?;
        }
        for c in &self.centers {
            check(c.parent)?;
            for &ch in &c.children {
                check(ch)?;
            }
        }
        Ok(())
    }

    /// Runs Bellman-Ford on the difference-constraint graph (nodes `0..var_count`, plus virtual
    /// anchor node `var_count` fixed at `0`). Returns a feasible integer potential vector of
    /// length `var_count + 1` shifted so `potential[anchor] == 0`, or the exact conflicting
    /// constraint indices on a positive-weight cycle.
    fn check_feasibility(&self) -> Result<Vec<i128>, SolveError> {
        let anchor = self.var_count;
        let nodes = anchor.saturating_add(1);

        // Build directed edges (from, to, weight, constraint_idx) for `x[from] + weight <= x[to]`.
        let mut edges: Vec<(usize, usize, i128, usize)> =
            Vec::with_capacity(self.hard.len().saturating_mul(2));
        for (idx, hc) in self.hard.iter().enumerate() {
            match *hc {
                HardConstraint::Sep(c) => {
                    let w = i128::from(c.min_gap);
                    edges.push((c.left.0, c.right.0, w, idx));
                    if c.exact {
                        edges.push((c.right.0, c.left.0, neg_i128(w), idx));
                    }
                }
                HardConstraint::Pin { var, value } => {
                    let w = i128::from(value);
                    edges.push((anchor, var.0, w, idx));
                    edges.push((var.0, anchor, neg_i128(w), idx));
                }
            }
        }

        let mut dist = vec![0i128; nodes];
        let mut pred_node: Vec<Option<usize>> = vec![None; nodes];
        let mut pred_edge: Vec<Option<usize>> = vec![None; nodes];

        for iter in 0..nodes {
            let mut last_updated: Option<usize> = None;
            for &(u, v, w, c_idx) in &edges {
                let du = dist.get(u).copied().unwrap_or(0);
                let dv = dist.get(v).copied().unwrap_or(0);
                let cand = add_i128(du, w);
                if cand > dv {
                    if let Some(slot) = dist.get_mut(v) {
                        *slot = cand;
                    }
                    if let Some(slot) = pred_node.get_mut(v) {
                        *slot = Some(u);
                    }
                    if let Some(slot) = pred_edge.get_mut(v) {
                        *slot = Some(c_idx);
                    }
                    last_updated = Some(v);
                }
            }
            if last_updated.is_none() {
                break;
            }
            if iter == nodes.saturating_sub(1)
                && let Some(start) = last_updated
            {
                return Err(SolveError::Infeasible(extract_cycle(
                    start, nodes, &pred_node, &pred_edge,
                )));
            }
        }

        // Shift so `dist[anchor] == 0`, preserving all differences `dist[v] - dist[u]`.
        let anchor_val = dist.get(anchor).copied().unwrap_or(0);
        for d in &mut dist {
            *d = sub_i128(*d, anchor_val);
        }
        Ok(dist)
    }

    /// Contracts exact equalities and pins into rigid super-variables `z[0..num_groups]`.
    fn reduce_equalities(&self, bf_potentials: &[i128]) -> ReducedSystem {
        let anchor = self.var_count;
        let nodes = anchor.saturating_add(1);

        // Undirected adjacency list of exact equalities and pins: `(neighbor, delta)` meaning
        // `x[neighbor] = x[node] + delta`.
        let mut eq_adj: Vec<Vec<(usize, i128)>> = vec![Vec::new(); nodes];
        for hc in &self.hard {
            match *hc {
                HardConstraint::Sep(c) if c.exact => {
                    let w = i128::from(c.min_gap);
                    if let Some(adj) = eq_adj.get_mut(c.left.0) {
                        adj.push((c.right.0, w));
                    }
                    if let Some(adj) = eq_adj.get_mut(c.right.0) {
                        adj.push((c.left.0, neg_i128(w)));
                    }
                }
                HardConstraint::Pin { var, value } => {
                    let w = i128::from(value);
                    if let Some(adj) = eq_adj.get_mut(anchor) {
                        adj.push((var.0, w));
                    }
                    if let Some(adj) = eq_adj.get_mut(var.0) {
                        adj.push((anchor, neg_i128(w)));
                    }
                }
                HardConstraint::Sep(_) => {}
            }
        }

        let mut node_group: Vec<Option<usize>> = vec![None; nodes];
        let mut node_off: Vec<i128> = vec![0; nodes];
        let mut num_groups: usize = 0;

        // First BFS from `anchor` so any pinned variables land in `pin_group = 0`.
        let mut queue = Vec::with_capacity(nodes);
        let pin_group = if !eq_adj.get(anchor).is_none_or(Vec::is_empty) {
            let gid = num_groups;
            num_groups = num_groups.saturating_add(1);
            assign_eq_component(
                anchor,
                gid,
                &eq_adj,
                &mut node_group,
                &mut node_off,
                &mut queue,
            );
            Some(gid)
        } else {
            None
        };

        // Remaining variables in deterministic index order.
        for v in 0..self.var_count {
            if node_group.get(v).copied().flatten().is_none() {
                let gid = num_groups;
                num_groups = num_groups.saturating_add(1);
                assign_eq_component(v, gid, &eq_adj, &mut node_group, &mut node_off, &mut queue);
            }
        }

        let mut var_group = Vec::with_capacity(self.var_count);
        let mut var_off = Vec::with_capacity(self.var_count);
        for v in 0..self.var_count {
            var_group.push(node_group.get(v).copied().flatten().unwrap_or(0));
            var_off.push(node_off.get(v).copied().unwrap_or(0));
        }

        // Initial feasible super-variable potentials from Bellman-Ford (guaranteed feasible!).
        let mut init_feasible = vec![0i128; num_groups];
        let mut seen_group = vec![false; num_groups];
        if let Some(pg) = pin_group {
            if let Some(slot) = init_feasible.get_mut(pg) {
                *slot = 0;
            }
            if let Some(slot) = seen_group.get_mut(pg) {
                *slot = true;
            }
        }
        for v in 0..self.var_count {
            let g = var_group.get(v).copied().unwrap_or(0);
            if !seen_group.get(g).copied().unwrap_or(true) {
                let pot = bf_potentials.get(v).copied().unwrap_or(0);
                let off = var_off.get(v).copied().unwrap_or(0);
                if let Some(slot) = init_feasible.get_mut(g) {
                    *slot = mul_i128(sub_i128(pot, off), FRAC_SCALE);
                }
                if let Some(slot) = seen_group.get_mut(g) {
                    *slot = true;
                }
            }
        }

        // Reduce separation inequalities and deduplicate parallel edges keeping the tightest gap.
        let mut best_ineqs: BTreeMap<(usize, usize), i128> = BTreeMap::new();
        for hc in &self.hard {
            if let HardConstraint::Sep(c) = *hc
                && !c.exact
            {
                let gl = var_group.get(c.left.0).copied().unwrap_or(0);
                let gr = var_group.get(c.right.0).copied().unwrap_or(0);
                if gl == gr {
                    continue;
                }
                let ol = var_off.get(c.left.0).copied().unwrap_or(0);
                let or = var_off.get(c.right.0).copied().unwrap_or(0);
                // x[l] + min_gap <= x[r]  <=>  z[gl] + (min_gap + ol - or) <= z[gr]
                let eff_gap = sub_i128(add_i128(i128::from(c.min_gap), ol), or);
                best_ineqs
                    .entry((gl, gr))
                    .and_modify(|g| {
                        if eff_gap > *g {
                            *g = eff_gap;
                        }
                    })
                    .or_insert(eff_gap);
            }
        }
        let ineqs: Vec<ReducedIneq> = best_ineqs
            .into_iter()
            .map(|((left, right), gap)| ReducedIneq { left, right, gap })
            .collect();

        // Reduce objective terms into super-variable linear residuals: `w * (sum a_k z_k + c)^2`.
        let mut desired_terms = Vec::with_capacity(self.desired.len());
        for t in &self.desired {
            let g = var_group.get(t.var.0).copied().unwrap_or(0);
            if Some(g) == pin_group {
                continue;
            }
            let off = var_off.get(t.var.0).copied().unwrap_or(0);
            // x[v] - desired = z[g] + (off - desired)
            desired_terms.push(ReducedDesired {
                group: g,
                target: sub_i128(i128::from(t.desired), off),
                weight: i128::from(t.weight),
            });
        }

        let mut spring_terms = Vec::with_capacity(self.springs.len());
        for s in &self.springs {
            let ga = var_group.get(s.a.0).copied().unwrap_or(0);
            let gb = var_group.get(s.b.0).copied().unwrap_or(0);
            if ga == gb {
                continue;
            }
            let oa = var_off.get(s.a.0).copied().unwrap_or(0);
            let ob = var_off.get(s.b.0).copied().unwrap_or(0);
            // x[a] + offset - x[b] = z[ga] - z[gb] + (oa + offset - ob)
            let constant = sub_i128(add_i128(oa, i128::from(s.offset)), ob);
            spring_terms.push(ReducedSpring {
                a: ga,
                b: gb,
                constant,
                weight: i128::from(s.weight),
            });
        }

        let mut center_terms = Vec::with_capacity(self.centers.len());
        for c in &self.centers {
            let k = i128::try_from(c.children.len()).unwrap_or(0);
            if k <= 0 {
                continue;
            }
            let mut coeffs: BTreeMap<usize, i128> = BTreeMap::new();
            let mut constant: i128 = 0;

            let gp = var_group.get(c.parent.0).copied().unwrap_or(0);
            let op = var_off.get(c.parent.0).copied().unwrap_or(0);
            constant = add_i128(constant, mul_i128(k, op));
            if Some(gp) != pin_group {
                let entry = coeffs.entry(gp).or_insert(0);
                *entry = add_i128(*entry, k);
            }

            for &ch in &c.children {
                let gc = var_group.get(ch.0).copied().unwrap_or(0);
                let oc = var_off.get(ch.0).copied().unwrap_or(0);
                constant = sub_i128(constant, oc);
                if Some(gc) != pin_group {
                    let entry = coeffs.entry(gc).or_insert(0);
                    *entry = sub_i128(*entry, 1);
                }
            }

            let terms: Vec<(usize, i128)> = coeffs
                .into_iter()
                .filter(|&(_, coeff)| coeff != 0)
                .collect();
            if !terms.is_empty() {
                center_terms.push(ReducedCenter {
                    terms,
                    constant,
                    weight: i128::from(c.weight),
                });
            }
        }

        ReducedSystem {
            num_groups,
            pin_group,
            var_group,
            var_off,
            init_feasible,
            ineqs,
            desired: desired_terms,
            springs: spring_terms,
            centers: center_terms,
        }
    }
}

fn extract_cycle(
    start: usize,
    nodes: usize,
    pred_node: &[Option<usize>],
    pred_edge: &[Option<usize>],
) -> Vec<usize> {
    // Walk back `nodes` steps to guarantee we are inside the positive-weight cycle.
    let mut cur = start;
    for _ in 0..nodes {
        if let Some(prev) = pred_node.get(cur).copied().flatten() {
            cur = prev;
        } else {
            break;
        }
    }
    let anchor = cur;
    let mut cycle = Vec::new();
    for _ in 0..=nodes {
        if let Some(edge_idx) = pred_edge.get(cur).copied().flatten() {
            cycle.push(edge_idx);
        }
        cur = match pred_node.get(cur).copied().flatten() {
            Some(prev) => prev,
            None => break,
        };
        if cur == anchor {
            break;
        }
    }
    // Reverse to forward cycle order, deduplicate consecutive/repeated constraint indices, and
    // rotate so the smallest constraint index comes first (canonical deterministic ordering).
    cycle.reverse();
    let mut dedup = Vec::with_capacity(cycle.len());
    for idx in cycle {
        if !dedup.contains(&idx) {
            dedup.push(idx);
        }
    }
    if let Some((min_pos, _)) = dedup.iter().enumerate().min_by_key(|&(_, &v)| v) {
        dedup.rotate_left(min_pos);
    }
    dedup
}

fn assign_eq_component(
    root: usize,
    gid: usize,
    eq_adj: &[Vec<(usize, i128)>],
    node_group: &mut [Option<usize>],
    node_off: &mut [i128],
    queue: &mut Vec<usize>,
) {
    queue.clear();
    if let Some(slot) = node_group.get_mut(root) {
        *slot = Some(gid);
    }
    if let Some(slot) = node_off.get_mut(root) {
        *slot = 0;
    }
    queue.push(root);
    let mut head = 0;
    while head < queue.len() {
        let u = queue.get(head).copied().unwrap_or(0);
        head = head.saturating_add(1);
        let u_off = node_off.get(u).copied().unwrap_or(0);
        if let Some(neighbors) = eq_adj.get(u) {
            for &(v, delta) in neighbors {
                if node_group.get(v).copied().flatten().is_none() {
                    if let Some(slot) = node_group.get_mut(v) {
                        *slot = Some(gid);
                    }
                    if let Some(slot) = node_off.get_mut(v) {
                        *slot = add_i128(u_off, delta);
                    }
                    queue.push(v);
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct ReducedIneq {
    left: usize,
    right: usize,
    gap: i128,
}

#[derive(Clone, Copy, Debug)]
struct ReducedDesired {
    group: usize,
    target: i128,
    weight: i128,
}

#[derive(Clone, Copy, Debug)]
struct ReducedSpring {
    a: usize,
    b: usize,
    constant: i128,
    weight: i128,
}

#[derive(Clone, Debug)]
struct ReducedCenter {
    terms: Vec<(usize, i128)>,
    constant: i128,
    weight: i128,
}

struct ReducedSystem {
    num_groups: usize,
    pin_group: Option<usize>,
    var_group: Vec<usize>,
    var_off: Vec<i128>,
    init_feasible: Vec<i128>,
    ineqs: Vec<ReducedIneq>,
    desired: Vec<ReducedDesired>,
    springs: Vec<ReducedSpring>,
    centers: Vec<ReducedCenter>,
}

/// Spanning-forest block decomposition for the current active inequality set.
struct Forest {
    num_free_blocks: usize,
    /// `None` for the pinned block, `Some(block_id)` for free blocks.
    block_of: Vec<Option<usize>>,
    /// Exact integer offset of each super-variable relative to its block root.
    block_off: Vec<i128>,
    /// Parent pointer in the spanning tree: `(parent_node, ineq_idx, parent_to_child)`.
    parent: Vec<Option<(usize, usize, bool)>>,
    /// Depth of each node in its spanning tree (used for LCA path finding).
    depth: Vec<usize>,
    /// BFS discovery order across all blocks (reverse is valid bottom-up post-order).
    order: Vec<usize>,
}

impl ReducedSystem {
    /// Solves the reduced inequality-constrained convex QP using:
    /// 1. Fast unconstrained check (0 merges when already feasible).
    /// 2. Dwyer block-merging warm start (reaches feasibility near the optimum rapidly).
    /// 3. Primal active-set QP with exact blocking step length (monotone objective decrease,
    ///    zero active-set cycles, exact KKT global optimality).
    fn solve_qp(&self) -> Vec<i128> {
        let m = self.ineqs.len();
        let mut active = vec![false; m];

        // Phase 0: Try unconstrained optimum first.
        let forest0 = self.build_forest(&active);
        let z0 = self.solve_blocks(&forest0);
        if self.most_violated(&z0).is_none() {
            return z0;
        }

        // Phase 1: Dwyer active-set block-merging warm start to find a feasible active forest.
        // In each round, greedily batch all violated inter-block constraints that keep the active
        // set acyclic (spanning forest), falling back to a single same-block pivot when all
        // remaining violations are intra-block.
        let warm_limit = m.saturating_mul(4).saturating_add(16);
        let mut z_cur = z0;
        let mut forest = forest0;
        let mut feasible = false;
        let mut seen_phase1: std::collections::BTreeSet<Vec<bool>> =
            std::collections::BTreeSet::new();
        for _ in 0..warm_limit {
            if !seen_phase1.insert(active.clone()) {
                break;
            }
            let mut violated: Vec<(usize, i128)> = Vec::new();
            for (idx, ineq) in self.ineqs.iter().enumerate() {
                let zl = z_cur.get(ineq.left).copied().unwrap_or(0);
                let zr = z_cur.get(ineq.right).copied().unwrap_or(0);
                let viol = sub_i128(add_i128(zl, mul_i128(ineq.gap, FRAC_SCALE)), zr);
                if viol > 0 {
                    violated.push((idx, viol));
                }
            }
            if violated.is_empty() {
                feasible = true;
                break;
            }
            // Descending violation, deterministic tie-break by constraint index.
            violated.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

            // Union-Find over current blocks (block `num_free_blocks` represents the pinned block).
            let pin_slot = forest.num_free_blocks;
            let mut uf: Vec<usize> = (0..=pin_slot).collect();
            let mut merged_any = false;
            for &(c_idx, _) in &violated {
                let Some(&ineq) = self.ineqs.get(c_idx) else {
                    continue;
                };
                let bl = forest
                    .block_of
                    .get(ineq.left)
                    .copied()
                    .flatten()
                    .unwrap_or(pin_slot);
                let br = forest
                    .block_of
                    .get(ineq.right)
                    .copied()
                    .flatten()
                    .unwrap_or(pin_slot);
                let rl = uf_find(&mut uf, bl);
                let rr = uf_find(&mut uf, br);
                if rl != rr {
                    if let Some(slot) = uf.get_mut(rl) {
                        *slot = rr;
                    }
                    if let Some(slot) = active.get_mut(c_idx) {
                        *slot = true;
                    }
                    merged_any = true;
                }
            }

            if !merged_any {
                // Every remaining violation is intra-block: pivot the most violated one by
                // dropping the forward tree edge with smallest Lagrange multiplier.
                let Some(&(c_idx, _)) = violated.first() else {
                    break;
                };
                let Some(&ineq) = self.ineqs.get(c_idx) else {
                    break;
                };
                let lambdas = self.compute_multipliers(&forest, &z_cur);
                let forward = tree_forward_edges(&forest, ineq.left, ineq.right);
                let best_drop = forward
                    .into_iter()
                    .min_by_key(|&e_idx| (lambdas.get(e_idx).copied().unwrap_or(0), e_idx));
                if let Some(drop_idx) = best_drop {
                    if let Some(slot) = active.get_mut(drop_idx) {
                        *slot = false;
                    }
                    if let Some(slot) = active.get_mut(c_idx) {
                        *slot = true;
                    }
                } else {
                    break;
                }
            }

            forest = self.build_forest(&active);
            z_cur = self.solve_blocks(&forest);
        }

        if !feasible {
            // Guaranteed feasible fallback from Bellman-Ford potentials with empty active set.
            active.fill(false);
            forest = self.build_forest(&active);
            z_cur = self.init_feasible.clone();
        }

        // Phase 2: Exact Primal Active-Set QP starting from feasible `z_cur` tightly on `active`.
        let max_iters = self
            .num_groups
            .saturating_add(m)
            .saturating_add(1)
            .saturating_mul(32);
        let mut last_split: Option<usize> = None;
        let mut seen_phase2: std::collections::BTreeSet<Vec<bool>> =
            std::collections::BTreeSet::new();

        for _ in 0..max_iters {
            if !seen_phase2.insert(active.clone()) {
                break;
            }
            let z_star = self.solve_blocks(&forest);

            // Check if `z_star` is feasible for all inequalities; otherwise find exact blocking
            // constraint along `z(alpha) = z_cur + alpha * (z_star - z_cur)`.
            if let Some((block_idx, alpha_num, alpha_den)) =
                self.find_blocking_step(&z_cur, &z_star, &forest)
            {
                // Move to blocking boundary: `z_cur += (alpha_num / alpha_den) * (z_star - z_cur)`.
                if alpha_num > 0 {
                    for u in 0..self.num_groups {
                        let zu = z_cur.get(u).copied().unwrap_or(0);
                        let zs = z_star.get(u).copied().unwrap_or(0);
                        let step = mul_div_i128(sub_i128(zs, zu), alpha_num, alpha_den);
                        if let Some(slot) = z_cur.get_mut(u) {
                            *slot = add_i128(zu, step);
                        }
                    }
                    last_split = None;
                }
                if let Some(slot) = active.get_mut(block_idx) {
                    *slot = true;
                }
                forest = self.build_forest(&active);
                // Re-snap block offsets so active edges remain exact to the bit.
                self.resnap_to_forest(&forest, &mut z_cur);
                continue;
            }

            // `z_star` is primal feasible! Move directly to `z_star` and test dual feasibility.
            z_cur = z_star;
            let lambdas = self.compute_multipliers(&forest, &z_cur);

            // Find most negative Lagrange multiplier among active inequalities.
            let mut best_split: Option<(usize, i128)> = None;
            for (idx, &is_act) in active.iter().enumerate() {
                if !is_act {
                    continue;
                }
                let lam = lambdas.get(idx).copied().unwrap_or(0);
                if lam < neg_i128(DUAL_TOL) && Some(idx) != last_split {
                    let take = match best_split {
                        None => true,
                        Some((best_idx, best_lam)) => {
                            lam < best_lam || (lam == best_lam && idx < best_idx)
                        }
                    };
                    if take {
                        best_split = Some((idx, lam));
                    }
                }
            }

            if let Some((drop_idx, _)) = best_split {
                if let Some(slot) = active.get_mut(drop_idx) {
                    *slot = false;
                }
                last_split = Some(drop_idx);
                forest = self.build_forest(&active);
            } else {
                // KKT optimal!
                break;
            }
        }

        z_cur
    }

    /// Builds the spanning forest block decomposition for `active`.
    fn build_forest(&self, active: &[bool]) -> Forest {
        let n = self.num_groups;
        let mut adj: Vec<Vec<(usize, usize, i128, bool)>> = vec![Vec::new(); n];
        for (idx, (&is_act, ineq)) in active.iter().zip(self.ineqs.iter()).enumerate() {
            if is_act {
                // `z[left] + gap == z[right]`
                if let Some(list) = adj.get_mut(ineq.left) {
                    list.push((ineq.right, idx, ineq.gap, true));
                }
                if let Some(list) = adj.get_mut(ineq.right) {
                    list.push((ineq.left, idx, neg_i128(ineq.gap), false));
                }
            }
        }

        let mut visited = vec![false; n];
        let mut forest = Forest {
            num_free_blocks: 0,
            block_of: vec![None; n],
            block_off: vec![0i128; n],
            parent: vec![None; n],
            depth: vec![0usize; n],
            order: Vec::with_capacity(n),
        };

        // Pinned block first (if any).
        if let Some(pg) = self.pin_group {
            forest.explore_block(pg, None, &adj, &mut visited);
        }

        // Free blocks in deterministic node order.
        for u in 0..n {
            if !visited.get(u).copied().unwrap_or(true) {
                let bid = forest.num_free_blocks;
                forest.num_free_blocks = forest.num_free_blocks.saturating_add(1);
                forest.explore_block(u, Some(bid), &adj, &mut visited);
            }
        }

        forest
    }

    /// Assembles the reduced quadratic objective over the free blocks of `forest` and solves
    /// `H * y = rhs` in exact fixed-point `i128` arithmetic.
    fn solve_blocks(&self, forest: &Forest) -> Vec<i128> {
        let m = forest.num_free_blocks;
        if m == 0 {
            return forest
                .block_off
                .iter()
                .map(|&off| mul_i128(off, FRAC_SCALE))
                .collect();
        }

        let mut h_mat = vec![0i128; m.saturating_mul(m)];
        let mut rhs = vec![0i128; m];
        let mut anchored = vec![false; m];

        // 1. Desired position terms: w * (y[b] - (target - block_off[g]))^2.
        for t in &self.desired {
            if let Some(b) = forest.block_of.get(t.group).copied().flatten() {
                let off = forest.block_off.get(t.group).copied().unwrap_or(0);
                let eff_target = sub_i128(t.target, off);
                add_mat(&mut h_mat, m, b, b, t.weight);
                if let Some(slot) = rhs.get_mut(b) {
                    *slot = add_i128(*slot, mul_i128(t.weight, eff_target));
                }
                if let Some(slot) = anchored.get_mut(b) {
                    *slot = true;
                }
            }
        }

        // 2. Pairwise springs: w * (z[a] - z[b] + constant)^2.
        for s in &self.springs {
            let ba = forest.block_of.get(s.a).copied().flatten();
            let bb = forest.block_of.get(s.b).copied().flatten();
            let oa = forest.block_off.get(s.a).copied().unwrap_or(0);
            let ob = forest.block_off.get(s.b).copied().unwrap_or(0);
            // Residual: y[ba] - y[bb] + c, where y[pinned] = 0.
            let c = sub_i128(add_i128(s.constant, oa), ob);
            match (ba, bb) {
                (Some(ia), Some(ib)) if ia == ib => {}
                (Some(ia), Some(ib)) => {
                    add_mat(&mut h_mat, m, ia, ia, s.weight);
                    add_mat(&mut h_mat, m, ib, ib, s.weight);
                    add_mat(&mut h_mat, m, ia, ib, neg_i128(s.weight));
                    add_mat(&mut h_mat, m, ib, ia, neg_i128(s.weight));
                    let wc = mul_i128(s.weight, c);
                    if let Some(slot) = rhs.get_mut(ia) {
                        *slot = sub_i128(*slot, wc);
                    }
                    if let Some(slot) = rhs.get_mut(ib) {
                        *slot = add_i128(*slot, wc);
                    }
                }
                (Some(ia), None) => {
                    add_mat(&mut h_mat, m, ia, ia, s.weight);
                    if let Some(slot) = rhs.get_mut(ia) {
                        *slot = sub_i128(*slot, mul_i128(s.weight, c));
                    }
                    if let Some(slot) = anchored.get_mut(ia) {
                        *slot = true;
                    }
                }
                (None, Some(ib)) => {
                    add_mat(&mut h_mat, m, ib, ib, s.weight);
                    if let Some(slot) = rhs.get_mut(ib) {
                        *slot = add_i128(*slot, mul_i128(s.weight, c));
                    }
                    if let Some(slot) = anchored.get_mut(ib) {
                        *slot = true;
                    }
                }
                (None, None) => {}
            }
        }

        // 3. Multi-variable centering springs: w * (sum_b beta_b * y[b] + c)^2.
        let mut block_coeffs: BTreeMap<usize, i128> = BTreeMap::new();
        for c_term in &self.centers {
            block_coeffs.clear();
            let mut c_val = c_term.constant;
            let mut touches_pin = false;
            for &(g, alpha) in &c_term.terms {
                let off = forest.block_off.get(g).copied().unwrap_or(0);
                c_val = add_i128(c_val, mul_i128(alpha, off));
                if let Some(b) = forest.block_of.get(g).copied().flatten() {
                    let entry = block_coeffs.entry(b).or_insert(0);
                    *entry = add_i128(*entry, alpha);
                } else {
                    touches_pin = true;
                }
            }
            let active_terms: Vec<(usize, i128)> = block_coeffs
                .iter()
                .filter(|&(_, &beta)| beta != 0)
                .map(|(&b, &beta)| (b, beta))
                .collect();
            if active_terms.is_empty() {
                continue;
            }
            for &(bi, ai) in &active_terms {
                if touches_pin && let Some(slot) = anchored.get_mut(bi) {
                    *slot = true;
                }
                let w_ai = mul_i128(c_term.weight, ai);
                if let Some(slot) = rhs.get_mut(bi) {
                    *slot = sub_i128(*slot, mul_i128(w_ai, c_val));
                }
                for &(bj, aj) in &active_terms {
                    add_mat(&mut h_mat, m, bi, bj, mul_i128(w_ai, aj));
                }
            }
        }

        // Scale RHS to Q16 and solve `H * y = rhs_q16` via exact fixed-point `LDL^T`.
        let rhs_q16: Vec<i128> = rhs.iter().map(|&v| mul_i128(v, FRAC_SCALE)).collect();
        let y_q16 = solve_psd_system(m, &h_mat, &rhs_q16, &anchored);

        // Expand block positions to super-variables.
        let mut z = Vec::with_capacity(self.num_groups);
        for u in 0..self.num_groups {
            let off_q16 = mul_i128(forest.block_off.get(u).copied().unwrap_or(0), FRAC_SCALE);
            let base = match forest.block_of.get(u).copied().flatten() {
                Some(b) => y_q16.get(b).copied().unwrap_or(0),
                None => 0,
            };
            z.push(add_i128(base, off_q16));
        }
        z
    }

    /// Returns the index of the most-violated inequality constraint at `z`, or `None` if feasible.
    fn most_violated(&self, z: &[i128]) -> Option<usize> {
        let mut best: Option<(usize, i128)> = None;
        for (idx, ineq) in self.ineqs.iter().enumerate() {
            let zl = z.get(ineq.left).copied().unwrap_or(0);
            let zr = z.get(ineq.right).copied().unwrap_or(0);
            let viol = sub_i128(add_i128(zl, mul_i128(ineq.gap, FRAC_SCALE)), zr);
            if viol > 0 {
                let take = match best {
                    None => true,
                    Some((_, best_viol)) => viol > best_viol,
                };
                if take {
                    best = Some((idx, viol));
                }
            }
        }
        best.map(|(idx, _)| idx)
    }

    /// Finds the first blocking inequality along the segment `z_cur + alpha * (z_star - z_cur)`
    /// for `alpha in [0, 1)`. Returns `(ineq_idx, alpha_num, alpha_den)` if any inequality blocks.
    fn find_blocking_step(
        &self,
        z_cur: &[i128],
        z_star: &[i128],
        forest: &Forest,
    ) -> Option<(usize, i128, i128)> {
        let mut best: Option<(usize, i128, i128)> = None;
        for (idx, ineq) in self.ineqs.iter().enumerate() {
            let bl = forest.block_of.get(ineq.left).copied().flatten();
            let br = forest.block_of.get(ineq.right).copied().flatten();
            let l_pinned = forest.block_of.get(ineq.left).is_some_and(Option::is_none);
            let r_pinned = forest.block_of.get(ineq.right).is_some_and(Option::is_none);
            if (l_pinned && r_pinned) || (bl.is_some() && bl == br) {
                continue;
            }

            let zl_cur = z_cur.get(ineq.left).copied().unwrap_or(0);
            let zr_cur = z_cur.get(ineq.right).copied().unwrap_or(0);
            let zl_star = z_star.get(ineq.left).copied().unwrap_or(0);
            let zr_star = z_star.get(ineq.right).copied().unwrap_or(0);
            let gap_q16 = mul_i128(ineq.gap, FRAC_SCALE);

            // Only blocking if `z_star` strictly violates the constraint.
            if add_i128(zl_star, gap_q16) <= zr_star {
                continue;
            }
            let dl = sub_i128(zl_star, zl_cur);
            let dr = sub_i128(zr_star, zr_cur);
            let den = sub_i128(dl, dr);
            if den <= 0 {
                continue;
            }
            let slack = sub_i128(zr_cur, add_i128(zl_cur, gap_q16)).max(0);
            if slack >= den {
                continue;
            }
            let take = match best {
                None => true,
                Some((best_idx, best_num, best_den)) => {
                    match cmp_ratio_nonneg(slack, den, best_num, best_den) {
                        std::cmp::Ordering::Less => true,
                        std::cmp::Ordering::Equal => idx < best_idx,
                        std::cmp::Ordering::Greater => false,
                    }
                }
            };
            if take {
                best = Some((idx, slack, den));
            }
        }
        best
    }

    /// Re-snaps `z` onto exact block offsets after merging a newly tight blocking constraint.
    fn resnap_to_forest(&self, forest: &Forest, z: &mut [i128]) {
        let mut root_pos: Vec<Option<i128>> = vec![None; forest.num_free_blocks];
        for &u in &forest.order {
            let off_q16 = mul_i128(forest.block_off.get(u).copied().unwrap_or(0), FRAC_SCALE);
            match forest.block_of.get(u).copied().flatten() {
                None => {
                    if let Some(slot) = z.get_mut(u) {
                        *slot = off_q16;
                    }
                }
                Some(bid) => {
                    let base = match root_pos.get(bid).copied().flatten() {
                        Some(p) => p,
                        None => {
                            let p = sub_i128(z.get(u).copied().unwrap_or(0), off_q16);
                            if let Some(slot) = root_pos.get_mut(bid) {
                                *slot = Some(p);
                            }
                            p
                        }
                    };
                    if let Some(slot) = z.get_mut(u) {
                        *slot = add_i128(base, off_q16);
                    }
                }
            }
        }
    }

    /// Computes exact Lagrange multipliers for every active inequality in `forest` at `z`, using
    /// the full coupled gradient `g = 1/2 * grad F(z)`.
    fn compute_multipliers(&self, forest: &Forest, z: &[i128]) -> Vec<i128> {
        let mut grad = vec![0i128; self.num_groups];

        for t in &self.desired {
            let zu = z.get(t.group).copied().unwrap_or(0);
            let target_q16 = mul_i128(t.target, FRAC_SCALE);
            let delta = mul_i128(t.weight, sub_i128(zu, target_q16));
            if let Some(slot) = grad.get_mut(t.group) {
                *slot = add_i128(*slot, delta);
            }
        }

        for s in &self.springs {
            let za = z.get(s.a).copied().unwrap_or(0);
            let zb = z.get(s.b).copied().unwrap_or(0);
            let resid = add_i128(sub_i128(za, zb), mul_i128(s.constant, FRAC_SCALE));
            let force = mul_i128(s.weight, resid);
            if let Some(slot) = grad.get_mut(s.a) {
                *slot = add_i128(*slot, force);
            }
            if let Some(slot) = grad.get_mut(s.b) {
                *slot = sub_i128(*slot, force);
            }
        }

        for c in &self.centers {
            let mut resid = mul_i128(c.constant, FRAC_SCALE);
            for &(g, alpha) in &c.terms {
                let zg = z.get(g).copied().unwrap_or(0);
                resid = add_i128(resid, mul_i128(alpha, zg));
            }
            let w_resid = mul_i128(c.weight, resid);
            for &(g, alpha) in &c.terms {
                let delta = mul_i128(alpha, w_resid);
                if let Some(slot) = grad.get_mut(g) {
                    *slot = add_i128(*slot, delta);
                }
            }
        }

        let mut lambdas = vec![0i128; self.ineqs.len()];
        let mut subtree = grad;
        for &u in forest.order.iter().rev() {
            if let Some((parent_node, ineq_idx, parent_to_child)) =
                forest.parent.get(u).copied().flatten()
            {
                let s = subtree.get(u).copied().unwrap_or(0);
                if let Some(slot) = lambdas.get_mut(ineq_idx) {
                    *slot = if parent_to_child { s } else { neg_i128(s) };
                }
                if let Some(slot) = subtree.get_mut(parent_node) {
                    *slot = add_i128(*slot, s);
                }
            }
        }
        lambdas
    }
}

impl Forest {
    fn explore_block(
        &mut self,
        root: usize,
        bid: Option<usize>,
        adj: &[Vec<(usize, usize, i128, bool)>],
        visited: &mut [bool],
    ) {
        if let Some(slot) = visited.get_mut(root) {
            *slot = true;
        }
        if let Some(slot) = self.block_of.get_mut(root) {
            *slot = bid;
        }
        if let Some(slot) = self.block_off.get_mut(root) {
            *slot = 0;
        }
        let start = self.order.len();
        self.order.push(root);
        let mut head = start;
        while head < self.order.len() {
            let u = self.order.get(head).copied().unwrap_or(0);
            head = head.saturating_add(1);
            let u_off = self.block_off.get(u).copied().unwrap_or(0);
            let u_depth = self.depth.get(u).copied().unwrap_or(0);
            if let Some(neighbors) = adj.get(u) {
                for &(v, ineq_idx, delta, parent_to_child) in neighbors {
                    if !visited.get(v).copied().unwrap_or(true) {
                        if let Some(slot) = visited.get_mut(v) {
                            *slot = true;
                        }
                        if let Some(slot) = self.block_of.get_mut(v) {
                            *slot = bid;
                        }
                        if let Some(slot) = self.block_off.get_mut(v) {
                            *slot = add_i128(u_off, delta);
                        }
                        if let Some(slot) = self.parent.get_mut(v) {
                            *slot = Some((u, ineq_idx, parent_to_child));
                        }
                        if let Some(slot) = self.depth.get_mut(v) {
                            *slot = u_depth.saturating_add(1);
                        }
                        self.order.push(v);
                    }
                }
            }
        }
    }
}

fn uf_find(parent: &mut [usize], mut x: usize) -> usize {
    while let Some(&p) = parent.get(x) {
        if p == x {
            break;
        }
        if let Some(&gp) = parent.get(p)
            && let Some(slot) = parent.get_mut(x)
        {
            *slot = gp;
        }
        x = p;
    }
    x
}

/// Returns all forward-oriented active edges along the unique tree path from `from` to `to`.
fn tree_forward_edges(forest: &Forest, from: usize, to: usize) -> Vec<usize> {
    let mut u = from;
    let mut v = to;
    let mut forward = Vec::new();

    while forest.depth.get(u).copied().unwrap_or(0) > forest.depth.get(v).copied().unwrap_or(0) {
        if let Some((p, ineq_idx, parent_to_child)) = forest.parent.get(u).copied().flatten() {
            // Walking UP from `u` to `p`: forward along `from -> to` means `u -> p`, which is
            // `!parent_to_child`.
            if !parent_to_child {
                forward.push(ineq_idx);
            }
            u = p;
        } else {
            break;
        }
    }
    while forest.depth.get(v).copied().unwrap_or(0) > forest.depth.get(u).copied().unwrap_or(0) {
        if let Some((p, ineq_idx, parent_to_child)) = forest.parent.get(v).copied().flatten() {
            // Walking DOWN from `p` to `v`: forward along `from -> to` means `p -> v`, which is
            // `parent_to_child`.
            if parent_to_child {
                forward.push(ineq_idx);
            }
            v = p;
        } else {
            break;
        }
    }
    while u != v {
        if let Some((pu, idx_u, p2c_u)) = forest.parent.get(u).copied().flatten() {
            if !p2c_u {
                forward.push(idx_u);
            }
            u = pu;
        } else {
            break;
        }
        if let Some((pv, idx_v, p2c_v)) = forest.parent.get(v).copied().flatten() {
            if p2c_v {
                forward.push(idx_v);
            }
            v = pv;
        } else {
            break;
        }
    }
    forward
}

/// Solves a symmetric positive semidefinite linear system `A * y = b` in exact fixed-point `i128`
/// using `LDL^T` factorization + 2 steps of iterative refinement, fixing one gauge node per
/// unanchored connected component so floating components have a deterministic unique solution.
fn solve_psd_system(m: usize, a_mat: &[i128], b_vec: &[i128], anchored: &[bool]) -> Vec<i128> {
    if m == 0 {
        return Vec::new();
    }

    // Fast path: check if `A` is purely diagonal (separable quadratic objective — O(m)!).
    let mut is_diagonal = true;
    'diag: for i in 0..m {
        let row = i.saturating_mul(m);
        for j in 0..m {
            if i != j && a_mat.get(row.saturating_add(j)).copied().unwrap_or(0) != 0 {
                is_diagonal = false;
                break 'diag;
            }
        }
    }
    if is_diagonal {
        let mut y = vec![0i128; m];
        for i in 0..m {
            let diag = a_mat
                .get(i.saturating_mul(m).saturating_add(i))
                .copied()
                .unwrap_or(0);
            if diag > 0 {
                let bi = b_vec.get(i).copied().unwrap_or(0);
                if let Some(slot) = y.get_mut(i) {
                    *slot = round_div_i128(bi, diag);
                }
            }
        }
        return y;
    }

    // Gauge-fix one representative in each floating (unanchored) connected component.
    let mut fixed = vec![false; m];
    let mut visited = vec![false; m];
    let mut queue = Vec::with_capacity(m);
    for start in 0..m {
        if visited.get(start).copied().unwrap_or(true) {
            continue;
        }
        queue.clear();
        queue.push(start);
        if let Some(slot) = visited.get_mut(start) {
            *slot = true;
        }
        let mut comp_anchored = anchored.get(start).copied().unwrap_or(false);
        let mut head = 0;
        while head < queue.len() {
            let u = queue.get(head).copied().unwrap_or(0);
            head = head.saturating_add(1);
            let row = u.saturating_mul(m);
            for v in 0..m {
                if !visited.get(v).copied().unwrap_or(true)
                    && a_mat.get(row.saturating_add(v)).copied().unwrap_or(0) != 0
                {
                    if let Some(slot) = visited.get_mut(v) {
                        *slot = true;
                    }
                    if anchored.get(v).copied().unwrap_or(false) {
                        comp_anchored = true;
                    }
                    queue.push(v);
                }
            }
        }
        if !comp_anchored && let Some(slot) = fixed.get_mut(start) {
            *slot = true;
        }
    }

    // Build reduced index list of active (non-gauge-fixed) unknowns.
    let active_idx: Vec<usize> = (0..m)
        .filter(|&i| !fixed.get(i).copied().unwrap_or(false))
        .collect();
    let k = active_idx.len();
    if k == 0 {
        return vec![0i128; m];
    }

    // `L` (lower unit triangular, off-diagonals scaled by `FACTOR_SCALE`) and `D` (scaled by
    // `FACTOR_SCALE`).
    let mut l_mat = vec![0i128; k.saturating_mul(k)];
    let mut d_vec = vec![0i128; k];

    for j in 0..k {
        let gj = active_idx.get(j).copied().unwrap_or(0);
        let a_jj = a_mat
            .get(gj.saturating_mul(m).saturating_add(gj))
            .copied()
            .unwrap_or(0);
        let a_jj_s = mul_i128(a_jj, FACTOR_SCALE);
        let mut sum_d = 0i128;
        let row_j = j.saturating_mul(k);
        for p in 0..j {
            let l_jp = l_mat.get(row_j.saturating_add(p)).copied().unwrap_or(0);
            if l_jp != 0 {
                let dp = d_vec.get(p).copied().unwrap_or(0);
                let l_jp_dp = mul_div_i128(l_jp, dp, FACTOR_SCALE);
                let term = mul_div_i128(l_jp, l_jp_dp, FACTOR_SCALE);
                sum_d = add_i128(sum_d, term);
            }
        }
        let dj = sub_i128(a_jj_s, sum_d);
        let tol = (a_jj_s >> 24).max(1);
        if dj <= tol {
            // Rank-deficient pivot: leave `d_vec[j] = 0` and column `L[i, j] = 0`.
            continue;
        }
        if let Some(slot) = d_vec.get_mut(j) {
            *slot = dj;
        }

        for i in j.saturating_add(1)..k {
            let gi = active_idx.get(i).copied().unwrap_or(0);
            let a_ij = a_mat
                .get(gi.saturating_mul(m).saturating_add(gj))
                .copied()
                .unwrap_or(0);
            let mut sum_l = 0i128;
            let row_i = i.saturating_mul(k);
            for p in 0..j {
                let l_ip = l_mat.get(row_i.saturating_add(p)).copied().unwrap_or(0);
                if l_ip == 0 {
                    continue;
                }
                let l_jp = l_mat.get(row_j.saturating_add(p)).copied().unwrap_or(0);
                if l_jp == 0 {
                    continue;
                }
                let dp = d_vec.get(p).copied().unwrap_or(0);
                let l_jp_dp = mul_div_i128(l_jp, dp, FACTOR_SCALE);
                let term = mul_div_i128(l_ip, l_jp_dp, FACTOR_SCALE);
                sum_l = add_i128(sum_l, term);
            }
            let num = sub_i128(mul_i128(a_ij, FACTOR_SCALE), sum_l);
            let l_ij = mul_div_i128(num, FACTOR_SCALE, dj);
            if let Some(slot) = l_mat.get_mut(row_i.saturating_add(j)) {
                *slot = l_ij;
            }
        }
    }

    let b_red: Vec<i128> = active_idx
        .iter()
        .map(|&gi| b_vec.get(gi).copied().unwrap_or(0))
        .collect();
    let mut x_red = ldlt_backsolve(k, &l_mat, &d_vec, &b_red);

    // Two steps of iterative refinement against exact integer `A` eliminate fixed-point drift.
    let mut resid = vec![0i128; k];
    for _ in 0..2 {
        let mut max_abs = 0i128;
        for i in 0..k {
            let gi = active_idx.get(i).copied().unwrap_or(0);
            let row = gi.saturating_mul(m);
            let mut ax = 0i128;
            for j in 0..k {
                let gj = active_idx.get(j).copied().unwrap_or(0);
                let a_ij = a_mat.get(row.saturating_add(gj)).copied().unwrap_or(0);
                if a_ij != 0 {
                    let xj = x_red.get(j).copied().unwrap_or(0);
                    ax = add_i128(ax, mul_i128(a_ij, xj));
                }
            }
            let r = sub_i128(b_red.get(i).copied().unwrap_or(0), ax);
            if let Some(slot) = resid.get_mut(i) {
                *slot = r;
            }
            let abs_r = r.unsigned_abs();
            if i128::try_from(abs_r).unwrap_or(i128::MAX) > max_abs {
                max_abs = i128::try_from(abs_r).unwrap_or(i128::MAX);
            }
        }
        if max_abs == 0 {
            break;
        }
        let delta = ldlt_backsolve(k, &l_mat, &d_vec, &resid);
        let mut changed = false;
        for i in 0..k {
            let d = delta.get(i).copied().unwrap_or(0);
            if d != 0 {
                changed = true;
                if let Some(slot) = x_red.get_mut(i) {
                    *slot = add_i128(*slot, d);
                }
            }
        }
        if !changed {
            break;
        }
    }

    let mut y = vec![0i128; m];
    for (i, &gi) in active_idx.iter().enumerate() {
        if let Some(slot) = y.get_mut(gi) {
            *slot = x_red.get(i).copied().unwrap_or(0);
        }
    }
    y
}

fn ldlt_backsolve(k: usize, l_mat: &[i128], d_vec: &[i128], rhs: &[i128]) -> Vec<i128> {
    // Forward solve: L * u = rhs.
    let mut u = rhs.to_vec();
    for i in 0..k {
        let mut sum = u.get(i).copied().unwrap_or(0);
        let row_i = i.saturating_mul(k);
        for p in 0..i {
            let l_ip = l_mat.get(row_i.saturating_add(p)).copied().unwrap_or(0);
            if l_ip != 0 {
                let up = u.get(p).copied().unwrap_or(0);
                sum = sub_i128(sum, mul_div_i128(l_ip, up, FACTOR_SCALE));
            }
        }
        if let Some(slot) = u.get_mut(i) {
            *slot = sum;
        }
    }

    // Diagonal solve: D * v = u (remember D is scaled by `FACTOR_SCALE`).
    let mut v = vec![0i128; k];
    for i in 0..k {
        let di = d_vec.get(i).copied().unwrap_or(0);
        if di > 0 {
            let ui = u.get(i).copied().unwrap_or(0);
            if let Some(slot) = v.get_mut(i) {
                *slot = mul_div_i128(ui, FACTOR_SCALE, di);
            }
        }
    }

    // Backward solve: L^T * x = v.
    let mut x = v;
    for i in (0..k).rev() {
        let mut sum = x.get(i).copied().unwrap_or(0);
        for p in i.saturating_add(1)..k {
            let l_pi = l_mat
                .get(p.saturating_mul(k).saturating_add(i))
                .copied()
                .unwrap_or(0);
            if l_pi != 0 {
                let xp = x.get(p).copied().unwrap_or(0);
                sum = sub_i128(sum, mul_div_i128(l_pi, xp, FACTOR_SCALE));
            }
        }
        if let Some(slot) = x.get_mut(i) {
            *slot = sum;
        }
    }
    x
}

fn add_mat(mat: &mut [i128], m: usize, row: usize, col: usize, delta: i128) {
    if let Some(slot) = mat.get_mut(row.saturating_mul(m).saturating_add(col)) {
        *slot = add_i128(*slot, delta);
    }
}

fn add_i128(a: i128, b: i128) -> i128 {
    a.saturating_add(b)
}

fn sub_i128(a: i128, b: i128) -> i128 {
    a.saturating_sub(b)
}

fn neg_i128(a: i128) -> i128 {
    a.saturating_neg()
}

fn mul_i128(a: i128, b: i128) -> i128 {
    a.saturating_mul(b)
}

fn clamp_i128_to_i64(v: i128) -> i64 {
    let clamped = v.clamp(i128::from(i64::MIN), i128::from(i64::MAX));
    i64::try_from(clamped).unwrap_or(0)
}

/// Ceiling division `ceil(a / b)` for positive `b`.
fn ceil_div_i64(a: i64, b: i64) -> i64 {
    let q = a.checked_div_euclid(b).unwrap_or(0);
    let r = a.rem_euclid(b);
    if r > 0 { q.saturating_add(1) } else { q }
}

/// Exact round-half-up division `floor((a + d/2) / d)` for positive `d`.
/// Notice that for any integer `g`, `round_div(x + g * d, d) == round_div(x, d) + g`, so
/// rounding all variables simultaneously preserves every integer difference constraint!
fn round_div_i128(a: i128, d: i128) -> i128 {
    if d <= 0 {
        return 0;
    }
    let half = d >> 1;
    let shifted = a.saturating_add(half);
    shifted.checked_div_euclid(d).unwrap_or(0)
}

/// Computes `round((a * b) / d)` for positive `d`, using an exact 256-bit intermediate product
/// whenever `a * b` would overflow `i128`.
fn mul_div_i128(a: i128, b: i128, d: i128) -> i128 {
    if a == 0 || b == 0 || d <= 0 {
        return 0;
    }
    if let Some(prod) = a.checked_mul(b) {
        let half = d >> 1;
        if prod >= 0 {
            return prod
                .checked_add(half)
                .map_or_else(|| mul_div_wide(a, b, d), |n| n.checked_div(d).unwrap_or(0));
        }
        return prod
            .checked_sub(half)
            .map_or_else(|| mul_div_wide(a, b, d), |n| n.checked_div(d).unwrap_or(0));
    }
    mul_div_wide(a, b, d)
}

fn mul_div_wide(a: i128, b: i128, d: i128) -> i128 {
    let negative = (a < 0) != (b < 0);
    let ua = a.unsigned_abs();
    let ub = b.unsigned_abs();
    let ud = d.unsigned_abs();
    let (mut hi, mut lo) = mul_u128_wide(ua, ub);

    // Round to nearest by adding `ud / 2`.
    let (lo2, carry) = lo.overflowing_add(ud >> 1);
    lo = lo2;
    if carry {
        hi = hi.saturating_add(1);
    }

    let q = div_u256_by_u128(hi, lo, ud);
    let clamped = q.min(i128::MAX.unsigned_abs());
    let val = i128::try_from(clamped).unwrap_or(i128::MAX);
    if negative { neg_i128(val) } else { val }
}

/// Exact 128x128 -> 256-bit unsigned multiplication `(hi, lo)`.
fn mul_u128_wide(a: u128, b: u128) -> (u128, u128) {
    let mask = u128::from(u64::MAX);
    let a_lo = a & mask;
    let a_hi = a >> 64;
    let b_lo = b & mask;
    let b_hi = b >> 64;

    let p0 = a_lo.saturating_mul(b_lo);
    let p1 = a_lo.saturating_mul(b_hi);
    let p2 = a_hi.saturating_mul(b_lo);
    let p3 = a_hi.saturating_mul(b_hi);

    let (mid, carry_mid) = p1.overflowing_add(p2);
    let mid_lo = mid << 64;
    let mid_hi = (mid >> 64).saturating_add(if carry_mid { 1u128 << 64 } else { 0 });

    let (lo, carry_lo) = p0.overflowing_add(mid_lo);
    let hi = p3
        .saturating_add(mid_hi)
        .saturating_add(u128::from(carry_lo));
    (hi, lo)
}

/// Exact unsigned division of 256-bit `(hi, lo)` by positive `d`, saturated to `u128::MAX`.
fn div_u256_by_u128(hi: u128, lo: u128, d: u128) -> u128 {
    if d == 0 {
        return 0;
    }
    if hi >= d {
        return u128::MAX;
    }
    if hi == 0 {
        return lo.checked_div(d).unwrap_or(0);
    }
    // Binary long division over the 128 bits of `lo` starting with remainder `rem = hi < d`.
    let mut rem = hi;
    let mut q = 0u128;
    for bit in (0..128u32).rev() {
        let next_bit = (lo >> bit) & 1;
        let overflow = (rem >> 127) != 0;
        rem = (rem << 1) | next_bit;
        if overflow || rem >= d {
            rem = rem.wrapping_sub(d);
            q |= 1u128 << bit;
        }
    }
    q
}

/// Compares two non-negative rational ratios `n1 / d1` and `n2 / d2` (`d1 > 0, d2 > 0`) exactly
/// using 256-bit cross-multiplication.
fn cmp_ratio_nonneg(n1: i128, d1: i128, n2: i128, d2: i128) -> std::cmp::Ordering {
    let lhs = mul_u128_wide(n1.unsigned_abs(), d2.unsigned_abs());
    let rhs = mul_u128_wide(n2.unsigned_abs(), d1.unsigned_abs());
    lhs.cmp(&rhs)
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    const U: i64 = WHOLE_UNIT;

    /// Evaluates the exact quadratic objective `F(x)` for a candidate position vector.
    fn objective(solver: &Solver, pos: &[i64]) -> i128 {
        let mut total = 0i128;
        for t in &solver.desired {
            let d = i128::from(pos[t.var.0]) - i128::from(t.desired);
            total += i128::from(t.weight) * d * d;
        }
        for s in &solver.springs {
            let d = i128::from(pos[s.a.0]) + i128::from(s.offset) - i128::from(pos[s.b.0]);
            total += i128::from(s.weight) * d * d;
        }
        for c in &solver.centers {
            let k = c.children.len() as i128;
            let mut d = k * i128::from(pos[c.parent.0]);
            for &ch in &c.children {
                d -= i128::from(pos[ch.0]);
            }
            total += i128::from(c.weight) * d * d;
        }
        total
    }

    #[test]
    fn empty_and_single_var() {
        let empty = Solver::new();
        let sol = empty.solve().unwrap();
        assert!(sol.positions().is_empty());

        let mut single = Solver::new();
        let v = single.add_var();
        single.add_desired(v, 42 * U, 5);
        let sol = single.solve().unwrap();
        assert_eq!(sol.get(v), 42 * U);
        assert!(single.verify(sol.positions()));
    }

    #[test]
    fn single_chain_separation() {
        let mut s = Solver::new();
        let [a, b, c, d] = s.add_vars(4).try_into().unwrap();
        s.pin(a, 0);
        s.add_separation(a, b, 100 * U);
        s.add_separation(b, c, 80 * U);
        s.add_separation(c, d, 120 * U);
        // Compactness pull toward 0 packs the chain tightly against the origin pin.
        for v in [a, b, c, d] {
            s.add_desired(v, 0, 1);
        }
        let sol = s.solve().unwrap();
        assert!(s.verify(sol.positions()));
        assert_eq!(sol.get(a), 0);
        assert_eq!(sol.get(b), 100 * U);
        assert_eq!(sol.get(c), 180 * U);
        assert_eq!(sol.get(d), 300 * U);
    }

    #[test]
    fn spanning_boxes() {
        // Three columns c0..c3 with intrinsic widths 40, 40, 40 and gaps 20 between them,
        // plus a spanning box covering c0..c3 needing width 260 (extra 100 above 40+20+40+20+40=160).
        let mut s = Solver::new();
        let c0_l = s.add_var();
        let c0_r = s.add_var();
        let c1_l = s.add_var();
        let c1_r = s.add_var();
        let c2_l = s.add_var();
        let c2_r = s.add_var();

        s.pin(c0_l, 0);
        s.add_separation(c0_l, c0_r, 40 * U);
        s.add_equality(c0_r, c1_l, 20 * U);
        s.add_separation(c1_l, c1_r, 40 * U);
        s.add_equality(c1_r, c2_l, 20 * U);
        s.add_separation(c2_l, c2_r, 40 * U);
        // Spanning box requires total span >= 260.
        s.add_separation(c0_l, c2_r, 260 * U);

        // Equal spring compactness across each column shares extra width evenly!
        s.add_spring(c0_l, c0_r, 40 * U, 10);
        s.add_spring(c1_l, c1_r, 40 * U, 10);
        s.add_spring(c2_l, c2_r, 40 * U, 10);

        let sol = s.solve().unwrap();
        assert!(s.verify(sol.positions()));
        assert_eq!(sol.get(c0_l), 0);
        assert_eq!(sol.get(c2_r), 260 * U);
        let w0 = sol.get(c0_r) - sol.get(c0_l);
        let w1 = sol.get(c1_r) - sol.get(c1_l);
        let w2 = sol.get(c2_r) - sol.get(c2_l);
        // 100 extra divided equally across 3 columns -> each column gets ~73.33 units (within 1 sub-unit).
        assert!((w0 - w1).abs() <= 2);
        assert!((w1 - w2).abs() <= 2);
        assert_eq!(w0 + w1 + w2 + 40 * U, 260 * U);
    }

    #[test]
    fn nested_containers() {
        // Outer container holds inner container (with padding + heading band) holding two stacked boxes.
        let mut s = Solver::new();
        let outer_t = s.add_var();
        let outer_b = s.add_var();
        let inner_t = s.add_var();
        let inner_b = s.add_var();
        let box1_t = s.add_var();
        let box1_b = s.add_var();
        let box2_t = s.add_var();
        let box2_b = s.add_var();

        s.pin(outer_t, 0);
        // Outer heading + top padding = 36, bottom padding = 16.
        s.add_separation(outer_t, inner_t, 36 * U);
        s.add_separation(inner_b, outer_b, 16 * U);
        // Inner heading + top padding = 28, bottom padding = 12.
        s.add_separation(inner_t, box1_t, 28 * U);
        s.add_equality(box1_t, box1_b, 50 * U);
        s.add_separation(box1_b, box2_t, 20 * U);
        s.add_equality(box2_t, box2_b, 60 * U);
        s.add_separation(box2_b, inner_b, 12 * U);
        // Pull containers tight.
        s.add_spring(outer_t, outer_b, 0, 1);
        s.add_spring(inner_t, inner_b, 0, 1);
        s.add_desired(box1_t, 0, 1);
        s.add_desired(box2_t, 0, 1);

        let sol = s.solve().unwrap();
        assert!(s.verify(sol.positions()));
        assert_eq!(sol.get(outer_t), 0);
        assert_eq!(sol.get(inner_t), 36 * U);
        assert_eq!(sol.get(box1_t), 64 * U);
        assert_eq!(sol.get(box1_b), 114 * U);
        assert_eq!(sol.get(box2_t), 134 * U);
        assert_eq!(sol.get(box2_b), 194 * U);
        assert_eq!(sol.get(inner_b), 206 * U);
        assert_eq!(sol.get(outer_b), 222 * U);
    }

    #[test]
    fn symmetric_align_with_moves_cheaper_side() {
        // Side A has 3 boxes strongly wanting x = 100 (total weight 30).
        // Side B has 1 box wanting x = 220 (weight 10).
        // Symmetric hard equality `a_center == b_center` moves B 3x as far as A:
        // equilibrium = (30 * 100 + 10 * 220) / 40 = 130!
        let mut s = Solver::new();
        let a = s.add_var();
        let b = s.add_var();
        s.add_desired(a, 100 * U, 30);
        s.add_desired(b, 220 * U, 10);
        s.add_equality(a, b, 0);

        let sol = s.solve().unwrap();
        assert!(s.verify(sol.positions()));
        assert_eq!(sol.get(a), 130 * U);
        assert_eq!(sol.get(b), 130 * U);

        // Now reverse the weights: B is heavier (weight 30) and A is lighter (weight 10).
        // Because `align_with` is symmetric, A now moves 3x as far as B -> equilibrium = 190!
        let mut s2 = Solver::new();
        let a2 = s2.add_var();
        let b2 = s2.add_var();
        s2.add_desired(a2, 100 * U, 10);
        s2.add_desired(b2, 220 * U, 30);
        s2.add_equality(a2, b2, 0);

        let sol2 = s2.solve().unwrap();
        assert!(s2.verify(sol2.positions()));
        assert_eq!(sol2.get(a2), 190 * U);
        assert_eq!(sol2.get(b2), 190 * U);
    }

    #[test]
    fn cross_container_bakery_columns_zero_jog() {
        // Models the Y-axis of `gallery/showcase/bakery.toml`'s 5 sibling containers:
        // `stores`, `night`, `dawn`, `morning`, `town`.
        // All 5 sibling containers share equal top and bottom.
        // In `morning`: `crumbs` (height 64, has note), `shelf` (44), `bicycle` (44).
        // In `town`: `neighbours` (44, no note!), `school` (44), `cafe` (44).
        // Cross-container edges: `oven -> shelf`, `oven -> bicycle`, `shelf -> neighbours`,
        // `bicycle -> school`, `bicycle -> cafe`.
        // Without global springs, `bicycle` and `cafe` jog by ~8-10px because `crumbs` is taller
        // than `neighbours`. With soft cross-container alignment springs, `shelf` aligns with
        // `neighbours` and `bicycle` aligns cleanly with `cafe` (or splits symmetrically) with
        // zero hard constraint violations!
        let mut s = Solver::new();
        let row_top = s.add_var();
        let row_bot = s.add_var();
        s.pin(row_top, 0);

        let heading_pad = 36 * U;
        let bot_pad = 16 * U;
        let gap = 20 * U;

        // Helper creating 3 stacked boxes inside `[row_top, row_bot]`, returning `(top, center)`s.
        let mut add_col = |heights: [i64; 3]| -> [(Var, Var); 3] {
            let mut out = [(Var(0), Var(0)); 3];
            let mut prev_bot: Option<Var> = None;
            for (i, &h) in heights.iter().enumerate() {
                let t = s.add_var();
                let b = s.add_var();
                let c = s.add_var();
                s.add_equality(t, b, h);
                s.add_equality(t, c, h / 2);
                if let Some(pb) = prev_bot {
                    s.add_separation(pb, t, gap);
                } else {
                    s.add_separation(row_top, t, heading_pad);
                }
                s.add_desired(t, 0, 1); // gentle compactness
                prev_bot = Some(b);
                out[i] = (t, c);
            }
            if let Some(last_b) = prev_bot {
                s.add_separation(last_b, row_bot, bot_pad);
            }
            out
        };

        let _stores = add_col([48 * U, 48 * U, 48 * U]);
        let _night = add_col([44 * U, 64 * U, 64 * U]);
        let dawn = add_col([44 * U, 64 * U, 64 * U]);
        let morning = add_col([64 * U, 44 * U, 44 * U]); // crumbs (tall), shelf, bicycle
        let town = add_col([44 * U, 44 * U, 44 * U]); // neighbours (short!), school, cafe

        // Keep total container height compact.
        s.add_spring(row_top, row_bot, 0, 2);

        // Cross-container straight-edge springs (strong relative to unit compactness pull).
        let spring_w = 10_000;
        let shelf_c = morning[1].1;
        let bicycle_c = morning[2].1;
        let oven_c = dawn[2].1;
        let neighbours_c = town[0].1;
        let cafe_c = town[2].1;

        // `shelf -> neighbours` and `bicycle -> cafe` (the exact bakery.toml stair-step edge!)
        s.add_spring(shelf_c, neighbours_c, 0, spring_w);
        s.add_spring(bicycle_c, cafe_c, 0, spring_w);
        // `oven -> bicycle`
        s.add_spring(oven_c, bicycle_c, 0, spring_w);

        let sol = s.solve().unwrap();
        assert!(s.verify(sol.positions()));

        // `bicycle` and `cafe` align within 1 scene unit (zero stair-step!), and `shelf` aligns
        // with `neighbours`!
        let jog_bicycle_cafe = (sol.get(bicycle_c) - sol.get(cafe_c)).abs();
        let jog_shelf_neighbours = (sol.get(shelf_c) - sol.get(neighbours_c)).abs();
        assert!(
            jog_bicycle_cafe <= U,
            "expected bicycle->cafe jog <= 1 unit, got {jog_bicycle_cafe} sub-units"
        );
        assert!(
            jog_shelf_neighbours <= U,
            "expected shelf->neighbours jog <= 1 unit, got {jog_shelf_neighbours} sub-units"
        );

        let whole = sol.round_whole(&s).unwrap();
        assert!(s.verify(&whole));
    }

    #[test]
    fn cross_container_observatory_loop_and_long_label_stability() {
        // Models the X-axis of `gallery/showcase/observatory.toml` with ZERO hand offsets:
        // Row 0: `people` | `desk(requests, scheduler)` | `dome(mast, scope, camera)`
        // Row 1: `archive(catalogue, reducer, frames)` spanning all 3 outer columns!
        // Cross-container vertical edges requiring X-centre alignment:
        //   - `catalogue <-> people`
        //   - `reducer <-> scheduler`
        //   - `frames <-> camera`
        // Run twice: first with normal "Scheduler" width (120), then with long
        // "Night-sky target scheduler" width (220), proving zero bends in BOTH cases!
        let solve_observatory_x = |scheduler_width: i64| -> (Solver, Solution, [Var; 6]) {
            let mut s = Solver::new();
            let col_gap = 48 * U;
            let pad = 16 * U;
            let inner_gap = 28 * U;

            // Helper for a fixed-width box returning (left, right, center).
            let mut make_box = |w: i64| -> (Var, Var, Var) {
                let l = s.add_var();
                let r = s.add_var();
                let c = s.add_var();
                s.add_equality(l, r, w);
                s.add_equality(l, c, w / 2);
                s.add_desired(l, 0, 1);
                (l, r, c)
            };

            let people = make_box(110 * U);
            let requests = make_box(100 * U);
            let scheduler = make_box(scheduler_width);
            let camera = make_box(100 * U);
            let catalogue = make_box(120 * U);
            let reducer = make_box(110 * U);
            let frames = make_box(100 * U);

            // Container bounds: `desk`, `dome`, `archive`.
            let desk_l = s.add_var();
            let desk_r = s.add_var();
            let dome_l = s.add_var();
            let dome_r = s.add_var();
            let arch_l = s.add_var();
            let arch_r = s.add_var();

            let origin = s.add_var();
            s.pin(origin, 0);
            s.add_separation(origin, people.0, 0);
            s.add_separation(origin, arch_l, 0);

            // Row 0 order: people | desk | dome
            s.add_separation(people.1, desk_l, col_gap);
            s.add_separation(desk_r, dome_l, col_gap);

            // `desk` holds `requests`, `scheduler`
            s.add_separation(desk_l, requests.0, pad);
            s.add_separation(requests.1, scheduler.0, inner_gap);
            s.add_separation(scheduler.1, desk_r, pad);

            // `dome` holds `camera`
            s.add_separation(dome_l, camera.0, pad);
            s.add_separation(camera.1, dome_r, pad);

            // `archive` spans from origin to at least `dome_r`, holding `catalogue`, `reducer`, `frames`.
            s.add_separation(arch_l, catalogue.0, pad);
            s.add_separation(catalogue.1, reducer.0, inner_gap);
            s.add_separation(reducer.1, frames.0, inner_gap);
            s.add_separation(frames.1, arch_r, pad);
            s.add_separation(dome_r, arch_r, 0);

            // Compactness springs on containers.
            s.add_spring(desk_l, desk_r, 0, 2);
            s.add_spring(dome_l, dome_r, 0, 2);
            s.add_spring(arch_l, arch_r, 0, 2);

            // Cross-container vertical straight-edge alignment springs!
            let w_align = 20_000;
            s.add_spring(people.2, catalogue.2, 0, w_align);
            s.add_spring(scheduler.2, reducer.2, 0, w_align);
            s.add_spring(camera.2, frames.2, 0, w_align);

            let sol = s.solve().unwrap();
            (
                s,
                sol,
                [
                    people.2,
                    catalogue.2,
                    scheduler.2,
                    reducer.2,
                    camera.2,
                    frames.2,
                ],
            )
        };

        for sched_w in [120 * U, 220 * U] {
            let (s, sol, [people_c, cat_c, sched_c, red_c, cam_c, frames_c]) =
                solve_observatory_x(sched_w);
            assert!(s.verify(sol.positions()));
            assert!(
                (sol.get(people_c) - sol.get(cat_c)).abs() <= U,
                "people/catalogue misaligned at sched_w={sched_w}: {} vs {}",
                sol.get(people_c),
                sol.get(cat_c)
            );
            assert!(
                (sol.get(sched_c) - sol.get(red_c)).abs() <= U,
                "scheduler/reducer misaligned at sched_w={sched_w}: {} vs {}",
                sol.get(sched_c),
                sol.get(red_c)
            );
            assert!(
                (sol.get(cam_c) - sol.get(frames_c)).abs() <= U,
                "camera/frames misaligned at sched_w={sched_w}: {} vs {}",
                sol.get(cam_c),
                sol.get(frames_c)
            );
        }
    }

    #[test]
    fn asymmetric_tree_parent_centering() {
        // Three children with asymmetric widths: 40, 120, 60 (gaps 20):
        // Child 0: [0, 40], center = 20
        // Child 1: [60, 180], center = 120
        // Child 2: [200, 260], center = 230
        // Mean of child centres = (20 + 120 + 230) / 3 = 370 / 3 = 123.333... units.
        let mut s = Solver::new();
        let c0 = s.add_var();
        let c1 = s.add_var();
        let c2 = s.add_var();
        let parent = s.add_var();

        s.pin(c0, 20 * U);
        s.pin(c1, 120 * U);
        s.pin(c2, 230 * U);
        s.add_center_spring(parent, vec![c0, c1, c2], 100);

        let sol = s.solve().unwrap();
        assert!(s.verify(sol.positions()));
        let expected = (20 * U + 120 * U + 230 * U) / 3;
        assert!(
            (sol.get(parent) - expected).abs() <= 1,
            "parent={}, expected={expected}",
            sol.get(parent)
        );
    }

    #[test]
    fn table_row_to_row_hard_equalities() {
        // Two tables in one row: Table A has row 2 at offset +56 from top(A);
        // Table B has row 0 at offset +24 from top(B).
        // Hard equality `top(A) + 56 == top(B) + 24`, i.e., `top(A) + 32 == top(B)`.
        let mut s = Solver::new();
        let row_top = s.add_var();
        let row_bot = s.add_var();
        let top_a = s.add_var();
        let top_b = s.add_var();

        s.pin(row_top, 0);
        s.add_separation(row_top, top_a, 0);
        s.add_separation(row_top, top_b, 0);
        // Table A height = 100, Table B height = 80.
        s.add_separation(top_a, row_bot, 100 * U);
        s.add_separation(top_b, row_bot, 80 * U);
        // Hard row-to-row equality!
        s.add_equality(top_a, top_b, 32 * U);
        // Compactness
        s.add_desired(top_a, 0, 1);
        s.add_desired(top_b, 0, 1);
        s.add_desired(row_bot, 0, 1);

        let sol = s.solve().unwrap();
        assert!(s.verify(sol.positions()));
        assert_eq!(sol.get(top_a), 0);
        assert_eq!(sol.get(top_b), 32 * U);
        assert_eq!(sol.get(top_a) + 56 * U, sol.get(top_b) + 24 * U);
        // Row bottom accommodates `top_b + 80 = 112` > `top_a + 100 = 100`.
        assert_eq!(sol.get(row_bot), 112 * U);
    }

    #[test]
    fn infeasible_contradictory_cycles() {
        // 1. Positive 3-cycle of separations.
        let mut s = Solver::new();
        let [a, b, c] = s.add_vars(3).try_into().unwrap();
        let c0 = s.add_separation(a, b, 50 * U);
        let c1 = s.add_separation(b, c, 50 * U);
        let c2 = s.add_separation(c, a, 50 * U);
        assert_eq!(s.solve(), Err(SolveError::Infeasible(vec![c0, c1, c2])));

        // 2. Contradictory pins + separation.
        let mut s2 = Solver::new();
        let [x, y] = s2.add_vars(2).try_into().unwrap();
        let p0 = s2.pin(x, 0);
        let p1 = s2.pin(y, 100 * U);
        let sep = s2.add_separation(x, y, 150 * U);
        let err = s2.solve().unwrap_err();
        let SolveError::Infeasible(cycle) = err else {
            panic!("expected Infeasible, got {err:?}");
        };
        assert_eq!(cycle.len(), 3);
        assert!(cycle.contains(&p0));
        assert!(cycle.contains(&p1));
        assert!(cycle.contains(&sep));

        // 3. Contradictory equality + separation.
        let mut s3 = Solver::new();
        let [u, v] = s3.add_vars(2).try_into().unwrap();
        let e0 = s3.add_equality(u, v, 10 * U);
        let e1 = s3.add_separation(v, u, 20 * U);
        assert_eq!(s3.solve(), Err(SolveError::Infeasible(vec![e0, e1])));

        // 4. Positive self-loop.
        let mut s4 = Solver::new();
        let z = s4.add_var();
        let self_c = s4.add_separation(z, z, 1);
        assert_eq!(s4.solve(), Err(SolveError::Infeasible(vec![self_c])));

        // 5. Invalid variable index.
        let mut s5 = Solver::new();
        let _ = s5.add_var();
        s5.add_separation(Var(0), Var(99), 10);
        assert_eq!(s5.solve(), Err(SolveError::InvalidVar(99)));
    }

    #[test]
    fn rounding_preserves_all_hard_constraints() {
        // Non-multiple separation gaps (1500, 2500 sub-units) projected to whole (1024) and even
        // (2048) scene units must preserve EVERY hard separation inequality!
        let mut s = Solver::new();
        let [a, b, c, d] = s.add_vars(4).try_into().unwrap();
        s.pin(a, 0);
        s.add_separation(a, b, 1500); // not a multiple of 1024 or 2048
        s.add_separation(b, c, 2500);
        s.add_equality(c, d, EVEN_UNIT); // aligned with both 1024 and 2048
        s.add_desired(b, 1500, 1);
        s.add_desired(c, 4000, 1);

        let sol = s.solve().unwrap();
        assert!(s.verify(sol.positions()));

        let whole = sol.round_whole(&s).unwrap();
        assert!(s.verify(&whole));
        assert!(whole.iter().all(|&p| p.rem_euclid(WHOLE_UNIT) == 0));

        let even = sol.round_even(&s).unwrap();
        assert!(s.verify(&even));
        assert!(even.iter().all(|&p| p.rem_euclid(EVEN_UNIT) == 0));

        // Unaligned equality cannot be projected to `EVEN_UNIT`.
        let mut bad = Solver::new();
        let [p, q] = bad.add_vars(2).try_into().unwrap();
        let eq_idx = bad.add_equality(p, q, 500);
        let bad_sol = bad.solve().unwrap();
        assert_eq!(
            bad_sol.round_even(&bad),
            Err(SolveError::UnalignedConstraint {
                index: eq_idx,
                quantum: EVEN_UNIT
            })
        );

        // Quantized cycle: continuously feasible (500 + 500 <= 1024), but rounding each separation
        // outward to 1024 requires 1024 + 1024 <= 1024, which is infeasible!
        let mut qcyc = Solver::new();
        let [x, y, z] = qcyc.add_vars(3).try_into().unwrap();
        qcyc.add_separation(x, y, 500);
        qcyc.add_separation(y, z, 500);
        qcyc.add_equality(x, z, WHOLE_UNIT);
        let qcyc_sol = qcyc.solve().unwrap();
        assert!(qcyc.verify(qcyc_sol.positions()));
        assert!(matches!(
            qcyc_sol.round_whole(&qcyc),
            Err(SolveError::Infeasible(_))
        ));

        // Non-positive quantum rejected.
        assert_eq!(sol.round_to(&s, 0), Err(SolveError::InvalidQuantum(0)));
        assert_eq!(sol.round_to(&s, -10), Err(SolveError::InvalidQuantum(-10)));
    }

    #[test]
    fn floating_unpinned_component_gauge_fixed_deterministically() {
        // Two variables with a pairwise spring and a separation, NO pins and NO desired terms.
        let mut s = Solver::new();
        let [a, b] = s.add_vars(2).try_into().unwrap();
        s.add_separation(a, b, 50 * U);
        s.add_spring(a, b, 0, 100);
        // Zero-weight terms are cleanly ignored.
        s.add_desired(a, 999 * U, 0);
        s.add_spring(a, b, 999 * U, 0);
        s.add_center_spring(a, vec![b], 0);
        s.add_center_spring(a, Vec::new(), 100);

        let sol = s.solve().unwrap();
        assert!(s.verify(sol.positions()));
        assert_eq!(sol.get(b) - sol.get(a), 50 * U);
    }

    #[test]
    fn determinism_identical_across_runs() {
        let build = || {
            let mut s = Solver::new();
            let vars = s.add_vars(12);
            s.pin(vars[0], 0);
            for i in 0..11 {
                s.add_separation(vars[i], vars[i + 1], ((i as i64) * 7 + 15) * U);
            }
            s.add_equality(vars[2], vars[5], 180 * U);
            s.add_spring(vars[1], vars[7], 300 * U, 50);
            s.add_spring(vars[3], vars[9], 200 * U, 80);
            s.add_center_spring(vars[4], vec![vars[1], vars[6], vars[10]], 30);
            for (i, &v) in vars.iter().enumerate() {
                s.add_desired(v, (i as i64) * 40 * U, 3);
            }
            s
        };
        let s1 = build();
        let s2 = build();
        let sol1 = s1.solve().unwrap();
        let sol2 = s2.solve().unwrap();
        assert_eq!(sol1, sol2);
        assert_eq!(sol1.round_whole(&s1), sol2.round_whole(&s2));
        assert_eq!(sol1.round_even(&s1), sol2.round_even(&s2));
    }

    #[test]
    fn property_random_systems_feasible_and_locally_optimal() {
        // Deterministic xorshift64 generator (zero external dependencies).
        let mut seed = 0x5EED_CAFE_BABE_1234u64;
        let mut next_u64 = || -> u64 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };

        for trial in 0..60 {
            let n = 4 + (next_u64() % 12) as usize;
            let mut s = Solver::new();
            let vars = s.add_vars(n);

            // Construct a guaranteed-feasible ground truth `truth[0..n]` in multiples of EVEN_UNIT.
            let mut truth = Vec::with_capacity(n);
            let mut cur = 0i64;
            for _ in 0..n {
                cur += ((next_u64() % 20) as i64) * EVEN_UNIT;
                truth.push(cur);
            }
            s.pin(vars[0], truth[0]);

            // Add DAG separations consistent with `truth`.
            for i in 0..n {
                for j in (i + 1)..n {
                    if next_u64() % 3 == 0 {
                        let max_gap = truth[j] - truth[i];
                        let slack = ((next_u64() % 8) as i64) * EVEN_UNIT;
                        let gap = (max_gap - slack).max(0);
                        if next_u64() % 11 == 0 && gap == max_gap {
                            s.add_equality(vars[i], vars[j], gap);
                        } else {
                            s.add_separation(vars[i], vars[j], gap);
                        }
                    }
                }
            }

            // Desired positions with varying weights.
            for &v in &vars {
                let d = ((next_u64() % 200) as i64) * U;
                let w = 1 + (next_u64() % 20);
                s.add_desired(v, d, w);
            }

            // Pairwise alignment springs.
            for _ in 0..(n / 2) {
                let a = (next_u64() as usize) % n;
                let b = (next_u64() as usize) % n;
                if a != b {
                    let off = (((next_u64() % 40) as i64) - 20) * U;
                    let w = 1 + (next_u64() % 40);
                    s.add_spring(vars[a], vars[b], off, w);
                }
            }

            // One multi-variable centering spring.
            if n >= 4 {
                let p = (next_u64() as usize) % n;
                let c1 = (next_u64() as usize) % n;
                let c2 = (next_u64() as usize) % n;
                s.add_center_spring(vars[p], vec![vars[c1], vars[c2]], 1 + (next_u64() % 15));
            }

            let sol = s.solve().expect("guaranteed-feasible system must solve");
            assert!(
                s.verify(sol.positions()),
                "trial {trial}: hard constraint violated"
            );

            // Quantized whole & even projections must also satisfy all hard constraints.
            let whole = sol.round_whole(&s).expect("whole rounding must succeed");
            assert!(s.verify(&whole), "trial {trial}: whole rounding violated");
            let even = sol.round_even(&s).expect("even rounding must succeed");
            assert!(s.verify(&even), "trial {trial}: even rounding violated");

            // Check that no single-variable feasible step of ±100 sub-units lowers `F(x)`.
            let base_obj = objective(&s, sol.positions());
            for i in 0..n {
                for delta in [-100i64, 100] {
                    let mut cand = sol.positions().to_vec();
                    cand[i] += delta;
                    if s.verify(&cand) {
                        let cand_obj = objective(&s, &cand);
                        assert!(
                            cand_obj >= base_obj,
                            "trial {trial}: var {i} step {delta} improved objective {base_obj} -> {cand_obj}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn stress_50_boxes_under_5ms() {
        // 50 boxes across 5 containers (10 boxes each = 100 edge vars + 10 container vars = 110 vars)
        // with cross-container straight-edge springs, centering springs, spanning constraints, and
        // container bounds.
        let mut s = Solver::new();
        let origin = s.add_var();
        s.pin(origin, 0);

        let mut containers = Vec::new();
        let mut boxes: Vec<Vec<(Var, Var, Var)>> = Vec::new();

        for c in 0..5 {
            let cl = s.add_var();
            let cr = s.add_var();
            containers.push((cl, cr));
            if c == 0 {
                s.add_separation(origin, cl, 0);
            } else {
                s.add_separation(containers[c - 1].1, cl, 48 * U);
            }
            s.add_spring(cl, cr, 0, 2);

            let mut col_boxes: Vec<(Var, Var, Var)> = Vec::new();
            for b in 0..10 {
                let l = s.add_var();
                let r = s.add_var();
                let mid = s.add_var();
                let w = (60 + ((c * 13 + b * 17) % 60) as i64) * EVEN_UNIT;
                s.add_equality(l, r, w);
                s.add_equality(l, mid, w / 2);
                s.add_separation(cl, l, 16 * U);
                s.add_separation(r, cr, 16 * U);
                s.add_desired(l, 0, 1);
                if b > 0 && b % 2 == 1 {
                    // Pair up boxes side-by-side inside each container row.
                    s.add_separation(col_boxes[b - 1].1, l, 24 * U);
                }
                col_boxes.push((l, r, mid));
            }
            boxes.push(col_boxes);
        }

        // Cross-container alignment springs & parent centering springs.
        for pair in boxes.windows(2) {
            for (left_box, right_box) in pair[0].iter().zip(pair[1].iter()) {
                s.add_spring(left_box.2, right_box.2, 220 * U, 200);
            }
        }
        for col in &boxes {
            s.add_center_spring(col[0].2, vec![col[2].2, col[4].2, col[6].2], 80);
        }

        // Warm one call, then measure solve + whole-unit rounding.
        let first = s.solve().unwrap();
        let t0 = Instant::now();
        let sol = s.solve().unwrap();
        let whole = sol.round_whole(&s).unwrap();
        let elapsed = t0.elapsed();

        assert_eq!(first, sol);
        assert!(s.verify(sol.positions()));
        assert!(s.verify(&whole));
        eprintln!(
            "50-box stress test ({} vars, {} hard constraints): {:?}",
            s.var_count(),
            s.hard.len(),
            elapsed
        );
        assert!(
            elapsed.as_millis() < 5,
            "50-box solve took {elapsed:?}, exceeding 5ms budget"
        );
    }

    #[test]
    fn wide_mul_div_exactness() {
        // Test products far larger than `i128::MAX` (~1.7e38).
        let big = 1i128 << 90;
        let d = 1i128 << 60;
        assert_eq!(mul_div_i128(big, big, d), 1i128 << 120);
        assert_eq!(mul_div_i128(-big, big, d), -(1i128 << 120));
        assert_eq!(mul_div_i128(-big, -big, d), 1i128 << 120);

        // Rounding half-up on exact rational.
        assert_eq!(mul_div_i128(3, 5, 2), 8); // 15 / 2 = 7.5 -> 8
        assert_eq!(mul_div_i128(-3, 5, 2), -8);
        assert_eq!(mul_div_i128(100, 7, 3), 233); // 700 / 3 = 233.33 -> 233
    }
}
