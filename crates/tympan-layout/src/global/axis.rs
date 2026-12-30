//! The global 1D constraint system of one axis, built and solved.

use std::collections::BTreeMap;

use tympan_model::diag::Diagnostic;
use tympan_model::figure::Area;
use tympan_model::id::Name;

use super::boxes::{BoxRep, CellBox};
use super::couplings::{self, AxisCouplings};
use super::edges::edge_attach_ref;
use super::reach::span_on;
use super::refusal::{HardNote, solve_error_diagnostic};
use super::{Axis, AxisResult, W_CELL_CENTER, W_EDGE, W_FORK, W_GAP, W_TRACK_GROW, rebuild};
use crate::block::{add, floor_whole, half, sub};
use crate::place::SizedGrid;
use crate::solve::{Solver, Var};

/// Variables allocated for one grid along one axis.
pub(super) struct GridVars {
    pub(super) starts: Vec<Var>,
    pub(super) ends: Vec<Var>,
}

/// The variables and constraints of one axis as they are put together.
#[derive(Default)]
pub(super) struct Model<'a> {
    pub(super) solver: Solver,
    notes: BTreeMap<usize, HardNote<'a>>,
    pub(super) grid_vars: BTreeMap<Option<&'a Name>, GridVars>,
    pub(super) box_reps: BTreeMap<&'a Name, BoxRep>,
}

/// A coupled box or container that is free to sit anywhere in its cell.
type Free<'a> = (&'a Name, Option<&'a Name>, &'a Area);

/// Builds and solves the global 1D constraint system for one axis.
pub(super) fn solve<'a>(
    axis: Axis<'_, 'a>,
    root_origin: i64,
) -> Result<AxisResult<'a>, Vec<Diagnostic>> {
    let couplings = couplings::collect(axis);
    // With no cross-box alignment relation on this axis, the baseline grid placement is already
    // the exact unique global optimum of the compactness and cell-centring constraints.
    if couplings.is_empty() {
        return Ok(rebuild::baseline_axis(axis));
    }

    let mut model = Model::default();
    model.add_tracks(axis, &couplings, root_origin);
    let free = model.add_boxes(axis, &couplings);
    model.align(&couplings);
    model.centre_forks(&couplings);
    model.spring_edges(axis, &couplings);
    model.centre_free(axis, free);
    let solution = model.solve(axis)?;
    Ok(rebuild::reconstruct(axis, &model, &solution))
}

impl<'a> Model<'a> {
    /// Says which boxes the hard constraint `index` is about.
    pub(super) fn note(&mut self, index: usize, note: HardNote<'a>) {
        self.notes.insert(index, note);
    }

    /// Allocates track variables for active grids (grids holding any coupled box or ancestor of
    /// one); uncoupled subtrees inherit their solved container position directly afterward.
    fn add_tracks(&mut self, axis: Axis<'_, 'a>, couplings: &AxisCouplings<'a>, root_origin: i64) {
        let Axis { given, across } = axis;
        for &(container, grid) in &given.measured.grids {
            if !couplings.active_grids.contains(&container) {
                continue;
            }
            let Some(sg) = given.sized.get(&container) else {
                continue;
            };
            let count = if across {
                grid.areas.value.columns()
            } else {
                grid.areas.value.rows()
            };
            let starts = self.solver.add_vars(count);
            let ends = self.solver.add_vars(count);
            if container.is_none()
                && let Some(&first) = starts.first()
            {
                self.solver.pin(first, root_origin);
            }
            add_track_constraints(&mut self.solver, sg, across, &starts, &ends);
            self.grid_vars.insert(container, GridVars { starts, ends });
        }
    }

