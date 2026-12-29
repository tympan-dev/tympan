//! Stage-1 candidate generation, exact bounded branch-and-bound refinement, `--keep`
//! order-preserving placement (`spec/ArrangeGrid.als`), and finalist selection.

use std::collections::{BTreeMap, BTreeSet};

use tympan_model::figure::{Area, Areas, FlowDir, UnarrangedFigure};
use tympan_model::id::Name;

use crate::graph::{ContainerProblem, extract_hierarchy, layer_and_order};
use crate::score::{
    GridScore, SiblingEdge, estimate_height_subunits, estimate_width_subunits, score_grid,
};
use crate::{ArrangeOptions, ArrangedCandidate, BoxSize, GridPlacement, SearchResult};

/// Entry point for Stage 1 search.
pub(crate) fn run(
    unarranged: &UnarrangedFigure,
    base_sizes: &BTreeMap<Name, BoxSize>,
    target_width: Option<i32>,
    options: &ArrangeOptions,
) -> SearchResult {
    let flow = unarranged
        .parts
        .flow
        .as_ref()
        .map_or(FlowDir::Right, |f| f.value);
    let problems = extract_hierarchy(unarranged);
    let mut sizes = base_sizes.clone();
    let mut total_scored = 0usize;

    // Arrange inner containers first (fixing their best grid & updating their estimated size
    // in `sizes`), then generate multiple top finalists for the figure (or single container)
    // and combine with the top variants of inner containers.
    let mut fixed_inner: Vec<(Name, Areas, GridScore)> = Vec::new();
    let mut figure_candidates: Vec<(Areas, GridScore)> = Vec::new();

    let explicit_flow = unarranged.parts.flow.is_some();
    for problem in &problems {
        let (scored, cands) =
            arrange_container(problem, flow, explicit_flow, &sizes, target_width, options);
        total_scored = total_scored.saturating_add(scored);
        match &problem.owner {
            Some(owner) => {
                if let Some((best_areas, best_score)) = cands.first() {
                    let w = estimate_width_subunits(best_areas, &sizes).saturating_add(48 * 1024);
                    let h = estimate_height_subunits(best_areas, &sizes).saturating_add(64 * 1024);
                    sizes.insert(
                        owner.clone(),
                        BoxSize {
                            width: i32::try_from(w).unwrap_or(i32::MAX),
                            height: i32::try_from(h).unwrap_or(i32::MAX),
                        },
                    );
                    fixed_inner.push((owner.clone(), best_areas.clone(), *best_score));
                }
            }
            None => {
                figure_candidates = cands;
            }
        }
    }

    // Sort inner container placements by box declaration order for deterministic output.
    let box_order: BTreeMap<&Name, usize> = unarranged
        .parts
        .boxes
        .iter()
        .enumerate()
        .map(|(i, b)| (&b.name.value, i))
        .collect();
    fixed_inner.sort_by_key(|(name, _, _)| box_order.get(name).copied().unwrap_or(usize::MAX));

    let inner_score = fixed_inner
        .iter()
        .fold(GridScore::default(), |acc, (_, _, s)| {
            acc.saturating_add(*s)
        });

    let max_f = options.max_finalists.max(1);
    let mut finalists = Vec::with_capacity(figure_candidates.len().min(max_f));
    for (fig_areas, fig_score) in figure_candidates.into_iter().take(max_f) {
        let mut grids = Vec::with_capacity(fixed_inner.len().saturating_add(1));
        grids.push(GridPlacement {
            owner: None,
            areas: fig_areas,
        });
        for (owner, areas, _) in &fixed_inner {
            grids.push(GridPlacement {
                owner: Some(owner.clone()),
                areas: areas.clone(),
            });
        }
        finalists.push(ArrangedCandidate {
            grids,
            score: fig_score.saturating_add(inner_score),
        });
    }

    SearchResult {
        scored: total_scored,
        finalists,
    }
}

