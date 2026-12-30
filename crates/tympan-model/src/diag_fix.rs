//! Fix and arrange outcome types flattened into [`crate::diag::Report`].

use serde::Serialize;

use crate::diag::{Code, Edit};

/// What `tympan fix` did, and what a `--dry-run` would have written; flattened into the report.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize)]
pub struct FixOutcome {
    /// Fixes applied and kept by `tympan fix`; `None` outside a `fix` run.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub applied: Option<Vec<AppliedFix>>,
    /// Fixes tried by `tympan fix` and not kept; `None` outside a `fix` run.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub not_kept: Option<Vec<NotKeptFix>>,
    /// The rewritten figure source under `tympan fix --dry-run` or `tympan arrange --dry-run`:
    /// `None` outside `--dry-run`, `Some(None)` when unchanged, `Some(Some(text))` when changed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fixed_source: Option<Option<String>>,
}

/// One finalist grid evaluated during Stage 2 of `tympan arrange` ([arrange RFC]).
///
/// [arrange RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-arrange.md
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct ArrangedFinalist {
    /// 1-based candidate rank from Stage 1.
    pub rank: usize,
    /// Whether the finalist passed the checker with zero errors.
    pub sound: bool,
    /// Number of errors found by Stage 2 check.
    pub errors: usize,
    /// Number of warnings found by Stage 2 check.
    pub warnings: usize,
    /// Number of edge crossings reported in Stage 2.
    pub crossings: usize,
    /// Canvas area (`width * height` in scene units) when laid out.
    pub canvas_area: Option<u64>,
}

/// Summary of a `tympan arrange` run ([arrange RFC]).
///
/// [arrange RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-arrange.md
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct ArrangedSummary {
    /// Number of candidate grids scored in Stage 1.
    pub scored: usize,
    /// Number of distinct finalists evaluated through the full pipeline in Stage 2.
    pub checked: usize,
    /// Grid paths written (e.g. `figure.areas`, `box.group.areas`); empty if nothing was written.
    pub written: Vec<String>,
    /// Stage 2 finalists with their measured outcomes.
    pub finalists: Vec<ArrangedFinalist>,
}

/// A fix that `tympan fix` applied and kept ([fix command RFC]).
///
/// [fix command RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-fix-command.md
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct AppliedFix {
    /// The diagnostic's code.
    pub code: Code,
    /// What the change is, in words.
    pub title: String,
    /// The edits that were applied.
    pub edits: Vec<Edit>,
}

/// A fix that `tympan fix` tried and did not keep because the figure was not improved
/// ([fix command RFC]).
///
/// [fix command RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-fix-command.md
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct NotKeptFix {
    /// The diagnostic's code.
    pub code: Code,
    /// What the change would have done, in words.
    pub title: String,
    /// The edits that were tried.
    pub edits: Vec<Edit>,
    /// Errors in the figure after applying the fix.
    pub errors: usize,
    /// Warnings in the figure after applying the fix.
    pub warnings: usize,
}
