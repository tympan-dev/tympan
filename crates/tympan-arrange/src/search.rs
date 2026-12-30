//! Stage-1 candidate generation, exact bounded branch-and-bound refinement, `--keep`
//! order-preserving placement (`spec/ArrangeGrid.als`), and finalist selection.

mod cells;
mod container;
mod keep;
mod pool;
mod refine;
mod seeds;

use std::collections::BTreeMap;

use tympan_model::figure::{Areas, FlowDir, UnarrangedFigure};
use tympan_model::id::Name;

use crate::graph::extract_hierarchy;
use crate::score::{GridScore, estimate_height_subunits, estimate_width_subunits};
use crate::{ArrangeOptions, ArrangedCandidate, BoxSize, GridPlacement, SearchResult};
use container::Arranger;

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

    let arranger = Arranger {
        flow,
        explicit_flow: unarranged.parts.flow.is_some(),
        target_width,
        options,
    };
    for problem in &problems {
        let (scored, cands) = arranger.arrange_container(problem, &sizes);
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
