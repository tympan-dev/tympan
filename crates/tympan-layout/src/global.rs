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

use std::collections::{BTreeMap, BTreeSet};

use tympan_kernel::scene::CANVAS_LIMIT;
use tympan_kernel::tracks::Placed as Track;
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::figure::{Align, Area, EdgeDecl, PortAt, Side, TrackSpec};
use tympan_model::id::{ItemRef, Name};
use tympan_model::span::Span;

use crate::block::{add, floor_whole, half, rect, sub, to_i32, up_whole};
use crate::fork::{self, Fork};
use crate::grid::{Demand, Tracks};
use crate::outline;
use crate::overrides;
use crate::place::{Arrangement, Frame, Measured, MeasuredBox, Sides, Size, SizedGrid, too_large};
use crate::ports::{opposite, side_key, sideways};
use crate::solve::{SolveError, Solver, Var};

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

/// Metadata attached to a hard constraint so [`SolveError::Infeasible`] names the conflicting
/// boxes and points at every `align_with` in the cycle.
#[derive(Clone)]
struct HardNote<'a> {
    box_a: &'a Name,
    box_b: Option<&'a Name>,
    align_with: Option<(&'a Name, String, Span)>,
}

/// Variables allocated for one grid along one axis.
struct GridVars {
    starts: Vec<Var>,
    ends: Vec<Var>,
}

/// Representation of a box inside [`Solver`] along one axis.
#[derive(Clone, Copy)]
enum BoxRep {
    /// Fixed extent `size`, centre offset `mid = floor_whole(half(size))`: one variable (`start`).
    Fixed { start: Var, size: i64, mid: i64 },
    /// Variable extent (stretching box or container): `start`, `end`, and an optional dynamic
    /// `center` allocated only when referenced by `align_with`, an edge/fork spring, or inner
    /// grid centring.
    Flex {
        start: Var,
        end: Var,
        center: Option<Var>,
    },
}

impl BoxRep {
    fn start(self) -> Var {
        match self {
            BoxRep::Fixed { start, .. } | BoxRep::Flex { start, .. } => start,
        }
    }

    /// Returns `(var, offset)` such that `x[var] + offset` is the box's centre along this axis.
    fn center_ref(self) -> Option<(Var, i64)> {
        match self {
            BoxRep::Fixed { start, mid, .. } => Some((start, mid)),
            BoxRep::Flex { center, .. } => center.map(|v| (v, 0)),
        }
    }

    fn bounds(self, solution: &[i64]) -> (i64, i64) {
        let get = |v: Var| solution.get(v.0).copied().unwrap_or(0);
        match self {
            BoxRep::Fixed { start, size, .. } => {
                let s = get(start);
                (s, add(s, size))
            }
            BoxRep::Flex { start, end, .. } => (get(start), get(end)),
        }
    }
}

/// A straight-edge alignment candidate on one axis.
#[derive(Clone, Copy)]
struct EdgeCandidate<'a> {
    from: &'a Name,
    from_side: u8,
    from_row: Option<i64>,
    to: &'a Name,
    to_side: u8,
    to_row: Option<i64>,
    from_slack: i64,
    to_slack: i64,
    /// True when both ends share the exact same track span in the same grid with matching side
    /// midpoints (already level in baseline unless pulled apart by another coupling).
    trivial: bool,
}

/// One resolved table row-to-row equality `top(a) + delta == top(b)`.
#[derive(Clone, Copy)]
struct TableRowJoin<'a> {
    a: &'a Name,
    b: &'a Name,
    delta: i64,
}

/// One resolved fork centring relation `parent` over `children`.
struct ForkCenter<'a> {
    parent: &'a Name,
    children: Vec<&'a Name>,
}

/// All coupling relations collected for one axis before building the QP.
struct AxisCouplings<'a> {
    align_withs: Vec<(&'a Name, &'a Name, String, Span)>,
    table_joins: Vec<TableRowJoin<'a>>,
    fork_centers: Vec<ForkCenter<'a>>,
    edge_springs: Vec<EdgeCandidate<'a>>,
    coupled_boxes: BTreeSet<&'a Name>,
    active_grids: BTreeSet<Option<&'a Name>>,
}

impl<'a> AxisCouplings<'a> {
    fn is_empty(&self) -> bool {
        self.align_withs.is_empty()
            && self.table_joins.is_empty()
            && self.fork_centers.is_empty()
            && self.edge_springs.is_empty()
    }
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
    let limit = i64::from(CANVAS_LIMIT);
    let over = |w: i64, h: i64| w > limit || h > limit;
    let Some(root) = sized.get(&None) else {
        return Err(refuse());
    };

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
    let (pad, lanes) = (root.inset, root.lanes);
    let root_x0 = add(margin.left, add(pad.left, lanes.left));
    let root_y0 = add(add(margin.top, title_band), add(pad.top, lanes.top));

    let grids_slice: Vec<_> = measured
        .grids
        .iter()
        .map(|&(c, g)| (c, g.areas.value.areas()))
        .collect();
    let forks = fork::find(measured.figure, &grids_slice);

    let x_sol = solve_axis(
        measured, demand, sizes, sized, baseline, &forks, true, root_x0,
    )?;
    let y_sol = solve_axis(
        measured, demand, sizes, sized, baseline, &forks, false, root_y0,
    )?;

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
        return Err(refuse());
    }

    let mut arrangement = Arrangement {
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
    };

    // Walk grids top-down so a container's explicit `offset` shifts its grid and descendants
    // together while leaving every other box and gap untouched.
    let mut grid_shifts: BTreeMap<Option<&Name>, (i64, i64)> = BTreeMap::new();
    grid_shifts.insert(None, (0, 0));

    for &(container, grid) in &measured.grids {
        let shift = grid_shifts.get(&container).copied().unwrap_or((0, 0));
        let shift_tracks = |list: &[Track], by: i64| -> Vec<Track> {
            list.iter()
                .map(|t| Track {
                    start: to_i32(add(i64::from(t.start), by)),
                    end: to_i32(add(i64::from(t.end), by)),
                })
                .collect()
        };
        let cols = x_sol
            .grids
            .get(&container)
            .map_or_else(Vec::new, |list| shift_tracks(list, shift.0));
        let rows = y_sol
            .grids
            .get(&container)
            .map_or_else(Vec::new, |list| shift_tracks(list, shift.1));
        arrangement.grids.insert(
            container.cloned(),
            Tracks {
                columns: cols,
                rows,
            },
        );

        for area in grid.areas.value.areas() {
            let Some(b) = measured.boxes.get(&area.name) else {
                continue;
            };
            let Some(&(x0, x1)) = x_sol.boxes.get(&area.name) else {
                continue;
            };
            let Some(&(y0, y1)) = y_sol.boxes.get(&area.name) else {
                continue;
            };
            let own_off = if nudged {
                overrides::offset(b.decl)
            } else {
                (0, 0)
            };
            let total_shift = (add(shift.0, own_off.0), add(shift.1, own_off.1));
            let frame = rect(
                add(x0, total_shift.0),
                add(y0, total_shift.1),
                add(x1, total_shift.0),
                add(y1, total_shift.1),
            );
            let band = sized.get(&Some(&area.name)).and_then(|inner| {
                grid_shifts.insert(Some(&b.decl.name.value), total_shift);
                heading_band(measured, b, inner, frame)
            });
            let heading = band.map(|band| occupied_heading(b, band));
            arrangement.boxes.insert(
                area.name.clone(),
                Frame {
                    rect: frame,
                    heading,
                    band,
                },
            );
        }
    }

    Ok(arrangement)
}

/// Solved 1D intervals for every grid's tracks and every box along one axis.
struct AxisResult<'a> {
    grids: BTreeMap<Option<&'a Name>, Vec<Track>>,
    boxes: BTreeMap<&'a Name, (i64, i64)>,
}

/// Extracts the baseline 1D intervals directly when an axis has no cross-box coupling.
fn baseline_axis<'a>(
    measured: &Measured<'a>,
    baseline: &Arrangement,
    across: bool,
) -> AxisResult<'a> {
    let mut grids = BTreeMap::new();
    for &(container, _) in &measured.grids {
        if let Some(tracks) = baseline.grids.get(&container.cloned()) {
            let list = if across {
                tracks.columns.clone()
            } else {
                tracks.rows.clone()
            };
            grids.insert(container, list);
        }
    }
    let mut boxes = BTreeMap::new();
    for decl in &measured.figure.boxes {
        if let Some(frame) = baseline.boxes.get(&decl.name.value) {
            let pair = if across {
                (i64::from(frame.rect.x0), i64::from(frame.rect.x1))
            } else {
                (i64::from(frame.rect.y0), i64::from(frame.rect.y1))
            };
            boxes.insert(&decl.name.value, pair);
        }
    }
    AxisResult { grids, boxes }
}

