//! Port distribution along box sides and gap/margin/label room demands.
//!
//! - **Inputs:** [`Measured`] figure, current [`Arrangement`], active [`Plan`]s and (for label
//!   clearance demands) computed route polylines.
//! - **Outputs:** initialized and adjusted [`Sides`] port tables, [`Demand`] additions for gaps,
//!   boxes and outer lanes, and label home stretches.
//! - **Preconditions:** every active plan has a chosen [`Way`] from [`super::plans`] and box
//!   frames are placed in [`Arrangement`].

use std::collections::{BTreeMap, BTreeSet};

use tympan_kernel::Rect;
use tympan_model::figure::{Heading, PortAt, Side};
use tympan_model::geom::Insets;
use tympan_model::head::HeadKind;
use tympan_model::id::Name;

use crate::block::{add, even_up, floor_whole, half, sub, to_i32, up_whole};
use crate::grid::Demand;
use crate::labels;
use crate::lanes;
use crate::outline;
use crate::place::{Arrangement, Measured};
use crate::ports::{
    Bearing, Port as Slot, PortDir, SidePorts, clear_intervals, extent, side_key, sideways,
};

use super::plans::chain;
use super::types::{Home, Pen, Plan, Shape, Sides, Trunk, UNIT, Way, fixed_gap, frame};
use super::ways::{has_gap_after, own_area};

#[derive(Clone, Copy)]
struct End {
    bearing: Bearing,
    plan: usize,
    target: bool,
}

