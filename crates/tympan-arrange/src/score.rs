//! Exact integer Stage-1 grid scoring and canonical `areas` formatting ([arrange RFC]).

mod estimate;
mod format;

use std::collections::BTreeMap;

use tympan_model::figure::{Area, Areas, FlowDir};
use tympan_model::id::Name;

use crate::BoxSize;
pub(crate) use estimate::{estimate_height_subunits, estimate_width_subunits};
pub use format::format_areas;

/// Exact lexicographic integer grid score (lower is better).
///
/// Field order defines the comparison order specified in RFC `2026-12-27-arrange`:
/// 1. `non_neighbour`: edges between boxes that are neither row- nor column-adjacent.
/// 2. `crossings`: straight-line crossings between cell middles of non-incident edges.
/// 3. `against_flow`: directed edges pointing strictly against `flow`.
/// 4. `off_center`: parents whose horizontal/vertical centre deviates from their children's.
/// 5. `width_over_target`: estimated width exceeding `target` (in whole scene units).
/// 6. `empty_cells`: unused `.` cells in the grid.
/// 7. `cells_moved`: boxes placed in a different cell than their prior `areas`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub struct GridScore {
    /// Edges between boxes that are not grid neighbours.
    pub non_neighbour: usize,
    /// Straight-line crossings between cell centres.
    pub crossings: usize,
    /// Edges running strictly against the declared reading `flow`.
    pub against_flow: usize,
    /// Parents off the centre of their immediate children (in half-cell units).
    pub off_center: usize,
    /// Estimated canvas width over target width (in whole units).
    pub width_over_target: usize,
    /// Empty `.` cells in the grid.
    pub empty_cells: usize,
    /// Boxes whose cell changed relative to a prior grid.
    pub cells_moved: usize,
}

impl GridScore {
    /// Component-wise saturating sum of two scores (used when combining containers).
    #[must_use]
    pub fn saturating_add(self, other: Self) -> Self {
        Self {
            non_neighbour: self.non_neighbour.saturating_add(other.non_neighbour),
            crossings: self.crossings.saturating_add(other.crossings),
            against_flow: self.against_flow.saturating_add(other.against_flow),
            off_center: self.off_center.saturating_add(other.off_center),
            width_over_target: self
                .width_over_target
                .saturating_add(other.width_over_target),
            empty_cells: self.empty_cells.saturating_add(other.empty_cells),
            cells_moved: self.cells_moved.saturating_add(other.cells_moved),
        }
    }
}

/// Directed edge between two sibling indices in one container.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct SiblingEdge {
    /// Source sibling index.
    pub from: usize,
    /// Target sibling index.
    pub to: usize,
    /// Whether direction is meaningful (false for quiet undirected ties `--`).
    pub directed: bool,
    /// Optional 0-based slot/table row index on `from` (preserves vertical port order).
    pub from_slot: Option<usize>,
    /// Optional 0-based slot/table row index on `to` (preserves vertical port order).
    pub to_slot: Option<usize>,
}

/// What one container's grids are scored against: its sibling `edges`, the reading `flow`,
/// pre-measured `sizes`, optional `target_width` (subunits) and optional `prior` grid.
pub(crate) struct Scoring<'a> {
    pub(crate) nodes: &'a [Name],
    pub(crate) edges: &'a [SiblingEdge],
    pub(crate) zone_groups: &'a [Vec<usize>],
    pub(crate) flow: FlowDir,
    pub(crate) sizes: &'a BTreeMap<Name, BoxSize>,
    pub(crate) target_width: Option<i32>,
    pub(crate) prior: Option<&'a Areas>,
}

/// The straight line between two siblings: their indices, then both centres.
type Segment = (usize, usize, i64, i64, i64, i64);