/// Builds and solves the global 1D constraint system for either X (`across = true`) or Y.
#[expect(
    clippy::too_many_arguments,
    reason = "axis solver takes measured figure, demands, baseline sizes/layout, forks and origin"
)]
fn solve_axis<'a>(
    measured: &Measured<'a>,
    demand: &Demand,
    sizes: &BTreeMap<&'a Name, Size>,
    sized: &BTreeMap<Option<&'a Name>, SizedGrid>,
    baseline: &Arrangement,
    forks: &[Fork],
    across: bool,
    root_origin: i64,
) -> Result<AxisResult<'a>, Vec<Diagnostic>> {
    let couplings = collect_couplings(measured, baseline, sized, forks, across);
    // With no cross-box alignment relation on this axis, the baseline grid placement is already
    // the exact unique global optimum of the compactness and cell-centring constraints.
    if couplings.is_empty() {
        return Ok(baseline_axis(measured, baseline, across));
    }

    let mut solver = Solver::new();
    let mut notes: BTreeMap<usize, HardNote<'a>> = BTreeMap::new();
    let mut grid_vars: BTreeMap<Option<&'a Name>, GridVars> = BTreeMap::new();
    let mut box_reps: BTreeMap<&'a Name, BoxRep> = BTreeMap::new();

    // 1. Allocate track variables for active grids (grids holding any coupled box or ancestor of
    //    one); uncoupled subtrees inherit their solved container position directly afterward.
    for &(container, grid) in &measured.grids {
        if !couplings.active_grids.contains(&container) {
            continue;
        }
        let Some(sg) = sized.get(&container) else {
            continue;
        };
        let count = if across {
            grid.areas.value.columns()
        } else {
            grid.areas.value.rows()
        };
        let starts = solver.add_vars(count);
        let ends = solver.add_vars(count);
        if container.is_none()
            && let Some(&first) = starts.first()
        {
            solver.pin(first, root_origin);
        }
        add_track_constraints(&mut solver, sg, across, &starts, &ends);
        grid_vars.insert(container, GridVars { starts, ends });
    }

    // 2. Allocate variables for coupled boxes and active containers inside active grids.
    //    Uncoupled leaf boxes sit directly in their solved cells after the QP finishes.
    let mut free_coupled: Vec<(&'a Name, Option<&'a Name>, &'a Area)> = Vec::new();
    for &(container, grid) in &measured.grids {
        let Some(gv) = grid_vars.get(&container) else {
            continue;
        };
        for area in grid.areas.value.areas() {
            let (Some(b), Some(&size)) = (measured.boxes.get(&area.name), sizes.get(&area.name))
            else {
                continue;
            };
            let is_coupled = couplings.coupled_boxes.contains(&area.name);
            let is_active_container = couplings.active_grids.contains(&Some(&area.name));
            let (first, span) = if across {
                (area.column, area.columns)
            } else {
                (area.row, area.rows)
            };
            let last = first.saturating_add(span).saturating_sub(1);
            let (Some(&cell_start), Some(&cell_end)) = (gv.starts.get(first), gv.ends.get(last))
            else {
                continue;
            };
            if !is_coupled && !is_active_container {
                // Even an uncoupled spanning box must still fit inside its solved cell when
                // pre-widened minimum gaps are used.
                if span > 1 {
                    let needed = if across { size.width } else { size.height };
                    solver.add_separation(cell_start, cell_end, needed);
                }
                continue;
            }
            let needs_center = is_coupled || (across && is_active_container);
            let (rep, free) = add_box_constraints(
                &mut solver,
                &mut notes,
                measured,
                demand,
                b,
                size,
                sized.get(&Some(&area.name)),
                grid_vars.get(&Some(&area.name)),
                (cell_start, cell_end),
                across,
                needs_center,
            );
            let has_cell_slack = span > 1
                || sized.get(&container).is_some_and(|sg| {
                    let tracks = if across { &sg.columns } else { &sg.rows };
                    let t_sz = tracks
                        .get(first)
                        .map_or(0, |t| sub(i64::from(t.end), i64::from(t.start)));
                    let own_sz = if across { size.width } else { size.height };
                    t_sz > own_sz
                });
            if free && (!is_coupled || has_cell_slack) {
                free_coupled.push((&b.decl.name.value, container, area));
            }
            box_reps.insert(&b.decl.name.value, rep);
        }
    }

    // 3. Hard equalities: explicit symmetric `align_with`.
    for (a_name, b_name, path, span) in &couplings.align_withs {
        let (Some(ra), Some(rb)) = (box_reps.get(a_name), box_reps.get(b_name)) else {
            continue;
        };
        if let (Some((va, oa)), Some((vb, ob))) = (ra.center_ref(), rb.center_ref()) {
            let c_idx = solver.add_equality(va, vb, sub(oa, ob));
            notes.insert(
                c_idx,
                HardNote {
                    box_a: a_name,
                    box_b: Some(b_name),
                    align_with: Some((a_name, path.clone(), *span)),
                },
            );
        }
    }

    // 4. Hard equalities: acyclic table row-to-row joins in non-fixed rows (Y only).
    for join in &couplings.table_joins {
        if let (Some(&ra), Some(&rb)) = (box_reps.get(join.a), box_reps.get(join.b)) {
            solver.add_equality(ra.start(), rb.start(), join.delta);
        }
    }

    // 5. Soft tree/fork centring springs.
    for fc in &couplings.fork_centers {
        let Some(p_ref) = box_reps.get(fc.parent).and_then(|r| r.center_ref()) else {
            continue;
        };
        let mut child_vars = Vec::with_capacity(fc.children.len());
        let mut const_offset: i64 = 0;
        for &child in &fc.children {
            if let Some((cv, co)) = box_reps.get(child).and_then(|r| r.center_ref()) {
                child_vars.push(cv);
                const_offset = add(const_offset, co);
            }
        }
        if child_vars.len() < 2 {
            continue;
        }
        let k = i64::try_from(child_vars.len()).unwrap_or(1);
        // k * (x[p] + p_off) - sum(x[c] + c_off) == k * x[p] - sum(x[c]) + (k*p_off - sum(c_off))
        // Absorb the constant offset into an auxiliary parent var shifted by `p_off - c_off/k`
        // when needed; for fixed leaf boxes with equal-parity offsets this is exact in whole units.
        let shift = sub(
            p_ref.1,
            half(add(0, const_offset.checked_div(k).unwrap_or(0)).saturating_mul(2)),
        );
        let p_var = if shift == 0 {
            p_ref.0
        } else {
            let v = solver.add_var();
            solver.add_equality(p_ref.0, v, floor_whole(shift));
            v
        };
        solver
            .objective
            .add_center_spring(p_var, child_vars, W_FORK);
    }

    // 6. Soft cross-container and intra-grid straight-edge springs.
    for c in &couplings.edge_springs {
        let (Some(&ra), Some(&rb)) = (box_reps.get(c.from), box_reps.get(c.to)) else {
            continue;
        };
        let end_a = edge_attach_ref(measured, sizes, c.from, ra, c.from_row, across);
        let end_b = edge_attach_ref(measured, sizes, c.to, rb, c.to_row, across);
        if let (Some((va, oa)), Some((vb, ob))) = (end_a, end_b) {
            solver.objective.add_spring(va, vb, sub(oa, ob), W_EDGE);
        }
    }

    // 7. Soft cell centring for uncoupled free containers in active grids.
    for (name, container, area) in free_coupled {
        let (Some(rep), Some(gv)) = (box_reps.get(name), grid_vars.get(&container)) else {
            continue;
        };
        let Some((c_var, c_off)) = rep.center_ref() else {
            continue;
        };
        let (first, span) = if across {
            (area.column, area.columns)
        } else {
            (area.row, area.rows)
        };
        let (mid_first, mid_last) = if !across && span > 1 && span.checked_rem(2) == Some(1) {
            let mid = first.saturating_add(span >> 1);
            (mid, mid)
        } else {
            (first, first.saturating_add(span).saturating_sub(1))
        };
        if let (Some(&lo), Some(&hi)) = (gv.starts.get(mid_first), gv.ends.get(mid_last)) {
            let target = if c_off == 0 {
                c_var
            } else {
                let v = solver.add_var();
                solver.add_equality(c_var, v, c_off);
                v
            };
            solver
                .objective
                .add_center_spring(target, vec![lo, hi], W_CELL_CENTER);
        }
    }

    // 8. Solve and project onto whole scene units while preserving every hard constraint.
    let raw = solver
        .solve()
        .map_err(|err| solve_error_diagnostic(measured, err, &notes, across))?;
    debug_assert!(
        solver.verify(raw.positions()),
        "raw solve() violated hard constraint (across={across})"
    );
    let solution = raw
        .round_whole(&solver)
        .map_err(|err| solve_error_diagnostic(measured, err, &notes, across))?;
    debug_assert!(
        solver.verify(&solution),
        "round_whole() violated hard constraint (across={across})"
    );

    // 9. Reconstruct solved tracks and boxes top-down, placing uncoupled boxes and subtrees in
    //    their solved parent cells.
    reconstruct_axis(
        measured, sizes, sized, &grid_vars, &box_reps, &solution, across,
    )
}

