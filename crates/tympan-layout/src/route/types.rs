//! Shared routing data structures, constants and port-table operations.
//!
//! - **Inputs:** edge declarations, kit edge styles and arranged box frames.
//! - **Outputs:** [`Plan`], [`Way`], [`Pen`], [`Sides`], [`Geometry`] and [`ROUTING_LIMIT`].
//! - **Preconditions:** none; every later routing phase builds on these types.

use std::collections::{BTreeMap, BTreeSet};

use tympan_kernel::Rect;
use tympan_model::figure::{Area, EdgeDecl, Lane, Side, TrackSpec};
use tympan_model::head::HeadKind;
use tympan_model::id::Name;
use tympan_model::kit::{ColorRole, EdgeStyle};

use crate::block::{add, even_up, floor_whole, half, rect, sub, to_i32, up_whole};
use crate::grid::Demand;
use crate::overrides;
use crate::place::{Arrangement, Measured};
use crate::ports::{SidePorts, border};

/// The most work spent finding the routes of one figure, in steps: a point of the lattice a
/// route is searched on is one, and every edge placed on every pass is [`PLAN_STEPS`]. A count,
/// not a clock, so the same figure is always answered the same way. About a second.
pub const ROUTING_LIMIT: u64 = 8_000_000;
/// The steps one edge costs on one pass, without a search.
pub(super) const PLAN_STEPS: u64 = 64;

/// A length of a list, as work.
pub(crate) fn count(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

pub(super) const UNIT: i64 = 1024;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Shape {
    Straight,
    Elbow,
    /// Through the gap with this index of the edge's grid.
    Channel(usize),
    /// Out to a lane and back, or through an inner gap.
    Lane(Lane),
    /// Out of a box and back into it.
    Loop,
    /// Whatever way there is round what stands between.
    Detour,
    /// Through the waypoints the figure gives.
    Via,
}

#[derive(Clone, Copy)]
pub(super) struct Way {
    pub(super) shape: Shape,
    pub(super) leave: Side,
    pub(super) enter: Side,
}

/// The measures of one edge style, in sub-units.
#[derive(Clone, Copy)]
pub(super) struct Pen {
    pub(super) width: i64,
    pub(super) radius: i64,
    pub(super) head_length: i64,
    pub(super) head_width: i64,
    /// The length of the head at `from`; 0 without one.
    pub(super) tail_length: i64,
    /// The heads of the two ends; the box of a head is the style's, or the default edge's.
    pub(super) head: Option<HeadKind>,
    pub(super) tail: Option<HeadKind>,
    pub(super) size: (i64, i64),
    /// The dash and the gap of a line that is not solid.
    pub(super) dash: Option<(i32, i32)>,
    /// Between a label and its line, and between a label and the ends of its leg.
    pub(super) label_gap: i64,
    pub(super) label_margin: i64,
    /// Least distance between two ports of a side.
    pub(super) apart: i64,
    /// Between the centre lines of two tracks.
    pub(super) pitch: i64,
}

impl Pen {
    pub(super) fn new(
        style: &EdgeStyle,
        lane_pitch: i32,
        decl: &EdgeDecl,
        fallback: &EdgeStyle,
    ) -> Pen {
        let width = i64::from(style.stroke).max(1);
        let radius = i64::from(style.corner).max(0);
        let real = |style: &EdgeStyle| style.head.filter(|h| h.length > 0 && h.width > 0);
        let head = decl
            .to_head
            .as_ref()
            .map_or_else(|| real(style).map(|_| HeadKind::Triangle), |h| h.value);
        let tail = decl.from_head.as_ref().and_then(|h| h.value);
        let size = real(style)
            .or_else(|| real(fallback))
            .map_or((0, 0), |h| (i64::from(h.length), i64::from(h.width)));
        // A kit without a head anywhere draws none.
        let (head, tail) = if size.0 > 0 {
            (head, tail)
        } else {
            (None, None)
        };
        let length = |kind: HeadKind| i64::from(kind.length(to_i32(size.0)));
        let head_length = head.map_or(0, length);
        let tail_length = tail.map_or(0, length);
        let head_width = head.or(tail).map_or(0, |_| size.1);
        let apart = up_whole(add(head_width.max(add(width, width)), 4 * UNIT)).max(12 * UNIT);
        let pitch = i64::from(lane_pitch)
            .max(add(add(radius, width), UNIT))
            .max(add(head_width, add(width, UNIT)));
        Pen {
            width,
            radius,
            head_length,
            head_width,
            tail_length,
            head,
            tail,
            size,
            dash: style.dash,
            label_gap: i64::from(style.label_gap).max(0),
            label_margin: up_whole(i64::from(style.label_margin).max(radius)),
            apart,
            pitch: even_up(pitch),
        }
    }

    /// The room a route would like between a box and its first turn.
    pub(super) fn lead(self) -> i64 {
        up_whole(add(
            self.head_length.max(self.tail_length),
            add(self.radius, self.radius).max(add(self.width, 4 * UNIT)),
        ))
    }

    /// The least length of a leg that carries the arrowhead.
    pub(super) fn head_leg(self, legs: usize) -> i64 {
        let turn = if legs > 1 { self.radius } else { 0 };
        add(self.head_length, add(turn, self.width))
    }

    /// The least length of the leg at `from`: with a head there, as for the other end.
    pub(super) fn tail_leg(self) -> i64 {
        if self.tail_length > 0 {
            add(self.tail_length, add(self.radius, self.width))
        } else {
            add(self.radius, self.width)
        }
    }
}

/// Membership in a paired reciprocal link (`a -> b` and `b -> a` on shared facing/elbow tracks).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Reciprocal {
    /// Plan index of the opposite-direction partner edge.
    pub(super) partner: usize,
    /// Stable pair identifier, assigned in source order.
    pub(super) pair: usize,
    /// True for the earlier edge in source order.
    pub(super) first: bool,
}

