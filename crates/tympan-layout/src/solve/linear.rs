//! Exact fixed-point `LDL^T` solution of a symmetric positive semidefinite system.

use super::FACTOR_SCALE;
use super::exact::{add_i128, mul_div_i128, mul_i128, round_div_i128, sub_i128};

/// Solves a symmetric positive semidefinite linear system `A * y = b` in exact fixed-point `i128`
/// using `LDL^T` factorization + 2 steps of iterative refinement, fixing one gauge node per
/// unanchored connected component so floating components have a deterministic unique solution.
pub(super) fn solve_psd_system(
    m: usize,
    a_mat: &[i128],
    b_vec: &[i128],
    anchored: &[bool],
) -> Vec<i128> {
    if m == 0 {
        return Vec::new();
    }

    // Fast path: check if `A` is purely diagonal (separable quadratic objective — O(m)!).
    if is_diagonal(m, a_mat) {
        return solve_diagonal(m, a_mat, b_vec);
    }

    let fixed = gauge(m, a_mat, anchored);
    // Build reduced index list of active (non-gauge-fixed) unknowns.
    let active_idx: Vec<usize> = (0..m)
        .filter(|&i| !fixed.get(i).copied().unwrap_or(false))
        .collect();
    let k = active_idx.len();
    if k == 0 {
        return vec![0i128; m];
    }

    let factor = Factor::new(m, a_mat, &active_idx);
    let b_red: Vec<i128> = active_idx
        .iter()
        .map(|&gi| b_vec.get(gi).copied().unwrap_or(0))
        .collect();
    let mut x_red = factor.backsolve(&b_red);
    factor.refine((m, a_mat), &active_idx, &b_red, &mut x_red);

    let mut y = vec![0i128; m];
    for (i, &gi) in active_idx.iter().enumerate() {
        if let Some(slot) = y.get_mut(gi) {
            *slot = x_red.get(i).copied().unwrap_or(0);
        }
    }
    y
}

fn is_diagonal(m: usize, a_mat: &[i128]) -> bool {
    for i in 0..m {
        let row = i.saturating_mul(m);
        for j in 0..m {
            if i != j && a_mat.get(row.saturating_add(j)).copied().unwrap_or(0) != 0 {
                return false;
            }
        }
    }
    true
}

fn solve_diagonal(m: usize, a_mat: &[i128], b_vec: &[i128]) -> Vec<i128> {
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
    y
}

/// Gauge-fix one representative in each floating (unanchored) connected component.
fn gauge(m: usize, a_mat: &[i128], anchored: &[bool]) -> Vec<bool> {
    let mut fixed = vec![false; m];
    let mut visited = vec![false; m];
    let mut queue = Vec::with_capacity(m);
    for start in 0..m {
        if visited.get(start).copied().unwrap_or(true) {
            continue;
        }
        let held = spread(start, (m, a_mat), anchored, &mut visited, &mut queue);
        if !held && let Some(slot) = fixed.get_mut(start) {
            *slot = true;
        }
    }
    fixed
}

/// Visits the component of `start`, and says whether anything anchors it.
fn spread(
    start: usize,
    (m, a_mat): (usize, &[i128]),
    anchored: &[bool],
    visited: &mut [bool],
    queue: &mut Vec<usize>,
) -> bool {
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
    comp_anchored
}

/// `L` (lower unit triangular, off-diagonals scaled by `FACTOR_SCALE`) and `D` (scaled by
/// `FACTOR_SCALE`).
struct Factor {
    k: usize,
    l_mat: Vec<i128>,
    d_vec: Vec<i128>,
}

