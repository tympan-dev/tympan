//! The hard and soft constraints of one box inside its cell, and of a container round its
//! grid.

use tympan_model::figure::Align;
use tympan_model::id::Name;

use super::axis::{GridVars, Model};
use super::refusal::note_box;
use super::{Axis, W_CENTER_DEF, W_CONTAINER, W_INNER_CENTER, W_INNER_TOP};
use crate::block::{add, floor_whole, half, sub, up_whole};
use crate::overrides;
use crate::place::{MeasuredBox, Size, SizedGrid};
use crate::solve::{Solver, Var};

/// Representation of a box inside [`Solver`] along one axis.
#[derive(Clone, Copy)]
pub(super) enum BoxRep {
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
    pub(super) fn start(self) -> Var {
        match self {
            BoxRep::Fixed { start, .. } | BoxRep::Flex { start, .. } => start,
        }
    }

    /// Returns `(var, offset)` such that `x[var] + offset` is the box's centre along this axis.
    pub(super) fn center_ref(self) -> Option<(Var, i64)> {
        match self {
            BoxRep::Fixed { start, mid, .. } => Some((start, mid)),
            BoxRep::Flex { center, .. } => center.map(|v| (v, 0)),
        }
    }

    pub(super) fn bounds(self, solution: &[i64]) -> (i64, i64) {
        let get = |v: Var| solution.get(v.0).copied().unwrap_or(0);
        match self {
            BoxRep::Fixed { start, size, .. } => {
                let s = get(start);
                (s, add(s, size))
            }
            BoxRep::Flex { start, end, .. } => (get(start), get(end)),
        }
    }

    /// `(var, offset)` such that `x[var] + offset` is the box's far edge.
    fn far(self) -> (Var, i64) {
        match self {
            BoxRep::Fixed { start, size, .. } => (start, size),
            BoxRep::Flex { end, .. } => (end, 0),
        }
    }
}

/// What a container's grid and heading ask of its border along one axis.
#[derive(Default)]
struct Shell {
    pad_before: i64,
    pad_after: i64,
    min_own: i64,
    inner_natural: i64,
}

/// One box as the axis sees it, and the cell it is in.
pub(super) struct CellBox<'m, 'a> {
    name: &'a Name,
    b: &'m MeasuredBox<'a>,
    size: Size,
    cell: (Var, Var),
    across: bool,
    needs_center: bool,
    align: Option<Align>,
    /// Whether it has a size of its own on this axis.
    fixed_dim: bool,
    stretch: bool,
}

impl<'m, 'a> CellBox<'m, 'a> {
    pub(super) fn new(
        axis: Axis<'m, 'a>,
        b: &'m MeasuredBox<'a>,
        size: Size,
        cell: (Var, Var),
        needs_center: bool,
    ) -> Self {
        let across = axis.across;
        let is_container = b.decl.inside.container.is_some();
        let (across_align, down_align) = overrides::alignment(b.decl);
        let axis_align = if across { across_align } else { down_align };
        let has_align_with = b.decl.geometry.align_with.as_ref().is_some_and(|aw| {
            if across {
                aw.x.is_some()
            } else {
                aw.y.is_some()
            }
        });
        let own = !b.style.shape.stretches();
        let fixed_dim = if across {
            b.decl.geometry.width.is_some()
        } else {
            b.decl.geometry.height.is_some()
        };
        let stretch = !own
            && !fixed_dim
            && !has_align_with
            && match axis_align {
                Some(Align::Stretch) => true,
                None => is_container,
                Some(Align::Start | Align::Center | Align::End) => false,
            };
        CellBox {
            name: &b.decl.name.value,
            b,
            size,
            cell,
            across,
            needs_center,
            align: axis_align,
            fixed_dim,
            stretch,
        }
    }

    /// The box's own extent along the axis.
    fn extent(&self) -> i64 {
        if self.across {
            self.size.width
        } else {
            self.size.height
        }
    }

    /// Adds the variables of a box that holds no grid.
    pub(super) fn leaf(&self, model: &mut Model<'a>) -> BoxRep {
        let box_size = self.extent();
        if self.stretch {
            let start = model.solver.add_var();
            let end = model.solver.add_var();
            let c_min = model.solver.add_separation(start, end, box_size);
            model.note(c_min, note_box(self.name));
            let center = self
                .needs_center
                .then(|| define_flex_center(&mut model.solver, start, end));
            BoxRep::Flex { start, end, center }
        } else {
            let start = model.solver.add_var();
            BoxRep::Fixed {
                start,
                size: box_size,
                mid: floor_whole(half(box_size)),
            }
        }
    }

    /// What the container's grid asks of its border.
    fn shell(&self, axis: Axis<'_, 'a>, inner_sized: Option<&SizedGrid>) -> Shell {
        let (b, name, across) = (self.b, self.name, self.across);
        let (measured, demand) = (axis.given.measured, axis.given.demand);
        let Some(inner) = inner_sized else {
            return Shell::default();
        };
        let (head_w, head_h) = b.head();
        let least_box = demand.boxes.get(name).copied().unwrap_or((0, 0));
        let (pad_before, pad_after, min_own, inner_natural) = if across {
            let pb = add(inner.inset.left, inner.lanes.left);
            let pa = add(inner.inset.right, inner.lanes.right);
            let min_w = b
                .decl
                .geometry
                .min_width
                .as_ref()
                .map_or(0, |l| i64::from(l.value));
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
            let min_h = b
                .decl
                .geometry
                .min_height
                .as_ref()
                .map_or(0, |l| i64::from(l.value));
            let own = add(band, inner.inset.down())
                .max(i64::from(least_box.1))
                .max(min_h);
            (pb, pa, up_whole(own), inner.height)
        };
        Shell {
            pad_before,
            pad_after,
            min_own,
            inner_natural,
        }
    }

