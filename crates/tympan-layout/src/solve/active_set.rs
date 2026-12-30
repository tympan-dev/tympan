//! The active-set method: which inequalities hold with equality at the optimum.

use std::collections::BTreeSet;

use super::exact::{add_i128, cmp_ratio_nonneg, mul_div_i128, mul_i128, neg_i128, sub_i128};
use super::forest::{Forest, tree_forward_edges};
use super::reduce::ReducedSystem;
use super::{DUAL_TOL, FRAC_SCALE};

/// The inequalities taken as equalities, the blocks they make and the point they are at.
struct ActiveSet<'s> {
    system: &'s ReducedSystem,
    active: Vec<bool>,
    forest: Forest,
    z: Vec<i128>,
}

impl ReducedSystem {
    /// Solves the reduced inequality-constrained convex QP using:
    /// 1. Fast unconstrained check (0 merges when already feasible).
    /// 2. Dwyer block-merging warm start (reaches feasibility near the optimum rapidly).
    /// 3. Primal active-set QP with exact blocking step length (monotone objective decrease,
    ///    zero active-set cycles, exact KKT global optimality).
    pub(super) fn solve_qp(&self) -> Vec<i128> {
        let active = vec![false; self.ineqs.len()];

        // Phase 0: Try unconstrained optimum first.
        let forest = Forest::new(self, &active);
        let z = self.solve_blocks(&forest);
        if self.most_violated(&z).is_none() {
            return z;
        }

        let mut set = ActiveSet {
            system: self,
            active,
            forest,
            z,
        };
        if !set.warm_start() {
            // Guaranteed feasible fallback from Bellman-Ford potentials with empty active set.
            set.active.fill(false);
            set.rebuild();
            set.z = self.init_feasible.clone();
        }
        set.primal();
        set.z
    }

    /// The inequalities that `z` breaks, the worst first.
    fn violations(&self, z: &[i128]) -> Vec<(usize, i128)> {
        let mut violated: Vec<(usize, i128)> = Vec::new();
        for (idx, ineq) in self.ineqs.iter().enumerate() {
            let zl = z.get(ineq.left).copied().unwrap_or(0);
            let zr = z.get(ineq.right).copied().unwrap_or(0);
            let viol = sub_i128(add_i128(zl, mul_i128(ineq.gap, FRAC_SCALE)), zr);
            if viol > 0 {
                violated.push((idx, viol));
            }
        }
        // Descending violation, deterministic tie-break by constraint index.
        violated.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        violated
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
}

impl ActiveSet<'_> {
    fn rebuild(&mut self) {
        self.forest = Forest::new(self.system, &self.active);
    }

    /// Takes `idx` into the active set, or out of it.
    fn set(&mut self, idx: usize, held: bool) {
        if let Some(slot) = self.active.get_mut(idx) {
            *slot = held;
        }
    }

    /// Phase 1: Dwyer active-set block-merging warm start to find a feasible active forest.
    /// In each round, greedily batch all violated inter-block constraints that keep the active
    /// set acyclic (spanning forest), falling back to a single same-block pivot when all
    /// remaining violations are intra-block. Whether it reached a feasible point.
    fn warm_start(&mut self) -> bool {
        let warm_limit = self.system.ineqs.len().saturating_mul(4).saturating_add(16);
        let mut seen: BTreeSet<Vec<bool>> = BTreeSet::new();
        for _ in 0..warm_limit {
            if !seen.insert(self.active.clone()) {
                break;
            }
            let violated = self.system.violations(&self.z);
            if violated.is_empty() {
                return true;
            }
            if !self.merge_blocks(&violated) && !self.pivot(&violated) {
                break;
            }
            self.rebuild();
            self.z = self.system.solve_blocks(&self.forest);
        }
        false
    }