/// Reconstructs all grid tracks and box bounds top-down from the solved variables plus direct
/// cell placement for uncoupled leaf boxes and uncoupled container subtrees.
fn reconstruct_axis<'a>(
    measured: &Measured<'a>,
    sizes: &BTreeMap<&'a Name, Size>,
    sized: &BTreeMap<Option<&'a Name>, SizedGrid>,
    grid_vars: &BTreeMap<Option<&'a Name>, GridVars>,
    box_reps: &BTreeMap<&'a Name, BoxRep>,
    solution: &[i64],
    across: bool,
) -> Result<AxisResult<'a>, Vec<Diagnostic>> {
    let get = |v: Var| solution.get(v.0).copied().unwrap_or(0);
    let mut grids_out: BTreeMap<Option<&'a Name>, Vec<Track>> = BTreeMap::new();
    let mut boxes_out: BTreeMap<&'a Name, (i64, i64)> = BTreeMap::new();
    let mut uncoupled_origins: BTreeMap<Option<&'a Name>, i64> = BTreeMap::new();

    for &(container, grid) in &measured.grids {
        let tracks: Vec<Track> = if let Some(gv) = grid_vars.get(&container) {
            gv.starts
                .iter()
                .zip(&gv.ends)
                .map(|(&s, &e)| Track {
                    start: to_i32(get(s)),
                    end: to_i32(get(e)),
                })
                .collect()
        } else if let (Some(sg), Some(&origin)) =
            (sized.get(&container), uncoupled_origins.get(&container))
        {
            let base = if across { &sg.columns } else { &sg.rows };
            base.iter()
                .map(|t| Track {
                    start: to_i32(add(i64::from(t.start), origin)),
                    end: to_i32(add(i64::from(t.end), origin)),
                })
                .collect()
        } else {
            Vec::new()
        };

        for area in grid.areas.value.areas() {
            let (Some(b), Some(&size)) = (measured.boxes.get(&area.name), sizes.get(&area.name))
            else {
                continue;
            };
            let (b0, b1) = if let Some(&rep) = box_reps.get(&area.name) {
                rep.bounds(solution)
            } else {
                place_in_cell(b, size, area, &tracks, across)
            };
            boxes_out.insert(&b.decl.name.value, (b0, b1));

            // If this box is a container whose own grid was not in `grid_vars`, record its inner
            // grid origin for the top-down walk.
            if !grid_vars.contains_key(&Some(&b.decl.name.value))
                && let Some(inner) = sized.get(&Some(&b.decl.name.value))
            {
                let origin = uncoupled_inner_origin(measured, b, inner, (b0, b1), across);
                uncoupled_origins.insert(Some(&b.decl.name.value), origin);
            }
        }

        grids_out.insert(container, tracks);
    }

    Ok(AxisResult {
        grids: grids_out,
        boxes: boxes_out,
    })
}

/// Places an uncoupled box directly inside its solved cell `[cell_start, cell_end]`.
fn place_in_cell(
    b: &MeasuredBox<'_>,
    size: Size,
    area: &Area,
    tracks: &[Track],
    across: bool,
) -> (i64, i64) {
    let (first, span) = if across {
        (area.column, area.columns)
    } else {
        (area.row, area.rows)
    };
    let last = first.saturating_add(span).saturating_sub(1);
    let lo = tracks.get(first).map_or(0, |t| i64::from(t.start));
    let hi = tracks.get(last).map_or(lo, |t| i64::from(t.end));
    let is_container = b.decl.container.is_some();
    let (ax, ay) = overrides::alignment(b.decl);
    let align = if across { ax } else { ay };
    let own = !b.style.shape.stretches();
    let fixed_dim = if across {
        b.decl.width.is_some()
    } else {
        b.decl.height.is_some()
    };
    let stretch = !own
        && !fixed_dim
        && match align {
            Some(Align::Stretch) => true,
            None => is_container,
            Some(Align::Start | Align::Center | Align::End) => false,
        };
    if stretch {
        return (lo, hi);
    }
    let dim = if across { size.width } else { size.height };
    let (hang_before, hang_after) = if across { b.hang() } else { (0, 0) };
    let start = match align {
        Some(Align::Start) => sub(lo, hang_before),
        Some(Align::End) => add(sub(hi, dim), hang_after),
        Some(Align::Center | Align::Stretch) | None => {
            if !across && span > 1 && span.checked_rem(2) == Some(1) {
                let mid = first.saturating_add(span >> 1);
                let m0 = tracks.get(mid).map_or(lo, |t| i64::from(t.start));
                let m1 = tracks.get(mid).map_or(hi, |t| i64::from(t.end));
                let y = add(m0, floor_whole(half(sub(sub(m1, m0), dim))));
                y.min(sub(hi, dim)).max(lo)
            } else {
                add(lo, floor_whole(half(sub(sub(hi, lo), dim))))
            }
        }
    };
    (start, add(start, dim))
}

fn uncoupled_inner_origin(
    measured: &Measured<'_>,
    b: &MeasuredBox<'_>,
    inner: &SizedGrid,
    (b0, b1): (i64, i64),
    across: bool,
) -> i64 {
    if across {
        let left = add(b0, inner.inset.left);
        let right = sub(b1, inner.inset.right);
        let spare = sub(sub(right, left), add(inner.width, inner.lanes.across()));
        add(left, add(floor_whole(half(spare)), inner.lanes.left))
    } else {
        let band = measured.band(b, b.head().1);
        let below = b.heading_below();
        let top = add(b0, inner.inset.top);
        let free_top = if below { top } else { add(top, band) };
        add(free_top, inner.lanes.top)
    }
}

/// Collects every alignment coupling on `across` and marks all boxes and ancestor grids that must
/// enter the global solver.
fn collect_couplings<'a>(
    measured: &Measured<'a>,
    baseline: &Arrangement,
    sized: &BTreeMap<Option<&'a Name>, SizedGrid>,
    forks: &[Fork],
    across: bool,
) -> AxisCouplings<'a> {
    let mut align_withs = Vec::new();
    let mut explicitly_aligned: BTreeSet<&'a Name> = BTreeSet::new();
    for decl in &measured.figure.boxes {
        let Some(aw) = &decl.align_with else {
            continue;
        };
        let target_loc = if across { &aw.x } else { &aw.y };
        if let Some(target) = target_loc {
            let a = &decl.name.value;
            let b = &target.value;
            if measured.boxes.contains_key(b) {
                align_withs.push((a, b, target.path.clone(), target.span));
                explicitly_aligned.insert(a);
                explicitly_aligned.insert(b);
            }
        }
    }

    let mut row_joined: BTreeSet<&'a Name> = BTreeSet::new();
    let table_joins = if !across {
        collect_table_row_joins(measured, &explicitly_aligned, &mut row_joined)
    } else {
        Vec::new()
    };

    let fork_centers = collect_fork_centers(measured, baseline, sized, forks, across);
    let mut edge_springs =
        collect_straight_edge_springs(measured, baseline, sized, forks, &row_joined, across);
    if align_withs.is_empty()
        && table_joins.is_empty()
        && fork_centers.is_empty()
        && edge_springs.iter().all(|e| e.trivial)
    {
        edge_springs.clear();
    }

    let mut coupled_boxes: BTreeSet<&'a Name> = BTreeSet::new();
    for &(a, b, _, _) in &align_withs {
        coupled_boxes.insert(a);
        coupled_boxes.insert(b);
    }
    for j in &table_joins {
        coupled_boxes.insert(j.a);
        coupled_boxes.insert(j.b);
    }
    for fc in &fork_centers {
        coupled_boxes.insert(fc.parent);
        for &c in &fc.children {
            coupled_boxes.insert(c);
        }
    }
    for e in &edge_springs {
        coupled_boxes.insert(e.from);
        coupled_boxes.insert(e.to);
    }

    // Any grid holding a coupled box, plus every ancestor grid up to `None`, must enter the QP.
    let mut active_grids: BTreeSet<Option<&'a Name>> = BTreeSet::new();
    for &name in &coupled_boxes {
        let mut cur = measured.figure.parent_of(name);
        while let Some(parent) = cur {
            active_grids.insert(Some(parent));
            cur = measured.figure.parent_of(parent);
        }
        active_grids.insert(None);
    }

    AxisCouplings {
        align_withs,
        table_joins,
        fork_centers,
        edge_springs,
        coupled_boxes,
        active_grids,
    }
}