/// Generates and scores candidate `Areas` for a single container.
#[expect(
    clippy::too_many_lines,
    reason = "Stage-1 seed generation, exact B&B, and local refinement"
)]
fn arrange_container(
    problem: &ContainerProblem,
    flow: FlowDir,
    explicit_flow: bool,
    sizes: &BTreeMap<Name, BoxSize>,
    target_width: Option<i32>,
    options: &ArrangeOptions,
) -> (usize, Vec<(Areas, GridScore)>) {
    let n = problem.children.len();
    if n == 0 {
        return (0, Vec::new());
    }
    if n == 1 {
        let only = problem.children.first().cloned();
        let cells = vec![vec![only]];
        if let Ok(a) = Areas::new(cells) {
            let s = score_grid(
                &a,
                &problem.children,
                &problem.edges,
                &problem.zone_groups,
                flow,
                sizes,
                target_width,
                problem.prior.as_ref(),
            );
            return (1, vec![(a, s)]);
        }
        return (0, Vec::new());
    }

    let mut seen: BTreeSet<Vec<Vec<Option<Name>>>> = BTreeSet::new();
    let mut pool: Vec<(Areas, GridScore)> = Vec::new();
    let mut scored = 0usize;

    let mut consider = |cells: Vec<Vec<Option<Name>>>| {
        if scored >= options.node_budget {
            return;
        }
        let trimmed = trim_empty_tracks(cells);
        if !seen.insert(trimmed.clone()) {
            return;
        }
        if let Ok(areas) = Areas::new(trimmed) {
            let s = score_grid(
                &areas,
                &problem.children,
                &problem.edges,
                &problem.zone_groups,
                flow,
                sizes,
                target_width,
                problem.prior.as_ref(),
            );
            scored = scored.saturating_add(1);
            pool.push((areas, s));
        }
    };

    // Case 1: `--keep` mode with an existing prior grid covering a non-empty subset of children.
    if options.keep
        && let Some(prior) = &problem.prior
    {
        let kept_names: BTreeSet<&Name> = prior.areas().iter().map(|a| &a.name).collect();
        let missing: Vec<Name> = problem
            .children
            .iter()
            .filter(|c| !kept_names.contains(c))
            .cloned()
            .collect();
        if missing.is_empty() {
            // Everything in this container is already placed and pinned under `--keep`.
            consider(areas_to_cells(prior));
            return (scored, pool);
        }
        if !kept_names.is_empty() {
            let keep_seeds =
                build_keep_candidates(prior, &missing, &problem.children, &problem.edges, flow);
            for seed in keep_seeds {
                consider(seed);
            }
            pool.sort_by_key(|(_, s)| *s);
            pool.truncate(options.max_finalists.max(1));
            return (scored, pool);
        }
    }

    // Case 2: Full arrangement (no prior grid, or `--all`).
    let layered = layer_and_order(n, &problem.ranks, &problem.edges, &problem.zone_groups);

    // Seed 1: Direct layered placement along `flow`.
    consider(layers_to_cells(
        &layered.layers,
        &problem.children,
        flow,
        false,
    ));
    // Seed 2: Centered-span placement (widens parents over multi-child layers, e.g. stay stay / day week).
    consider(layers_to_cells(
        &layered.layers,
        &problem.children,
        flow,
        true,
    ));
    // Seed 3: Opposite orientation fallback only when the author did not state `flow` explicitly.
    if !explicit_flow {
        let alt_flow = match flow {
            FlowDir::Right => FlowDir::Down,
            FlowDir::Down => FlowDir::Right,
        };
        consider(layers_to_cells(
            &layered.layers,
            &problem.children,
            alt_flow,
            true,
        ));
    }
    // Seed 4: Compact wrapped serpentine/row grid for long chains (>= 4 layers).
    if layered.layers.len() >= 4 {
        for cols in [2usize, 3, 4] {
            if cols < n {
                consider(wrap_layers_to_cells(
                    &layered.layers,
                    &problem.children,
                    cols,
                ));
            }
        }
    }
    // Seed 5: Prior grid itself (so `--all` never does worse than the hand-written grid).
    if let Some(prior) = &problem.prior {
        let prior_names: BTreeSet<&Name> = prior.areas().iter().map(|a| &a.name).collect();
        if problem.children.iter().all(|c| prior_names.contains(c)) {
            consider(areas_to_cells(prior));
        }
    }

    // Exact bounded branch-and-bound permutation of within-layer orders for compact containers
    // (`n <= 16` and every layer has size `<= 5`).
    if n <= 16 && layered.layers.iter().all(|l| l.len() <= 5) {
        let mut perm_layers = layered.layers.clone();
        branch_and_bound_layers(
            &mut perm_layers,
            0,
            &problem.children,
            flow,
            &mut consider,
            options.node_budget / 2,
            &mut 0usize,
        );
    }

    // Collect top 4 seeds from the initial pool, then run deterministic local refinement.
    let _ = consider;
    pool.sort_by_key(|(_, s)| *s);
    let top_seeds: Vec<Areas> = pool.iter().take(4).map(|(a, _)| a.clone()).collect();
    let mut local_moves: Vec<Vec<Vec<Option<Name>>>> = Vec::new();
    for seed in &top_seeds {
        // 1. Swap pairs of equal-span boxes.
        let rects = seed.areas();
        for i in 0..rects.len() {
            for j in i.saturating_add(1)..rects.len() {
                if let (Some(a), Some(b)) = (rects.get(i), rects.get(j))
                    && a.columns == b.columns
                    && a.rows == b.rows
                {
                    let mut cells = areas_to_cells(seed);
                    swap_rects(&mut cells, a, b);
                    local_moves.push(cells);
                }
            }
        }
        // 2. Swap adjacent rows or adjacent columns.
        if seed.rows() >= 2 {
            for r in 0..seed.rows().saturating_sub(1) {
                let mut cells = areas_to_cells(seed);
                cells.swap(r, r.saturating_add(1));
                local_moves.push(cells);
            }
        }
        if seed.columns() >= 2 {
            for c in 0..seed.columns().saturating_sub(1) {
                let mut cells = areas_to_cells(seed);
                for row in &mut cells {
                    row.swap(c, c.saturating_add(1));
                }
                local_moves.push(cells);
            }
        }
        // 3. Move 1x1 box into an empty cell (if any).
        let base_cells = areas_to_cells(seed);
        let empties: Vec<(usize, usize)> = base_cells
            .iter()
            .enumerate()
            .flat_map(|(r, row)| {
                row.iter()
                    .enumerate()
                    .filter_map(move |(c, cell)| cell.is_none().then_some((r, c)))
            })
            .collect();
        if !empties.is_empty() {
            for area in rects {
                if area.columns == 1 && area.rows == 1 {
                    for &(er, ec) in empties.iter().take(8) {
                        let mut cells = base_cells.clone();
                        if let Some(src_row) = cells.get_mut(area.row)
                            && let Some(src_cell) = src_row.get_mut(area.column)
                        {
                            *src_cell = None;
                        }
                        if let Some(dst_row) = cells.get_mut(er)
                            && let Some(dst_cell) = dst_row.get_mut(ec)
                        {
                            *dst_cell = Some(area.name.clone());
                        }
                        local_moves.push(cells);
                    }
                }
            }
        }
        // 4. Expand 1x1 box into an adjacent empty cell (to centre a hub/parent).
        for area in rects {
            local_moves.extend(expand_into_empty(&base_cells, area));
        }
    }
    for cells in local_moves {
        if scored >= options.node_budget {
            break;
        }
        let trimmed = trim_empty_tracks(cells);
        if !seen.insert(trimmed.clone()) {
            continue;
        }
        if let Ok(areas) = Areas::new(trimmed) {
            let s = score_grid(
                &areas,
                &problem.children,
                &problem.edges,
                &problem.zone_groups,
                flow,
                sizes,
                target_width,
                problem.prior.as_ref(),
            );
            scored = scored.saturating_add(1);
            pool.push((areas, s));
        }
    }

    pool.sort_by_key(|(_, s)| *s);
    pool.truncate(options.max_finalists.max(1));
    (scored, pool)
}

