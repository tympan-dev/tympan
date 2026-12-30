//! The edges that could be drawn straight, and which of them pull.

use std::collections::{BTreeMap, BTreeSet};

use tympan_model::figure::{Align, Area, EdgeDecl, PortAt, Side};
use tympan_model::id::Name;

use super::Axis;
use super::reach::{
    common_grid, extent_on, movable_for_spring, own_area, reachable_in_grid, span_on,
};
use crate::block::{add, floor_whole, half, rect, sub};
use crate::outline;
use crate::overrides;
use crate::place::{Measured, MeasuredBox, Size};
use crate::ports::{opposite, side_key, sideways};
use crate::solve::Var;

use super::boxes::BoxRep;

/// A straight-edge alignment candidate on one axis.
#[derive(Clone, Copy)]
pub(super) struct EdgeCandidate<'a> {
    pub(super) from: &'a Name,
    pub(super) from_side: u8,
    pub(super) from_row: Option<i64>,
    pub(super) to: &'a Name,
    pub(super) to_side: u8,
    pub(super) to_row: Option<i64>,
    pub(super) from_slack: i64,
    pub(super) to_slack: i64,
    /// True when both ends share the exact same track span in the same grid with matching side
    /// midpoints (already level in baseline unless pulled apart by another coupling).
    pub(super) trivial: bool,
}

/// One end of a straight-edge candidate along the axis.
struct End {
    /// The row of a table or `slots` card it meets, below the box's top.
    row: Option<i64>,
    /// The box's baseline interval.
    extent: (i64, i64),
    /// Where the line meets it in the baseline.
    meets: i64,
    /// How far down its side the line meets it, past the box's middle.
    side_shift: i64,
    /// How far the meeting point can move inside the box's cell.
    reach: (i64, i64),
}

