//! Container hierarchy extraction, Network-Simplex tight layering, and Barycenter/Median
//! crossing minimization ([arrange RFC], #42).

use std::collections::{BTreeMap, BTreeSet};

use tympan_model::figure::{Areas, RankHint, UnarrangedFigure};
use tympan_model::id::Name;

use crate::score::SiblingEdge;

/// One container (or the top-level figure when `owner == None`) to be arranged.
#[derive(Clone, Debug)]
pub(crate) struct ContainerProblem {
    /// `None` for `[figure]`, `Some(name)` for `[box.<name>]`.
    pub owner: Option<Name>,
    /// Direct child box ids in deterministic source order.
    pub children: Vec<Name>,
    /// Rank hints aligned with `children`.
    pub ranks: Vec<Option<RankHint>>,
    /// Sibling edges lifted into this container's children.
    pub edges: Vec<SiblingEdge>,
    /// Zone membership groups (indices of `children` that share a `[zone.*]`).
    pub zone_groups: Vec<Vec<usize>>,
    /// Existing `areas` if this container already stated one.
    pub prior: Option<Areas>,
}

struct LiftedEdge {
    from: Name,
    to: Name,
    directed: bool,
    from_slot: Option<usize>,
    to_slot: Option<usize>,
}

/// Extracts all containers (innermost-first post-order, figure last) from `unarranged`.
#[expect(
    clippy::too_many_lines,
    reason = "extracts container hierarchy, lifted edges, and post-order"
)]
#[must_use]
pub(crate) fn extract_hierarchy(unarranged: &UnarrangedFigure) -> Vec<ContainerProblem> {
    let parts = &unarranged.parts;
    let mut parent_of: BTreeMap<Name, Name> = BTreeMap::new();
    let mut container_children: BTreeMap<Name, Vec<Name>> = BTreeMap::new();
    let mut prior_of: BTreeMap<Name, Areas> = BTreeMap::new();

    // Collect declared container memberships from both existing `container.grid.areas` and `holds`.
    for decl in &parts.boxes {
        let mut kids = Vec::new();
        let mut seen = BTreeSet::new();
        if let Some(container) = &decl.container {
            prior_of.insert(decl.name.value.clone(), container.grid.areas.value.clone());
            for area in container.grid.areas.value.areas() {
                if seen.insert(area.name.clone()) {
                    kids.push(area.name.clone());
                }
            }
        }
        for held in &decl.holds {
            if seen.insert(held.value.clone()) {
                kids.push(held.value.clone());
            }
        }
        if !kids.is_empty() {
            for kid in &kids {
                parent_of
                    .entry(kid.clone())
                    .or_insert_with(|| decl.name.value.clone());
            }
            container_children.insert(decl.name.value.clone(), kids);
        }
    }

    // Top-level children: every box with no container parent.
    let mut top_children = Vec::new();
    for decl in &parts.boxes {
        if !parent_of.contains_key(&decl.name.value) {
            top_children.push(decl.name.value.clone());
        }
    }

    let rank_of: BTreeMap<Name, RankHint> = parts
        .boxes
        .iter()
        .filter_map(|b| b.rank.as_ref().map(|r| (b.name.value.clone(), r.value)))
        .collect();

    // Map `(box_name, slot_id) -> 0-based row index` so lifted edges know vertical port order.
    let mut slot_index: BTreeMap<(Name, String), usize> = BTreeMap::new();
    for decl in &parts.boxes {
        if let Some(slots) = &decl.slots {
            for (r, row) in slots.rows.iter().enumerate() {
                if let tympan_model::figure::SlotRow::Item { id: Some(id), .. } = &row.value {
                    slot_index.insert((decl.name.value.clone(), id.as_str().to_owned()), r);
                }
            }
        }
        if let Some(table) = &decl.table {
            for (r, row) in table.rows().enumerate() {
                slot_index.insert((decl.name.value.clone(), row.name.value.clone()), r);
            }
        }
    }

    // Lift every edge to its lowest common ancestor container.
    let mut lifted: BTreeMap<Option<Name>, Vec<LiftedEdge>> = BTreeMap::new();
    for edge in &parts.edges {
        if edge.from.value == edge.to.value {
            continue;
        }
        let chain_a = ancestor_chain(&edge.from.value, &parent_of);
        let chain_b = ancestor_chain(&edge.to.value, &parent_of);
        if let Some((owner, child_a, child_b)) = lowest_common_pair(&chain_a, &chain_b) {
            let directed = !edge.quiet;
            let from_slot = edge.from_row.as_ref().and_then(|r| {
                slot_index
                    .get(&(edge.from.value.clone(), r.value.clone()))
                    .copied()
            });
            let to_slot = edge.to_row.as_ref().and_then(|r| {
                slot_index
                    .get(&(edge.to.value.clone(), r.value.clone()))
                    .copied()
            });
            lifted.entry(owner).or_default().push(LiftedEdge {
                from: child_a,
                to: child_b,
                directed,
                from_slot,
                to_slot,
            });
        }
    }

    // Post-order traversal: innermost containers first, figure last.
    let mut order: Vec<Option<Name>> = Vec::new();
    let mut visited: BTreeSet<Option<Name>> = BTreeSet::new();
    let mut stack: Vec<(Option<Name>, bool)> = vec![(None, false)];
    while let Some((node, expanded)) = stack.pop() {
        if expanded {
            order.push(node);
            continue;
        }
        if !visited.insert(node.clone()) {
            continue;
        }
        stack.push((node.clone(), true));
        let kids = match &node {
            None => &top_children,
            Some(c) => container_children.get(c).map_or(&[][..], Vec::as_slice),
        };
        for kid in kids.iter().rev() {
            if container_children.contains_key(kid) {
                stack.push((Some(kid.clone()), false));
            }
        }
    }

    let mut problems = Vec::with_capacity(order.len());
    for owner in order {
        let children = match &owner {
            None => top_children.clone(),
            Some(c) => container_children.get(c).cloned().unwrap_or_default(),
        };
        let ranks = children
            .iter()
            .map(|c| rank_of.get(c).copied())
            .collect::<Vec<_>>();
        let mut edges = Vec::new();
        if let Some(raw_edges) = lifted.get(&owner) {
            for le in raw_edges {
                if let (Some(from), Some(to)) = (
                    children.iter().position(|c| c == &le.from),
                    children.iter().position(|c| c == &le.to),
                ) && from != to
                {
                    let e = SiblingEdge {
                        from,
                        to,
                        directed: le.directed,
                        from_slot: le.from_slot,
                        to_slot: le.to_slot,
                    };
                    if !edges.contains(&e) {
                        edges.push(e);
                    }
                }
            }
        }
        let mut zone_groups = Vec::new();
        for zone in &parts.zones {
            let members: Vec<usize> = zone
                .over
                .iter()
                .filter_map(|m| children.iter().position(|c| c == &m.value))
                .collect();
            if members.len() >= 2 {
                zone_groups.push(members);
            }
        }
        let prior = match &owner {
            None if unarranged.has_figure_areas => Some(parts.grid.areas.value.clone()),
            None => None,
            Some(c) => prior_of.get(c).cloned(),
        };
        problems.push(ContainerProblem {
            owner,
            children,
            ranks,
            edges,
            zone_groups,
            prior,
        });
    }
    problems
}