    /// Allocates variables for coupled boxes and active containers inside active grids.
    /// Uncoupled leaf boxes sit directly in their solved cells after the QP finishes.
    fn add_boxes(&mut self, axis: Axis<'_, 'a>, couplings: &AxisCouplings<'a>) -> Vec<Free<'a>> {
        let mut free = Vec::new();
        for &(container, grid) in &axis.given.measured.grids {
            for area in grid.areas.value.areas() {
                self.add_box(axis, couplings, (container, area), &mut free);
            }
        }
        free
    }

    fn add_box(
        &mut self,
        axis: Axis<'_, 'a>,
        couplings: &AxisCouplings<'a>,
        (container, area): (Option<&'a Name>, &'a Area),
        free_coupled: &mut Vec<Free<'a>>,
    ) {
        let Axis { given, across } = axis;
        let Some(gv) = self.grid_vars.get(&container) else {
            return;
        };
        let (Some(b), Some(&size)) = (
            given.measured.boxes.get(&area.name),
            given.sizes.get(&area.name),
        ) else {
            return;
        };
        let is_coupled = couplings.coupled_boxes.contains(&area.name);
        let is_active_container = couplings.active_grids.contains(&Some(&area.name));
        let (first, span) = span_on(area, across);
        let last = first.saturating_add(span).saturating_sub(1);
        let (Some(&cell_start), Some(&cell_end)) = (gv.starts.get(first), gv.ends.get(last)) else {
            return;
        };
        let own_size = if across { size.width } else { size.height };
        if !is_coupled && !is_active_container {
            // Even an uncoupled spanning box must still fit inside its solved cell when
            // pre-widened minimum gaps are used.
            if span > 1 {
                self.solver.add_separation(cell_start, cell_end, own_size);
            }
            return;
        }
        let needs_center = is_coupled || (across && is_active_container);
        let placed = CellBox::new(axis, b, size, (cell_start, cell_end), needs_center);
        let rep = if b.decl.inside.container.is_none() {
            placed.leaf(self)
        } else {
            let inner_vars = self.grid_vars.remove(&Some(&area.name));
            let inner_sized = given.sized.get(&Some(&area.name));
            let rep = placed.container(self, axis, inner_sized, inner_vars.as_ref());
            if let Some(vars) = inner_vars {
                self.grid_vars.insert(Some(&area.name), vars);
            }
            rep
        };
        let free = placed.keep_in_cell(self, rep);
        let has_cell_slack = span > 1
            || given.sized.get(&container).is_some_and(|sg| {
                let tracks = if across { &sg.columns } else { &sg.rows };
                let t_sz = tracks
                    .get(first)
                    .map_or(0, |t| sub(i64::from(t.end), i64::from(t.start)));
                t_sz > own_size
            });
        if free && (!is_coupled || has_cell_slack) {
            free_coupled.push((&b.decl.name.value, container, area));
        }
        self.box_reps.insert(&b.decl.name.value, rep);
    }

    /// Hard equalities: explicit symmetric `align_with`, then acyclic table row-to-row joins in
    /// non-fixed rows (Y only).
    fn align(&mut self, couplings: &AxisCouplings<'a>) {
        for (a_name, b_name, path, span) in &couplings.align_withs {
            let (Some(ra), Some(rb)) = (self.box_reps.get(a_name), self.box_reps.get(b_name))
            else {
                continue;
            };
            if let (Some((va, oa)), Some((vb, ob))) = (ra.center_ref(), rb.center_ref()) {
                let c_idx = self.solver.add_equality(va, vb, sub(oa, ob));
                self.notes.insert(
                    c_idx,
                    HardNote {
                        box_a: a_name,
                        box_b: Some(b_name),
                        align_with: Some((a_name, path.clone(), *span)),
                    },
                );
            }
        }
        for join in &couplings.table_joins {
            if let (Some(&ra), Some(&rb)) = (self.box_reps.get(join.a), self.box_reps.get(join.b)) {
                self.solver.add_equality(ra.start(), rb.start(), join.delta);
            }
        }
    }

    /// Soft tree/fork centring springs.
    fn centre_forks(&mut self, couplings: &AxisCouplings<'a>) {
        for fc in &couplings.fork_centers {
            let Some(p_ref) = self.box_reps.get(fc.parent).and_then(|r| r.center_ref()) else {
                continue;
            };
            let mut child_vars = Vec::with_capacity(fc.children.len());
            let mut const_offset: i64 = 0;
            for &child in &fc.children {
                if let Some((cv, co)) = self.box_reps.get(child).and_then(|r| r.center_ref()) {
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
                let v = self.solver.add_var();
                self.solver.add_equality(p_ref.0, v, floor_whole(shift));
                v
            };
            self.solver
                .objective
                .add_center_spring(p_var, child_vars, W_FORK);
        }
    }

    /// Soft cross-container and intra-grid straight-edge springs.
    fn spring_edges(&mut self, axis: Axis<'_, 'a>, couplings: &AxisCouplings<'a>) {
        let Axis { given, across } = axis;
        for c in &couplings.edge_springs {
            let (Some(&ra), Some(&rb)) = (self.box_reps.get(c.from), self.box_reps.get(c.to))
            else {
                continue;
            };
            let end_a =
                edge_attach_ref(given.measured, given.sizes, c.from, ra, c.from_row, across);
            let end_b = edge_attach_ref(given.measured, given.sizes, c.to, rb, c.to_row, across);
            if let (Some((va, oa)), Some((vb, ob))) = (end_a, end_b) {
                self.solver
                    .objective
                    .add_spring(va, vb, sub(oa, ob), W_EDGE);
            }
        }
    }

    /// Soft cell centring for uncoupled free containers in active grids.
    fn centre_free(&mut self, axis: Axis<'_, 'a>, free: Vec<Free<'a>>) {
        let across = axis.across;
        for (name, container, area) in free {
            let (Some(rep), Some(gv)) = (self.box_reps.get(name), self.grid_vars.get(&container))
            else {
                continue;
            };
            let Some((c_var, c_off)) = rep.center_ref() else {
                continue;
            };
            let (first, span) = span_on(area, across);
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
                    let v = self.solver.add_var();
                    self.solver.add_equality(c_var, v, c_off);
                    v
                };
                self.solver
                    .objective
                    .add_center_spring(target, vec![lo, hi], W_CELL_CENTER);
            }
        }
    }

    /// Solves and projects onto whole scene units while preserving every hard constraint.
    fn solve(&self, axis: Axis<'_, 'a>) -> Result<Vec<i64>, Vec<Diagnostic>> {
        let Axis { given, across } = axis;
        let refused = |err| solve_error_diagnostic(given.measured, err, &self.notes, across);
        let raw = self.solver.solve().map_err(refused)?;
        debug_assert!(
            self.solver.verify(raw.positions()),
            "raw solve() violated hard constraint (across={across})"
        );
        let solution = raw.round_whole(&self.solver).map_err(refused)?;
        debug_assert!(
            self.solver.verify(&solution),
            "round_whole() violated hard constraint (across={across})"
        );
        Ok(solution)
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