impl Factor {
    /// Factorizes the rows and columns of `a_mat` that `active_idx` names.
    fn new(m: usize, a_mat: &[i128], active_idx: &[usize]) -> Factor {
        let k = active_idx.len();
        let mut factor = Factor {
            k,
            l_mat: vec![0i128; k.saturating_mul(k)],
            d_vec: vec![0i128; k],
        };
        let at = |i: usize, j: usize| {
            let gi = active_idx.get(i).copied().unwrap_or(0);
            let gj = active_idx.get(j).copied().unwrap_or(0);
            a_mat
                .get(gi.saturating_mul(m).saturating_add(gj))
                .copied()
                .unwrap_or(0)
        };
        for j in 0..k {
            let a_jj_s = mul_i128(at(j, j), FACTOR_SCALE);
            let mut sum_d = 0i128;
            let row_j = j.saturating_mul(k);
            for p in 0..j {
                let l_jp = factor.l(row_j.saturating_add(p));
                if l_jp != 0 {
                    let dp = factor.d(p);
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
            if let Some(slot) = factor.d_vec.get_mut(j) {
                *slot = dj;
            }

            for i in j.saturating_add(1)..k {
                let row_i = i.saturating_mul(k);
                let sum_l = factor.dot(row_i, row_j, j);
                let num = sub_i128(mul_i128(at(i, j), FACTOR_SCALE), sum_l);
                let l_ij = mul_div_i128(num, FACTOR_SCALE, dj);
                if let Some(slot) = factor.l_mat.get_mut(row_i.saturating_add(j)) {
                    *slot = l_ij;
                }
            }
        }
        factor
    }

    fn l(&self, at: usize) -> i128 {
        self.l_mat.get(at).copied().unwrap_or(0)
    }

    fn d(&self, at: usize) -> i128 {
        self.d_vec.get(at).copied().unwrap_or(0)
    }

    /// `sum_p L[i, p] * D[p] * L[j, p]` over the first `upto` columns, for the rows that start
    /// at `row_i` and `row_j`.
    fn dot(&self, row_i: usize, row_j: usize, upto: usize) -> i128 {
        let mut sum_l = 0i128;
        for p in 0..upto {
            let l_ip = self.l(row_i.saturating_add(p));
            if l_ip == 0 {
                continue;
            }
            let l_jp = self.l(row_j.saturating_add(p));
            if l_jp == 0 {
                continue;
            }
            let l_jp_dp = mul_div_i128(l_jp, self.d(p), FACTOR_SCALE);
            let term = mul_div_i128(l_ip, l_jp_dp, FACTOR_SCALE);
            sum_l = add_i128(sum_l, term);
        }
        sum_l
    }

    /// Two steps of iterative refinement against exact integer `A` eliminate fixed-point drift.
    fn refine(
        &self,
        (m, a_mat): (usize, &[i128]),
        active_idx: &[usize],
        b_red: &[i128],
        x_red: &mut [i128],
    ) {
        let k = self.k;
        let mut resid = vec![0i128; k];
        for _ in 0..2 {
            let mut max_abs = 0i128;
            for i in 0..k {
                let gi = active_idx.get(i).copied().unwrap_or(0);
                let ax = row_times(a_mat, gi.saturating_mul(m), active_idx, x_red);
                let r = sub_i128(b_red.get(i).copied().unwrap_or(0), ax);
                if let Some(slot) = resid.get_mut(i) {
                    *slot = r;
                }
                let abs_r = r.unsigned_abs();
                max_abs = max_abs.max(i128::try_from(abs_r).unwrap_or(i128::MAX));
            }
            if max_abs == 0 {
                break;
            }
            let delta = self.backsolve(&resid);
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
    }

    fn backsolve(&self, rhs: &[i128]) -> Vec<i128> {
        let (k, l_mat, d_vec) = (self.k, &self.l_mat, &self.d_vec);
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
}

/// The product of the row of `a_mat` that starts at `row` with `x`, over the active columns.
fn row_times(a_mat: &[i128], row: usize, active_idx: &[usize], x: &[i128]) -> i128 {
    let mut ax = 0i128;
    for (j, &gj) in active_idx.iter().enumerate() {
        let a_ij = a_mat.get(row.saturating_add(gj)).copied().unwrap_or(0);
        if a_ij != 0 {
            let xj = x.get(j).copied().unwrap_or(0);
            ax = add_i128(ax, mul_i128(a_ij, xj));
        }
    }
    ax
}

pub(super) fn add_mat(mat: &mut [i128], m: usize, row: usize, col: usize, delta: i128) {
    if let Some(slot) = mat.get_mut(row.saturating_mul(m).saturating_add(col)) {
        *slot = add_i128(*slot, delta);
    }
}