/// Returns `[root_child, ..., node]` from outermost container downward.
fn ancestor_chain(node: &Name, parent_of: &BTreeMap<Name, Name>) -> Vec<Name> {
    let mut chain = vec![node.clone()];
    let mut cur = node;
    let mut seen = BTreeSet::new();
    seen.insert(cur.clone());
    while let Some(p) = parent_of.get(cur) {
        if !seen.insert(p.clone()) {
            break;
        }
        chain.push(p.clone());
        cur = p;
    }
    chain.reverse();
    chain
}

/// Finds the lowest common container and its two distinct child ancestors for `a` and `b`.
fn lowest_common_pair(a: &[Name], b: &[Name]) -> Option<(Option<Name>, Name, Name)> {
    let mut i = 0usize;
    while i < a.len() && i < b.len() && a.get(i) == b.get(i) {
        i = i.saturating_add(1);
    }
    let child_a = a.get(i)?.clone();
    let child_b = b.get(i)?.clone();
    let owner = if i == 0 {
        None
    } else {
        a.get(i.saturating_sub(1)).cloned()
    };
    Some((owner, child_a, child_b))
}

/// Layered graph produced by Network-Simplex tight ranking + Barycenter/Median ordering.
#[derive(Clone, Debug)]
pub(crate) struct Layered {
    /// Ordered node indices in each layer (`layers[r]` is rank `r`).
    pub layers: Vec<Vec<usize>>,
}