/// Strictly order-preserving `--keep` placement (`spec/ArrangeGrid.als`):
/// keeps every previously placed box fixed in its relative row/column order while inserting
/// unplaced boxes into empty cells or newly appended tracks adjacent to their neighbours.
fn build_keep_candidates(
    prior: &Areas,
    missing: &[Name],
    children: &[Name],
    edges: &[SiblingEdge],
    flow: FlowDir,
) -> Vec<Vec<Vec<Option<Name>>>> {
    let mut out = Vec::new();
    let base = areas_to_cells(prior);

    // Strategy A: Fill existing empty cells first, then append a new column (FlowDir::Right)
    // or row (FlowDir::Down) for remaining boxes.
    out.push(place_missing_keep(
        &base, missing, children, edges, flow, true,
    ));
    // Strategy B: Always append a clean new track along `flow` (without crowding existing holes).
    out.push(place_missing_keep(
        &base, missing, children, edges, flow, false,
    ));
    // Strategy C: Append orthogonal track.
    let alt = match flow {
        FlowDir::Right => FlowDir::Down,
        FlowDir::Down => FlowDir::Right,
    };
    out.push(place_missing_keep(
        &base, missing, children, edges, alt, false,
    ));
    out
}

fn place_missing_keep(
    base: &[Vec<Option<Name>>],
    missing: &[Name],
    children: &[Name],
    edges: &[SiblingEdge],
    flow: FlowDir,
    use_holes: bool,
) -> Vec<Vec<Option<Name>>> {
    let mut cells = base.to_vec();
    for m in missing {
        let m_idx = children.iter().position(|c| c == m);
        // Find preferred `(row, col)` near any already-placed neighbour.
        let pref = m_idx.and_then(|idx| preferred_coord(&cells, idx, children, edges));
        let mut placed = false;

        if use_holes {
            let mut best_hole: Option<(usize, usize, usize)> = None;
            for (r, row) in cells.iter().enumerate() {
                for (c, cell) in row.iter().enumerate() {
                    if cell.is_none() {
                        let dist = pref.map_or(r.saturating_add(c), |(pr, pc)| {
                            r.abs_diff(pr).saturating_add(c.abs_diff(pc))
                        });
                        if best_hole.is_none_or(|(bd, _, _)| dist < bd) {
                            best_hole = Some((dist, r, c));
                        }
                    }
                }
            }
            if let Some((_, r, c)) = best_hole
                && let Some(row) = cells.get_mut(r)
                && let Some(slot) = row.get_mut(c)
            {
                *slot = Some(m.clone());
                placed = true;
            }
        }

        if !placed {
            match flow {
                FlowDir::Right => {
                    // Append a new rightmost column and place at preferred row (clamped).
                    let target_r = pref.map_or(0, |(pr, _)| pr.min(cells.len().saturating_sub(1)));
                    for (r, row) in cells.iter_mut().enumerate() {
                        row.push(if r == target_r { Some(m.clone()) } else { None });
                    }
                }
                FlowDir::Down => {
                    let cols = cells.first().map_or(1, Vec::len);
                    let target_c = pref.map_or(0, |(_, pc)| pc.min(cols.saturating_sub(1)));
                    let mut new_row = vec![None; cols];
                    if let Some(slot) = new_row.get_mut(target_c) {
                        *slot = Some(m.clone());
                    }
                    cells.push(new_row);
                }
            }
        }
    }
    cells
}

