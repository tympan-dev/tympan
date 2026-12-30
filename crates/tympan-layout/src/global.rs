//! Global cross-container 1D constraint placement ([alignment-by-relation RFC]).
//!
//! Solves X and Y coordinates globally across all nested grids in one deterministic quadratic
//! separation-constraint pass per axis using [`crate::solve::Solver`]. Hard constraints enforce
//! intrinsic/fixed sizes, grid ordering and gaps, container containment with padding/heading
//! bands, row-shared sibling container heights, acyclic table row-to-row joins, and explicit
//! symmetric `align_with`. Soft quadratic objectives keep tracks and gaps compact while aligning
//! facing cross-container straight edges and centring tree forks.
//!
//! [alignment-by-relation RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-alignment-by-relation.md

use std::collections::BTreeMap;

use tympan_kernel::scene::CANVAS_LIMIT;
use tympan_kernel::tracks::Placed as Track;
use tympan_model::diag::Diagnostic;
use tympan_model::id::Name;

use crate::block::{add, rect, sub, up_whole};
use crate::fork::{self, Fork};
use crate::grid::Demand;
use crate::place::{Arrangement, Measured, Sides, Size, SizedGrid, too_large};

mod apply;
mod axis;
mod boxes;
mod couplings;
mod edges;
mod reach;
mod rebuild;
mod refusal;

/// Cell centring for a free box inside its already-sized cell.
const W_CELL_CENTER: u64 = 1;
/// Horizontal centring of a container's inner grid inside its border.
const W_INNER_CENTER: u64 = 2;
/// Keeps a container's inner grid directly under its heading on Y.
const W_INNER_TOP: u64 = 4;
/// Keeps open gaps tight against their minimum gap unless alignment pulls them.
const W_GAP: u64 = 4;
/// Keeps tracks tight against their baseline size.
const W_TRACK_GROW: u64 = 8;
/// Keeps compact containers tight against their own minimum size.
const W_CONTAINER: u64 = 8;
/// Tree/fork parent centring over children (`k * center(parent) == sum(center(children))`).
const W_FORK: u64 = 4096;
/// Cross-container and intra-grid straight-edge alignment spring.
const W_EDGE: u64 = 32768;
/// Defines `center(b) == (start(b) + end(b)) / 2` for stretching boxes that need a centre.
const W_CENTER_DEF: u64 = 16384;

/// What both axes are solved from.
#[derive(Clone, Copy)]
struct Inputs<'m, 'a> {
    measured: &'m Measured<'a>,
    demand: &'m Demand,
    sizes: &'m BTreeMap<&'a Name, Size>,
    sized: &'m BTreeMap<Option<&'a Name>, SizedGrid>,
    baseline: &'m Arrangement,
    forks: &'m [Fork],
}

/// One axis of the problem: X when `across`, else Y.
#[derive(Clone, Copy)]
struct Axis<'m, 'a> {
    given: Inputs<'m, 'a>,
    across: bool,
}

/// Solved 1D intervals for every grid's tracks and every box along one axis.
struct AxisResult<'a> {
    grids: BTreeMap<Option<&'a Name>, Vec<Track>>,
    boxes: BTreeMap<&'a Name, (i64, i64)>,
}

/// The room round the root grid: the margin and the title above it.
struct Surround {
    margin: Sides,
    title_width: i64,
    title_height: i64,
    title_band: i64,
}

/// Places every grid and box globally using [`Solver`] on X and Y, then applies explicit `offset`s
/// top-down when `nudged` is `true`.
pub(crate) fn place(
    measured: &Measured<'_>,
    demand: &Demand,
    sizes: &BTreeMap<&Name, Size>,
    sized: &BTreeMap<Option<&Name>, SizedGrid>,
    baseline: &Arrangement,
    nudged: bool,
) -> Result<Arrangement, Vec<Diagnostic>> {
    let refuse = || vec![too_large(measured.figure)];
    let Some(root) = sized.get(&None) else {
        return Err(refuse());
    };
    let around = surround(measured);
    let (margin, title_band) = (around.margin, around.title_band);
    let (pad, lanes) = (root.inset, root.lanes);
    let root_x0 = add(margin.left, add(pad.left, lanes.left));
    let root_y0 = add(add(margin.top, title_band), add(pad.top, lanes.top));

    let grids_slice: Vec<_> = measured
        .grids
        .iter()
        .map(|&(c, g)| (c, g.areas.value.areas()))
        .collect();
    let forks = fork::find(measured.figure, &grids_slice);

    let given = Inputs {
        measured,
        demand,
        sizes,
        sized,
        baseline,
        forks: &forks,
    };
    let x_sol = axis::solve(
        Axis {
            given,
            across: true,
        },
        root_x0,
    )?;
    let y_sol = axis::solve(
        Axis {
            given,
            across: false,
        },
        root_y0,
    )?;

    let mut arrangement = canvas(measured, root, &around, (&x_sol, &y_sol)).ok_or_else(refuse)?;
    apply::walk(measured, sized, (&x_sol, &y_sol), nudged, &mut arrangement);
    Ok(arrangement)
}

fn surround(measured: &Measured<'_>) -> Surround {
    let spacing = measured.kit.spacing;
    let margin = Sides::new(spacing.margin, 0);
    let (title_width, title_height) = measured
        .title
        .as_ref()
        .filter(|t| !t.is_empty())
        .map_or((0, 0), |t| (t.width, up_whole(t.height)));
    let title_band = if title_height == 0 {
        0
    } else {
        add(
            sub(title_height, measured.title_lift),
            up_whole(i64::from(spacing.title_gap).max(0)),
        )
    };
    Surround {
        margin,
        title_width,
        title_height,
        title_band,
    }
}

/// An empty arrangement on a canvas that holds the solved root grid, or `None` when that is
/// larger than any canvas.
fn canvas(
    measured: &Measured<'_>,
    root: &SizedGrid,
    around: &Surround,
    (x_sol, y_sol): (&AxisResult<'_>, &AxisResult<'_>),
) -> Option<Arrangement> {
    let limit = i64::from(CANVAS_LIMIT);
    let over = |w: i64, h: i64| w > limit || h > limit;
    let &Surround {
        margin,
        title_width,
        title_height,
        title_band,
    } = around;
    let (pad, lanes) = (root.inset, root.lanes);
    let root_cols = x_sol.grids.get(&None).map(Vec::as_slice).unwrap_or(&[]);
    let root_rows = y_sol.grids.get(&None).map(Vec::as_slice).unwrap_or(&[]);
    let root_w = root_cols
        .last()
        .zip(root_cols.first())
        .map_or(0, |(last, first)| {
            sub(i64::from(last.end), i64::from(first.start))
        });
    let root_h = root_rows
        .last()
        .zip(root_rows.first())
        .map_or(0, |(last, first)| {
            sub(i64::from(last.end), i64::from(first.start))
        });

    let across = add(add(root_w, lanes.across()), pad.across());
    let down = add(add(root_h, lanes.down()), pad.down());
    let width = up_whole(add(across.max(title_width), margin.across()));
    let height = add(add(title_band, down), margin.down());
    if over(width, height) {
        return None;
    }

    Some(Arrangement {
        border: Sides {
            top: add(margin.top, pad.top),
            right: add(margin.right, pad.right),
            bottom: add(margin.bottom, pad.bottom),
            left: add(margin.left, pad.left),
        },
        canvas: rect(0, 0, width, height),
        boxes: BTreeMap::new(),
        grids: BTreeMap::new(),
        title: if title_height == 0 {
            0
        } else {
            add(margin.top, sub(title_height, measured.title_lift))
        },
    })
}