/// One edge while it is being routed.
pub(super) struct Plan<'a> {
    /// Routed without the preferences of [`super::place`]'s first attempt.
    pub(super) plain: bool,
    /// A straight line may leave from as near a corner as a port may be: asked for only where
    /// keeping further off leaves a figure the checker refuses.
    pub(super) hugs: bool,
    /// Whether an upright label gets no more room than keeps it clear.
    pub(super) tight: bool,
    /// Where a route through waypoints meets its two boxes.
    pub(super) met: Option<(overrides::Met, overrides::Met)>,
    /// Paired reciprocal partner, when both facing sides accept two ports.
    pub(super) reciprocal: Option<Reciprocal>,
    pub(super) number: usize,
    pub(super) decl: &'a EdgeDecl,
    /// The line this one leaves or arrives as.
    pub(super) trunk: Option<Trunk>,
    pub(super) grid: Option<&'a Name>,
    /// The boxes of that grid that are or hold the two ends.
    pub(super) outer: (&'a Area, &'a Area),
    pub(super) pen: Pen,
    pub(super) color: ColorRole,
    /// For an end that names a row, `from` first: how far below the top of the box its middle is.
    /// The end stands there and never moves.
    pub(super) rows: [Option<i64>; 2],
    pub(super) ways: Vec<Way>,
    pub(super) chosen: usize,
}

/// What lines have in common that may run as one.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Trunk {
    /// The trunk that the figure names.
    Named(Name),
    /// A fork: the box it leaves, and the row if it leaves one.
    Fork(Name, Option<String>),
    /// Rows that refer to one row, and end in one head there: whether that allows none.
    Row(Name, String, bool),
}