/// Cross-container and intra-grid straight-edge springs on one axis.
pub(super) fn straight_edge_springs<'a>(
    axis: Axis<'_, 'a>,
    row_joined: &BTreeSet<&'a Name>,
) -> Vec<EdgeCandidate<'a>> {
    let Axis { given, across } = axis;
    let fork_edges: BTreeSet<usize> = given
        .forks
        .iter()
        .filter(|f| !f.beside && matches!(f.side, Side::N | Side::S) == across)
        .flat_map(|f| f.edges.iter().copied())
        .collect();

    let mut candidates: Vec<EdgeCandidate<'a>> = Vec::new();
    for (edge_idx, edge) in given.measured.figure.edges.iter().enumerate() {
        if fork_edges.contains(&edge_idx) {
            continue;
        }
        if let Some(cand) = edge_candidate(axis, edge) {
            candidates.push(cand);
        }
    }
    if candidates.is_empty() {
        return Vec::new();
    }

    let mut out = Vec::new();
    for i in uncontested(&candidates) {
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

/// The candidates that are alone on their sides, or the one of a side that has no slack.
fn uncontested(candidates: &[EdgeCandidate<'_>]) -> BTreeSet<usize> {
    let mut on_side: BTreeMap<(&Name, u8, Option<i64>), Vec<usize>> = BTreeMap::new();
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
    allowed
}

/// Whether `b` stretches to its cell along `across`.
fn stretches_on(b: &MeasuredBox<'_>, across: bool) -> bool {
    let (ax, ay) = overrides::alignment(b.decl);
    let align = if across { ax } else { ay };
    let fixed_dim = if across {
        b.decl.geometry.width.is_some()
    } else {
        b.decl.geometry.height.is_some()
    };
    b.style.shape.stretches()
        && !fixed_dim
        && match align {
            Some(Align::Stretch) => true,
            None => b.decl.inside.container.is_some(),
            Some(Align::Start | Align::Center | Align::End) => false,
        }
}

/// Whether `edge` is one a spring may straighten at all.
fn may_straighten(edge: &EdgeDecl, across: bool) -> bool {
    if edge.routing.via.is_some() || edge.routing.lane.is_some() {
        return false;
    }
    if edge.from.value == edge.to.value {
        return false;
    }
    let ports_suit = [&edge.from_end.port, &edge.to_end.port]
        .into_iter()
        .flatten()
        .all(|port| port.value.at == PortAt::Auto && sideways(port.value.side) != across);
    ports_suit && !(across && (edge.from_end.row.is_some() || edge.to_end.row.is_some()))
}

/// Evaluates whether `edge` is a valid straight-edge alignment candidate on `across`.
fn edge_candidate<'a>(axis: Axis<'_, 'a>, edge: &'a EdgeDecl) -> Option<EdgeCandidate<'a>> {
    let Axis { given, across } = axis;
    let measured = given.measured;
    if !may_straighten(edge, across) {
        return None;
    }
    let (from, to) = (&edge.from.value, &edge.to.value);
    let (b_from, b_to) = (measured.boxes.get(from)?, measured.boxes.get(to)?);
    if b_from.decl.geometry.offset.is_some() || b_to.decl.geometry.offset.is_some() {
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
    if (from_row.is_some() && to_row.is_none() && b_to.decl.inside.container.is_some())
        || (to_row.is_some() && from_row.is_none() && b_from.decl.inside.container.is_some())
    {
        return None;
    }

    let a = end(axis, from, &outer_from.name, grid, from_row)?;
    let b = end(axis, to, &outer_to.name, grid, to_row)?;
    let ((a0, a1), (b0, b1)) = (a.extent, b.extent);
    let (lo_a, hi_a) = a.reach;
    let (lo_b, hi_b) = b.reach;

    let intervals_overlap = lo_a <= hi_b && lo_b <= hi_a;
    let centers_overlap = (a0 <= b.meets && b.meets <= a1) || (b0 <= a.meets && a.meets <= b1);
    let same_edge = same_boundary(measured, (from, outer_from), (to, outer_to), across);
    if !intervals_overlap && !centers_overlap && !same_edge {
        return None;
    }

    let mut trivial = false;
    if a.row.is_none()
        && b.row.is_none()
        && measured.figure.parent_of(from) == measured.figure.parent_of(to)
        && let (Some((_, af)), Some((_, at))) = (own_area(measured, from), own_area(measured, to))
    {
        let (from_span, to_span) = (span_on(af, across), span_on(at, across));
        trivial = from_span == to_span && a.side_shift == b.side_shift;
        if covers((b_from, from_span), to_span, across)
            || covers((b_to, to_span), from_span, across)
        {
            return None;
        }
    }

    Some(EdgeCandidate {
        from,
        from_side: side_key(side),
        from_row: a.row,
        to,
        to_side: side_key(opposite(side)),
        to_row: b.row,
        from_slack: sub(hi_a, lo_a).max(0),
        to_slack: sub(hi_b, lo_b).max(0),
        trivial,
    })
}

/// A sibling stretching across multiple tracks (or a spanning chart) already covers a narrower
/// sibling inside those tracks; centring the narrower box on the spanning one would bloat its
/// track.
fn covers(
    (wide, (first, span)): (&MeasuredBox<'_>, (usize, usize)),
    (other_first, other_span): (usize, usize),
    across: bool,
) -> bool {
    span > other_span
        && first <= other_first
        && other_first.saturating_add(other_span) <= first.saturating_add(span)
        && (stretches_on(wide, across) || wide.decl.is_chart)
}

fn end<'a>(
    axis: Axis<'_, 'a>,
    name: &'a Name,
    outer: &'a Name,
    grid: Option<&'a Name>,
    row: Option<i64>,
) -> Option<End> {
    let Axis { given, across } = axis;
    let (min, max) = reachable_in_grid(axis, name, outer, grid);
    let r = given.baseline.boxes.get(name)?.rect;
    let (a0, a1) = extent_on(r, across);
    let side_shift = if across {
        0
    } else {
        let h = sub(i64::from(r.y1), i64::from(r.y0));
        sub(side_mid_y(given.measured, name, r), half(h))
    };
    let meets = row.map_or_else(
        || add(half(add(a0, a1)), side_shift),
        |r| add(a0, floor_whole(r)),
    );
    let shift = sub(meets, half(add(a0, a1)));
    Some(End {
        row,
        extent: (a0, a1),
        meets,
        side_shift,
        reach: (add(min, shift), add(max, shift)),
    })
}

/// Whether `a` (inside `outer_a`) and `b` (inside `outer_b`) both stand at the very first track
/// or both stand at the very last track along `across` inside their common outer boundary (for
/// example, `catalogue` in `archive` col 0 facing `people` in outer col 0).
fn same_boundary<'a>(
    measured: &Measured<'a>,
    (a, outer_a): (&'a Name, &Area),
    (b, outer_b): (&'a Name, &Area),
    across: bool,
) -> bool {
    let ((a_first, a_span), (b_first, b_span)) =
        (span_on(outer_a, across), span_on(outer_b, across));
    let (a_start, a_end) = (a_first, a_first.saturating_add(a_span));
    let (b_start, b_end) = (b_first, b_first.saturating_add(b_span));
    let at_start = |cur, outer| on_boundary(measured, cur, outer, across, false);
    let at_end = |cur, outer| on_boundary(measured, cur, outer, across, true);
    (a_start == b_start && at_start(a, &outer_a.name) && at_start(b, &outer_b.name))
        || (a_end == b_end && at_end(a, &outer_a.name) && at_end(b, &outer_b.name))
}

/// Whether `cur` and every container round it up to `outer` stand in the first track of their
/// grid along the axis, or, with `last`, in its last.
fn on_boundary<'a>(
    measured: &Measured<'a>,
    mut cur: &'a Name,
    outer: &Name,
    across: bool,
    last: bool,
) -> bool {
    while cur != outer {
        let Some((grid, area)) = own_area(measured, cur) else {
            return false;
        };
        let (first, span) = span_on(area, across);
        if !last && first != 0 {
            return false;
        }
        if last {
            let Some(&(_, g)) = measured.grids.iter().find(|(c, _)| *c == grid) else {
                return false;
            };
            let total = if across {
                g.areas.value.columns()
            } else {
                g.areas.value.rows()
            };
            if first.saturating_add(span) != total {
                return false;
            }
        }
        let Some(parent) = measured.figure.parent_of(cur) else {
            return false;
        };
        cur = parent;
    }
    true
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
pub(super) fn edge_attach_ref(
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