/// Adds hard minimum widths/heights, fixed tracks, and gap inequalities/compactness for one grid.
fn add_track_constraints(
    solver: &mut Solver,
    sg: &SizedGrid,
    across: bool,
    starts: &[Var],
    ends: &[Var],
) {
    let tracks = if across { &sg.columns } else { &sg.rows };
    let fixed_tracks = if across { &sg.col_fixed } else { &sg.row_fixed };
    let min_gaps = if across {
        &sg.col_gaps_min
    } else {
        &sg.row_gaps_min
    };
    let fixed_gaps = if across {
        &sg.col_gap_fixed
    } else {
        &sg.row_gap_fixed
    };

    for i in 0..starts.len() {
        let (Some(&s), Some(&e)) = (starts.get(i), ends.get(i)) else {
            continue;
        };
        let base_size = tracks
            .get(i)
            .map_or(0, |t| sub(i64::from(t.end), i64::from(t.start)));
        if let Some(fixed_sz) = fixed_tracks.get(i).copied().flatten() {
            solver.add_equality(s, e, fixed_sz);
        } else {
            solver.add_separation(s, e, base_size);
            solver.objective.add_spring(s, e, base_size, W_TRACK_GROW);
        }
        if let (Some(&next_s), Some(&min_g)) = (starts.get(i.saturating_add(1)), min_gaps.get(i)) {
            if fixed_gaps.get(i).copied().unwrap_or(false) {
                solver.add_equality(e, next_s, min_g);
            } else {
                solver.add_separation(e, next_s, min_g);
                solver.objective.add_spring(e, next_s, min_g, W_GAP);
            }
        }
    }
}

/// Adds hard and soft constraints for one box inside its parent cell (and its inner grid when it
/// is a container). Returns `(BoxRep, is_free_in_cell)`.
#[expect(
    clippy::too_many_arguments,
    reason = "per-box constraint setup needs measured box, size, container grid and cell variables"
)]
fn add_box_constraints<'a>(
    solver: &mut Solver,
    notes: &mut BTreeMap<usize, HardNote<'a>>,
    measured: &Measured<'a>,
    demand: &Demand,
    b: &MeasuredBox<'a>,
    size: Size,
    inner_sized: Option<&SizedGrid>,
    inner_vars: Option<&GridVars>,
    (cell_start, cell_end): (Var, Var),
    across: bool,
    needs_center: bool,
) -> (BoxRep, bool) {
    let name = &b.decl.name.value;
    let is_container = b.decl.container.is_some();
    let (across_align, down_align) = overrides::alignment(b.decl);
    let axis_align = if across { across_align } else { down_align };
    let has_align_with = b.decl.align_with.as_ref().is_some_and(|aw| {
        if across {
            aw.x.is_some()
        } else {
            aw.y.is_some()
        }
    });
    let own = !b.style.shape.stretches();
    let fixed_dim = if across {
        b.decl.width.is_some()
    } else {
        b.decl.height.is_some()
    };
    let stretch = !own
        && !fixed_dim
        && !has_align_with
        && match axis_align {
            Some(Align::Stretch) => true,
            None => is_container,
            Some(Align::Start | Align::Center | Align::End) => false,
        };
    let box_size = if across { size.width } else { size.height };

    let rep = if !is_container {
        if stretch {
            let start = solver.add_var();
            let end = solver.add_var();
            let c_min = solver.add_separation(start, end, box_size);
            notes.insert(c_min, note_box(name));
            let center = needs_center.then(|| define_flex_center(solver, start, end));
            BoxRep::Flex { start, end, center }
        } else {
            let start = solver.add_var();
            BoxRep::Fixed {
                start,
                size: box_size,
                mid: floor_whole(half(box_size)),
            }
        }
    } else {
        add_container_constraints(
            solver,
            notes,
            measured,
            demand,
            b,
            size,
            inner_sized,
            inner_vars,
            across,
            fixed_dim,
            stretch,
            needs_center,
        )
    };

    // Cell containment & explicit `align`.
    let (hang_before, hang_after) = if across { b.hang() } else { (0, 0) };
    let free = match rep {
        BoxRep::Fixed { start, size, .. } => {
            match axis_align {
                Some(Align::Start) => {
                    let c0 = solver.add_equality(cell_start, start, sub(0, hang_before));
                    notes.insert(c0, note_box(name));
                    if hang_before == 0 {
                        let c1 = solver.add_separation(start, cell_end, size);
                        notes.insert(c1, note_box(name));
                    }
                    false
                }
                Some(Align::End) => {
                    // start + size == cell_end + hang_after  <=>  start + (size - hang_after) == cell_end
                    let c1 = solver.add_equality(start, cell_end, sub(size, hang_after));
                    notes.insert(c1, note_box(name));
                    if hang_after == 0 {
                        let c0 = solver.add_separation(cell_start, start, 0);
                        notes.insert(c0, note_box(name));
                    }
                    false
                }
                Some(Align::Center | Align::Stretch) | None => {
                    let c0 = solver.add_separation(cell_start, start, 0);
                    let c1 = solver.add_separation(start, cell_end, size);
                    notes.insert(c0, note_box(name));
                    notes.insert(c1, note_box(name));
                    true
                }
            }
        }
        BoxRep::Flex { start, end, .. } => {
            if stretch {
                let c0 = solver.add_equality(cell_start, start, 0);
                let c1 = solver.add_equality(end, cell_end, 0);
                notes.insert(c0, note_box(name));
                notes.insert(c1, note_box(name));
                false
            } else {
                match axis_align {
                    Some(Align::Start) => {
                        let c0 = solver.add_equality(cell_start, start, sub(0, hang_before));
                        notes.insert(c0, note_box(name));
                        if hang_before == 0 {
                            let c1 = solver.add_separation(end, cell_end, 0);
                            notes.insert(c1, note_box(name));
                        }
                        false
                    }
                    Some(Align::End) => {
                        let c1 = solver.add_equality(end, cell_end, sub(0, hang_after));
                        notes.insert(c1, note_box(name));
                        if hang_after == 0 {
                            let c0 = solver.add_separation(cell_start, start, 0);
                            notes.insert(c0, note_box(name));
                        }
                        false
                    }
                    Some(Align::Center | Align::Stretch) | None => {
                        let c0 = solver.add_separation(cell_start, start, 0);
                        let c1 = solver.add_separation(end, cell_end, 0);
                        notes.insert(c0, note_box(name));
                        notes.insert(c1, note_box(name));
                        true
                    }
                }
            }
        }
    };
    (rep, free)
}

fn define_flex_center(solver: &mut Solver, start: Var, end: Var) -> Var {
    let center = solver.add_var();
    solver.add_separation(start, center, 0);
    solver.add_separation(center, end, 0);
    solver
        .objective
        .add_center_spring(center, vec![start, end], W_CENTER_DEF);
    center
}

