//! Network-Simplex tight layering and Barycenter/Median crossing minimization.

use std::collections::BTreeSet;

use tympan_model::figure::RankHint;

use crate::score::SiblingEdge;

/// Layered graph produced by Network-Simplex tight ranking + Barycenter/Median ordering.
#[derive(Clone, Debug)]
pub(crate) struct Layered {
    /// Ordered node indices in each layer (`layers[r]` is rank `r`).
    pub layers: Vec<Vec<usize>>,
}

/// Computes tight deterministic ranks and crossing-minimized layer orders for `n` nodes.
#[must_use]
pub(crate) fn layer_and_order(
    n: usize,
    ranks_hint: &[Option<RankHint>],
    edges: &[SiblingEdge],
    zone_groups: &[Vec<usize>],
) -> Layered {
    if n == 0 {
        return Layered { layers: Vec::new() };
    }
    // Step 1: Build DAG edges by breaking cycles deterministically (respecting RankHint & source order).
    let dag = acyclic(n, ranks_hint, edges);
    // Step 2: Longest-path initial ranks, then Network-Simplex tight-span pull-forward pass.
    let mut rank = longest_path(n, &dag);
    pull_forward(&mut rank, &dag, ranks_hint);
    pin_hinted(&mut rank, ranks_hint);
    let mut layers = compressed(&rank);
    // Step 3: Barycenter / Median crossing-minimization sweeps (4 alternating passes),
    // breaking ties by slot-row port order so row-port edges never cross unnecessarily.
    reduce_crossings(&mut layers, n, edges);
    // Keep zone members contiguous within each layer so `[zone.*]` backdrops never swallow
    // unrelated siblings placed between them.
    for group in zone_groups {
        for layer in &mut layers {
            keep_together(layer, group);
        }
    }
    Layered { layers }
}

/// The edges as arcs of a graph without cycles: one that would close a cycle is left out.
fn acyclic(
    n: usize,
    ranks_hint: &[Option<RankHint>],
    edges: &[SiblingEdge],
) -> Vec<(usize, usize)> {
    let mut dag: Vec<(usize, usize)> = Vec::new();
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    for e in edges {
        let (u, v) = orient_edge(e, ranks_hint);
        if u == v || reaches(&adj, v, u) {
            continue;
        }
        if let Some(list) = adj.get_mut(u)
            && !list.contains(&v)
        {
            list.push(v);
            dag.push((u, v));
        }
    }
    dag
}