fn preferred_coord(
    cells: &[Vec<Option<Name>>],
    idx: usize,
    children: &[Name],
    edges: &[SiblingEdge],
) -> Option<(usize, usize)> {
    let mut sum_r = 0usize;
    let mut sum_c = 0usize;
    let mut cnt = 0usize;
    for e in edges {
        let other = if e.from == idx {
            e.to
        } else if e.to == idx {
            e.from
        } else {
            continue;
        };
        let Some(name) = children.get(other) else {
            continue;
        };
        for (r, row) in cells.iter().enumerate() {
            for (c, cell) in row.iter().enumerate() {
                if cell.as_ref() == Some(name) {
                    sum_r = sum_r.saturating_add(r);
                    sum_c = sum_c.saturating_add(c);
                    cnt = cnt.saturating_add(1);
                }
            }
        }
    }
    (cnt > 0).then(|| (sum_r / cnt, sum_c / cnt))
}

/// Converts ordered layers into a CSS grid matrix along `flow`.
/// When `span_centered` is true, a single-node layer spans across the full orthogonal track
/// width (producing e.g. `stay stay / day week` automatically!).
fn layers_to_cells(
    layers: &[Vec<usize>],
    nodes: &[Name],
    flow: FlowDir,
    span_centered: bool,
) -> Vec<Vec<Option<Name>>> {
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
fn wrap_layers_to_cells(
    layers: &[Vec<usize>],
    nodes: &[Name],
    cols: usize,
) -> Vec<Vec<Option<Name>>> {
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
fn branch_and_bound_layers<F>(
    layers: &mut [Vec<usize>],
    layer_idx: usize,
    nodes: &[Name],
    flow: FlowDir,
    consider: &mut F,
    limit: usize,
    visited: &mut usize,
) where
    F: FnMut(Vec<Vec<Option<Name>>>),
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

fn areas_to_cells(areas: &Areas) -> Vec<Vec<Option<Name>>> {
    let mut cells = vec![vec![None; areas.columns()]; areas.rows()];
    for r in 0..areas.rows() {
        for c in 0..areas.columns() {
            if let Some(row) = cells.get_mut(r)
                && let Some(slot) = row.get_mut(c)
            {
                *slot = areas.cell(c, r).cloned();
            }
        }
    }
    cells
}

fn swap_rects(cells: &mut [Vec<Option<Name>>], a: &Area, b: &Area) {
    for dr in 0..a.rows {
        for dc in 0..a.columns {
            if let Some(row) = cells.get_mut(a.row.saturating_add(dr))
                && let Some(slot) = row.get_mut(a.column.saturating_add(dc))
            {
                *slot = Some(b.name.clone());
            }
            if let Some(row) = cells.get_mut(b.row.saturating_add(dr))
                && let Some(slot) = row.get_mut(b.column.saturating_add(dc))
            {
                *slot = Some(a.name.clone());
            }
        }
    }
}

fn expand_into_empty(cells: &[Vec<Option<Name>>], area: &Area) -> Vec<Vec<Vec<Option<Name>>>> {
    let rows = cells.len();
    let cols = cells.first().map_or(0, Vec::len);
    let mut out = Vec::new();
    // Try expanding right by 1 col if all adjacent cells are None.
    let next_c = area.column.saturating_add(area.columns);
    if next_c < cols
        && (area.row..area.row.saturating_add(area.rows)).all(|r| {
            cells
                .get(r)
                .and_then(|row| row.get(next_c))
                .is_some_and(Option::is_none)
        })
    {
        let mut next = cells.to_vec();
        for r in area.row..area.row.saturating_add(area.rows) {
            if let Some(row) = next.get_mut(r)
                && let Some(slot) = row.get_mut(next_c)
            {
                *slot = Some(area.name.clone());
            }
        }
        out.push(next);
    }
    // Try expanding down by 1 row if all adjacent cells are None.
    let next_r = area.row.saturating_add(area.rows);
    if next_r < rows
        && (area.column..area.column.saturating_add(area.columns)).all(|c| {
            cells
                .get(next_r)
                .and_then(|row| row.get(c))
                .is_some_and(Option::is_none)
        })
    {
        let mut next = cells.to_vec();
        for c in area.column..area.column.saturating_add(area.columns) {
            if let Some(row) = next.get_mut(next_r)
                && let Some(slot) = row.get_mut(c)
            {
                *slot = Some(area.name.clone());
            }
        }
        out.push(next);
    }
    out
}

fn trim_empty_tracks(mut cells: Vec<Vec<Option<Name>>>) -> Vec<Vec<Option<Name>>> {
    cells.retain(|row| row.iter().any(Option::is_some));
    if cells.is_empty() {
        return cells;
    }
    let cols = cells.first().map_or(0, Vec::len);
    let keep_cols: Vec<usize> = (0..cols)
        .filter(|&c| {
            cells
                .iter()
                .any(|row| row.get(c).is_some_and(Option::is_some))
        })
        .collect();
    if keep_cols.len() == cols {
        return cells;
    }
    cells
        .into_iter()
        .map(|row| {
            keep_cols
                .iter()
                .map(|&c| row.get(c).cloned().flatten())
                .collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tympan_model::figure::{BoxDecl, EdgeDecl, FigureParts, Grid, KeyCard, TrackSpec};
    use tympan_model::span::{LineIndex, Located, Span};

    fn nm(s: &str) -> Name {
        Name::new(s).unwrap_or_else(|| unreachable!())
    }

    fn loc<T>(v: T) -> Located<T> {
        Located::new(v, Span::default(), String::new())
    }

    fn make_unarranged(
        flow: FlowDir,
        boxes: &[&str],
        edges: &[(&str, &str)],
        prior_areas: Option<&str>,
    ) -> UnarrangedFigure {
        let mut decls = Vec::new();
        for b in boxes {
            decls.push(BoxDecl::new(loc(nm(b)), loc((*b).to_owned())));
        }
        let edge_decls = edges
            .iter()
            .map(|(u, v)| EdgeDecl::new(Span::default(), loc(nm(u)), loc(nm(v))))
            .collect();
        let (grid_areas, has_figure_areas) = match prior_areas {
            Some(text) => {
                let cells: Vec<Vec<Option<Name>>> = text
                    .lines()
                    .filter(|l| !l.trim().is_empty())
                    .map(|l| {
                        l.split_whitespace()
                            .map(|w| if w == "." { None } else { Some(nm(w)) })
                            .collect()
                    })
                    .collect();
                (Areas::new(cells).unwrap_or_else(|_| unreachable!()), true)
            }
            None => (
                Areas::new(vec![vec![None]]).unwrap_or_else(|_| unreachable!()),
                false,
            ),
        };
        let mut parts = FigureParts {
            file: "t.toml".to_owned(),
            lines: LineIndex::new(""),
            title: None,
            subtitle: None,
            alt: None,
            kit: None,
            theme: None,
            edge_color: None,
            grid: Grid::new(loc(grid_areas)),
            boxes: decls,
            edges: edge_decls,
            zones: Vec::new(),
            callouts: Vec::new(),
            key: Vec::new(),
            key_card: KeyCard::default(),
            allows: Vec::new(),
            warning_allows: Vec::new(),
            target: None,
            math: false,
            colors: Vec::new(),
            wrap: None,
            flow: Some(loc(flow)),
            imports: Vec::new(),
            shapes: BTreeMap::default(),
            imports_digest: String::new(),
        };
        parts.grid.columns = None::<Vec<Located<TrackSpec>>>;
        UnarrangedFigure {
            parts,
            has_figure_areas,
            figure_span: Span::default(),
            embedded_charts: Vec::new(),
        }
    }

    #[test]
    fn decision_tree_centres_parent_over_two_children() {
        let u = make_unarranged(
            FlowDir::Down,
            &["stay", "day", "week"],
            &[("stay", "day"), ("stay", "week")],
            None,
        );
        let res = crate::search(&u, &BTreeMap::new(), None, &ArrangeOptions::default());
        assert!(!res.finalists.is_empty());
        let best = res
            .finalists
            .first()
            .and_then(|f| f.grids.first())
            .map(|g| &g.areas);
        assert!(best.is_some());
        if let Some(best) = best {
            assert_eq!(best.rows(), 2);
            assert_eq!(best.columns(), 2);
            assert_eq!(best.cell(0, 0).map(Name::as_str), Some("stay"));
            assert_eq!(best.cell(1, 0).map(Name::as_str), Some("stay"));
        }
    }

    #[test]
    fn keep_preserves_placed_boxes_order() {
        let u = make_unarranged(
            FlowDir::Right,
            &["a", "b", "c"],
            &[("a", "b"), ("b", "c")],
            Some("a b"),
        );
        let res = crate::search(
            &u,
            &BTreeMap::new(),
            None,
            &ArrangeOptions {
                keep: true,
                ..ArrangeOptions::default()
            },
        );
        let best = res
            .finalists
            .first()
            .and_then(|f| f.grids.first())
            .map(|g| &g.areas);
        assert!(best.is_some());
        if let Some(best) = best {
            assert_eq!(best.cell(0, 0).map(Name::as_str), Some("a"));
            assert_eq!(best.cell(1, 0).map(Name::as_str), Some("b"));
            assert_eq!(best.cell(2, 0).map(Name::as_str), Some("c"));
        }
    }

    #[test]
    fn search_is_deterministic() {
        let u = make_unarranged(
            FlowDir::Right,
            &["a", "b", "c", "d", "e"],
            &[("a", "b"), ("a", "c"), ("b", "d"), ("c", "d"), ("d", "e")],
            None,
        );
        let r1 = crate::search(&u, &BTreeMap::new(), None, &ArrangeOptions::default());
        let r2 = crate::search(&u, &BTreeMap::new(), None, &ArrangeOptions::default());
        assert_eq!(r1, r2);
    }
}
