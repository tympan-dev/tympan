//! The quadratic objective over the blocks of a forest, and its gradient.

use std::collections::BTreeMap;

use super::FRAC_SCALE;
use super::exact::{add_i128, mul_i128, neg_i128, sub_i128};
use super::forest::Forest;
use super::linear::{add_mat, solve_psd_system};
use super::reduce::{ReducedCenter, ReducedDesired, ReducedSpring, ReducedSystem};

/// The normal equations `H * y = rhs` over the free blocks of a forest.
struct Normal<'f> {
    forest: &'f Forest,
    m: usize,
    h_mat: Vec<i128>,
    rhs: Vec<i128>,
    /// The blocks that something holds to a place, and not only to one another.
    anchored: Vec<bool>,
}

impl Normal<'_> {
    fn add_rhs(&mut self, block: usize, delta: i128) {
        if let Some(slot) = self.rhs.get_mut(block) {
            *slot = add_i128(*slot, delta);
        }
    }

    fn sub_rhs(&mut self, block: usize, delta: i128) {
        if let Some(slot) = self.rhs.get_mut(block) {
            *slot = sub_i128(*slot, delta);
        }
    }

    fn anchor(&mut self, block: usize) {
        if let Some(slot) = self.anchored.get_mut(block) {
            *slot = true;
        }
    }

    fn add(&mut self, row: usize, col: usize, delta: i128) {
        add_mat(&mut self.h_mat, self.m, row, col, delta);
    }

    /// Desired position term: `w * (y[b] - (target - block_off[g]))^2`.
    fn desired(&mut self, t: &ReducedDesired) {
        let Some(b) = self.forest.block_of.get(t.group).copied().flatten() else {
            return;
        };
        let off = self.forest.block_off.get(t.group).copied().unwrap_or(0);
        let eff_target = sub_i128(t.target, off);
        self.add(b, b, t.weight);
        self.add_rhs(b, mul_i128(t.weight, eff_target));
        self.anchor(b);
    }

    /// Pairwise spring: `w * (z[a] - z[b] + constant)^2`.
    fn spring(&mut self, s: &ReducedSpring) {
        let ba = self.forest.block_of.get(s.a).copied().flatten();
        let bb = self.forest.block_of.get(s.b).copied().flatten();
        let oa = self.forest.block_off.get(s.a).copied().unwrap_or(0);
        let ob = self.forest.block_off.get(s.b).copied().unwrap_or(0);
        // Residual: y[ba] - y[bb] + c, where y[pinned] = 0.
        let c = sub_i128(add_i128(s.constant, oa), ob);
        match (ba, bb) {
            (Some(ia), Some(ib)) if ia == ib => {}
            (Some(ia), Some(ib)) => {
                self.add(ia, ia, s.weight);
                self.add(ib, ib, s.weight);
                self.add(ia, ib, neg_i128(s.weight));
                self.add(ib, ia, neg_i128(s.weight));
                let wc = mul_i128(s.weight, c);
                self.sub_rhs(ia, wc);
                self.add_rhs(ib, wc);
            }
            (Some(ia), None) => {
                self.add(ia, ia, s.weight);
                self.sub_rhs(ia, mul_i128(s.weight, c));
                self.anchor(ia);
            }
            (None, Some(ib)) => {
                self.add(ib, ib, s.weight);
                self.add_rhs(ib, mul_i128(s.weight, c));
                self.anchor(ib);
            }
            (None, None) => {}
        }
    }

    /// Multi-variable centering spring: `w * (sum_b beta_b * y[b] + c)^2`. `block_coeffs` is
    /// scratch space.
    fn center(&mut self, c_term: &ReducedCenter, block_coeffs: &mut BTreeMap<usize, i128>) {
        block_coeffs.clear();
        let mut c_val = c_term.constant;
        let mut touches_pin = false;
        for &(g, alpha) in &c_term.terms {
            let off = self.forest.block_off.get(g).copied().unwrap_or(0);
            c_val = add_i128(c_val, mul_i128(alpha, off));
            if let Some(b) = self.forest.block_of.get(g).copied().flatten() {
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
        for &(bi, ai) in &active_terms {
            if touches_pin {
                self.anchor(bi);
            }
            let w_ai = mul_i128(c_term.weight, ai);
            self.sub_rhs(bi, mul_i128(w_ai, c_val));
            for &(bj, aj) in &active_terms {
                self.add(bi, bj, mul_i128(w_ai, aj));
            }
        }
    }
}

impl ReducedSystem {
    /// Assembles the reduced quadratic objective over the free blocks of `forest` and solves
    /// `H * y = rhs` in exact fixed-point `i128` arithmetic.
    pub(super) fn solve_blocks(&self, forest: &Forest) -> Vec<i128> {
        let m = forest.num_free_blocks;
        if m == 0 {
            return forest
                .block_off
                .iter()
                .map(|&off| mul_i128(off, FRAC_SCALE))
                .collect();
        }

        let mut normal = Normal {
            forest,
            m,
            h_mat: vec![0i128; m.saturating_mul(m)],
            rhs: vec![0i128; m],
            anchored: vec![false; m],
        };
        for t in &self.desired {
            normal.desired(t);
        }
        for s in &self.springs {
            normal.spring(s);
        }
        let mut block_coeffs: BTreeMap<usize, i128> = BTreeMap::new();
        for c_term in &self.centers {
            normal.center(c_term, &mut block_coeffs);
        }

        // Scale RHS to Q16 and solve `H * y = rhs_q16` via exact fixed-point `LDL^T`.
        let rhs_q16: Vec<i128> = normal
            .rhs
            .iter()
            .map(|&v| mul_i128(v, FRAC_SCALE))
            .collect();
        let y_q16 = solve_psd_system(m, &normal.h_mat, &rhs_q16, &normal.anchored);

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

    /// The full coupled gradient `g = 1/2 * grad F(z)`.
    pub(super) fn gradient(&self, z: &[i128]) -> Vec<i128> {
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

        grad
    }
}