impl Scoring<'_> {
    /// Scores one grid.
    pub(crate) fn score(&self, areas: &Areas) -> GridScore {
        let mut rect_of: Vec<Option<&Area>> = vec![None; self.nodes.len()];
        for area in areas.areas() {
            if let Some(idx) = self.nodes.iter().position(|n| n == &area.name)
                && let Some(slot) = rect_of.get_mut(idx)
            {
                *slot = Some(area);
            }
        }

        // Penalize any unrelated sibling placed inside the grid bounding box of a `[zone.*]`.
        let intrusions = zone_intrusions(&rect_of, self.zone_groups);
        let mut non_neighbour = intrusions.saturating_mul(4);
        let mut against_flow = 0usize;
        let mut segments: Vec<Segment> = Vec::with_capacity(self.edges.len());
        for edge in self.edges {
            let Some(Some(a)) = rect_of.get(edge.from) else {
                continue;
            };
            let Some(Some(b)) = rect_of.get(edge.to) else {
                continue;
            };
            if !are_neighbours(a, b) {
                non_neighbour = non_neighbour.saturating_add(1);
            }
            let (ax, ay) = center2(a);
            let (bx, by) = center2(b);
            if edge.directed {
                let backward = match self.flow {
                    FlowDir::Right => bx < ax,
                    FlowDir::Down => by < ay,
                };
                if backward {
                    against_flow = against_flow.saturating_add(1);
                }
            }
            segments.push((edge.from, edge.to, ax, ay, bx, by));
        }

        GridScore {
            non_neighbour,
            crossings: crossings(&segments),
            against_flow,
            off_center: off_center(&rect_of, self.edges, self.flow),
            width_over_target: self.width_over_target(areas),
            empty_cells: empty_cells(areas),
            cells_moved: self.cells_moved(areas),
        }
    }

    /// Width estimate over target (in whole scene units).
    fn width_over_target(&self, areas: &Areas) -> usize {
        match self.target_width {
            Some(limit) if limit > 0 => {
                let est = estimate_width_subunits(areas, self.sizes);
                let over = est.saturating_sub(i64::from(limit));
                usize::try_from(over.saturating_div(1024)).unwrap_or(0)
            }
            _ => 0,
        }
    }

    /// Cells moved relative to the prior grid.
    fn cells_moved(&self, areas: &Areas) -> usize {
        let Some(prior) = self.prior else {
            return 0;
        };
        let stays = |prev: &Area| {
            areas
                .areas()
                .iter()
                .find(|a| a.name == prev.name)
                .is_some_and(|now| {
                    now.column == prev.column
                        && now.row == prev.row
                        && now.columns == prev.columns
                        && now.rows == prev.rows
                })
        };
        prior.areas().iter().filter(|prev| !stays(prev)).count()
    }
}

/// The boxes of no `[zone.*]` that stand within one's bounds.
fn zone_intrusions(placed: &[Option<&Area>], zone_groups: &[Vec<usize>]) -> usize {
    let mut intrusions = 0usize;
    for group in zone_groups {
        let mut r0 = usize::MAX;
        let mut r1 = 0usize;
        let mut c0 = usize::MAX;
        let mut c1 = 0usize;
        for &idx in group {
            if let Some(Some(rect)) = placed.get(idx) {
                r0 = r0.min(rect.row);
                r1 = r1.max(rect.row.saturating_add(rect.rows));
                c0 = c0.min(rect.column);
                c1 = c1.max(rect.column.saturating_add(rect.columns));
            }
        }
        if r0 >= r1 || c0 >= c1 {
            continue;
        }
        for (idx, rect_opt) in placed.iter().enumerate() {
            if group.contains(&idx) {
                continue;
            }
            if let Some(rect) = rect_opt {
                let rr1 = rect.row.saturating_add(rect.rows);
                let cc1 = rect.column.saturating_add(rect.columns);
                if rect.row < r1 && rr1 > r0 && rect.column < c1 && cc1 > c0 {
                    intrusions = intrusions.saturating_add(1);
                }
            }
        }
    }
    intrusions
}

/// Exact integer proper segment crossing count between non-incident edges.
fn crossings(segments: &[Segment]) -> usize {
    let mut crossings = 0usize;
    for (i, &(u1, v1, x1, y1, x2, y2)) in segments.iter().enumerate() {
        for &(u2, v2, x3, y3, x4, y4) in segments.iter().skip(i.saturating_add(1)) {
            if u1 == u2 || u1 == v2 || v1 == u2 || v1 == v2 {
                continue;
            }
            if segments_cross((x1, y1), (x2, y2), (x3, y3), (x4, y4)) {
                crossings = crossings.saturating_add(1);
            }
        }
    }
    crossings
}

/// How far parents of two or more are from the middle of their children, in half cells.
fn off_center(placed: &[Option<&Area>], edges: &[SiblingEdge], flow: FlowDir) -> usize {
    // Off-centre penalty for parents with >= 2 outgoing children.
    let mut children_of: Vec<Vec<usize>> = vec![Vec::new(); placed.len()];
    for edge in edges {
        if let Some(list) = children_of.get_mut(edge.from)
            && !list.contains(&edge.to)
        {
            list.push(edge.to);
        }
    }
    let mut off_center = 0usize;
    for (parent, kids) in children_of.iter().enumerate() {
        if kids.len() < 2 {
            continue;
        }
        let Some(Some(p_rect)) = placed.get(parent) else {
            continue;
        };
        off_center = off_center.saturating_add(off_by(p_rect, kids, placed, flow));
    }
    off_center
}