impl Plan<'_> {
    pub(super) fn way(&self) -> Option<Way> {
        self.ways.get(self.chosen).copied()
    }

    /// Where on `rect`, the frame of the box at one end, the row is that the end names.
    pub(super) fn row_on(&self, target: bool, rect: Rect) -> Option<i64> {
        let row = if target { self.rows[1] } else { self.rows[0] };
        row.map(|row| add(i64::from(rect.y0), row))
    }

    /// Whether an end names a row.
    pub(super) fn at_rows(&self) -> bool {
        self.rows.iter().any(Option::is_some)
    }

    /// Whether the line goes back to the side it comes from, as a C.
    pub(super) fn returns(&self) -> bool {
        self.way()
            .is_some_and(|w| w.leave == w.enter && matches!(w.shape, Shape::Channel(_)))
    }

    /// The gap between the two boxes, when they are neighbours: by rows or columns, and which.
    pub(super) fn boundaries(&self) -> impl Iterator<Item = (bool, usize)> {
        let (a, b) = self.outer;
        let next = |a_end: usize, a_start: usize, b_end: usize, b_start: usize| {
            if a_end == b_start {
                b_start.checked_sub(1)
            } else if b_end == a_start {
                a_start.checked_sub(1)
            } else {
                None
            }
        };
        let column = next(
            a.column.saturating_add(a.columns),
            a.column,
            b.column.saturating_add(b.columns),
            b.column,
        );
        let row = next(
            a.row.saturating_add(a.rows),
            a.row,
            b.row.saturating_add(b.rows),
            b.row,
        );
        column
            .map(|i| (true, i))
            .into_iter()
            .chain(row.map(|i| (false, i)))
    }
}

/// An end as the source writes it: `loan`, or `loan.due` for a row.
pub(super) fn end_name(decl: &EdgeDecl, target: bool) -> String {
    let name = if target { &decl.to } else { &decl.from };
    decl.row(target).map_or_else(
        || name.value.to_string(),
        |row| format!("{}.{row}", name.value),
    )
}

/// The routes of one arrangement.
pub(super) struct Geometry {
    /// The corners of each plan's route, ends on the borders; `None` for one that has no
    /// route here.
    pub(super) points: Vec<Option<Vec<(i64, i64)>>>,
    /// For each plan with a label: the leg with room for it, and the stretch it has there.
    pub(super) homes: BTreeMap<usize, Home>,
    /// What the arrangement must have for them.
    pub(super) need: Demand,
    /// Fixed gaps smaller than what turns in them: grid, columns or rows, gap, size, least.
    pub(super) misfits: Vec<(Option<Name>, bool, usize, i64, i64)>,
}

/// One end of one plan's route on a side.
pub(super) fn frame(arrangement: &Arrangement, name: &Name) -> Rect {
    arrangement
        .boxes
        .get(name)
        .map_or_else(|| rect(0, 0, 0, 0), |f| f.rect)
}

/// The ports of every side that has any, and for each plan the side and place in it of each
/// end.
pub(super) struct Sides {
    /// For each plan, how many ports its two sides have.
    pub(super) counts: Vec<[usize; 2]>,
    pub(super) ports: Vec<SidePorts>,
    pub(super) ends: Vec<[Option<(usize, usize)>; 2]>,
}

impl Sides {
    pub(super) fn at(&self, plan: usize, target: bool) -> Option<i64> {
        let (side, i) = (*self.ends.get(plan)?.get(usize::from(target))?)?;
        Some(self.ports.get(side)?.ports.get(i)?.at)
    }

    /// Whether an end is already held where it is.
    pub(super) fn fixed(&self, plan: usize, target: bool) -> bool {
        self.ends
            .get(plan)
            .and_then(|e| *e.get(usize::from(target))?)
            .and_then(|(side, i)| self.ports.get(side)?.ports.get(i))
            .is_some_and(|port| port.fixed)
    }

    /// Puts one end at `at`, for good.
    pub(super) fn set(&mut self, plan: usize, target: bool, at: i64) {
        let found = self.ends.get(plan).and_then(|e| e.get(usize::from(target)));
        if let Some(&Some((side, i))) = found
            && let Some(port) = self.ports.get_mut(side).and_then(|s| s.ports.get_mut(i))
        {
            port.at = at;
            port.fixed = true;
        }
    }

    /// Moves one port to `step` from `from`, on either hand, where its side has room.
    pub(super) fn shift(&mut self, plan: usize, target: bool, from: i64, step: i64) -> bool {
        self.shift_within(plan, target, from, step, None)
    }

