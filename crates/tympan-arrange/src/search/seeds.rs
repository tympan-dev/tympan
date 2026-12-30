//! Grids made from a layering: along the flow, wrapped, and in other orders within layers.

use tympan_model::figure::FlowDir;
use tympan_model::id::Name;

use super::cells::Cells;

/// Converts ordered layers into a CSS grid matrix along `flow`.
/// When `span_centered` is true, a single-node layer spans across the full orthogonal track
/// width (producing e.g. `stay stay / day week` automatically!).
pub(super) fn layers_to_cells(
    layers: &[Vec<usize>],
    nodes: &[Name],
    flow: FlowDir,
    span_centered: bool,
) -> Cells {
    let num_layers = layers.len().max(1);
    let max_breadth = layers.iter().map(Vec::len).max().unwrap_or(1).max(1);

    let (rows, cols) = match flow {
        FlowDir::Right => (max_breadth, num_layers),
        FlowDir::Down => (num_layers, max_breadth),
    };
    let mut cells = vec![vec![None; cols]; rows];

    for (l, layer) in layers.iter().enumerate() {
        let k = layer.len();
        if k == 0 {
            continue;
        }
        if span_centered && k == 1 && max_breadth > 1 {
            let name = layer.first().and_then(|&idx| nodes.get(idx)).cloned();
            for b in 0..max_breadth {
                let (r, c) = match flow {
                    FlowDir::Right => (b, l),
                    FlowDir::Down => (l, b),
                };
                if let Some(row) = cells.get_mut(r)
                    && let Some(slot) = row.get_mut(c)
                {
                    slot.clone_from(&name);
                }
            }
        } else {
            // Distribute `k` items symmetrically across `max_breadth` slots.
            let offset = max_breadth.saturating_sub(k) / 2;
            for (i, &idx) in layer.iter().enumerate() {
                let b = offset.saturating_add(i);
                let (r, c) = match flow {
                    FlowDir::Right => (b, l),
                    FlowDir::Down => (l, b),
                };
                if let Some(row) = cells.get_mut(r)
                    && let Some(slot) = row.get_mut(c)
                {
                    *slot = nodes.get(idx).cloned();
                }
            }
        }
    }
    cells
}

/// Wraps ordered nodes into rows of width `cols` (serpentine-free left-to-right reading rows).
pub(super) fn wrap_layers_to_cells(layers: &[Vec<usize>], nodes: &[Name], cols: usize) -> Cells {
    let flat: Vec<usize> = layers.iter().flatten().copied().collect();
    let cols = cols.max(1);
    let rows = flat.len().div_ceil(cols).max(1);
    let mut cells = vec![vec![None; cols]; rows];
    for (i, idx) in flat.into_iter().enumerate() {
        let r = i / cols;
        let c = i % cols;
        if let Some(row) = cells.get_mut(r)
            && let Some(slot) = row.get_mut(c)
        {
            *slot = nodes.get(idx).cloned();
        }
    }
    cells
}

/// Exact bounded branch-and-bound over within-layer permutations for compact grids.
pub(super) fn branch_and_bound_layers<F>(
    layers: &mut [Vec<usize>],
    layer_idx: usize,
    nodes: &[Name],
    flow: FlowDir,
    consider: &mut F,
    limit: usize,
    visited: &mut usize,
) where
    F: FnMut(Cells),
{
    if *visited >= limit {
        return;
    }
    if layer_idx >= layers.len() {
        *visited = visited.saturating_add(1);
        consider(layers_to_cells(layers, nodes, flow, true));
        consider(layers_to_cells(layers, nodes, flow, false));
        return;
    }
    let len = layers.get(layer_idx).map_or(0, Vec::len);
    if len <= 1 {
        branch_and_bound_layers(
            layers,
            layer_idx.saturating_add(1),
            nodes,
            flow,
            consider,
            limit,
            visited,
        );
        return;
    }
    // Explore original order plus pairwise transpositions (and full permutations for len <= 3).
    let orig = layers.get(layer_idx).cloned().unwrap_or_default();
    let perms = layer_permutations(&orig);
    for p in perms {
        if *visited >= limit {
            break;
        }
        if let Some(slot) = layers.get_mut(layer_idx) {
            *slot = p;
        }
        branch_and_bound_layers(
            layers,
            layer_idx.saturating_add(1),
            nodes,
            flow,
            consider,
            limit,
            visited,
        );
    }
    if let Some(slot) = layers.get_mut(layer_idx) {
        *slot = orig;
    }
}

fn layer_permutations(items: &[usize]) -> Vec<Vec<usize>> {
    match items {
        [] => vec![Vec::new()],
        [a] => vec![vec![*a]],
        [a, b] => vec![vec![*a, *b], vec![*b, *a]],
        [a, b, c] => vec![
            vec![*a, *b, *c],
            vec![*a, *c, *b],
            vec![*b, *a, *c],
            vec![*b, *c, *a],
            vec![*c, *a, *b],
            vec![*c, *b, *a],
        ],
        many => {
            let mut out = vec![many.to_vec()];
            for i in 0..many.len() {
                for j in i.saturating_add(1)..many.len() {
                    let mut swapped = many.to_vec();
                    swapped.swap(i, j);
                    out.push(swapped);
                }
            }
            out
        }
    }
}