/// How far one parent is from the middle of its placed children.
fn off_by(p_rect: &Area, kids: &[usize], placed: &[Option<&Area>], flow: FlowDir) -> usize {
    let mut min_k = i64::MAX;
    let mut max_k = i64::MIN;
    let mut valid_kids = 0usize;
    for &k in kids {
        if let Some(Some(k_rect)) = placed.get(k) {
            let (kx, ky) = center2(k_rect);
            let coord = match flow {
                FlowDir::Right => ky,
                FlowDir::Down => kx,
            };
            min_k = min_k.min(coord);
            max_k = max_k.max(coord);
            valid_kids = valid_kids.saturating_add(1);
        }
    }
    if valid_kids < 2 {
        return 0;
    }
    let (px, py) = center2(p_rect);
    let p_coord = match flow {
        FlowDir::Right => py,
        FlowDir::Down => px,
    };
    // Double both sides so midpoint `(min_k + max_k) / 2` stays exact integer.
    let diff = p_coord
        .saturating_mul(2)
        .saturating_sub(min_k.saturating_add(max_k))
        .unsigned_abs();
    usize::try_from(diff).unwrap_or(usize::MAX)
}

/// The `.` cells of a grid.
fn empty_cells(areas: &Areas) -> usize {
    let mut occupied = 0usize;
    for area in areas.areas() {
        occupied = occupied.saturating_add(area.columns.saturating_mul(area.rows));
    }
    let total_cells = areas.columns().saturating_mul(areas.rows());
    total_cells.saturating_sub(occupied)
}

/// Two grid rectangles are neighbours if they share an adjacent column or row band with at
/// most 0 empty tracks between them and overlap (or touch diagonally) on the orthogonal axis.
fn are_neighbours(a: &Area, b: &Area) -> bool {
    let a_col_end = a.column.saturating_add(a.columns);
    let b_col_end = b.column.saturating_add(b.columns);
    let a_row_end = a.row.saturating_add(a.rows);
    let b_row_end = b.row.saturating_add(b.rows);

    let col_gap = if a_col_end <= b.column {
        b.column.saturating_sub(a_col_end)
    } else if b_col_end <= a.column {
        a.column.saturating_sub(b_col_end)
    } else {
        0
    };
    let row_gap = if a_row_end <= b.row {
        b.row.saturating_sub(a_row_end)
    } else if b_row_end <= a.row {
        a.row.saturating_sub(b_row_end)
    } else {
        0
    };
    let col_overlap = a.column < b_col_end && b.column < a_col_end;
    let row_overlap = a.row < b_row_end && b.row < a_row_end;

    (col_gap == 0 && row_overlap) || (row_gap == 0 && col_overlap)
}

/// Twice the `(col, row)` centre of an area, exact integer.
fn center2(a: &Area) -> (i64, i64) {
    let cx = i64::try_from(a.column.saturating_mul(2).saturating_add(a.columns)).unwrap_or(0);
    let cy = i64::try_from(a.row.saturating_mul(2).saturating_add(a.rows)).unwrap_or(0);
    (cx, cy)
}

/// Exact integer proper segment intersection test (using `i128` cross products).
fn segments_cross(p1: (i64, i64), p2: (i64, i64), p3: (i64, i64), p4: (i64, i64)) -> bool {
    let orient = |a: (i64, i64), b: (i64, i64), c: (i64, i64)| -> i128 {
        let abx = i128::from(b.0) - i128::from(a.0);
        let aby = i128::from(b.1) - i128::from(a.1);
        let acx = i128::from(c.0) - i128::from(a.0);
        let acy = i128::from(c.1) - i128::from(a.1);
        abx * acy - aby * acx
    };
    let o1 = orient(p1, p2, p3);
    let o2 = orient(p1, p2, p4);
    let o3 = orient(p3, p4, p1);
    let o4 = orient(p3, p4, p2);
    ((o1 > 0 && o2 < 0) || (o1 < 0 && o2 > 0)) && ((o3 > 0 && o4 < 0) || (o3 < 0 && o4 > 0))
}