/// The straight lines that run on through a box: each set has two or more, and every two
/// neighbours in it are the only lines on two opposite sides of one box.
pub(super) fn runs_through(plans: &[Plan<'_>], sides: &Sides) -> Vec<BTreeSet<usize>> {
    let mut alone: BTreeMap<(&Name, bool), Vec<usize>> = BTreeMap::new();
    for (p, plan) in plans.iter().enumerate() {
        let Some(way) = plan.way().filter(|way| way.shape == Shape::Straight) else {
            continue;
        };
        let counts = sides.counts.get(p).copied().unwrap_or_default();
        let ends = [
            (&plan.decl.from.value, way.leave),
            (&plan.decl.to.value, way.enter),
        ];
        for ((name, side), count) in ends.into_iter().zip(counts) {
            if count == 1 {
                alone.entry((name, sideways(side))).or_default().push(p);
            }
        }
    }
    let mut runs: Vec<BTreeSet<usize>> = Vec::new();
    for through in alone.into_values().filter(|through| through.len() > 1) {
        let mut run: BTreeSet<usize> = through.into_iter().collect();
        runs.retain(|other| {
            let apart = other.is_disjoint(&run);
            if !apart {
                run.extend(other.iter().copied());
            }
            apart
        });
        runs.push(run);
    }
    runs
}
/// A plan, the clear stretch of its leg, and its label's width.
type Stretch = (usize, i64, i64, i64);

/// Which end of a route its label is by: `None` for a straight line, which has one leg for
/// both. An elbow's label is on its level leg. A Z's is at the end whose box has fewer ports,
/// so that the labels of a fork or a join stand where the lines are apart.
pub(super) fn label_end(way: Way, [from, to]: [usize; 2]) -> Option<bool> {
    match way.shape {
        Shape::Straight => None,
        Shape::Lane(_) | Shape::Loop | Shape::Detour | Shape::Via => Some(from > to),
        Shape::Elbow => Some(!sideways(way.leave)),
        Shape::Channel(_) => Some(from > to),
    }
}
/// The length a label needs of the leg it is beside.
pub(super) fn label_need(pen: Pen, text: &labels::Text, level: bool, head: bool) -> i64 {
    // A head at `from` is allowed for on whatever leg: the room asked is then never too small.
    let body = if level {
        add(text.width, add(pen.label_margin, pen.label_margin))
    } else {
        add(text.height(), add(pen.label_gap, pen.label_gap))
    };
    add(
        add(body, if head { pen.head_length } else { 0 }),
        pen.tail_length,
    )
}

/// What a row gap has for a label beside an upright leg over what keeps it clear: as much
/// line above and below the label as a level line has before and after its own. Nothing in a
/// gap the author pinned.
pub(super) fn air(measured: &Measured<'_>, plan: &Plan<'_>, gap: usize) -> i64 {
    if fixed_gap(measured, plan.grid, false, gap).is_some() {
        return 0;
    }
    if plan.tight {
        return 0;
    }
    let pen = plan.pen;
    let more = sub(pen.label_margin, pen.label_gap).max(0);
    add(more, more)
}

/// Level legs that leave one box, or enter one, carry their labels in one column: each is
/// centred on the stretch all of them have. This is for labels no gap has given a place.
pub(super) fn align_homes<'a>(
    measured: &Measured<'_>,
    plans: &[Plan<'a>],
    points: &[Option<Vec<(i64, i64)>>],
    homes: &mut BTreeMap<usize, Home>,
) {
    let mut groups: BTreeMap<(&'a Name, bool), Vec<Stretch>> = BTreeMap::new();
    for (&p, &(leg, home)) in homes.iter() {
        let (Some(plan), Some(Some(corners))) = (plans.get(p), points.get(p)) else {
            continue;
        };
        let (Some(&[a, b]), Some(text)) = (
            corners.windows(2).nth(leg),
            measured.labels.get(&plan.number),
        ) else {
            continue;
        };
        if home.is_some() || a.1 != b.1 {
            continue;
        }
        // The end it shares with more of the other labelled edges.
        let shared = |name: &Name, source: bool| {
            plans
                .iter()
                .filter(|other| measured.labels.contains_key(&other.number))
                .filter(|other| {
                    let end = if source {
                        &other.decl.from
                    } else {
                        &other.decl.to
                    };
                    &end.value == name
                })
                .count()
        };
        let (from, to) = (&plan.decl.from.value, &plan.decl.to.value);
        let target = shared(to, false) > shared(from, true);
        let name = if target { to } else { from };
        // What the leg has clear of its ends and its head.
        let pen = plan.pen;
        let head = if leg.saturating_add(2) == corners.len() {
            pen.head_length
        } else {
            0
        };
        let tail = if leg == 0 { pen.tail_length } else { 0 };
        let (low, high) = if a.0 <= b.0 {
            (
                add(a.0, add(pen.label_margin, tail)),
                sub(b.0, add(pen.label_margin, head)),
            )
        } else {
            (
                add(b.0, add(pen.label_margin, head)),
                sub(a.0, add(pen.label_margin, tail)),
            )
        };
        groups
            .entry((name, target))
            .or_default()
            .push((p, low, high, text.width));
    }
    for group in groups.into_values() {
        let low = group.iter().map(|g| g.1).max().unwrap_or(0);
        let high = group.iter().map(|g| g.2).min().unwrap_or(0);
        let width = group.iter().map(|g| g.3).max().unwrap_or(0);
        if group.len() > 1 && sub(high, low) >= width {
            for (p, ..) in group {
                if let Some((_, home)) = homes.get_mut(&p) {
                    *home = Some((low, high));
                }
            }
        }
    }
}

/// A leg is cut by the borders of the containers its ends are in. Returns the longest piece,
/// and the piece outside all of them, which is what a wider gap lengthens.
pub(super) fn stretches(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    plan: &Plan<'_>,
    a: (i64, i64),
    b: (i64, i64),
) -> (i64, i64) {
    let level = a.1 == b.1;
    let (from, to) = if level { (a.0, b.0) } else { (a.1, b.1) };
    let (low, high) = (from.min(to), from.max(to));
    let mut cuts = vec![low, high];
    let mut outside = (low, high);
    for end in [&plan.decl.from.value, &plan.decl.to.value] {
        let holders = chain(measured, end)
            .into_iter()
            .skip(1)
            .take_while(|&name| Some(name) != plan.grid);
        for holder in holders {
            let r = frame(arrangement, holder);
            let (near, far) = if level {
                (i64::from(r.x0), i64::from(r.x1))
            } else {
                (i64::from(r.y0), i64::from(r.y1))
            };
            for cut in [near, far] {
                if low < cut && cut < high {
                    cuts.push(cut);
                }
            }
            // The container holds one end of the leg: the outside starts past it.
            if near <= low && far < high {
                outside.0 = outside.0.max(far);
            }
            if far >= high && near > low {
                outside.1 = outside.1.min(near);
            }
        }
    }
    cuts.sort_unstable();
    let longest = cuts
        .windows(2)
        .filter_map(|w| match w {
            [a, b] => Some(sub(*b, *a)),
            _ => None,
        })
        .max()
        .unwrap_or(0);
    (longest, sub(outside.1, outside.0).max(0))
}

/// The least distance of a port from a corner of its box, however square the kit makes it: the
/// corner radius of the built-in kit's boxes. A line made straight keeps twice as far. A port
/// the figure places is held to the radius alone.
const CORNER: i64 = 8 * UNIT;

/// The size of a gap of an arrangement.
pub(super) fn gap_size(
    arrangement: &Arrangement,
    grid: Option<&Name>,
    columns: bool,
    gap: usize,
) -> (i64, i64) {
    let list = arrangement
        .grids
        .get(&grid.cloned())
        .map(|t| if columns { &t.columns } else { &t.rows });
    let start = list
        .and_then(|l| l.get(gap))
        .map_or(0, |t| i64::from(t.end));
    let end = list
        .and_then(|l| l.get(gap.saturating_add(1)))
        .map_or(start, |t| i64::from(t.start));
    (start, end)
}

/// Horizontal heading projections from enclosing containers that block `side` of `name`.
/// Only applies when `side` is `N` or `S`, `name` stands adjacent to the container's matching
/// border, and at least one unfixed end on `(name, side)` crosses that border.
/// Returns `(blocked_intervals, has_centered_heading)`.
fn heading_blocks(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    name: &Name,
    side: Side,
    ends: &[End],
    plans: &[Plan<'_>],
) -> (Vec<(i64, i64)>, bool) {
    if sideways(side) {
        return (Vec::new(), false);
    }
    let box_rect = frame(arrangement, name);
    let clearance = i64::from(measured.kit.spacing.clearance).max(0);
    let ancestors = chain(measured, name);
    let mut blocked = Vec::new();
    let mut centered = false;
    // Walk outward from `name`, stopping once `child` is no longer on its parent's `side` border.
    for pair in ancestors.windows(2) {
        let [child, holder] = pair else { break };
        let Some((grid, area)) = own_area(measured, child) else {
            break;
        };
        let on_border = match side {
            Side::N => area.row == 0,
            Side::S => !has_gap_after(measured, grid, false, area),
            Side::E | Side::W => false,
        };
        if !on_border {
            break;
        }
        let Some(heading) = arrangement.boxes.get(*holder).and_then(|f| f.heading) else {
            continue;
        };
        let on_same_side = match side {
            Side::N => heading.y1 <= box_rect.y0,
            Side::S => heading.y0 >= box_rect.y1,
            Side::E | Side::W => false,
        };
        if !on_same_side {
            continue;
        }
        // Only mask when at least one unfixed end crosses this container's border.
        let mut max_half_ink: Option<i64> = None;
        for end in ends {
            let Some(plan) = plans.get(end.plan) else {
                continue;
            };
            let asked = if end.target {
                &plan.decl.to_port
            } else {
                &plan.decl.from_port
            };
            let explicit = plan.met.is_some()
                || asked
                    .as_ref()
                    .is_some_and(|p| !matches!(p.value.at, PortAt::Auto));
            if explicit {
                continue;
            }
            let other = if end.target {
                &plan.decl.from.value
            } else {
                &plan.decl.to.value
            };
            if chain(measured, other).contains(holder) {
                continue;
            }
            let has_head = if end.target {
                plan.pen.head.is_some()
            } else {
                plan.pen.tail.is_some()
            };
            let ink = if has_head {
                plan.pen.head_width.max(plan.pen.width)
            } else {
                plan.pen.width
            };
            let half_ink = sub(ink, half(ink));
            max_half_ink = Some(max_half_ink.map_or(half_ink, |m| m.max(half_ink)));
        }
        let Some(half_ink) = max_half_ink else {
            continue;
        };
        let pad = up_whole(add(clearance, half_ink));
        blocked.push((
            sub(i64::from(heading.x0), pad),
            add(i64::from(heading.x1), pad),
        ));
        let heading_pos = measured
            .boxes
            .get(*holder)
            .and_then(|b| b.decl.container.as_ref())
            .and_then(|c| c.heading.as_ref())
            .map(|h| h.value);
        if matches!(heading_pos, Some(Heading::N | Heading::S)) {
            centered = true;
        }
    }
    (blocked, centered)
}

/// Computes any extra box width needed when container headings mask out too much of `usable`
/// for `unfixed_count` ports spaced `apart`. Returns `None` when a clear span already fits.
fn heading_width_demand(
    usable: (i64, i64),
    blocked: &[(i64, i64)],
    centered: bool,
    box_width: i64,
    unfixed_count: usize,
    apart: i64,
) -> Option<i32> {
    if blocked.is_empty() || unfixed_count == 0 {
        return None;
    }
    let needed = apart.saturating_mul(i64::try_from(unfixed_count.saturating_sub(1)).unwrap_or(0));
    let clear = clear_intervals(usable, blocked);
    let best_whole = clear
        .iter()
        .filter_map(|&(a, b)| {
            let lo = up_whole(a);
            let hi = floor_whole(b);
            (lo <= hi).then_some(sub(hi, lo))
        })
        .max();
    if best_whole.is_some_and(|w| w >= needed) {
        return None;
    }
    let deficit = if let Some(best) = best_whole {
        up_whole(sub(needed, best))
    } else {
        let b0 = blocked.iter().map(|&(a, _)| a).min().unwrap_or(usable.0);
        let b1 = blocked.iter().map(|&(_, b)| b).max().unwrap_or(usable.1);
        let left_short = sub(usable.0, b0).max(0);
        let right_short = sub(b1, usable.1).max(0);
        up_whole(add(left_short.min(right_short), add(needed, 2 * UNIT)))
    };
    let grow = if centered {
        add(deficit, deficit)
    } else {
        deficit
    };
    Some(to_i32(even_up(add(box_width, grow))))
}

/// Whether `first` (`p`) should precede `second` (`q`) along `side` for a paired reciprocal.
fn reciprocal_first_before_second(plans: &[Plan<'_>], p: usize, target_of_p: bool) -> bool {
    let Some(way) = plans.get(p).and_then(Plan::way) else {
        return true;
    };
    if way.shape != Shape::Elbow {
        return true;
    }
    let out_pos = |s: Side| matches!(s, Side::E | Side::S);
    if !target_of_p {
        !out_pos(way.enter)
    } else {
        !out_pos(way.leave)
    }
}

/// Classifies and sorts `ends` on one side: keeps paired reciprocals adjacent in non-crossing
/// order, partitions unfixed incoming ends before outgoing ends on flat mixed sides (ordered by
/// `Bearing` within each group), and returns the split index when an `In`/`Out` group gap applies.
fn order_side_ends(
    measured: &Measured<'_>,
    name: &Name,
    side: Side,
    plans: &[Plan<'_>],
    ends: &mut [End],
) -> Option<usize> {
    // Identify reciprocal pairs that have BOTH ends on this side.
    let mut pair_counts: BTreeMap<usize, usize> = BTreeMap::new();
    for end in ends.iter() {
        if let Some(rec) = plans.get(end.plan).and_then(|p| p.reciprocal) {
            let n = pair_counts.entry(rec.pair).or_insert(0);
            *n = n.saturating_add(1);
        }
    }
    let dir_of = |end: &End| -> PortDir {
        if let Some(rec) = plans.get(end.plan).and_then(|p| p.reciprocal)
            && pair_counts.get(&rec.pair).copied().unwrap_or(0) >= 2
        {
            return PortDir::Reciprocal(rec.pair);
        }
        if end.target {
            PortDir::In
        } else {
            PortDir::Out
        }
    };
    let is_plain_side = outline::spread(measured, name, side)
        && ends.iter().all(|end| {
            let Some(plan) = plans.get(end.plan) else {
                return false;
            };
            let asked = if end.target {
                &plan.decl.to_port
            } else {
                &plan.decl.from_port
            };
            let fixed = plan.met.is_some()
                || plan.at_rows()
                || asked
                    .as_ref()
                    .is_some_and(|p| !matches!(p.value.at, PortAt::Auto));
            let is_loop = plan.way().is_some_and(|w| w.shape == Shape::Loop);
            !fixed && !is_loop
        });
    let in_count = ends.iter().filter(|e| dir_of(e) == PortDir::In).count();
    let out_count = ends.iter().filter(|e| dir_of(e) == PortDir::Out).count();
    let has_recip = ends
        .iter()
        .any(|e| matches!(dir_of(e), PortDir::Reciprocal(_)));
    let mixed = is_plain_side && in_count > 0 && out_count > 0;

    // First sort by bearing (keeping reciprocal pairs adjacent in non-crossing canonical order,
    // and breaking identical-bearing ties with `In` before `Out`).
    let dir_tie = |d: PortDir| match d {
        PortDir::In => 0_u8,
        PortDir::Reciprocal(_) => 1,
        PortDir::Out => 2,
    };
    let compare_pair = |a: &End, b: &End| -> Option<std::cmp::Ordering> {
        let (da, db) = (dir_of(a), dir_of(b));
        if let (PortDir::Reciprocal(pa), PortDir::Reciprocal(pb)) = (da, db)
            && pa == pb
        {
            let ra = plans.get(a.plan).and_then(|p| p.reciprocal);
            let rb = plans.get(b.plan).and_then(|p| p.reciprocal);
            if let (Some(ra), Some(rb)) = (ra, rb)
                && ra.first != rb.first
            {
                let (first_end, first_is_a) = if ra.first { (a, true) } else { (b, false) };
                let first_before =
                    reciprocal_first_before_second(plans, first_end.plan, first_end.target);
                return Some(if first_before == first_is_a {
                    std::cmp::Ordering::Less
                } else {
                    std::cmp::Ordering::Greater
                });
            }
        }
        None
    };

    ends.sort_by(|a, b| {
        if let Some(ord) = compare_pair(a, b) {
            return ord;
        }
        a.bearing
            .order(b.bearing)
            .then_with(|| dir_tie(dir_of(a)).cmp(&dir_tie(dir_of(b))))
            .then_with(|| a.plan.cmp(&b.plan))
    });

    if !mixed {
        return None;
    }

    // Check whether `In` and `Out` are already non-interleaved in bearing order (at most one
    // transition between `In` and `Out`). Never invert a 2-end side or already-grouped side,
    // since doing so adds crossings and breaks straight lines without reducing interleaving.
    let mut transitions = 0_usize;
    let mut split_at: Option<usize> = None;
    let mut prev_dir: Option<PortDir> = None;
    for (idx, end) in ends.iter().enumerate() {
        let d = dir_of(end);
        if matches!(d, PortDir::In | PortDir::Out) {
            if let Some(prev) = prev_dir
                && prev != d
            {
                transitions = transitions.saturating_add(1);
                split_at = Some(idx);
            }
            prev_dir = Some(d);
        }
    }
    if transitions <= 1 {
        return (!has_recip).then_some(split_at).flatten();
    }

    // Truly interleaved (>= 3 ends): partition into two non-interleaved groups (`In` before `Out`
    // in reading order, or `Out` before `In` if strictly fewer inversions against bearing order
    // when a straight line is involved), preserving bearing order within each group.
    let rank_in_first = |d: PortDir| match d {
        PortDir::In => 0_u8,
        PortDir::Reciprocal(_) => 1,
        PortDir::Out => 2,
    };
    ends.sort_by(|a, b| {
        if let Some(ord) = compare_pair(a, b) {
            return ord;
        }
        rank_in_first(dir_of(a))
            .cmp(&rank_in_first(dir_of(b)))
            .then_with(|| a.bearing.order(b.bearing))
            .then_with(|| a.plan.cmp(&b.plan))
    });
    (!has_recip).then_some(in_count)
}

pub(super) fn sides(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    plans: &[Plan<'_>],
) -> (Sides, Demand) {
    let mut groups: BTreeMap<(&Name, u8), (Side, Vec<End>)> = BTreeMap::new();
    for (p, plan) in plans.iter().enumerate() {
        let Some(way) = plan.way() else { continue };
        let (from, to) = (&plan.decl.from.value, &plan.decl.to.value);
        for (target, here, there, side) in
            [(false, from, to, way.leave), (true, to, from, way.enter)]
        {
            let toward = Bearing::new(frame(arrangement, here), side, frame(arrangement, there));
            let bearing = match way.shape {
                Shape::Lane(_) => toward.around(
                    past(frame(arrangement, here), frame(arrangement, there), side),
                    lane_rank(plans, p),
                ),
                // Each end at the corner the loop is on, or paired together for a same-side U-loop.
                Shape::Loop if way.leave == way.enter => toward.loop_pair(target),
                Shape::Loop => toward.cornered(match (sideways(side), way.leave, way.enter) {
                    (false, _, enter) => enter == Side::E,
                    (true, leave, _) => leave == Side::S,
                }),
                Shape::Straight | Shape::Elbow | Shape::Channel(_) | Shape::Detour | Shape::Via => {
                    toward
                }
            };
            let group = groups
                .entry((here, side_key(side)))
                .or_insert_with(|| (side, Vec::new()));
            group.1.push(End {
                bearing,
                plan: p,
                target,
            });
        }
    }
    let mut demand = Demand::default();
    let mut counts = vec![[0_usize; 2]; plans.len()];
    for (_, ends) in groups.values() {
        for end in ends {
            if let Some(count) = counts
                .get_mut(end.plan)
                .and_then(|c| c.get_mut(usize::from(end.target)))
            {
                *count = ends.len();
            }
        }
    }
    let mut made = Sides {
        counts,
        ports: Vec::new(),
        ends: vec![[None, None]; plans.len()],
    };
    for ((name, _), (side, mut ends)) in groups {
        let group_split = order_side_ends(measured, name, side, plans, &mut ends);
        let b = measured.boxes.get(name);
        let inset =
            up_whole(b.map_or(0, |b| i64::from(b.style.radius.max(b.style.stroke)))).max(CORNER);
        let mut pair_here: BTreeMap<usize, usize> = BTreeMap::new();
        for end in &ends {
            if let Some(rec) = plans.get(end.plan).and_then(|p| p.reciprocal) {
                let n = pair_here.entry(rec.pair).or_insert(0);
                *n = n.saturating_add(1);
            }
        }
        let paired_here = |plan: &Plan<'_>| {
            plan.reciprocal
                .is_some_and(|rec| pair_here.get(&rec.pair).copied().unwrap_or(0) >= 2)
        };
        let apart = ends
            .iter()
            .filter_map(|e| plans.get(e.plan))
            .map(|p| {
                if paired_here(p) {
                    p.pen.apart.max(p.pen.pitch)
                } else {
                    p.pen.apart
                }
            })
            .max()
            .unwrap_or(0);
        // Level lines that carry their labels here are far enough apart to take one between.
        // Paired reciprocals put their labels on opposite outer sides, so they do not inflate apart.
        let mut labelled: Vec<i64> = ends
            .iter()
            .filter_map(|end| {
                let plan = plans.get(end.plan)?;
                if paired_here(plan) {
                    return None;
                }
                let text = measured.labels.get(&plan.number)?;
                let count = made.counts.get(end.plan).copied().unwrap_or_default();
                label_end(plan.way()?, count)
                    .is_none_or(|target| target == end.target)
                    .then(|| {
                        let room = add(add(plan.pen.label_gap, plan.pen.label_gap), plan.pen.width);
                        let size = if sideways(side) {
                            text.height()
                        } else {
                            text.width
                        };
                        up_whole(add(size, add(room, 2 * UNIT)))
                    })
            })
            .collect();
        labelled.extend(ends.iter().filter_map(|end| {
            let plan = plans.get(end.plan)?;
            if paired_here(plan) {
                return None;
            }
            let text = measured.ends.get(&(plan.number, end.target))?;
            let room = add(add(plan.pen.label_gap, plan.pen.label_gap), plan.pen.width);
            let size = if sideways(side) {
                text.height()
            } else {
                text.width
            };
            Some(up_whole(add(size, add(room, 2 * UNIT))))
        }));
        // Upright lines side by side likewise, a label's width apart.
        let apart = if labelled.len() > 1 {
            apart.max(labelled.into_iter().max().unwrap_or(0))
        } else {
            apart
        };
        // Edges of one trunk share a port, but for ends at different rows or with different
        // heads: those that leave by it one, those that arrive another. A head on the port a line
        // leaves by, or a second head of another kind over it, would read wrong.
        let box_frame = frame(arrangement, name);
        let row = |end: &End| plans.get(end.plan)?.row_on(end.target, box_frame);
        let head = |end: &End| {
            let pen = plans.get(end.plan)?.pen;
            if end.target { pen.head } else { pen.tail }
        };
        type SharedPort<'a> = (&'a Trunk, bool, Option<i64>, Option<HeadKind>);
        let mut shared: BTreeMap<SharedPort<'_>, usize> = BTreeMap::new();
        let mut at = Vec::with_capacity(ends.len());
        let mut single = Vec::with_capacity(ends.len());
        for end in &ends {
            let trunk = plans.get(end.plan).and_then(|p| p.trunk.as_ref());
            let key = trunk.map(|trunk| (trunk, end.target, row(end), head(end)));
            let known = key.and_then(|key| shared.get(&key).copied());
            let i = known.unwrap_or(single.len());
            if known.is_none() {
                single.push(*end);
                if let Some(key) = key {
                    shared.insert(key, i);
                }
            }
            at.push(i);
        }
        // An end at a row stands at the row; the others share the side out among themselves.
        let rows: Vec<Option<i64>> = single.iter().map(row).collect();
        let free: Vec<End> = single
            .iter()
            .zip(&rows)
            .filter(|(_, row)| row.is_none())
            .map(|(end, _)| *end)
            .collect();
        let wanted: Vec<_> = free
            .iter()
            .map(|e| {
                let plan = plans.get(e.plan)?;
                if let Some((from, to)) = plan.met {
                    let at = if e.target { to.at } else { from.at };
                    let (start, end) = extent(box_frame, side);
                    let middle = floor_whole(add(start, half(sub(end, start))));
                    return Some(PortAt::Offset(to_i32(sub(at, middle))));
                }
                let port = if e.target {
                    &plan.decl.to_port
                } else {
                    &plan.decl.from_port
                };
                port.as_ref().map(|p| p.value.at)
            })
            .collect();
        let free_split = group_split.filter(|&s| {
            rows.iter().all(Option::is_none) && single.len() == ends.len() && s < free.len()
        });
        let gaps = i64::try_from(free.len().saturating_sub(1)).unwrap_or(0);
        let side_of = extent(box_frame, side);
        let within = outline::within(measured, name, side, box_frame);
        // What the outline keeps from lines is room the box needs beside them.
        let kept = sub(sub(side_of.1, side_of.0), sub(within.1, within.0)).max(0);
        let extra_split = if free_split.is_some() {
            half(add(apart, 1))
        } else {
            0
        };
        let room = add(
            add(inset, inset),
            add(apart.saturating_mul(gaps), extra_split),
        );
        let length = to_i32(even_up(add(room, kept)));
        if free.len() > 1 {
            let (w, h) = if sideways(side) {
                (0, length)
            } else {
                (length, 0)
            };
            demand.require_box(name, w, h);
        }
        let (blocked, centered) = heading_blocks(measured, arrangement, name, side, &free, plans);
        let mut ports = SidePorts::spread_with(
            (side_of, within),
            inset,
            apart,
            &wanted,
            &blocked,
            free_split,
        );
        let unfixed_count = wanted
            .iter()
            .filter(|w| matches!(w, None | Some(PortAt::Auto)))
            .count();
        if let Some(need_w) = heading_width_demand(
            ports.usable,
            &blocked,
            centered,
            sub(side_of.1, side_of.0),
            unfixed_count,
            apart,
        ) {
            demand.require_box(name, need_w, 0);
        }
        // Keep a solo fork's shared stem at the middle of its side so one child cannot pull it off.
        // When other ports share the side, allow a straight child to align the stem to its middle.
        if free.len() == 1 {
            for (end, port) in free.iter().zip(&mut ports.ports) {
                if !end.target
                    && plans
                        .get(end.plan)
                        .is_some_and(|p| matches!(p.trunk, Some(Trunk::Fork(..))))
                {
                    port.fixed = true;
                }
            }
        }
        if sideways(side) {
            spare_straight(plans, &free, &wanted, &mut ports, inset);
        }
        if rows.iter().any(Option::is_some) {
            let pitch = ends
                .iter()
                .filter_map(|e| plans.get(e.plan))
                .map(|p| p.pen.pitch)
                .max()
                .unwrap_or(0);
            let places = ports.with_rows(&rows, pitch);
            for i in &mut at {
                *i = places.get(*i).copied().unwrap_or(*i);
            }
        }
        for (&i, end) in at.iter().zip(&ends) {
            if let Some(slot) = made
                .ends
                .get_mut(end.plan)
                .and_then(|e| e.get_mut(usize::from(end.target)))
            {
                *slot = Some((made.ports.len(), i));
            }
        }
        made.ports.push(ports);
    }
    (made, demand)
}

/// A self-loop must not push a straight line off the middle of a side. Where one ends on the
/// same side, the other ports stand as they would without the loop, and the loop's end takes
/// the place halfway between them and its corner, if that still keeps it apart from them.
fn spare_straight(
    plans: &[Plan<'_>],
    single: &[End],
    wanted: &[Option<PortAt>],
    ports: &mut SidePorts,
    inset: i64,
) {
    let shape = |end: &End| plans.get(end.plan).and_then(Plan::way).map(|w| w.shape);
    let looped = |end: &End| shape(end) == Some(Shape::Loop);
    if !single.iter().any(looped) || !single.iter().any(|e| shape(e) == Some(Shape::Straight)) {
        return;
    }
    let others: Vec<_> = single
        .iter()
        .zip(wanted)
        .filter(|(end, _)| !looped(end))
        .map(|(_, &want)| want)
        .collect();
    let apart = single
        .iter()
        .filter_map(|e| plans.get(e.plan))
        .map(|p| p.pen.apart)
        .max()
        .unwrap_or(0);
    let alone = SidePorts::spread((ports.side, ports.within), inset, apart, &others);
    let (first, last) = (
        alone.ports.first().map_or(ports.within.1, |p| p.at),
        alone.ports.last().map_or(ports.within.0, |p| p.at),
    );
    let mut placed = Vec::with_capacity(single.len());
    let mut rest = alone.ports.iter();
    for (n, (end, want)) in single.iter().zip(wanted).enumerate() {
        if looped(end) {
            // A loop's end is the first port of its side or the last.
            let (corner, next) = if n == 0 {
                (ports.within.0, first)
            } else {
                (ports.within.1, last)
            };
            let room = sub(next, corner);
            let step = half(room.saturating_abs()).max(apart);
            // Still clear of the rounded corner, and of the line beside it.
            if want.is_some() || add(step, inset) > room.saturating_abs() {
                return;
            }
            let at = floor_whole(sub(next, step.saturating_mul(room.signum())));
            placed.push(Slot { at, fixed: true });
        } else if let Some(&port) = rest.next() {
            placed.push(port);
        }
    }
    ports.ports = placed;
}

pub(super) fn require_gap(
    demand: &mut Demand,
    grid: Option<&Name>,
    columns: bool,
    gap: usize,
    size: i64,
) {
    if columns {
        demand.require_column_gap(grid, gap, to_i32(size));
    } else {
        demand.require_row_gap(grid, gap, to_i32(size));
    }
}

/// The ends of a plan's route on the low (left or upper) and the high side of its gap, as
/// whether each is the target end.
fn low_high(way: Way) -> (bool, bool) {
    let low_is_source = matches!(way.leave, Side::E | Side::S);
    (!low_is_source, low_is_source)
}

/// Two routes through one gap that trade heights, each entering level with where the other
/// leaves, lie along each other whichever takes the nearer track. One end of the later one is
/// moved off the line, and the two cross cleanly.
pub(super) fn part_mirrored(plans: &[Plan<'_>], sides: &mut Sides) {
    let turning: Vec<(usize, &Plan<'_>, Way)> = plans
        .iter()
        .enumerate()
        .filter_map(|(p, plan)| Some((p, plan, plan.way()?)))
        .filter(|(_, _, way)| matches!(way.shape, Shape::Channel(_)) && way.leave != way.enter)
        .collect();
    for (n, &(p, plan, way)) in turning.iter().enumerate() {
        for &(q, other, otherwise) in turning.iter().skip(n.saturating_add(1)) {
            if plan.grid != other.grid
                || way.shape != otherwise.shape
                || sideways(way.leave) != sideways(otherwise.leave)
            {
                continue;
            }
            let near = add(plan.pen.width, plan.pen.radius);
            let ((low, high), (low2, high2)) = (low_high(way), low_high(otherwise));
            let level = |a: Option<i64>, b: Option<i64>| {
                a.zip(b)
                    .is_some_and(|(a, b)| sub(a, b).saturating_abs() < near)
            };
            if level(sides.at(p, high), sides.at(q, low2))
                && level(sides.at(q, high2), sides.at(p, low))
                && let Some(from) = sides.at(p, high)
            {
                let step = add(near, plan.pen.apart);
                // Whichever end of the later route has room to move.
                if !sides.shift(q, low2, from, step) {
                    sides.shift(q, high2, from, step);
                }
            }
        }
    }
}

/// Whether the other box is further along a side than this one: to the right of it along a top
/// or bottom, below it along a left or right.
fn past(here: Rect, there: Rect, side: Side) -> bool {
    let middle = |r: Rect| {
        if sideways(side) {
            add(i64::from(r.y0), i64::from(r.y1))
        } else {
            add(i64::from(r.x0), i64::from(r.x1))
        }
    };
    middle(there) > middle(here)
}

/// Which track of its lane a plan takes, counted from 0.
fn lane_rank(plans: &[Plan<'_>], p: usize) -> usize {
    let of = |plan: &Plan<'_>| match plan.way()?.shape {
        Shape::Lane(lane) => Some((plan.grid.cloned(), lanes::key(lane))),
        Shape::Straight
        | Shape::Elbow
        | Shape::Channel(_)
        | Shape::Loop
        | Shape::Detour
        | Shape::Via => None,
    };
    let Some(mine) = plans.get(p).and_then(of) else {
        return 0;
    };
    plans
        .iter()
        .take(p)
        .filter(|other| of(other) == Some(mine.clone()))
        .count()
}

/// A Z whose two ends are all but level would step by less than its bends can show. It is made
/// straight where a port has room for that, and a plain step where none has.
pub(super) fn part_jogs(plans: &[Plan<'_>], sides: &mut Sides) {
    for (p, plan) in plans.iter().enumerate() {
        if !plan
            .way()
            .is_some_and(|w| matches!(w.shape, Shape::Channel(_)))
            || plan.returns()
        {
            continue;
        }
        let plain = add(add(plan.pen.radius, plan.pen.radius), plan.pen.width);
        let (Some(from), Some(to)) = (sides.at(p, false), sides.at(p, true)) else {
            continue;
        };
        let step = sub(from, to).saturating_abs();
        if step == 0 || step >= plain || sides.align(p, plan.hugs) {
            continue;
        }
        // Away from the other end, so that the step grows.
        let wanted = up_whole(plain);
        // With its ports' full spacing, or else with them as near as two bare lines may be: a
        // label then finds the other side of its line.
        for apart in [None, Some(plan.pen.apart)] {
            if sides.shift_within(p, true, from, wanted, apart)
                || sides.shift_within(p, false, to, wanted, apart)
            {
                break;
            }
        }
    }
}
/// A line that goes over the top row keeps the title's gap from the title, as the boxes do:
/// the grid moves down by what the line, and a label on it, reach above the first row. A line
/// through waypoints is the author's, and moves nothing.
pub(super) fn room_below_title(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    plans: &[Plan<'_>],
    points: &[Option<Vec<(i64, i64)>>],
    need: &mut Demand,
) {
    if arrangement.title == 0 {
        return;
    }
    let root = arrangement.grids.get(&None);
    let Some(first) = root.and_then(|t| t.rows.first()) else {
        return;
    };
    let top = i64::from(first.start);
    for (plan, route) in plans.iter().zip(points) {
        let Some(route) = route else { continue };
        if plan.way().is_none_or(|w| w.shape == Shape::Via) {
            continue;
        }
        let Some(highest) = route.iter().map(|p| p.1).min().filter(|&y| y < top) else {
            continue;
        };
        // A label stands above a level leg that far up.
        let level = route
            .windows(2)
            .any(|w| matches!(w, [a, b] if a.1 == highest && b.1 == highest));
        let label = measured
            .labels
            .get(&plan.number)
            .filter(|_| level)
            .map_or(0, |t| {
                add(t.height(), add(plan.pen.label_gap, plan.pen.label_gap))
            });
        let room = Insets {
            top: to_i32(up_whole(add(sub(top, highest), label))),
            ..Insets::default()
        };
        need.require_lanes(None, room);
    }
}

/// An upright leg of another route: where it is, from where to where, and how much of the room
/// to its right its label takes.
pub(super) type Upright = (i64, i64, i64, i64);

pub(super) fn upright(
    measured: &Measured<'_>,
    plans: &[Plan<'_>],
    points: &[Option<Vec<(i64, i64)>>],
    but: usize,
) -> Vec<Upright> {
    let mut found = Vec::new();
    for (p, (plan, corners)) in plans.iter().zip(points).enumerate() {
        let (false, Some(corners)) = (p == but, corners) else {
            continue;
        };
        let taken = measured.labels.get(&plan.number).map_or(0, |t| {
            add(t.width, add(plan.pen.label_gap, plan.pen.label_gap))
        });
        for pair in corners.windows(2) {
            if let [a, b] = pair
                && a.0 == b.0
            {
                found.push((a.0, a.1.min(b.1), a.1.max(b.1), taken));
            }
        }
    }
    found
}

/// An upright line needs room for its label on one side or the other, up to the next box or
/// the border of the container it runs in. Where neither side has it, the right one is widened:
/// the gap before the box there, or the container. Past the last box of the figure the canvas
/// grows instead.
pub(super) fn room_beside(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    plan: &Plan<'_>,
    (a, b): ((i64, i64), (i64, i64)),
    (text, others): (&labels::Text, &[Upright]),
    need: &mut Demand,
) {
    let pen = plan.pen;
    let width = add(
        text.width,
        add(pen.label_gap, add(pen.label_gap, pen.width)),
    );
    let (top, bottom) = (a.1.min(b.1), a.1.max(b.1));
    let x = a.0;
    // What stands nearest on each side: how far, and the box; a container's own border when
    // the line is inside it.
    let mut left: Option<i64> = None;
    let mut right: Option<(i64, &Name, bool)> = None;
    for (name, frame) in &arrangement.boxes {
        let r = frame.rect;
        let (x0, x1) = (i64::from(r.x0), i64::from(r.x1));
        if bottom <= i64::from(r.y0) || top >= i64::from(r.y1) {
            continue;
        }
        let holds = x0 < x && x < x1;
        let (near_left, near_right) = if holds {
            (Some(x0), Some(x1))
        } else {
            (Some(x1).filter(|&e| e <= x), Some(x0).filter(|&e| e >= x))
        };
        if let Some(e) = near_left {
            left = Some(left.map_or(e, |l| l.max(e)));
        }
        if let Some(e) = near_right
            && right.is_none_or(|(r, ..)| e < r)
        {
            right = Some((e, name, holds));
        }
    }
    // Another line to the left takes its own label's width of the room there.
    for &(at, from, to, taken) in others {
        if at < x && from < bottom && to > top {
            let end = add(at, taken);
            left = Some(left.map_or(end, |l| l.max(end)));
        }
    }
    let Some((edge, name, holds)) = right else {
        return;
    };
    let short = sub(width, sub(edge, x));
    if short <= 0 || left.is_some_and(|l| sub(x, l) >= width) {
        return;
    }
    if holds {
        let now = arrangement
            .grids
            .get(&Some(name.clone()))
            .and_then(|t| t.columns.last())
            .map_or(0, |t| i64::from(t.end));
        let inner = measured
            .boxes
            .get(name)
            .map_or(0, |b| i64::from(b.style.padding.right.max(0)));
        // What the container already has to the right of its grid counts.
        let spare = sub(sub(edge, inner), now).max(0);
        let lanes = Insets {
            right: to_i32(up_whole(add(spare, short))),
            ..Insets::default()
        };
        need.require_lanes(Some(name), lanes);
    } else if let Some((grid, area)) = own_area(measured, name)
        && let Some(column) = area.column.checked_sub(1)
    {
        let (start, end) = gap_size(arrangement, grid, true, column);
        need.require_column_gap(grid, column, to_i32(up_whole(add(sub(end, start), short))));
    }
}

/// Ensures paired reciprocals have room on their outer sides (left/right for vertical pairs,
/// above/below for horizontal pairs) so their labels sit cleanly on opposite outer tracks.
pub(super) fn room_for_reciprocals(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    plans: &[Plan<'_>],
    points: &[Option<Vec<(i64, i64)>>],
    homes: &BTreeMap<usize, Home>,
    need: &mut Demand,
) {
    for (p, plan) in plans.iter().enumerate() {
        let Some(rec) = plan.reciprocal else {
            continue;
        };
        let (Some(text), Some(Some(mine)), Some(Some(other)), Some(&(leg, _))) = (
            measured.labels.get(&plan.number),
            points.get(p),
            points.get(rec.partner),
            homes.get(&p),
        ) else {
            continue;
        };
        let Some(&[a, b]) = mine.windows(2).nth(leg) else {
            continue;
        };
        let level = a.1 == b.1;
        let delta = other
            .windows(2)
            .filter_map(|w| match w {
                [pa, pb] if (pa.1 == pb.1) == level => {
                    let d = if level {
                        sub(a.1, pa.1)
                    } else {
                        sub(a.0, pa.0)
                    };
                    (d != 0).then_some((d.saturating_abs(), d))
                }
                _ => None,
            })
            .min_by_key(|&(dist, _)| dist)
            .map(|(_, d)| d);
        let Some(delta) = delta else { continue };
        let pen = plan.pen;
        let pad = add(pen.label_gap, add(pen.label_gap, pen.width));
        if !level {
            let need_w = up_whole(add(text.width, pad));
            let (top, bottom) = (a.1.min(b.1), a.1.max(b.1));
            let x = a.0;
            if delta < 0 {
                // Left track: label goes left of x.
                let mut left_edge = arrangement.border.left;
                let mut blocker: Option<&Name> = None;
                for (name, f) in &arrangement.boxes {
                    let r = f.rect;
                    if bottom <= i64::from(r.y0) || top >= i64::from(r.y1) {
                        continue;
                    }
                    let x1 = i64::from(r.x1);
                    if x1 <= x && x1 > left_edge {
                        left_edge = x1;
                        blocker = Some(name);
                    }
                }
                let short = sub(need_w, sub(x, left_edge));
                if short > 0 {
                    if let Some(name) = blocker
                        && let Some((grid, area)) = own_area(measured, name)
                    {
                        let col = area.column.saturating_add(area.columns).saturating_sub(1);
                        if has_gap_after(measured, grid, true, area) {
                            let (s, e) = gap_size(arrangement, grid, true, col);
                            need.require_column_gap(
                                grid,
                                col,
                                to_i32(up_whole(add(sub(e, s), short))),
                            );
                        }
                    } else {
                        let grid_left = arrangement
                            .grids
                            .get(&plan.grid.cloned())
                            .and_then(|t| t.columns.first())
                            .map_or(arrangement.border.left, |t| i64::from(t.start));
                        let reach = sub(grid_left, sub(x, need_w)).max(short);
                        need.require_lanes(
                            plan.grid,
                            Insets {
                                left: to_i32(up_whole(reach)),
                                ..Insets::default()
                            },
                        );
                    }
                }
            } else {
                // Right track: label goes right of x.
                let mut right_edge: Option<(i64, &Name)> = None;
                for (name, f) in &arrangement.boxes {
                    let r = f.rect;
                    if bottom <= i64::from(r.y0) || top >= i64::from(r.y1) {
                        continue;
                    }
                    let x0 = i64::from(r.x0);
                    if x0 >= x && right_edge.is_none_or(|(best, _)| x0 < best) {
                        right_edge = Some((x0, name));
                    }
                }
                if let Some((edge, name)) = right_edge {
                    let short = sub(need_w, sub(edge, x));
                    if short > 0
                        && let Some((grid, area)) = own_area(measured, name)
                        && let Some(col) = area.column.checked_sub(1)
                    {
                        let (s, e) = gap_size(arrangement, grid, true, col);
                        need.require_column_gap(grid, col, to_i32(up_whole(add(sub(e, s), short))));
                    }
                }
            }
        } else {
            let need_h = up_whole(add(text.height(), pad));
            let (left, right) = (a.0.min(b.0), a.0.max(b.0));
            let y = a.1;
            if delta > 0 {
                // Lower track: label goes below y.
                for (name, f) in &arrangement.boxes {
                    let r = f.rect;
                    if right <= i64::from(r.x0) || left >= i64::from(r.x1) {
                        continue;
                    }
                    let y0 = i64::from(r.y0);
                    if y0 >= y {
                        let short = sub(need_h, sub(y0, y));
                        if short > 0
                            && let Some((grid, area)) = own_area(measured, name)
                            && let Some(row) = area.row.checked_sub(1)
                        {
                            let (s, e) = gap_size(arrangement, grid, false, row);
                            need.require_row_gap(
                                grid,
                                row,
                                to_i32(up_whole(add(sub(e, s), short))),
                            );
                        }
                    }
                }
            } else {
                // Upper track: label goes above y.
                for (name, f) in &arrangement.boxes {
                    let r = f.rect;
                    if right <= i64::from(r.x0) || left >= i64::from(r.x1) {
                        continue;
                    }
                    let y1 = i64::from(r.y1);
                    if y1 <= y {
                        let short = sub(need_h, sub(y, y1));
                        if short > 0
                            && let Some((grid, area)) = own_area(measured, name)
                        {
                            let row = area.row.saturating_add(area.rows).saturating_sub(1);
                            if has_gap_after(measured, grid, false, area) {
                                let (s, e) = gap_size(arrangement, grid, false, row);
                                need.require_row_gap(
                                    grid,
                                    row,
                                    to_i32(up_whole(add(sub(e, s), short))),
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}

/// A level line that passes under a box, inside a container or out, needs room above it for
/// its label: the row gap below that box grows until it has it.
pub(super) fn room_between_rows(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    plans: &[Plan<'_>],
    points: &[Option<Vec<(i64, i64)>>],
    need: &mut Demand,
) {
    for (plan, corners) in plans.iter().zip(points) {
        // A route through waypoints stays where it was drawn, whatever grows.
        let (Some(text), Some(corners), None) =
            (measured.labels.get(&plan.number), corners, plan.met)
        else {
            continue;
        };
        let pen = plan.pen;
        let above = add(text.height(), add(pen.label_gap, pen.width));
        for pair in corners.windows(2) {
            let &[a, b] = pair else { continue };
            // A leg too short for the label will not carry it.
            if a.1 != b.1 || sub(a.0, b.0).saturating_abs() < text.width {
                continue;
            }
            let (left, right) = (a.0.min(b.0), a.0.max(b.0));
            for (name, frame) in &arrangement.boxes {
                let r = frame.rect;
                let short = sub(above, sub(a.1, i64::from(r.y1)));
                let under = i64::from(r.y1) <= a.1 && short > 0;
                let over = left < i64::from(r.x1) && right > i64::from(r.x0);
                let is_end = *name == plan.decl.from.value || *name == plan.decl.to.value;
                let detour = plan.way().is_some_and(|w| matches!(w.shape, Shape::Detour));
                if !under || !over || (is_end && !detour) {
                    continue;
                }
                let grid = measured.figure.parent_of(name);
                let Some((_, area)) = own_area(measured, name) else {
                    continue;
                };
                let row = area.row.saturating_add(area.rows).saturating_sub(1);
                if !has_gap_after(measured, grid, false, area) {
                    continue;
                }
                let (start, end) = gap_size(arrangement, grid, false, row);
                let size = up_whole(add(sub(end, start), short));
                need.require_row_gap(grid, row, to_i32(size));
            }
        }
    }
}

/// The labels of a line's ends need legs long enough beside them: where a leg at a labelled end
/// is too short, the gap its box faces there grows. A straight line shares one leg between both
/// ends and the label in the middle; a bent one has about half the gap at each end.
pub(super) fn room_for_ends(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    plans: &[Plan<'_>],
    points: &[Option<Vec<(i64, i64)>>],
    need: &mut Demand,
) {
    for (plan, corners) in plans.iter().zip(points) {
        let (Some(corners), None) = (corners, plan.met) else {
            continue;
        };
        let pen = plan.pen;
        let straight = corners.len() == 2;
        let ends = [
            (
                false,
                &plan.decl.from.value,
                corners.first(),
                corners.get(1),
            ),
            (
                true,
                &plan.decl.to.value,
                corners.last(),
                corners.iter().rev().nth(1),
            ),
        ];
        let size = |text: &labels::Text, level: bool| {
            let body = if level { text.width } else { text.height() };
            add(body, add(pen.label_gap, pen.label_gap))
        };
        for (to, name, port, next) in ends {
            let (Some(text), Some(&a), Some(&b)) =
                (measured.ends.get(&(plan.number, to)), port, next)
            else {
                continue;
            };
            let level = a.1 == b.1;
            let head = if to { pen.head_length } else { pen.tail_length };
            let wanted = add(size(text, level), head);
            let mut short = sub(
                wanted,
                add(
                    sub(b.0, a.0).saturating_abs(),
                    sub(b.1, a.1).saturating_abs(),
                ),
            );
            if straight {
                // Both ends and the label in the middle share the leg: that one stands in the
                // middle, so there is room for the longer end on both sides of it, and the
                // labels keep apart enough to be read as three.
                let other = measured.ends.get(&(plan.number, !to)).map_or(0, |t| {
                    let head = if to { pen.tail_length } else { pen.head_length };
                    add(size(t, level), head)
                });
                let middle = measured.labels.get(&plan.number);
                let length = add(
                    sub(b.0, a.0).saturating_abs(),
                    sub(b.1, a.1).saturating_abs(),
                );
                let apart = add(pen.label_margin, pen.label_margin);
                let all = middle.map_or_else(
                    || add(add(wanted, other), if other > 0 { apart } else { 0 }),
                    |t| {
                        let ends = wanted.max(other);
                        add(add(size(t, level), add(ends, ends)), apart)
                    },
                );
                short = sub(all, length);
            }
            if short <= 0 {
                continue;
            }
            let grid = measured.figure.parent_of(name);
            let Some((_, area)) = own_area(measured, name) else {
                continue;
            };
            let columns = level;
            // The gap after the box when the line leaves it eastwards or downwards.
            let after = if level { b.0 > a.0 } else { b.1 > a.1 };
            let (first, span) = if columns {
                (area.column, area.columns)
            } else {
                (area.row, area.rows)
            };
            let gap = if after {
                has_gap_after(measured, grid, columns, area)
                    .then(|| first.saturating_add(span).saturating_sub(1))
            } else {
                first.checked_sub(1)
            };
            let Some(gap) = gap else { continue };
            let (start, end) = gap_size(arrangement, grid, columns, gap);
            let more = if straight { short } else { add(short, short) };
            require_gap(
                need,
                grid,
                columns,
                gap,
                up_whole(add(sub(end, start), more)),
            );
        }
    }
}
