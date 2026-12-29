//! Deterministic Stage-1 discrete CSS-grid search for `tympan arrange` ([arrange RFC], #42).
//!
//! This stage crate depends only on `tympan-model` (Hard Rule 4). It takes an
//! [`UnarrangedFigure`] plus pre-measured box dimensions from `tympan-engine`, runs
//! deterministic Network-Simplex layering, Barycenter/Median crossing minimization, exact
//! bounded branch-and-bound refinement for compact containers, and order-preserving `--keep`
//! insertion (`spec/ArrangeGrid.als`), returning the top distinct candidate grids ranked by an
//! exact integer [`GridScore`] for Stage-2 full kernel verification in `tympan-engine`.
//!
//! [arrange RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-arrange.md

mod graph;
mod score;
mod search;

use std::collections::BTreeMap;

use tympan_model::figure::{Areas, UnarrangedFigure};
use tympan_model::id::Name;

pub use crate::score::{GridScore, format_areas};

/// Pre-measured minimum size of a leaf box in subunits (`1/1024` scene unit), supplied by
/// `tympan-engine` so Stage 1 estimates target-width pressure accurately without depending on
/// `tympan-text` or `tympan-kit`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct BoxSize {
    /// Width in subunits.
    pub width: i32,
    /// Height in subunits.
    pub height: i32,
}

/// Search parameters for Stage 1 of `tympan arrange`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ArrangeOptions {
    /// When `true`, keep boxes already present in existing `areas` pinned in their relative
    /// row/column order and only place unplaced boxes (`--keep`).
    pub keep: bool,
    /// Maximum number of distinct top-ranked finalists returned to Stage 2 (typically `8..=16`).
    pub max_finalists: usize,
    /// Deterministic node/candidate budget per container (never wall-clock time).
    pub node_budget: usize,
}

impl Default for ArrangeOptions {
    fn default() -> Self {
        Self {
            keep: true,
            max_finalists: 12,
            node_budget: 512,
        }
    }
}

/// Arranged `areas` grid for either the figure (`owner = None`) or a container (`owner = Some`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GridPlacement {
    /// Container name, or `None` for `[figure].areas`.
    pub owner: Option<Name>,
    /// Valid contiguous rectangular `Areas`.
    pub areas: Areas,
}

/// One complete arrangement across the figure and all its containers.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ArrangedCandidate {
    /// Grids for the figure and each arranged container, figure first then containers in source
    /// order.
    pub grids: Vec<GridPlacement>,
    /// Summed integer Stage-1 grid score (lower is better).
    pub score: GridScore,
}

/// Output of Stage 1 candidate search.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SearchResult {
    /// Total number of candidate grids scored across the search.
    pub scored: usize,
    /// Top distinct finalists, ordered from best to worst [`GridScore`].
    pub finalists: Vec<ArrangedCandidate>,
}

/// Runs deterministic Stage-1 discrete grid search over `unarranged`.
#[tauten::pure]
#[must_use]
pub fn search(
    unarranged: &UnarrangedFigure,
    sizes: &BTreeMap<Name, BoxSize>,
    target_width: Option<i32>,
    options: &ArrangeOptions,
) -> SearchResult {
    search::run(unarranged, sizes, target_width, options)
}