    /// Adds containment, padding, heading-band and inner-grid positioning constraints for a
    /// container.
    pub(super) fn container(
        &self,
        model: &mut Model<'a>,
        axis: Axis<'_, 'a>,
        inner_sized: Option<&SizedGrid>,
        inner_vars: Option<&GridVars>,
    ) -> BoxRep {
        let Shell {
            pad_before,
            pad_after,
            min_own,
            inner_natural,
        } = self.shell(axis, inner_sized);

        let fixed_size = self.extent();
        let natural_needed = add(add(inner_natural, pad_before), pad_after);
        let undersized_fixed = self.fixed_dim && fixed_size < natural_needed;
        // When this container's own inner grid is not in the QP (`inner_vars.is_none()`), its rigid
        // inner grid still needs `natural_needed` inside its border.
        let min_hard = if inner_vars.is_some() {
            min_own
        } else {
            natural_needed.max(min_own)
        };

        let rep = if self.fixed_dim {
            let start = model.solver.add_var();
            BoxRep::Fixed {
                start,
                size: fixed_size,
                mid: floor_whole(half(fixed_size)),
            }
        } else {
            let start = model.solver.add_var();
            let end = model.solver.add_var();
            let c_min = model.solver.add_separation(start, end, min_hard);
            model.note(c_min, note_box(self.name));
            let center = self
                .needs_center
                .then(|| define_flex_center(&mut model.solver, start, end));
            if !self.stretch {
                model.solver.objective.add_spring(
                    start,
                    end,
                    natural_needed.max(min_own),
                    W_CONTAINER,
                );
            }
            BoxRep::Flex { start, end, center }
        };

        let Some(iv) = inner_vars else {
            return rep;
        };
        let (Some(&inner_first), Some(&inner_last)) = (iv.starts.first(), iv.ends.last()) else {
            return rep;
        };
        if undersized_fixed {
            let start = rep.start();
            let off = if self.across {
                let spare = sub(fixed_size, natural_needed);
                add(pad_before, floor_whole(half(spare)))
            } else {
                pad_before
            };
            model.solver.add_equality(start, inner_first, off);
        } else {
            self.tie_grid(
                model,
                rep,
                (inner_first, inner_last),
                (pad_before, pad_after),
            );
        }
        rep
    }

    /// Keeps the inner grid inside the padding, and where it belongs there.
    fn tie_grid(
        &self,
        model: &mut Model<'a>,
        rep: BoxRep,
        (inner_first, inner_last): (Var, Var),
        (pad_before, pad_after): (i64, i64),
    ) {
        let c0 = model
            .solver
            .add_separation(rep.start(), inner_first, pad_before);
        // inner_last + pad_after <= far  <=>  inner_last + (pad_after - size) <= start
        let (far, size) = rep.far();
        let c1 = model
            .solver
            .add_separation(inner_last, far, sub(pad_after, size));
        model.note(c0, note_box(self.name));
        model.note(c1, note_box(self.name));
        if !self.across {
            model
                .solver
                .objective
                .add_spring(rep.start(), inner_first, pad_before, W_INNER_TOP);
            return;
        }
        let Some((c_var, c_off)) = rep.center_ref() else {
            return;
        };
        let pad_shift = add(c_off, floor_whole(half(sub(pad_before, pad_after))));
        let target_mid = if pad_shift == 0 {
            c_var
        } else {
            let mid = model.solver.add_var();
            model.solver.add_equality(c_var, mid, pad_shift);
            mid
        };
        model.solver.objective.add_center_spring(
            target_mid,
            vec![inner_first, inner_last],
            W_INNER_CENTER,
        );
    }

    /// Cell containment & explicit `align`. Whether the box is left free in its cell.
    pub(super) fn keep_in_cell(&self, model: &mut Model<'a>, rep: BoxRep) -> bool {
        let (cell_start, cell_end) = self.cell;
        let (hang_before, hang_after) = if self.across { self.b.hang() } else { (0, 0) };
        let (start, (far, size)) = (rep.start(), rep.far());
        let note = note_box(self.name);
        if self.stretch && matches!(rep, BoxRep::Flex { .. }) {
            let c0 = model.solver.add_equality(cell_start, start, 0);
            let c1 = model.solver.add_equality(far, cell_end, 0);
            model.note(c0, note.clone());
            model.note(c1, note);
            return false;
        }
        match self.align {
            Some(Align::Start) => {
                let c0 = model
                    .solver
                    .add_equality(cell_start, start, sub(0, hang_before));
                model.note(c0, note.clone());
                if hang_before == 0 {
                    let c1 = model.solver.add_separation(far, cell_end, size);
                    model.note(c1, note);
                }
                false
            }
            Some(Align::End) => {
                // far + size == cell_end + hang_after  <=>  far + (size - hang_after) == cell_end
                let c1 = model
                    .solver
                    .add_equality(far, cell_end, sub(size, hang_after));
                model.note(c1, note.clone());
                if hang_after == 0 {
                    let c0 = model.solver.add_separation(cell_start, start, 0);
                    model.note(c0, note);
                }
                false
            }
            Some(Align::Center | Align::Stretch) | None => {
                let c0 = model.solver.add_separation(cell_start, start, 0);
                let c1 = model.solver.add_separation(far, cell_end, size);
                model.note(c0, note.clone());
                model.note(c1, note);
                true
            }
        }
    }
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
