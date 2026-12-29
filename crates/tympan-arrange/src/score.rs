//! Exact integer Stage-1 grid scoring and canonical `areas` formatting ([arrange RFC]).

use std::collections::BTreeMap;

use tympan_model::figure::{Area, Areas, FlowDir};
use tympan_model::id::Name;

use crate::BoxSize;

/// Default gap estimate in subunits (`32` scene units) for Stage-1 width estimation.
const EST_GAP: i64 = 32 * 1024;
/// Default leaf box width estimate in subunits (`144` scene units) if unmeasured.
const DEFAULT_BOX_W: i64 = 144 * 1024;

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

/// Scores a single container grid `areas` given its sibling `edges`, reading `flow`,
/// pre-measured `sizes`, optional `target_width` (subunits), and optional prior `prior_areas`.
#[expect(
    clippy::too_many_lines,
    clippy::too_many_arguments,
    reason = "computes the 7-component RFC grid score plus zone cohesion in one pass"
)]
#[must_use]
pub(crate) fn score_grid(
    areas: &Areas,
    nodes: &[Name],
    edges: &[SiblingEdge],
    zone_groups: &[Vec<usize>],
    flow: FlowDir,
    sizes: &BTreeMap<Name, BoxSize>,
    target_width: Option<i32>,
    prior_areas: Option<&Areas>,
) -> GridScore {
    let mut rect_of: Vec<Option<&Area>> = vec![None; nodes.len()];
    for area in areas.areas() {
        if let Some(idx) = nodes.iter().position(|n| n == &area.name)
            && let Some(slot) = rect_of.get_mut(idx)
        {
            *slot = Some(area);
        }
    }

    let mut non_neighbour = 0usize;
    let mut against_flow = 0usize;
    let mut segments: Vec<(usize, usize, i64, i64, i64, i64)> = Vec::with_capacity(edges.len());

    // Penalize any unrelated sibling placed inside the grid bounding box of a `[zone.*]`.
    for group in zone_groups {
        let mut r0 = usize::MAX;
        let mut r1 = 0usize;
        let mut c0 = usize::MAX;
        let mut c1 = 0usize;
        for &idx in group {
            if let Some(Some(rect)) = rect_of.get(idx) {
                r0 = r0.min(rect.row);
                r1 = r1.max(rect.row.saturating_add(rect.rows));
                c0 = c0.min(rect.column);
                c1 = c1.max(rect.column.saturating_add(rect.columns));
            }
        }
        if r0 < r1 && c0 < c1 {
            for (idx, rect_opt) in rect_of.iter().enumerate() {
                if group.contains(&idx) {
                    continue;
                }
                if let Some(rect) = rect_opt {
                    let rr1 = rect.row.saturating_add(rect.rows);
                    let cc1 = rect.column.saturating_add(rect.columns);
                    if rect.row < r1 && rr1 > r0 && rect.column < c1 && cc1 > c0 {
                        non_neighbour = non_neighbour.saturating_add(4);
                    }
                }
            }
        }
    }

    for edge in edges {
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
            let backward = match flow {
                FlowDir::Right => bx < ax,
                FlowDir::Down => by < ay,
            };
            if backward {
                against_flow = against_flow.saturating_add(1);
            }
        }
        segments.push((edge.from, edge.to, ax, ay, bx, by));
    }

    // Exact integer proper segment crossing count between non-incident edges.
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

    // Off-centre penalty for parents with >= 2 outgoing children.
    let mut children_of: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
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
        let Some(Some(p_rect)) = rect_of.get(parent) else {
            continue;
        };
        let mut min_k = i64::MAX;
        let mut max_k = i64::MIN;
        let mut valid_kids = 0usize;
        for &k in kids {
            if let Some(Some(k_rect)) = rect_of.get(k) {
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
        if valid_kids >= 2 {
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
            off_center = off_center.saturating_add(usize::try_from(diff).unwrap_or(usize::MAX));
        }
    }

    // Width estimate over target (in whole scene units).
    let width_over_target = match target_width {
        Some(limit) if limit > 0 => {
            let est = estimate_width_subunits(areas, sizes);
            let over = est.saturating_sub(i64::from(limit));
            usize::try_from(over.saturating_div(1024)).unwrap_or(0)
        }
        _ => 0,
    };

    // Empty cells count.
    let mut occupied = 0usize;
    for area in areas.areas() {
        occupied = occupied.saturating_add(area.columns.saturating_mul(area.rows));
    }
    let total_cells = areas.columns().saturating_mul(areas.rows());
    let empty_cells = total_cells.saturating_sub(occupied);

    // Cells moved relative to prior_areas.
    let mut cells_moved = 0usize;
    if let Some(prior) = prior_areas {
        for prev in prior.areas() {
            if let Some(now) = areas.areas().iter().find(|a| a.name == prev.name) {
                if now.column != prev.column
                    || now.row != prev.row
                    || now.columns != prev.columns
                    || now.rows != prev.rows
                {
                    cells_moved = cells_moved.saturating_add(1);
                }
            } else {
                cells_moved = cells_moved.saturating_add(1);
            }
        }
    }

    GridScore {
        non_neighbour,
        crossings,
        against_flow,
        off_center,
        width_over_target,
        empty_cells,
        cells_moved,
    }
}