fn longest_path(n: usize, dag: &[(usize, usize)]) -> Vec<usize> {
    let mut rank = vec![0usize; n];
    for _ in 0..n {
        let mut changed = false;
        for &(u, v) in dag {
            let ru = rank.get(u).copied().unwrap_or(0);
            let rv = rank.get(v).copied().unwrap_or(0);
            if rv <= ru
                && let Some(slot) = rank.get_mut(v)
            {
                *slot = ru.saturating_add(1);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    rank
}

/// Tight-span pull-forward (Network-Simplex optimality for trees & DAG chains):
/// pull nodes with out-degree > in-degree (or no incoming edges) as close as possible to their
/// earliest successor without violating `RankHint::First`.
fn pull_forward(rank: &mut [usize], dag: &[(usize, usize)], ranks_hint: &[Option<RankHint>]) {
    let n = rank.len();
    let mut in_deg = vec![0usize; n];
    let mut out_adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    for &(u, v) in dag {
        if let Some(d) = in_deg.get_mut(v) {
            *d = d.saturating_add(1);
        }
        if let Some(o) = out_adj.get_mut(u) {
            o.push(v);
        }
    }
    for _ in 0..n {
        let mut changed = false;
        for u in 0..n {
            if ranks_hint.get(u).copied().flatten() == Some(RankHint::First) {
                continue;
            }
            let Some(outs) = out_adj.get(u) else {
                continue;
            };
            let deg_in = in_deg.get(u).copied().unwrap_or(0);
            changed |= pull_one(rank, u, outs, deg_in);
        }
        if !changed {
            break;
        }
    }
}

/// Moves `u` up to just before its earliest successor, if it may; `true` if it moved.
fn pull_one(rank: &mut [usize], u: usize, outs: &[usize], deg_in: usize) -> bool {
    if outs.is_empty() {
        return false;
    }
    let min_succ = outs
        .iter()
        .filter_map(|&v| rank.get(v).copied())
        .min()
        .unwrap_or(0);
    let cur = rank.get(u).copied().unwrap_or(0);
    let target = min_succ.saturating_sub(1);
    if target > cur
        && (deg_in == 0 || outs.len() >= deg_in)
        && let Some(slot) = rank.get_mut(u)
    {
        *slot = target;
        return true;
    }
    false
}

/// Enforce explicit `RankHint::First` and `RankHint::Last`.
fn pin_hinted(rank: &mut [usize], ranks_hint: &[Option<RankHint>]) {
    let max_rank = rank.iter().copied().max().unwrap_or(0);
    for (u, hint) in ranks_hint.iter().enumerate() {
        match hint {
            Some(RankHint::First) => {
                if let Some(slot) = rank.get_mut(u) {
                    *slot = 0;
                }
            }
            Some(RankHint::Last) => {
                if let Some(slot) = rank.get_mut(u) {
                    *slot = max_rank;
                }
            }
            None => {}
        }
    }
}

/// Compress any empty ranks while preserving order.
fn compressed(rank: &[usize]) -> Vec<Vec<usize>> {
    let used_ranks: Vec<usize> = {
        let set: BTreeSet<usize> = rank.iter().copied().collect();
        set.into_iter().collect()
    };
    let mut layers: Vec<Vec<usize>> = vec![Vec::new(); used_ranks.len()];
    for (u, &r) in rank.iter().enumerate() {
        if let Some(pos) = used_ranks.iter().position(|&ur| ur == r)
            && let Some(layer) = layers.get_mut(pos)
        {
            layer.push(u);
        }
    }
    layers
}

/// Who is beside each node, with the slot row on their side of the edge.
type Neighbours = Vec<Vec<(usize, Option<usize>)>>;

/// The nodes before and after each node; an undirected edge counts both ways.
fn neighbours(n: usize, edges: &[SiblingEdge]) -> (Neighbours, Neighbours) {
    let mut neighbors_prev: Neighbours = vec![Vec::new(); n];
    let mut neighbors_next: Neighbours = vec![Vec::new(); n];
    for e in edges {
        if let Some(list) = neighbors_next.get_mut(e.from) {
            list.push((e.to, e.to_slot));
        }
        if let Some(list) = neighbors_prev.get_mut(e.to) {
            list.push((e.from, e.from_slot));
        }
        if !e.directed {
            if let Some(list) = neighbors_next.get_mut(e.to) {
                list.push((e.from, e.from_slot));
            }
            if let Some(list) = neighbors_prev.get_mut(e.from) {
                list.push((e.to, e.to_slot));
            }
        }
    }
    (neighbors_prev, neighbors_next)
}

fn reduce_crossings(layers: &mut [Vec<usize>], n: usize, edges: &[SiblingEdge]) {
    let (neighbors_prev, neighbors_next) = neighbours(n, edges);
    let mut pos_in_layer = vec![0usize; n];
    refresh_positions(layers, &mut pos_in_layer);

    for _ in 0..4 {
        // Forward sweep: order layer `l` by barycenter of neighbours in layer `l - 1`.
        for l in 1..layers.len() {
            sweep(
                layers,
                l,
                l.saturating_sub(1),
                &neighbors_prev,
                &mut pos_in_layer,
            );
        }
        // Backward sweep: order layer `l` by barycenter of neighbours in layer `l + 1`.
        for l in (0..layers.len().saturating_sub(1)).rev() {
            sweep(
                layers,
                l,
                l.saturating_add(1),
                &neighbors_next,
                &mut pos_in_layer,
            );
        }
    }
}

/// Orders layer `l` by where its `neighbours` stand in layer `beside`.
fn sweep(
    layers: &mut [Vec<usize>],
    l: usize,
    beside: usize,
    neighbours: &Neighbours,
    pos_in_layer: &mut [usize],
) {
    let reference: BTreeSet<usize> = layers.get(beside).into_iter().flatten().copied().collect();
    if let Some(layer) = layers.get_mut(l) {
        sort_layer_by_barycenter(layer, neighbours, &reference, pos_in_layer);
    }
    refresh_positions(layers, pos_in_layer);
}

/// Moves the members of `group` in `layer` together, to where the first of them stands.
fn keep_together(layer: &mut Vec<usize>, group: &[usize]) {
    let in_layer: Vec<usize> = layer
        .iter()
        .copied()
        .filter(|u| group.contains(u))
        .collect();
    if in_layer.len() < 2 {
        return;
    }
    let Some(first_pos) = layer.iter().position(|u| group.contains(u)) else {
        return;
    };
    let mut rebuilt = Vec::with_capacity(layer.len());
    for (i, &u) in layer.iter().enumerate() {
        if i == first_pos {
            rebuilt.extend_from_slice(&in_layer);
        }
        if !group.contains(&u) {
            rebuilt.push(u);
        }
    }
    *layer = rebuilt;
}

fn orient_edge(e: &SiblingEdge, ranks_hint: &[Option<RankHint>]) -> (usize, usize) {
    if e.directed {
        return (e.from, e.to);
    }
    let hf = ranks_hint.get(e.from).copied().flatten();
    let ht = ranks_hint.get(e.to).copied().flatten();
    if ht == Some(RankHint::First) || hf == Some(RankHint::Last) {
        (e.to, e.from)
    } else if hf == Some(RankHint::First) || ht == Some(RankHint::Last) || e.from < e.to {
        (e.from, e.to)
    } else {
        (e.to, e.from)
    }
}

fn reaches(adj: &[Vec<usize>], start: usize, goal: usize) -> bool {
    let mut visited = vec![false; adj.len()];
    let mut stack = vec![start];
    while let Some(u) = stack.pop() {
        if u == goal {
            return true;
        }
        if visited.get(u).copied().unwrap_or(true) {
            continue;
        }
        if let Some(slot) = visited.get_mut(u) {
            *slot = true;
        }
        if let Some(nexts) = adj.get(u) {
            stack.extend(nexts.iter().copied());
        }
    }
    false
}

fn refresh_positions(layers: &[Vec<usize>], pos: &mut [usize]) {
    for layer in layers {
        for (i, &u) in layer.iter().enumerate() {
            if let Some(slot) = pos.get_mut(u) {
                *slot = i;
            }
        }
    }
}

fn sort_layer_by_barycenter(
    layer: &mut [usize],
    neighbors: &[Vec<(usize, Option<usize>)>],
    ref_layer: &BTreeSet<usize>,
    pos: &[usize],
) {
    // Exact integer rational comparison: `(pos * 1024 + slot * 64) / count` so multiple edges
    // into/out of one slots card preserve the card's vertical row order cleanly.
    let key = |u: usize| -> (usize, usize) {
        let mut sum = 0usize;
        let mut cnt = 0usize;
        if let Some(ns) = neighbors.get(u) {
            for &(v, slot) in ns {
                if ref_layer.contains(&v) {
                    let base = pos.get(v).copied().unwrap_or(0).saturating_mul(1024);
                    let row_bias = slot.unwrap_or(0).saturating_mul(64);
                    sum = sum.saturating_add(base).saturating_add(row_bias);
                    cnt = cnt.saturating_add(1);
                }
            }
        }
        if cnt == 0 {
            let cur = pos.get(u).copied().unwrap_or(0);
            (cur.saturating_mul(1024), u)
        } else {
            (sum.saturating_div(cnt), u)
        }
    };
    layer.sort_by_key(|&u| key(u));
}
