//! One container: seed grids from its layering, or from what is pinned, then refine them.

use std::collections::{BTreeMap, BTreeSet};

use tympan_model::figure::{Areas, FlowDir};
use tympan_model::id::Name;

use super::cells::areas_to_cells;
use super::keep::build_keep_candidates;
use super::pool::Pool;
use super::refine::local_moves;
use super::seeds::{branch_and_bound_layers, layers_to_cells, wrap_layers_to_cells};
use crate::graph::{ContainerProblem, layer_and_order};
use crate::score::{GridScore, Scoring};
use crate::{ArrangeOptions, BoxSize};

/// What every container of one figure is arranged by.
pub(super) struct Arranger<'a> {
    pub(super) flow: FlowDir,
    pub(super) explicit_flow: bool,
    pub(super) target_width: Option<i32>,
    pub(super) options: &'a ArrangeOptions,
}

impl Arranger<'_> {
    /// Generates and scores candidate `Areas` for a single container.
    pub(super) fn arrange_container(
        &self,
        problem: &ContainerProblem,
        sizes: &BTreeMap<Name, BoxSize>,
    ) -> (usize, Vec<(Areas, GridScore)>) {
        let n = problem.children.len();
        if n == 0 {
            return (0, Vec::new());
        }
        let scoring = Scoring {
            nodes: &problem.children,
            edges: &problem.edges,
            zone_groups: &problem.zone_groups,
            flow: self.flow,
            sizes,
            target_width: self.target_width,
            prior: problem.prior.as_ref(),
        };
        if n == 1 {
            let only = problem.children.first().cloned();
            let cells = vec![vec![only]];
            if let Ok(a) = Areas::new(cells) {
                let s = scoring.score(&a);
                return (1, vec![(a, s)]);
            }
            return (0, Vec::new());
        }

        let mut pool = Pool::new(scoring, self.options.node_budget);
        let max_finalists = self.options.max_finalists.max(1);

        // Case 1: `--keep` mode with an existing prior grid covering a non-empty subset of children.
        if self.options.keep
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
                pool.consider(areas_to_cells(prior));
                return pool.all();
            }
            if !kept_names.is_empty() {
                let keep_seeds = build_keep_candidates(
                    prior,
                    &missing,
                    &problem.children,
                    &problem.edges,
                    self.flow,
                );
                for seed in keep_seeds {
                    pool.consider(seed);
                }
                return pool.finalists(max_finalists);
            }
        }

        // Case 2: Full arrangement (no prior grid, or `--all`).
        self.full(problem, &mut pool);

        // Collect top 4 seeds from the initial pool, then run deterministic local refinement.
        for cells in local_moves(&pool.best(4)) {
            pool.consider(cells);
        }

        pool.finalists(max_finalists)
    }

    /// The seeds of a full arrangement, and the orders within its layers.
    fn full(&self, problem: &ContainerProblem, pool: &mut Pool<'_>) {
        let n = problem.children.len();
        let flow = self.flow;
        let layered = layer_and_order(n, &problem.ranks, &problem.edges, &problem.zone_groups);
        let layers = &layered.layers;
        let nodes = &problem.children;

        // Seed 1: Direct layered placement along `flow`.
        pool.consider(layers_to_cells(layers, nodes, flow, false));
        // Seed 2: Centered-span placement (widens parents over multi-child layers, e.g. stay stay / day week).
        pool.consider(layers_to_cells(layers, nodes, flow, true));
        // Seed 3: Opposite orientation fallback only when the author did not state `flow` explicitly.
        if !self.explicit_flow {
            let alt_flow = match flow {
                FlowDir::Right => FlowDir::Down,
                FlowDir::Down => FlowDir::Right,
            };
            pool.consider(layers_to_cells(layers, nodes, alt_flow, true));
        }
        // Seed 4: Compact wrapped serpentine/row grid for long chains (>= 4 layers).
        if layers.len() >= 4 {
            for cols in [2usize, 3, 4] {
                if cols < n {
                    pool.consider(wrap_layers_to_cells(layers, nodes, cols));
                }
            }
        }
        // Seed 5: Prior grid itself (so `--all` never does worse than the hand-written grid).
        if let Some(prior) = &problem.prior {
            let prior_names: BTreeSet<&Name> = prior.areas().iter().map(|a| &a.name).collect();
            if nodes.iter().all(|c| prior_names.contains(c)) {
                pool.consider(areas_to_cells(prior));
            }
        }

        // Exact bounded branch-and-bound permutation of within-layer orders for compact containers
        // (`n <= 16` and every layer has size `<= 5`).
        if n <= 16 && layers.iter().all(|l| l.len() <= 5) {
            let mut perm_layers = layers.clone();
            branch_and_bound_layers(
                &mut perm_layers,
                0,
                nodes,
                flow,
                &mut |cells| pool.consider(cells),
                self.options.node_budget / 2,
                &mut 0usize,
            );
        }
    }
}