/// Adds containment, padding, heading-band and inner-grid positioning constraints for a container.
#[expect(
    clippy::too_many_arguments,
    reason = "container sizing requires measured box, demand, inner grid vars and mode flags"
)]
fn add_container_constraints<'a>(
    solver: &mut Solver,
    notes: &mut BTreeMap<usize, HardNote<'a>>,
    measured: &Measured<'a>,
    demand: &Demand,
    b: &MeasuredBox<'a>,
    size: Size,
    inner_sized: Option<&SizedGrid>,
    inner_vars: Option<&GridVars>,
    across: bool,
    fixed_dim: bool,
    stretch: bool,
    needs_center: bool,
) -> BoxRep {
    let name = &b.decl.name.value;
    let (pad_before, pad_after, min_own, inner_natural) = match inner_sized {
        Some(inner) => {
            let (head_w, head_h) = b.head();
            let least_box = demand.boxes.get(name).copied().unwrap_or((0, 0));
            if across {
                let pb = add(inner.inset.left, inner.lanes.left);
                let pa = add(inner.inset.right, inner.lanes.right);
                let min_w = b.decl.min_width.as_ref().map_or(0, |l| i64::from(l.value));
                let own = add(head_w, inner.inset.across())
                    .max(i64::from(least_box.0))
                    .max(min_w);
                (pb, pa, up_whole(own), inner.width)
            } else {
                let band = measured.band(b, head_h);
                let below = b.heading_below();
                let pb = add(
                    inner.inset.top,
                    add(if below { 0 } else { band }, inner.lanes.top),
                );
                let pa = add(
                    inner.inset.bottom,
                    add(if below { band } else { 0 }, inner.lanes.bottom),
                );
                let min_h = b.decl.min_height.as_ref().map_or(0, |l| i64::from(l.value));
                let own = add(band, inner.inset.down())
                    .max(i64::from(least_box.1))
                    .max(min_h);
                (pb, pa, up_whole(own), inner.height)
            }
        }
        None => (0, 0, 0, 0),
    };

    let fixed_size = if across { size.width } else { size.height };
    let natural_needed = add(add(inner_natural, pad_before), pad_after);
    let undersized_fixed = fixed_dim && fixed_size < natural_needed;
    // When this container's own inner grid is not in the QP (`inner_vars.is_none()`), its rigid
    // inner grid still needs `natural_needed` inside its border.
    let min_hard = if inner_vars.is_some() {
        min_own
    } else {
        natural_needed.max(min_own)
    };

    let rep = if fixed_dim {
        let start = solver.add_var();
        BoxRep::Fixed {
            start,
            size: fixed_size,
            mid: floor_whole(half(fixed_size)),
        }
    } else {
        let start = solver.add_var();
        let end = solver.add_var();
        let c_min = solver.add_separation(start, end, min_hard);
        notes.insert(c_min, note_box(name));
        let center = needs_center.then(|| define_flex_center(solver, start, end));
        if !stretch {
            solver
                .objective
                .add_spring(start, end, natural_needed.max(min_own), W_CONTAINER);
        }
        BoxRep::Flex { start, end, center }
    };

    if let Some(iv) = inner_vars
        && let (Some(&inner_first), Some(&inner_last)) = (iv.starts.first(), iv.ends.last())
    {
        if undersized_fixed {
            let start = rep.start();
            if across {
                let spare = sub(fixed_size, natural_needed);
                let off = add(pad_before, floor_whole(half(spare)));
                solver.add_equality(start, inner_first, off);
            } else {
                solver.add_equality(start, inner_first, pad_before);
            }
        } else {
            let c0 = solver.add_separation(rep.start(), inner_first, pad_before);
            let c1 = match rep {
                BoxRep::Fixed { start, size, .. } => {
                    // inner_last + pad_after <= start + size  <=>  inner_last + (pad_after - size) <= start
                    solver.add_separation(inner_last, start, sub(pad_after, size))
                }
                BoxRep::Flex { end, .. } => solver.add_separation(inner_last, end, pad_after),
            };
            notes.insert(c0, note_box(name));
            notes.insert(c1, note_box(name));
            if across {
                if let Some((c_var, c_off)) = rep.center_ref() {
                    let pad_shift = add(c_off, floor_whole(half(sub(pad_before, pad_after))));
                    let target_mid = if pad_shift == 0 {
                        c_var
                    } else {
                        let mid = solver.add_var();
                        solver.add_equality(c_var, mid, pad_shift);
                        mid
                    };
                    solver.objective.add_center_spring(
                        target_mid,
                        vec![inner_first, inner_last],
                        W_INNER_CENTER,
                    );
                }
            } else {
                solver
                    .objective
                    .add_spring(rep.start(), inner_first, pad_before, W_INNER_TOP);
            }
        }
    }

    rep
}

/// Acyclic table row-to-row joins within one non-fixed row of a grid (first edge wins on cycle).
fn collect_table_row_joins<'a>(
    measured: &Measured<'a>,
    explicitly_aligned: &BTreeSet<&'a Name>,
    row_joined: &mut BTreeSet<&'a Name>,
) -> Vec<TableRowJoin<'a>> {
    let mut joins = Vec::new();
    let mut parent: BTreeMap<&'a Name, &'a Name> = BTreeMap::new();
    for edge in &measured.figure.edges {
        if edge.via.is_some() || edge.lane.is_some() {
            continue;
        }
        let (Some(row_a), Some(row_b)) = (edge.row(false), edge.row(true)) else {
            continue;
        };
        let (a, b) = (&edge.from.value, &edge.to.value);
        if a == b || explicitly_aligned.contains(a) || explicitly_aligned.contains(b) {
            continue;
        }
        let (Some(at_a), Some(at_b)) = (measured.row_of(a, row_a), measured.row_of(b, row_b))
        else {
            continue;
        };
        let (Some((ga, area_a)), Some((gb, area_b))) =
            (own_area(measured, a), own_area(measured, b))
        else {
            continue;
        };
        if ga != gb || area_a.row != area_b.row || area_a.rows != 1 || area_b.rows != 1 {
            continue;
        }
        if !free_for_row_join(measured, a) || !free_for_row_join(measured, b) {
            continue;
        }
        if row_is_fixed(measured, ga, area_a.row) {
            continue;
        }
        let ra = uf_root(&parent, a);
        let rb = uf_root(&parent, b);
        if ra == rb {
            continue;
        }
        parent.insert(ra, rb);
        let delta = sub(floor_whole(at_a), floor_whole(at_b));
        joins.push(TableRowJoin { a, b, delta });
        row_joined.insert(a);
        row_joined.insert(b);
    }
    joins
}

fn uf_root<'a>(parent: &BTreeMap<&'a Name, &'a Name>, mut x: &'a Name) -> &'a Name {
    while let Some(&p) = parent.get(x) {
        if p == x {
            break;
        }
        x = p;
    }
    x
}

fn free_for_row_join(measured: &Measured<'_>, name: &Name) -> bool {
    measured.boxes.get(name).is_some_and(|b| {
        b.decl.container.is_none()
            && b.decl.offset.is_none()
            && !overrides::placed(overrides::alignment(b.decl).1)
    })
}

fn row_is_fixed(measured: &Measured<'_>, grid_owner: Option<&Name>, row: usize) -> bool {
    measured
        .grids
        .iter()
        .find(|(c, _)| *c == grid_owner)
        .and_then(|(_, g)| g.rows.as_ref())
        .and_then(|rows| rows.get(row))
        .is_some_and(|spec| matches!(spec.value, TrackSpec::Fixed(_)))
}

/// Tree & fork centring relations on `across`.
fn collect_fork_centers<'a>(
    measured: &Measured<'a>,
    baseline: &Arrangement,
    sized: &BTreeMap<Option<&'a Name>, SizedGrid>,
    forks: &[Fork],
    across: bool,
) -> Vec<ForkCenter<'a>> {
    let mut out = Vec::new();
    for f in forks {
        let fork_wants_x = matches!(f.side, Side::N | Side::S);
        if fork_wants_x != across || f.row.is_some() || f.beside {
            continue;
        }
        let Some(parent_box) = measured.boxes.get(&f.from) else {
            continue;
        };
        if !movable_for_spring(parent_box, across) {
            continue;
        }
        let Some((grid_owner, _)) = own_area(measured, &parent_box.decl.name.value) else {
            continue;
        };
        let mut children = Vec::new();
        let mut child_sum: i128 = 0;
        let mut child_count: i128 = 0;
        for &edge_idx in &f.edges {
            if let Some(edge) = measured.figure.edges.get(edge_idx)
                && let Some(r) = baseline.boxes.get(&edge.to.value).map(|fr| fr.rect)
            {
                children.push(&edge.to.value);
                let (c0, c1) = if across {
                    (i64::from(r.x0), i64::from(r.x1))
                } else {
                    (i64::from(r.y0), i64::from(r.y1))
                };
                child_sum = child_sum.saturating_add(i128::from(half(add(c0, c1))));
                child_count = child_count.saturating_add(1);
            }
        }
        if children.len() < 2 || child_count == 0 {
            continue;
        }
        let mean_child =
            i64::try_from(child_sum.checked_div(child_count).unwrap_or(0)).unwrap_or(0);
        let (min_p, max_p) = reachable_in_grid(
            measured,
            baseline,
            sized,
            &parent_box.decl.name.value,
            &parent_box.decl.name.value,
            grid_owner,
            across,
        );
        // Centre a parent over its children only when the children's mean lies inside the
        // parent's reachable cell, so a staggered tree never bloats a column to chase a parent.
        if min_p <= mean_child && mean_child <= max_p {
            out.push(ForkCenter {
                parent: &parent_box.decl.name.value,
                children,
            });
        }
    }
    out
}