    /// The same, with its neighbours let as near as `apart`.
    pub(super) fn shift_within(
        &mut self,
        plan: usize,
        target: bool,
        from: i64,
        step: i64,
        apart: Option<i64>,
    ) -> bool {
        let Some(&Some((side, i))) = self.ends.get(plan).and_then(|e| e.get(usize::from(target)))
        else {
            return false;
        };
        let Some(ports) = self.ports.get_mut(side) else {
            return false;
        };
        let room = apart.map_or_else(|| ports.room(i), |apart| ports.room_within(i, apart));
        let Some((low, high)) = room else {
            return false;
        };
        let to = [add(from, step), sub(from, step)]
            .into_iter()
            .map(floor_whole)
            .find(|&at| low <= at && at <= high);
        match (to, ports.ports.get_mut(i)) {
            (Some(at), Some(port)) => {
                port.at = at;
                port.fixed = true;
                true
            }
            _ => false,
        }
    }

    /// Where an end may be put for a straight line, the whole side of its box, and where the
    /// port stands on it: the side, its index among the ports, and how many there are.
    fn look(&self, plan: usize, target: bool, hugs: bool) -> Option<Look> {
        let (side, i) = (*self.ends.get(plan)?.get(usize::from(target))?)?;
        let ports = self.ports.get(side)?;
        let port = ports.ports.get(i)?;
        let room = if port.fixed || hugs {
            ports.room(i)?
        } else {
            // Not so near a corner that the line seems to leave from it; if a container heading
            // masked the middle away, allow the full clear span.
            let (low, high) = ports.room(i)?;
            let (from, to) = ports.clear();
            let narrowed = (low.max(from), high.min(to));
            if narrowed.0 <= narrowed.1 {
                narrowed
            } else if ports.clear_spans.as_slice() != [ports.usable] {
                (low, high)
            } else {
                narrowed
            }
        };
        Some((room, port.at, ports.ports.len(), ports.side))
    }