/// Computes tight deterministic ranks and crossing-minimized layer orders for `n` nodes.
#[expect(
    clippy::too_many_lines,
    reason = "runs DAG orientation, tight layering, and barycenter sweeps"
)]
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

    // Step 2: Longest-path initial ranks, then Network-Simplex tight-span pull-forward pass.
    let mut rank = vec![0usize; n];
    for _ in 0..n {
        let mut changed = false;
        for &(u, v) in &dag {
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

    // Tight-span pull-forward (Network-Simplex optimality for trees & DAG chains):
    // pull nodes with out-degree > in-degree (or no incoming edges) as close as possible to their
    // earliest successor without violating `RankHint::First`.
    let mut in_deg = vec![0usize; n];
    let mut out_adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    for &(u, v) in &dag {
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
            if outs.is_empty() {
                continue;
            }
            let min_succ = outs
                .iter()
                .filter_map(|&v| rank.get(v).copied())
                .min()
                .unwrap_or(0);
            let cur = rank.get(u).copied().unwrap_or(0);
            let target = min_succ.saturating_sub(1);
            let deg_in = in_deg.get(u).copied().unwrap_or(0);
            if target > cur
                && (deg_in == 0 || outs.len() >= deg_in)
                && let Some(slot) = rank.get_mut(u)
            {
                *slot = target;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }

    // Enforce explicit RankHint::First and RankHint::Last.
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

    // Compress any empty ranks while preserving order.
    let used_ranks: Vec<usize> = {
        let set: BTreeSet<usize> = rank.iter().copied().collect();
        set.into_iter().collect()
    };
    let mut layers: Vec<Vec<usize>> = vec![Vec::new(); used_ranks.len()];
    for u in 0..n {
        let r = rank.get(u).copied().unwrap_or(0);
        if let Some(pos) = used_ranks.iter().position(|&ur| ur == r)
            && let Some(layer) = layers.get_mut(pos)
        {
            layer.push(u);
        }
    }

    // Step 3: Barycenter / Median crossing-minimization sweeps (4 alternating passes),
    // breaking ties by slot-row port order so row-port edges never cross unnecessarily.
    let mut neighbors_prev: Vec<Vec<(usize, Option<usize>)>> = vec![Vec::new(); n];
    let mut neighbors_next: Vec<Vec<(usize, Option<usize>)>> = vec![Vec::new(); n];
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

    let mut pos_in_layer = vec![0usize; n];
    refresh_positions(&layers, &mut pos_in_layer);

    for _ in 0..4 {
        // Forward sweep: order layer `l` by barycenter of neighbours in layer `l - 1`.
        for l in 1..layers.len() {
            let prev_nodes: BTreeSet<usize> = layers
                .get(l.saturating_sub(1))
                .into_iter()
                .flatten()
                .copied()
                .collect();
            if let Some(layer) = layers.get_mut(l) {
                sort_layer_by_barycenter(layer, &neighbors_prev, &prev_nodes, &pos_in_layer);
            }
            refresh_positions(&layers, &mut pos_in_layer);
        }
        // Backward sweep: order layer `l` by barycenter of neighbours in layer `l + 1`.
        for l in (0..layers.len().saturating_sub(1)).rev() {
            let next_nodes: BTreeSet<usize> = layers
                .get(l.saturating_add(1))
                .into_iter()
                .flatten()
                .copied()
                .collect();
            if let Some(layer) = layers.get_mut(l) {
                sort_layer_by_barycenter(layer, &neighbors_next, &next_nodes, &pos_in_layer);
            }
            refresh_positions(&layers, &mut pos_in_layer);
        }
    }

    // Keep zone members contiguous within each layer so `[zone.*]` backdrops never swallow
    // unrelated siblings placed between them.
    for group in zone_groups {
        for layer in &mut layers {
            let in_layer: Vec<usize> = layer
                .iter()
                .copied()
                .filter(|u| group.contains(u))
                .collect();
            if in_layer.len() >= 2
                && let Some(first_pos) = layer.iter().position(|u| group.contains(u))
            {
                let mut rebuilt = Vec::with_capacity(layer.len());
                let mut inserted = false;
                for (i, &u) in layer.iter().enumerate() {
                    if i == first_pos && !inserted {
                        rebuilt.extend_from_slice(&in_layer);
                        inserted = true;
                    }
                    if !group.contains(&u) {
                        rebuilt.push(u);
                    }
                }
                *layer = rebuilt;
            }
        }
    }

    Layered { layers }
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