/// Cross-container and intra-grid straight-edge springs on one axis.
fn collect_straight_edge_springs<'a>(
    measured: &Measured<'a>,
    baseline: &Arrangement,
    sized: &BTreeMap<Option<&'a Name>, SizedGrid>,
    forks: &[Fork],
    row_joined: &BTreeSet<&'a Name>,
    across: bool,
) -> Vec<EdgeCandidate<'a>> {
    let fork_edges: BTreeSet<usize> = forks
        .iter()
        .filter(|f| !f.beside && matches!(f.side, Side::N | Side::S) == across)
        .flat_map(|f| f.edges.iter().copied())
        .collect();

    let mut candidates: Vec<EdgeCandidate<'a>> = Vec::new();
    for (edge_idx, edge) in measured.figure.edges.iter().enumerate() {
        if fork_edges.contains(&edge_idx) {
            continue;
        }
        if let Some(cand) = edge_candidate(measured, baseline, sized, edge, across) {
            candidates.push(cand);
        }
    }
    if candidates.is_empty() {
        return Vec::new();
    }

    let mut on_side: BTreeMap<(&'a Name, u8, Option<i64>), Vec<usize>> = BTreeMap::new();
    for (i, c) in candidates.iter().enumerate() {
        on_side
            .entry((c.from, c.from_side, c.from_row))
            .or_default()
            .push(i);
        on_side
            .entry((c.to, c.to_side, c.to_row))
            .or_default()
            .push(i);
    }

    let mut allowed: BTreeSet<usize> = (0..candidates.len()).collect();
    for (&(owner, _, _), list) in &on_side {
        if list.len() <= 1 {
            continue;
        }
        let other_slack = |idx: usize| -> i64 {
            candidates.get(idx).map_or(i64::MAX, |c| {
                if c.from == owner {
                    c.to_slack
                } else {
                    c.from_slack
                }
            })
        };
        let tight: Vec<usize> = list
            .iter()
            .copied()
            .filter(|&i| other_slack(i) == 0)
            .collect();
        let keep = tight.first().copied().filter(|_| tight.len() == 1);
        for &i in list {
            if Some(i) != keep {
                allowed.remove(&i);
            }
        }
    }

    let mut out = Vec::new();
    for i in allowed {
        let Some(&c) = candidates.get(i) else {
            continue;
        };
        if !across
            && c.from_row.is_some()
            && c.to_row.is_some()
            && row_joined.contains(c.from)
            && row_joined.contains(c.to)
        {
            continue;
        }
        out.push(c);
    }
    out
}

/// Whether `b` stretches to its cell along `across`.
fn stretches_on(b: &MeasuredBox<'_>, across: bool) -> bool {
    let (ax, ay) = overrides::alignment(b.decl);
    let align = if across { ax } else { ay };
    let fixed_dim = if across {
        b.decl.width.is_some()
    } else {
        b.decl.height.is_some()
    };
    b.style.shape.stretches()
        && !fixed_dim
        && match align {
            Some(Align::Stretch) => true,
            None => b.decl.container.is_some(),
            Some(Align::Start | Align::Center | Align::End) => false,
        }
}

/// Evaluates whether `edge` is a valid straight-edge alignment candidate on `across`.
fn edge_candidate<'a>(
    measured: &Measured<'a>,
    baseline: &Arrangement,
    sized: &BTreeMap<Option<&'a Name>, SizedGrid>,
    edge: &'a EdgeDecl,
    across: bool,
) -> Option<EdgeCandidate<'a>> {
    if edge.via.is_some() || edge.lane.is_some() {
        return None;
    }
    let (from, to) = (&edge.from.value, &edge.to.value);
    if from == to {
        return None;
    }
    let (b_from, b_to) = (measured.boxes.get(from)?, measured.boxes.get(to)?);
    if b_from.decl.offset.is_some() || b_to.decl.offset.is_some() {
        return None;
    }
    for port in [&edge.from_port, &edge.to_port].into_iter().flatten() {
        if port.value.at != PortAt::Auto {
            return None;
        }
        if across && sideways(port.value.side) {
            return None;
        }
        if !across && !sideways(port.value.side) {
            return None;
        }
    }
    if across && (edge.from_row.is_some() || edge.to_row.is_some()) {
        return None;
    }
    let (grid, outer_from, outer_to) = common_grid(measured, edge)?;
    let (horiz, vert) = facing_sides(outer_from, outer_to);
    let side = if across {
        if horiz.is_some() {
            return None;
        }
        vert?
    } else {
        if vert.is_some() {
            return None;
        }
        horiz?
    };
    if stands_between_areas(measured, grid, outer_from, outer_to, across) {
        return None;
    }
    if !movable_for_spring(b_from, across) && !movable_for_spring(b_to, across) {
        return None;
    }
    let from_row = edge.row(false).and_then(|r| measured.row_of(from, r));
    let to_row = edge.row(true).and_then(|r| measured.row_of(to, r));
    if (from_row.is_some() && to_row.is_none() && b_to.decl.container.is_some())
        || (to_row.is_some() && from_row.is_none() && b_from.decl.container.is_some())
    {
        return None;
    }

    let (min_a, max_a) = reachable_in_grid(
        measured,
        baseline,
        sized,
        from,
        &outer_from.name,
        grid,
        across,
    );
    let (min_b, max_b) =
        reachable_in_grid(measured, baseline, sized, to, &outer_to.name, grid, across);

    let (r_from, r_to) = (baseline.boxes.get(from)?.rect, baseline.boxes.get(to)?.rect);
    let (a0, a1) = if across {
        (i64::from(r_from.x0), i64::from(r_from.x1))
    } else {
        (i64::from(r_from.y0), i64::from(r_from.y1))
    };
    let (b0, b1) = if across {
        (i64::from(r_to.x0), i64::from(r_to.x1))
    } else {
        (i64::from(r_to.y0), i64::from(r_to.y1))
    };
    let side_shift = |name: &Name, r: tympan_kernel::Rect| -> i64 {
        if across {
            return 0;
        }
        let h = sub(i64::from(r.y1), i64::from(r.y0));
        sub(side_mid_y(measured, name, r), half(h))
    };
    let base_c_a = from_row.map_or_else(
        || add(half(add(a0, a1)), side_shift(from, r_from)),
        |r| add(a0, floor_whole(r)),
    );
    let base_c_b = to_row.map_or_else(
        || add(half(add(b0, b1)), side_shift(to, r_to)),
        |r| add(b0, floor_whole(r)),
    );

    let shift_a = sub(base_c_a, half(add(a0, a1)));
    let shift_b = sub(base_c_b, half(add(b0, b1)));
    let (lo_a, hi_a) = (add(min_a, shift_a), add(max_a, shift_a));
    let (lo_b, hi_b) = (add(min_b, shift_b), add(max_b, shift_b));

    let intervals_overlap = lo_a <= hi_b && lo_b <= hi_a;
    let centers_overlap = (a0 <= base_c_b && base_c_b <= a1) || (b0 <= base_c_a && base_c_a <= b1);
    let same_edge = same_boundary(measured, from, outer_from, to, outer_to, across);
    if !intervals_overlap && !centers_overlap && !same_edge {
        return None;
    }

    let mut trivial = false;
    if from_row.is_none()
        && to_row.is_none()
        && measured.figure.parent_of(from) == measured.figure.parent_of(to)
        && let (Some((_, af)), Some((_, at))) = (own_area(measured, from), own_area(measured, to))
    {
        let (f_first, f_span) = if across {
            (af.column, af.columns)
        } else {
            (af.row, af.rows)
        };
        let (t_first, t_span) = if across {
            (at.column, at.columns)
        } else {
            (at.row, at.rows)
        };
        let same_track = f_first == t_first && f_span == t_span;
        if same_track && side_shift(from, r_from) == side_shift(to, r_to) {
            trivial = true;
        }
        // A sibling stretching across multiple tracks (or a spanning chart) already covers a
        // narrower sibling inside those tracks; centring the narrower box on the spanning one
        // would bloat its track.
        let f_covers_t = f_span > t_span
            && f_first <= t_first
            && t_first.saturating_add(t_span) <= f_first.saturating_add(f_span)
            && (stretches_on(b_from, across) || b_from.decl.is_chart);
        let t_covers_f = t_span > f_span
            && t_first <= f_first
            && f_first.saturating_add(f_span) <= t_first.saturating_add(t_span)
            && (stretches_on(b_to, across) || b_to.decl.is_chart);
        if f_covers_t || t_covers_f {
            return None;
        }
    }

    Some(EdgeCandidate {
        from,
        from_side: side_key(side),
        from_row,
        to,
        to_side: side_key(opposite(side)),
        to_row,
        from_slack: sub(hi_a, lo_a).max(0),
        to_slack: sub(hi_b, lo_b).max(0),
        trivial,
    })
}