    /// Puts straight lines that run on through a box at one height (or at one x), where the
    /// sides of all their boxes allow it: each alone would take the middle of its own shorter
    /// side, and the two would meet the box between them a few units apart, which reads as a
    /// mistake. The height is the middle of the row: the one that most ends have at the middle
    /// of what their box's outline offers, and of equals that of the shortest, so that a tall
    /// box beside the row does not pull the lines off it.
    pub(super) fn level(&mut self, chain: &BTreeSet<usize>, plans: &[Plan<'_>]) {
        let mut range = (i64::MIN, i64::MAX);
        // By middle: how many ends have it, and the shortest of their stretches.
        let mut middles: BTreeMap<i64, (usize, i64)> = BTreeMap::new();
        for &p in chain {
            let hugs = plans.get(p).is_some_and(|plan| plan.hugs);
            for target in [false, true] {
                let (Some((room, ..)), Some((low, high))) =
                    (self.look(p, target, hugs), self.within(p, target))
                else {
                    return;
                };
                range = (range.0.max(room.0), range.1.min(room.1));
                let entry = middles
                    .entry(floor_whole(half(add(low, high))))
                    .or_insert((0, i64::MAX));
                *entry = (entry.0.saturating_add(1), entry.1.min(sub(high, low)));
            }
        }
        let (low, high) = (up_whole(range.0), floor_whole(range.1));
        let row = middles
            .into_iter()
            .max_by_key(|&(_, (ends, shortest))| (ends, std::cmp::Reverse(shortest)));
        let Some((middle, _)) = row.filter(|_| low <= high) else {
            return;
        };
        let at = middle.clamp(low, high);
        for &p in chain {
            self.set(p, false, at);
            self.set(p, true, at);
        }
    }

    /// The stretch of its side that the outline of the box at one end lets lines end on.
    fn within(&self, plan: usize, target: bool) -> Option<(i64, i64)> {
        let (side, _) = (*self.ends.get(plan)?.get(usize::from(target))?)?;
        Some(self.ports.get(side)?.within)
    }

    /// Moves the two ports of a plan to one coordinate, when both have room for it.
    pub(super) fn align(&mut self, plan: usize, hugs: bool) -> bool {
        let Some(&[Some(a), Some(b)]) = self.ends.get(plan) else {
            return false;
        };
        let (Some((ra, pa, na, sa)), Some((rb, pb, nb, sb))) =
            (self.look(plan, false, hugs), self.look(plan, true, hugs))
        else {
            return false;
        };
        let (low, high) = (up_whole(ra.0.max(rb.0)), floor_whole(ra.1.min(rb.1)));
        if low > high {
            return false;
        }
        let centre = |(s, e): (i64, i64)| half(add(s, e));
        // A port alone on its side goes to meet a crowded one; two alone take the middle of
        // the shorter side.
        let wanted = match (na, nb) {
            (1, 1) if sub(sb.1, sb.0) < sub(sa.1, sa.0) => centre(sb),
            (1, 1) => centre(sa),
            (1, _) => pb,
            (_, 1) => pa,
            _ => half(add(pa, pb)),
        };
        let at = floor_whole(wanted).clamp(low, high);
        for (side, i) in [a, b] {
            if let Some(port) = self.ports.get_mut(side).and_then(|s| s.ports.get_mut(i)) {
                port.at = at;
                port.fixed = true;
            }
        }
        true
    }

    /// Places a straight paired reciprocal `(p, q)` on two parallel tracks `pitch` apart, centred
    /// in the shared room of their facing sides. Returns true if both lines stay straight.
    pub(super) fn align_reciprocal_straight(
        &mut self,
        p: usize,
        q: usize,
        pitch: i64,
        hugs: bool,
    ) -> bool {
        let (Some(&[Some(pa), Some(pb)]), Some(&[Some(qa), Some(qb)])) =
            (self.ends.get(p), self.ends.get(q))
        else {
            return false;
        };
        // `p` goes `a -> b`, `q` goes `b -> a`: `pa` shares a side with `qb`, `pb` with `qa`.
        if pa.0 != qb.0 || pb.0 != qa.0 {
            return false;
        }
        let span_for = |side_idx: usize, i0: usize, i1: usize| -> Option<(i64, i64)> {
            let ports = self.ports.get(side_idx)?;
            let (first, second) = (i0.min(i1), i0.max(i1));
            if second != first.saturating_add(1) {
                return None;
            }
            let (lo, _) = ports.room(first)?;
            let (_, hi) = ports.room(second)?;
            let (lo, hi) = if hugs || ports.clear_spans.as_slice() != [ports.usable] {
                (lo, hi)
            } else {
                let (c0, c1) = ports.clear();
                let n = (lo.max(c0), hi.min(c1));
                if sub(n.1, n.0) >= pitch { n } else { (lo, hi) }
            };
            (sub(hi, lo) >= pitch).then_some((lo, hi))
        };
        let (Some((la, ha)), Some((lb, hb))) =
            (span_for(pa.0, pa.1, qb.1), span_for(pb.0, pb.1, qa.1))
        else {
            return false;
        };
        let low = up_whole(la.max(lb));
        let high = floor_whole(sub(ha.min(hb), pitch));
        if low > high {
            return false;
        }
        let side_a = self.ports.get(pa.0).map_or((low, high), |s| s.side);
        let side_b = self.ports.get(pb.0).map_or((low, high), |s| s.side);
        let centre = |(s, e): (i64, i64)| half(add(s, e));
        let mid = if sub(side_b.1, side_b.0) < sub(side_a.1, side_a.0) {
            centre(side_b)
        } else {
            centre(side_a)
        };
        let at_first = floor_whole(sub(mid, half(pitch))).clamp(low, high);
        let at_second = add(at_first, pitch);
        let set_pair = |sides: &mut Self, side_idx: usize, i_p: usize, i_q: usize| {
            let (p_at, q_at) = if i_p < i_q {
                (at_first, at_second)
            } else {
                (at_second, at_first)
            };
            if let Some(ports) = sides.ports.get_mut(side_idx) {
                if let Some(port) = ports.ports.get_mut(i_p) {
                    port.at = p_at;
                    port.fixed = true;
                }
                if let Some(port) = ports.ports.get_mut(i_q) {
                    port.at = q_at;
                    port.fixed = true;
                }
            }
        };
        set_pair(self, pa.0, pa.1, qb.1);
        set_pair(self, pb.0, pb.1, qa.1);
        true
    }

    /// Places the two ends of an elbow paired reciprocal `(p, q)` `pitch` apart on each shared
    /// side, keeping the outer/inner order established in `sides()`.
    pub(super) fn align_reciprocal_elbow(&mut self, p: usize, q: usize, pitch: i64) {
        let (Some(&[Some(pa), Some(pb)]), Some(&[Some(qa), Some(qb)])) =
            (self.ends.get(p), self.ends.get(q))
        else {
            return;
        };
        for (side_idx, i_p, i_q) in [(pa.0, pa.1, qb.1), (pb.0, pb.1, qa.1)] {
            if side_idx != (if side_idx == pa.0 { qb.0 } else { qa.0 }) {
                continue;
            }
            let (first, second) = (i_p.min(i_q), i_p.max(i_q));
            if second != first.saturating_add(1) {
                continue;
            }
            let Some(ports) = self.ports.get_mut(side_idx) else {
                continue;
            };
            let (Some((lo, _)), Some((_, hi))) = (ports.room(first), ports.room(second)) else {
                continue;
            };
            let low = up_whole(lo);
            let high = floor_whole(sub(hi, pitch));
            if low > high {
                continue;
            }
            let mid = ports
                .ports
                .get(first)
                .zip(ports.ports.get(second))
                .map_or_else(|| half(add(lo, hi)), |(a, b)| half(add(a.at, b.at)));
            let at_first = floor_whole(sub(mid, half(pitch))).clamp(low, high);
            let at_second = add(at_first, pitch);
            if let Some(port) = ports.ports.get_mut(first) {
                port.at = at_first;
                port.fixed = true;
            }
            if let Some(port) = ports.ports.get_mut(second) {
                port.at = at_second;
                port.fixed = true;
            }
        }
    }

    /// Re-spreads remaining unfixed ports evenly around fixed ports on every side.
    pub(super) fn respread_all(&mut self) {
        for side in &mut self.ports {
            side.respread();
        }
    }

    /// Slides an unfixed elbow port within its clear room when its leg would otherwise fall short
    /// of `head_leg(2)` / `tail_leg()` or clip a non-ancestor box along the leg.
    pub(super) fn nudge_elbow(
        &mut self,
        measured: &Measured<'_>,
        arrangement: &Arrangement,
        plan: &Plan<'_>,
        p: usize,
    ) {
        let Some(way) = plan.way().filter(|w| w.shape == Shape::Elbow) else {
            return;
        };
        if plan.met.is_some() || plan.reciprocal.is_some() {
            return;
        }
        let (Some(mut from_at), Some(mut to_at)) = (self.at(p, false), self.at(p, true)) else {
            return;
        };
        let from_name = &plan.decl.from.value;
        let to_name = &plan.decl.to.value;
        let from_border = border(frame(arrangement, from_name), way.leave);
        let to_border = border(frame(arrangement, to_name), way.enter);
        let head_need = up_whole(plan.pen.head_leg(2));
        let tail_need = up_whole(plan.pen.tail_leg());
        let outward_dist = |side: Side, b: i64, c: i64| match side {
            Side::N | Side::W => sub(b, c),
            Side::E | Side::S => sub(c, b),
        };
        let move_toward = |side: Side, b: i64, need: i64| match side {
            Side::N | Side::W => sub(b, need),
            Side::E | Side::S => add(b, need),
        };
        // Collect non-ancestor boxes that an elbow leg must stay clear of.
        let mut ignore: BTreeSet<&Name> = BTreeSet::new();
        for start in [from_name, to_name] {
            for anc in std::iter::successors(Some(start), |n| measured.figure.parent_of(n)) {
                ignore.insert(anc);
            }
        }
        let clear = up_whole(add(half(plan.pen.width), 6 * UNIT));
        let obstacles: Vec<Rect> = arrangement
            .boxes
            .iter()
            .filter(|(name, _)| !ignore.contains(name))
            .map(|(_, f)| f.rect)
            .collect();

        // Restrict port room to coordinates that satisfy leg length and clear every obstacle.
        let pick_clear = |current: i64,
                          room: (i64, i64),
                          min_side: Side,
                          min_border: i64,
                          min_need: i64,
                          leg_horizontal: bool,
                          span: (i64, i64)|
         -> Option<i64> {
            let (mut lo, mut hi) = (up_whole(room.0), floor_whole(room.1));
            let limit = move_toward(min_side, min_border, min_need);
            match min_side {
                Side::N | Side::W => hi = hi.min(floor_whole(limit)),
                Side::E | Side::S => lo = lo.max(up_whole(limit)),
            }
            if lo > hi {
                return None;
            }
            let (s0, s1) = (span.0.min(span.1), span.0.max(span.1));
            let mut blocked: Vec<(i64, i64)> = Vec::new();
            for &r in &obstacles {
                let (along0, along1, across0, across1) = if leg_horizontal {
                    (
                        i64::from(r.x0),
                        i64::from(r.x1),
                        i64::from(r.y0),
                        i64::from(r.y1),
                    )
                } else {
                    (
                        i64::from(r.y0),
                        i64::from(r.y1),
                        i64::from(r.x0),
                        i64::from(r.x1),
                    )
                };
                if along1 > sub(s0, clear) && along0 < add(s1, clear) {
                    blocked.push((sub(across0, clear), add(across1, clear)));
                }
            }
            let ok = |c: i64| lo <= c && c <= hi && !blocked.iter().any(|&(a, b)| a < c && c < b);
            if ok(current) {
                return None;
            }
            let mut candidates = vec![lo, hi];
            for &(a, b) in &blocked {
                candidates.push(floor_whole(a));
                candidates.push(up_whole(b));
            }
            candidates
                .into_iter()
                .filter(|&c| ok(c))
                .min_by_key(|&c| sub(c, current).saturating_abs())
        };

        let leave_horiz = matches!(way.leave, Side::E | Side::W);
        // Check `from` port (controls leaving leg's across coord and arriving leg's length).
        if let Some(&Some((side_idx, i))) = self.ends.get(p).and_then(|e| e.first())
            && let Some(ports) = self.ports.get_mut(side_idx)
            && !ports.ports.get(i).is_none_or(|port| port.fixed)
            && let Some(room) = ports.room(i)
            && let Some(target) = pick_clear(
                from_at,
                room,
                way.enter,
                to_border,
                head_need,
                leave_horiz,
                (from_border, to_at),
            )
            && let Some(port) = ports.ports.get_mut(i)
        {
            port.at = target;
            from_at = target;
        }
        // Check `to` port (controls arriving leg's across coord and leaving leg's length).
        if let Some(&Some((side_idx, i))) = self.ends.get(p).and_then(|e| e.get(1))
            && let Some(ports) = self.ports.get_mut(side_idx)
            && !ports.ports.get(i).is_none_or(|port| port.fixed)
            && let Some(room) = ports.room(i)
            && let Some(target) = pick_clear(
                to_at,
                room,
                way.leave,
                from_border,
                tail_need,
                !leave_horiz,
                (from_at, to_border),
            )
            && let Some(port) = ports.ports.get_mut(i)
        {
            port.at = target;
            to_at = target;
        }
        let _ = (outward_dist(way.leave, from_border, to_at), from_at);
    }
}

/// What [`Sides::look`] finds of one end.
type Look = ((i64, i64), i64, usize, (i64, i64));

/// Where a label goes: its leg, and the stretch of that leg it is centred on.
pub(super) type Home = (usize, Option<(i64, i64)>);

pub(super) fn fixed_gap<'a>(
    measured: &Measured<'a>,
    grid: Option<&Name>,
    columns: bool,
    gap: usize,
) -> Option<&'a tympan_model::span::Located<TrackSpec>> {
    let &(_, grid) = measured.grids.iter().find(|(c, _)| *c == grid)?;
    let specs = if columns {
        &grid.column_gaps
    } else {
        &grid.row_gaps
    };
    specs
        .as_ref()?
        .get(gap)
        .filter(|s| matches!(s.value, TrackSpec::Fixed(_)))
}
