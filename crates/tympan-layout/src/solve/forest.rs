//! The spanning forest of the active inequalities: which variables move as one block.

use super::exact::{add_i128, neg_i128};
use super::reduce::ReducedSystem;

/// Spanning-forest block decomposition for the current active inequality set.
pub(super) struct Forest {
    pub(super) num_free_blocks: usize,
    /// `None` for the pinned block, `Some(block_id)` for free blocks.
    pub(super) block_of: Vec<Option<usize>>,
    /// Exact integer offset of each super-variable relative to its block root.
    pub(super) block_off: Vec<i128>,
    /// Parent pointer in the spanning tree: `(parent_node, ineq_idx, parent_to_child)`.
    pub(super) parent: Vec<Option<(usize, usize, bool)>>,
    /// Depth of each node in its spanning tree (used for LCA path finding).
    pub(super) depth: Vec<usize>,
    /// BFS discovery order across all blocks (reverse is valid bottom-up post-order).
    pub(super) order: Vec<usize>,
}

impl Forest {
    /// Builds the spanning forest block decomposition of `system` for `active`.
    pub(super) fn new(system: &ReducedSystem, active: &[bool]) -> Forest {
        let n = system.num_groups;
        let mut adj: Vec<Vec<(usize, usize, i128, bool)>> = vec![Vec::new(); n];
        for (idx, (&is_act, ineq)) in active.iter().zip(system.ineqs.iter()).enumerate() {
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
        if let Some(pg) = system.pin_group {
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
            let Some(neighbors) = adj.get(u) else {
                continue;
            };
            for &(v, ineq_idx, delta, parent_to_child) in neighbors {
                if visited.get(v).copied().unwrap_or(true) {
                    continue;
                }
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

    /// The Lagrange multiplier of each of the `count` inequalities, from the gradient at a
    /// point: what each tree edge carries of the pull below it.
    pub(super) fn multipliers(&self, grad: Vec<i128>, count: usize) -> Vec<i128> {
        let mut lambdas = vec![0i128; count];
        let mut subtree = grad;
        for &u in self.order.iter().rev() {
            if let Some((parent_node, ineq_idx, parent_to_child)) =
                self.parent.get(u).copied().flatten()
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

/// Returns all forward-oriented active edges along the unique tree path from `from` to `to`.
pub(super) fn tree_forward_edges(forest: &Forest, from: usize, to: usize) -> Vec<usize> {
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