/// Whether `a` (inside `outer_a`) and `b` (inside `outer_b`) both stand at the very first track
/// or both stand at the very last track along `across` inside their common outer boundary (for
/// example, `catalogue` in `archive` col 0 facing `people` in outer col 0).
fn same_boundary<'a>(
    measured: &Measured<'a>,
    a: &'a Name,
    outer_a: &Area,
    b: &'a Name,
    outer_b: &Area,
    across: bool,
) -> bool {
    let at_start = |mut cur: &'a Name, outer: &Name| -> bool {
        while cur != outer {
            let Some((_, area)) = own_area(measured, cur) else {
                return false;
            };
            let first = if across { area.column } else { area.row };
            if first != 0 {
                return false;
            }
            let Some(parent) = measured.figure.parent_of(cur) else {
                return false;
            };
            cur = parent;
        }
        true
    };
    let at_end = |mut cur: &'a Name, outer: &Name| -> bool {
        while cur != outer {
            let Some((grid, area)) = own_area(measured, cur) else {
                return false;
            };
            let Some(&(_, g)) = measured.grids.iter().find(|(c, _)| *c == grid) else {
                return false;
            };
            let (end, total) = if across {
                (
                    area.column.saturating_add(area.columns),
                    g.areas.value.columns(),
                )
            } else {
                (area.row.saturating_add(area.rows), g.areas.value.rows())
            };
            if end != total {
                return false;
            }
            let Some(parent) = measured.figure.parent_of(cur) else {
                return false;
            };
            cur = parent;
        }
        true
    };
    let (a_start, a_end) = if across {
        (
            outer_a.column,
            outer_a.column.saturating_add(outer_a.columns),
        )
    } else {
        (outer_a.row, outer_a.row.saturating_add(outer_a.rows))
    };
    let (b_start, b_end) = if across {
        (
            outer_b.column,
            outer_b.column.saturating_add(outer_b.columns),
        )
    } else {
        (outer_b.row, outer_b.row.saturating_add(outer_b.rows))
    };
    (a_start == b_start && at_start(a, &outer_a.name) && at_start(b, &outer_b.name))
        || (a_end == b_end && at_end(a, &outer_a.name) && at_end(b, &outer_b.name))
}

/// Whether `b` is allowed to shift for automatic straight-edge or fork springs on `across`.
fn movable_for_spring(b: &MeasuredBox<'_>, across: bool) -> bool {
    if b.decl.offset.is_some() {
        return false;
    }
    let (ax, ay) = overrides::alignment(b.decl);
    let align = if across { ax } else { ay };
    if b.decl.container.is_some() {
        !matches!(align, Some(Align::Start | Align::End))
    } else {
        !overrides::placed(align)
    }
}

/// Reachable centre interval `[min_c, max_c]` of `name` inside `outer`'s baseline cell in `grid`
/// without growing `grid` itself.
fn reachable_in_grid<'a>(
    measured: &Measured<'a>,
    baseline: &Arrangement,
    sized: &BTreeMap<Option<&'a Name>, SizedGrid>,
    name: &'a Name,
    outer: &'a Name,
    grid: Option<&'a Name>,
    across: bool,
) -> (i64, i64) {
    let Some(r) = baseline.boxes.get(name).map(|f| f.rect) else {
        return (0, 0);
    };
    let (u0, u1) = if across {
        (i64::from(r.x0), i64::from(r.x1))
    } else {
        (i64::from(r.y0), i64::from(r.y1))
    };
    let u_size = sub(u1, u0);
    let u_center = half(add(u0, u1));

    if name == outer
        && let Some(b) = measured.boxes.get(name)
        && !movable_for_spring(b, across)
    {
        return (u_center, u_center);
    }

    let mut before = 0_i64;
    let mut after = 0_i64;
    let mut cur = name;
    while cur != outer {
        let Some(parent) = measured.figure.parent_of(cur) else {
            break;
        };
        let Some((_, area)) = own_area(measured, cur) else {
            break;
        };
        let Some(sg) = sized.get(&Some(parent)) else {
            break;
        };
        let Some(pb) = measured.boxes.get(parent) else {
            break;
        };
        let (tracks, span_total, pad_b, pad_a) = if across {
            (
                &sg.columns,
                sg.width,
                add(sg.inset.left, sg.lanes.left),
                add(sg.inset.right, sg.lanes.right),
            )
        } else {
            let band = measured.band(pb, pb.head().1);
            let below = pb.heading_below();
            (
                &sg.rows,
                sg.height,
                add(
                    sg.inset.top,
                    add(if below { 0 } else { band }, sg.lanes.top),
                ),
                add(
                    sg.inset.bottom,
                    add(if below { band } else { 0 }, sg.lanes.bottom),
                ),
            )
        };
        let (first, span) = if across {
            (area.column, area.columns)
        } else {
            (area.row, area.rows)
        };
        let last = first.saturating_add(span).saturating_sub(1);
        let t_start = tracks.get(first).map_or(0, |t| i64::from(t.start));
        let t_end = tracks.get(last).map_or(span_total, |t| i64::from(t.end));
        before = add(before, add(pad_b, t_start));
        after = add(after, add(pad_a, sub(span_total, t_end)));
        cur = parent;
    }

    let (cell_lo, cell_hi) = outer_bounds(measured, baseline, outer, grid, across);
    let min_c = add(add(cell_lo, before), half(u_size));
    let max_c = sub(sub(cell_hi, after), half(u_size));
    if min_c <= max_c {
        (min_c, max_c)
    } else {
        (min_c, min_c)
    }
}

/// The outer interval `[lo, hi]` that `outer` may occupy in `grid` in the baseline arrangement.
fn outer_bounds<'a>(
    measured: &Measured<'a>,
    baseline: &Arrangement,
    outer: &'a Name,
    grid: Option<&'a Name>,
    across: bool,
) -> (i64, i64) {
    let Some(outer_frame) = baseline.boxes.get(outer).map(|f| f.rect) else {
        return (0, 0);
    };
    let (o0, o1) = if across {
        (i64::from(outer_frame.x0), i64::from(outer_frame.x1))
    } else {
        (i64::from(outer_frame.y0), i64::from(outer_frame.y1))
    };
    let Some(outer_box) = measured.boxes.get(outer) else {
        return (o0, o1);
    };
    let (ax, ay) = overrides::alignment(outer_box.decl);
    let align = if across { ax } else { ay };
    if matches!(align, Some(Align::Start | Align::End)) {
        return (o0, o1);
    }
    let Some((_, area)) = own_area(measured, outer) else {
        return (o0, o1);
    };
    let Some(tracks) = baseline.grids.get(&grid.cloned()) else {
        return (o0, o1);
    };
    let list = if across {
        &tracks.columns
    } else {
        &tracks.rows
    };
    let (first, span) = if across {
        (area.column, area.columns)
    } else {
        (area.row, area.rows)
    };
    let last = first.saturating_add(span).saturating_sub(1);
    let start = list.get(first).map_or(o0, |t| i64::from(t.start));
    let end = list.get(last).map_or(o1, |t| i64::from(t.end));
    (start, end)
}