    /// Makes active every violated inequality that joins two blocks not yet joined.
    fn merge_blocks(&mut self, violated: &[(usize, i128)]) -> bool {
        // Union-Find over current blocks (block `num_free_blocks` represents the pinned block).
        let pin_slot = self.forest.num_free_blocks;
        let mut uf: Vec<usize> = (0..=pin_slot).collect();
        let mut merged_any = false;
        for &(c_idx, _) in violated {
            let Some(&ineq) = self.system.ineqs.get(c_idx) else {
                continue;
            };
            let block = |u: usize| {
                let of = self.forest.block_of.get(u).copied().flatten();
                of.unwrap_or(pin_slot)
            };
            let (bl, br) = (block(ineq.left), block(ineq.right));
            let rl = uf_find(&mut uf, bl);
            let rr = uf_find(&mut uf, br);
            if rl != rr {
                if let Some(slot) = uf.get_mut(rl) {
                    *slot = rr;
                }
                self.set(c_idx, true);
                merged_any = true;
            }
        }
        merged_any
    }

    /// Every remaining violation is intra-block: pivot the most violated one by dropping the
    /// forward tree edge with smallest Lagrange multiplier.
    fn pivot(&mut self, violated: &[(usize, i128)]) -> bool {
        let Some(&(c_idx, _)) = violated.first() else {
            return false;
        };
        let Some(&ineq) = self.system.ineqs.get(c_idx) else {
            return false;
        };
        let lambdas = self.multipliers();
        let forward = tree_forward_edges(&self.forest, ineq.left, ineq.right);
        let best_drop = forward
            .into_iter()
            .min_by_key(|&e_idx| (lambdas.get(e_idx).copied().unwrap_or(0), e_idx));
        let Some(drop_idx) = best_drop else {
            return false;
        };
        self.set(drop_idx, false);
        self.set(c_idx, true);
        true
    }

    fn multipliers(&self) -> Vec<i128> {
        let grad = self.system.gradient(&self.z);
        self.forest.multipliers(grad, self.system.ineqs.len())
    }

    /// Phase 2: Exact Primal Active-Set QP starting from feasible `z` tightly on `active`.
    fn primal(&mut self) {
        let max_iters = self
            .system
            .num_groups
            .saturating_add(self.system.ineqs.len())
            .saturating_add(1)
            .saturating_mul(32);
        let mut last_split: Option<usize> = None;
        let mut seen: BTreeSet<Vec<bool>> = BTreeSet::new();

        for _ in 0..max_iters {
            if !seen.insert(self.active.clone()) {
                break;
            }
            let z_star = self.system.solve_blocks(&self.forest);

            // Check if `z_star` is feasible for all inequalities; otherwise find exact blocking
            // constraint along `z(alpha) = z_cur + alpha * (z_star - z_cur)`.
            if let Some(blocking) = self
                .system
                .find_blocking_step(&self.z, &z_star, &self.forest)
            {
                if self.step_to(blocking, &z_star) {
                    last_split = None;
                }
                continue;
            }

            // `z_star` is primal feasible! Move directly to `z_star` and test dual feasibility.
            self.z = z_star;
            let Some(drop_idx) = self.most_negative(last_split) else {
                // KKT optimal!
                break;
            };
            self.set(drop_idx, false);
            last_split = Some(drop_idx);
            self.rebuild();
        }
    }

    /// Moves to the blocking boundary, `z += (alpha_num / alpha_den) * (z_star - z)`, and takes
    /// the constraint met there into the active set. Whether the point moved.
    fn step_to(
        &mut self,
        (block_idx, alpha_num, alpha_den): (usize, i128, i128),
        z_star: &[i128],
    ) -> bool {
        let moves = alpha_num > 0;
        if moves {
            for u in 0..self.system.num_groups {
                let zu = self.z.get(u).copied().unwrap_or(0);
                let zs = z_star.get(u).copied().unwrap_or(0);
                let step = mul_div_i128(sub_i128(zs, zu), alpha_num, alpha_den);
                if let Some(slot) = self.z.get_mut(u) {
                    *slot = add_i128(zu, step);
                }
            }
        }
        self.set(block_idx, true);
        self.rebuild();
        // Re-snap block offsets so active edges remain exact to the bit.
        self.system.resnap_to_forest(&self.forest, &mut self.z);
        moves
    }

    /// The active inequality with the most negative Lagrange multiplier, other than the one
    /// split last.
    fn most_negative(&self, last_split: Option<usize>) -> Option<usize> {
        let lambdas = self.multipliers();
        let mut best_split: Option<(usize, i128)> = None;
        for (idx, &is_act) in self.active.iter().enumerate() {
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
        best_split.map(|(idx, _)| idx)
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
