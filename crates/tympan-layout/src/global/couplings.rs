//! What ties boxes of one axis to one another, and so which boxes and grids the solver must
//! take.

use std::collections::{BTreeMap, BTreeSet};

use tympan_model::figure::{Side, TrackSpec};
use tympan_model::id::Name;
use tympan_model::span::Span;

use super::Axis;
use super::edges::{EdgeCandidate, straight_edge_springs};
use super::reach::{extent_on, movable_for_spring, own_area, reachable_in_grid};
use crate::block::{add, floor_whole, half, sub};
use crate::overrides;
use crate::place::Measured;

/// One `align_with`: the box, its target, and where it was written.
pub(super) type AlignWith<'a> = (&'a Name, &'a Name, String, Span);

/// One resolved table row-to-row equality `top(a) + delta == top(b)`.
#[derive(Clone, Copy)]
pub(super) struct TableRowJoin<'a> {
    pub(super) a: &'a Name,
    pub(super) b: &'a Name,
    pub(super) delta: i64,
}

/// One resolved fork centring relation `parent` over `children`.
pub(super) struct ForkCenter<'a> {
    pub(super) parent: &'a Name,
    pub(super) children: Vec<&'a Name>,
}

/// All coupling relations collected for one axis before building the QP.
pub(super) struct AxisCouplings<'a> {
    pub(super) align_withs: Vec<AlignWith<'a>>,
    pub(super) table_joins: Vec<TableRowJoin<'a>>,
    pub(super) fork_centers: Vec<ForkCenter<'a>>,
    pub(super) edge_springs: Vec<EdgeCandidate<'a>>,
    pub(super) coupled_boxes: BTreeSet<&'a Name>,
    pub(super) active_grids: BTreeSet<Option<&'a Name>>,
}

impl<'a> AxisCouplings<'a> {
    pub(super) fn is_empty(&self) -> bool {
        self.align_withs.is_empty()
            && self.table_joins.is_empty()
            && self.fork_centers.is_empty()
            && self.edge_springs.is_empty()
    }
}

/// Collects every alignment coupling on `across` and marks all boxes and ancestor grids that must
/// enter the global solver.
pub(super) fn collect<'a>(axis: Axis<'_, 'a>) -> AxisCouplings<'a> {
    let Axis { given, across } = axis;
    let measured = given.measured;
    let (align_withs, explicitly_aligned) = aligned_by_name(measured, across);

    let mut row_joined: BTreeSet<&'a Name> = BTreeSet::new();
    let table_joins = if !across {
        collect_table_row_joins(measured, &explicitly_aligned, &mut row_joined)
    } else {
        Vec::new()
    };

    let fork_centers = fork_centers(axis);
    let mut edge_springs = straight_edge_springs(axis, &row_joined);
    if align_withs.is_empty()
        && table_joins.is_empty()
        && fork_centers.is_empty()
        && edge_springs.iter().all(|e| e.trivial)
    {
        edge_springs.clear();
    }

    let mut couplings = AxisCouplings {
        align_withs,
        table_joins,
        fork_centers,
        edge_springs,
        coupled_boxes: BTreeSet::new(),
        active_grids: BTreeSet::new(),
    };
    couplings.coupled_boxes = coupled(&couplings);
    couplings.active_grids = holding(measured, &couplings.coupled_boxes);
    couplings
}

/// Every `align_with` on the axis whose target is drawn, and the boxes they name.
fn aligned_by_name<'a>(
    measured: &Measured<'a>,
    across: bool,
) -> (Vec<AlignWith<'a>>, BTreeSet<&'a Name>) {
    let mut align_withs = Vec::new();
    let mut explicitly_aligned: BTreeSet<&'a Name> = BTreeSet::new();
    for decl in &measured.figure.boxes {
        let Some(aw) = &decl.geometry.align_with else {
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
    (align_withs, explicitly_aligned)
}

/// Every box that some coupling ties.
fn coupled<'a>(couplings: &AxisCouplings<'a>) -> BTreeSet<&'a Name> {
    let mut coupled_boxes: BTreeSet<&'a Name> = BTreeSet::new();
    for &(a, b, _, _) in &couplings.align_withs {
        coupled_boxes.insert(a);
        coupled_boxes.insert(b);
    }
    for j in &couplings.table_joins {
        coupled_boxes.insert(j.a);
        coupled_boxes.insert(j.b);
    }
    for fc in &couplings.fork_centers {
        coupled_boxes.insert(fc.parent);
        for &c in &fc.children {
            coupled_boxes.insert(c);
        }
    }
    for e in &couplings.edge_springs {
        coupled_boxes.insert(e.from);
        coupled_boxes.insert(e.to);
    }
    coupled_boxes
}

/// Any grid holding a coupled box, plus every ancestor grid up to `None`, must enter the QP.
fn holding<'a>(
    measured: &Measured<'a>,
    coupled_boxes: &BTreeSet<&'a Name>,
) -> BTreeSet<Option<&'a Name>> {
    let mut active_grids: BTreeSet<Option<&'a Name>> = BTreeSet::new();
    for &name in coupled_boxes {
        let mut cur = measured.figure.parent_of(name);
        while let Some(parent) = cur {
            active_grids.insert(Some(parent));
            cur = measured.figure.parent_of(parent);
        }
        active_grids.insert(None);
    }
    active_grids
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
        if edge.routing.via.is_some() || edge.routing.lane.is_some() {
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
        b.decl.inside.container.is_none()
            && b.decl.geometry.offset.is_none()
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

/// Tree & fork centring relations on the axis.
fn fork_centers<'a>(axis: Axis<'_, 'a>) -> Vec<ForkCenter<'a>> {
    let Axis { given, across } = axis;
    let measured = given.measured;
    let mut out = Vec::new();
    for f in given.forks {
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
        let (children, mean_child) = children_of(axis, &f.edges);
        let Some(mean_child) = mean_child.filter(|_| children.len() >= 2) else {
            continue;
        };
        let name = &parent_box.decl.name.value;
        let (min_p, max_p) = reachable_in_grid(axis, name, name, grid_owner);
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

/// The boxes a fork's edges end at, and the mean of their baseline centres along the axis.
fn children_of<'a>(axis: Axis<'_, 'a>, edges: &BTreeSet<usize>) -> (Vec<&'a Name>, Option<i64>) {
    let Axis { given, across } = axis;
    let mut children = Vec::new();
    let mut child_sum: i128 = 0;
    let mut child_count: i128 = 0;
    for &edge_idx in edges {
        if let Some(edge) = given.measured.figure.edges.get(edge_idx)
            && let Some(r) = given.baseline.boxes.get(&edge.to.value).map(|fr| fr.rect)
        {
            children.push(&edge.to.value);
            let (c0, c1) = extent_on(r, across);
            child_sum = child_sum.saturating_add(i128::from(half(add(c0, c1))));
            child_count = child_count.saturating_add(1);
        }
    }
    let mean = (child_count > 0)
        .then(|| i64::try_from(child_sum.checked_div(child_count).unwrap_or(0)).unwrap_or(0));
    (children, mean)
}