/// Nearest common grid of an edge's two ends and the outer areas holding them.
fn common_grid<'a>(
    measured: &Measured<'a>,
    decl: &'a EdgeDecl,
) -> Option<(Option<&'a Name>, &'a Area, &'a Area)> {
    let chain = |name: &'a Name| -> Vec<&'a Name> {
        std::iter::successors(Some(name), |n| measured.figure.parent_of(n)).collect()
    };
    let (from, to) = (&decl.from.value, &decl.to.value);
    let (a, b) = (chain(from), chain(to));
    if a.contains(&to) || b.contains(&from) {
        return None;
    }
    for &outer_a in &a {
        let grid = measured.figure.parent_of(outer_a);
        if let Some(&outer_b) = b.iter().find(|n| measured.figure.parent_of(n) == grid) {
            let &(_, areas) = measured.grids.iter().find(|(c, _)| *c == grid)?;
            let area = |name: &Name| areas.areas.value.areas().iter().find(|a| &a.name == name);
            return Some((grid, area(outer_a)?, area(outer_b)?));
        }
    }
    None
}

fn own_area<'a>(measured: &Measured<'a>, name: &'a Name) -> Option<(Option<&'a Name>, &'a Area)> {
    let grid = measured.figure.parent_of(name);
    let &(_, areas) = measured.grids.iter().find(|(c, _)| *c == grid)?;
    let area = areas.areas.value.areas().iter().find(|a| &a.name == name)?;
    Some((grid, area))
}

fn facing_sides(a: &Area, b: &Area) -> (Option<Side>, Option<Side>) {
    let across = if b.column >= a.column.saturating_add(a.columns) {
        Some(Side::E)
    } else if a.column >= b.column.saturating_add(b.columns) {
        Some(Side::W)
    } else {
        None
    };
    let down = if b.row >= a.row.saturating_add(a.rows) {
        Some(Side::S)
    } else if a.row >= b.row.saturating_add(b.rows) {
        Some(Side::N)
    } else {
        None
    };
    (across, down)
}

fn stands_between_areas(
    measured: &Measured<'_>,
    grid: Option<&Name>,
    a: &Area,
    b: &Area,
    across: bool,
) -> bool {
    let Some(&(_, g)) = measured.grids.iter().find(|(c, _)| *c == grid) else {
        return false;
    };
    let ends = |x: &Area| {
        (
            (x.column, x.column.saturating_add(x.columns)),
            (x.row, x.row.saturating_add(x.rows)),
        )
    };
    let (one, other) = (ends(a), ends(b));
    let over = |p: (usize, usize), q: (usize, usize)| p.0 < q.1 && q.0 < p.1;
    let strict_between = |p: (usize, usize), q: (usize, usize)| {
        if p.1 <= q.0 { (p.1, q.0) } else { (q.1, p.0) }
    };
    let (cols, rows) = if across {
        // Vertically facing: only tracks strictly between their rows can stand in the way.
        let between = strict_between(one.1, other.1);
        if between.0 >= between.1 {
            return false;
        }
        let shared = (one.0.0.max(other.0.0), one.0.1.min(other.0.1));
        let band = if shared.0 < shared.1 {
            shared
        } else {
            (one.0.0.min(other.0.0), one.0.1.max(other.0.1))
        };
        (band, between)
    } else {
        // Horizontally facing: only tracks strictly between their columns can stand in the way.
        let between = strict_between(one.0, other.0);
        if between.0 >= between.1 {
            return false;
        }
        let shared = (one.1.0.max(other.1.0), one.1.1.min(other.1.1));
        let band = if shared.0 < shared.1 {
            shared
        } else {
            (one.1.0.min(other.1.0), one.1.1.max(other.1.1))
        };
        (between, band)
    };
    g.areas.value.areas().iter().any(|area| {
        let here = ends(area);
        here != one && here != other && over(here.0, cols) && over(here.1, rows)
    })
}

/// How far below the top of `frame` a level line meets `name`'s east/west outline side.
fn side_mid_y(measured: &Measured<'_>, name: &Name, frame: tympan_kernel::Rect) -> i64 {
    let (low, high) = outline::within(measured, name, Side::E, frame);
    sub(half(add(low, high)), i64::from(frame.y0))
}

/// Returns `(var, offset)` where a straight-edge spring attaches to `name` on `across`.
fn edge_attach_ref(
    measured: &Measured<'_>,
    sizes: &BTreeMap<&Name, Size>,
    name: &Name,
    rep: BoxRep,
    row: Option<i64>,
    across: bool,
) -> Option<(Var, i64)> {
    if !across && let Some(r) = row {
        return Some((rep.start(), floor_whole(r)));
    }
    if !across
        && let BoxRep::Fixed { start, size, .. } = rep
        && let Some(s) = sizes.get(name)
    {
        let probe = rect(0, 0, s.width, size);
        return Some((start, floor_whole(side_mid_y(measured, name, probe))));
    }
    rep.center_ref()
}

fn heading_band(
    measured: &Measured<'_>,
    b: &MeasuredBox<'_>,
    grid: &SizedGrid,
    frame: tympan_kernel::Rect,
) -> Option<tympan_kernel::Rect> {
    let band = measured.band(b, b.head().1);
    if band <= 0 {
        return None;
    }
    let below = b.heading_below();
    let left = add(i64::from(frame.x0), grid.inset.left);
    let right = sub(i64::from(frame.x1), grid.inset.right);
    let top = add(i64::from(frame.y0), grid.inset.top);
    let bottom = sub(i64::from(frame.y1), grid.inset.bottom);
    let head = up_whole(b.head().1);
    let from = if below { sub(bottom, head) } else { top };
    Some(rect(left, from, right, add(from, head)))
}

fn occupied_heading(b: &MeasuredBox<'_>, band: tympan_kernel::Rect) -> tympan_kernel::Rect {
    let (left, right) = (i64::from(band.x0), i64::from(band.x1));
    let width = b.head().0;
    let from = b.caption.flush.start(left, right, width);
    rect(
        floor_whole(from).max(left),
        i64::from(band.y0),
        up_whole(add(from, width)).min(right),
        i64::from(band.y1),
    )
}

fn note_box<'a>(name: &'a Name) -> HardNote<'a> {
    HardNote {
        box_a: name,
        box_b: None,
        align_with: None,
    }
}

/// Translates [`SolveError`] into a clear diagnostic naming the conflicting chain of boxes.
fn solve_error_diagnostic(
    measured: &Measured<'_>,
    err: SolveError,
    notes: &BTreeMap<usize, HardNote<'_>>,
    across: bool,
) -> Vec<Diagnostic> {
    let axis_word = if across { "x" } else { "y" };
    match err {
        SolveError::Infeasible(cycle) => {
            let mut chain: Vec<String> = Vec::new();
            let mut subjects = Vec::new();
            for c_idx in &cycle {
                let Some(note) = notes.get(c_idx) else {
                    continue;
                };
                for name in std::iter::once(note.box_a).chain(note.box_b) {
                    let s = format!("'{}'", name.as_str());
                    if !chain.contains(&s) {
                        chain.push(s);
                    }
                }
                if let Some((owner, path, span)) = &note.align_with {
                    let item = ItemRef::Box((*owner).clone());
                    subjects.push(measured.figure.subject(Some(&item), path, *span));
                }
            }
            if subjects.is_empty() {
                for c_idx in &cycle {
                    if let Some(note) = notes.get(c_idx)
                        && let Some(decl) = measured.figure.box_named(note.box_a)
                    {
                        let item = ItemRef::Box(decl.name.value.clone());
                        subjects.push(measured.figure.subject(
                            Some(&item),
                            &decl.name.path,
                            decl.name.span,
                        ));
                        break;
                    }
                }
            }
            let boxes_text = if chain.is_empty() {
                "the boxes".to_owned()
            } else {
                chain.join(", ")
            };
            let mut diagnostic = Diagnostic::new(
                Code::G010,
                format!(
                    "Cannot satisfy alignment on the {axis_word} axis for {boxes_text}: the \
                     `align_with` relations contradict the grid order or fixed track sizes."
                ),
            );
            diagnostic.subjects = subjects;
            vec![diagnostic]
        }
        SolveError::InvalidVar(_)
        | SolveError::UnalignedConstraint { .. }
        | SolveError::InvalidQuantum(_) => vec![crate::of_file(
            measured.figure,
            Code::I001,
            format!("Global placement solver failed on the {axis_word} axis: {err:?}."),
        )],
    }
}
