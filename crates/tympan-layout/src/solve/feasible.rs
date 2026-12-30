//! Whether the hard constraints can be met at all: the variables they name, and the longest
//! paths through them.

use super::exact::{add_i128, neg_i128, sub_i128};
use super::{HardConstraint, SolveError, Solver, Var};

pub(super) fn validate_vars(solver: &Solver) -> Result<(), SolveError> {
    let check = |v: Var| {
        if v.0 < solver.var_count {
            Ok(())
        } else {
            Err(SolveError::InvalidVar(v.0))
        }
    };
    for hc in &solver.hard {
        match *hc {
            HardConstraint::Sep(c) => {
                check(c.left)?;
                check(c.right)?;
            }
            HardConstraint::Pin { var, .. } => check(var)?,
        }
    }
    for t in &solver.objective.desired {
        check(t.var)?;
    }
    for s in &solver.objective.springs {
        check(s.a)?;
        check(s.b)?;
    }
    for c in &solver.objective.centers {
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
pub(super) fn potentials(
    hard: &[HardConstraint],
    var_count: usize,
) -> Result<Vec<i128>, SolveError> {
    let anchor = var_count;
    let nodes = anchor.saturating_add(1);

    let edges = difference_edges(hard, anchor);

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

/// The directed edges `(from, to, weight, constraint)` for `x[from] + weight <= x[to]`.
fn difference_edges(hard: &[HardConstraint], anchor: usize) -> Vec<(usize, usize, i128, usize)> {
    let mut edges: Vec<(usize, usize, i128, usize)> =
        Vec::with_capacity(hard.len().saturating_mul(2));
    for (idx, hc) in hard.iter().enumerate() {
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
    edges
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