/// Estimates the grid's total width in subunits from pre-measured box widths.
#[must_use]
pub(crate) fn estimate_width_subunits(areas: &Areas, sizes: &BTreeMap<Name, BoxSize>) -> i64 {
    let cols = areas.columns();
    if cols == 0 {
        return 0;
    }
    let mut col_w = vec![0i64; cols];
    for area in areas.areas() {
        let w = sizes
            .get(&area.name)
            .map_or(DEFAULT_BOX_W, |s| i64::from(s.width).max(DEFAULT_BOX_W / 2));
        let span = i64::try_from(area.columns.max(1)).unwrap_or(1);
        let per_col = w
            .saturating_add(span.saturating_sub(1))
            .saturating_div(span);
        for c in area.column..area.column.saturating_add(area.columns) {
            if let Some(slot) = col_w.get_mut(c) {
                *slot = (*slot).max(per_col);
            }
        }
    }
    let sum: i64 = col_w.iter().copied().sum();
    let gaps = i64::try_from(cols.saturating_sub(1))
        .unwrap_or(0)
        .saturating_mul(EST_GAP);
    sum.saturating_add(gaps)
}

/// Estimates the grid's total height in subunits from pre-measured box heights.
#[must_use]
pub(crate) fn estimate_height_subunits(areas: &Areas, sizes: &BTreeMap<Name, BoxSize>) -> i64 {
    let rows = areas.rows();
    if rows == 0 {
        return 0;
    }
    let default_h = 64 * 1024_i64;
    let mut row_h = vec![0i64; rows];
    for area in areas.areas() {
        let h = sizes
            .get(&area.name)
            .map_or(default_h, |s| i64::from(s.height).max(32 * 1024));
        let span = i64::try_from(area.rows.max(1)).unwrap_or(1);
        let per_row = h
            .saturating_add(span.saturating_sub(1))
            .saturating_div(span);
        for r in area.row..area.row.saturating_add(area.rows) {
            if let Some(slot) = row_h.get_mut(r) {
                *slot = (*slot).max(per_row);
            }
        }
    }
    let sum: i64 = row_h.iter().copied().sum();
    let gaps = i64::try_from(rows.saturating_sub(1))
        .unwrap_or(0)
        .saturating_mul(EST_GAP);
    sum.saturating_add(gaps)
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

/// Formats an [`Areas`] grid as a neat, column-aligned TOML string value (`"..."` for one row,
/// `"""\n...\n"""` for multiple rows).
#[must_use]
pub fn format_areas(areas: &Areas) -> String {
    let cols = areas.columns();
    let rows = areas.rows();
    if rows == 0 || cols == 0 {
        return "\"\"".to_owned();
    }
    let mut col_widths = vec![1usize; cols];
    for r in 0..rows {
        for c in 0..cols {
            let label = areas.cell(c, r).map_or(".", Name::as_str);
            if let Some(w) = col_widths.get_mut(c) {
                *w = (*w).max(label.len());
            }
        }
    }
    let mut lines = Vec::with_capacity(rows);
    for r in 0..rows {
        let mut line = String::new();
        for c in 0..cols {
            if c > 0 {
                line.push_str("  ");
            }
            let label = areas.cell(c, r).map_or(".", Name::as_str);
            line.push_str(label);
            if c.saturating_add(1) < cols {
                let target = col_widths.get(c).copied().unwrap_or(1);
                for _ in label.len()..target {
                    line.push(' ');
                }
            }
        }
        lines.push(line);
    }
    if lines.len() == 1 {
        let only = lines.first().map_or("", String::as_str);
        format!("\"{only}\"")
    } else {
        let mut out = String::from("\"\"\"\n");
        for line in lines {
            out.push_str("  ");
            out.push_str(&line);
            out.push('\n');
        }
        out.push_str("\"\"\"");
        out
    }
}
