//! Edges: which way each one goes, and the segments, bends and arrowhead that draw it.
//!
//! # Ways
//!
//! An edge is routed in the grid of the nearest common container of its ends, between the two
//! boxes of that grid that are or hold them. Which ways there are follows from those two
//! areas alone, tried in this order:
//!
//! 1. **straight**, when they face each other (they share a row or a column);
//! 2. **one elbow**, when they are diagonal: the leg that leaves or enters at the box with more
//!    edges is the vertical one if that box is the source (a fork), the horizontal one
//!    otherwise (a join reads left to right and then down). The elbow that leaves a side free
//!    for another edge's straight line comes first;
//! 3. **a Z through the gap** between two neighbouring columns, then between two neighbouring
//!    rows.
//!
//! A way is taken when its lines meet no box, heading or other edge; the checker's own rules
//! are the test. When two edges are in each other's way, the later one in the file tries its
//! next way first. An edge with no way left is G012 and nothing is drawn.
//!
//! # Room
//!
//! A way says which gaps it needs and how many ports it puts on each side. Both are stated as
//! a [`Demand`], the figure is arranged again, and only then are the coordinates fixed.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroUsize;

use tympan_kernel::{Edge, Item, Rect, Role, Rule, admit, check};
use tympan_model::diag::{Code, Diagnostic, Units};
use tympan_model::drawing::{Dash, Op, OpKind, Stem, bends};
use tympan_model::figure::{Area, EdgeDecl, Lane, Port, PortAt, Side, TrackSpec};
use tympan_model::geom::Insets;
use tympan_model::geom::Point;
use tympan_model::head::{HeadKind, HeadSize};
use tympan_model::id::{ItemRef, Name};
use tympan_model::kit::{ColorRole, EdgeStyle, Rgb8};
use tympan_model::near;
use tympan_model::outline::BoxShape;
use tympan_model::placed::Placed;

use crate::block::{add, even_up, floor_whole, half, rect, sub, to_i32, up_whole};
use crate::channel::{Leg, Run, tracks};
use crate::fork::{self, Fork};
use crate::grid::Demand;
use crate::labels;
use crate::lanes;
use crate::of_file;
use crate::outline;
use crate::overrides;
use crate::place::{Arrangement, Measured, Sides as Border, needed, there, written};
use crate::ports::{
    Bearing, Port as Slot, SidePorts, border, extent, opposite, side_key, sideways,
};
use crate::scene::{self, Out};
use crate::search::Costs;
use crate::settle;

/// The most work spent finding the routes of one figure, in steps: a point of the lattice a
/// route is searched on is one, and every edge placed on every pass is [`PLAN_STEPS`]. A count,
/// not a clock, so the same figure is always answered the same way. About a second.
pub const ROUTING_LIMIT: u64 = 8_000_000;
/// The steps one edge costs on one pass, without a search.
const PLAN_STEPS: u64 = 64;

/// A length of a list, as work.
pub(crate) fn count(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

const UNIT: i64 = 1024;
/// How often the figure is arranged again before the demand is taken as settled.
const ROUNDS: usize = 8;
/// The pairs of sides a route that must go round is tried on.
const DETOURS: usize = 16;
/// The most corners, ends included, of a route that goes round.
const CORNERS: usize = 7;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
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
struct Way {
    shape: Shape,
    leave: Side,
    enter: Side,
}

/// The measures of one edge style, in sub-units.
#[derive(Clone, Copy)]
struct Pen {
    width: i64,
    radius: i64,
    head_length: i64,
    head_width: i64,
    /// The length of the head at `from`; 0 without one.
    tail_length: i64,
    /// The heads of the two ends; the box of a head is the style's, or the default edge's.
    head: Option<HeadKind>,
    tail: Option<HeadKind>,
    size: (i64, i64),
    /// The dash and the gap of a line that is not solid.
    dash: Option<(i32, i32)>,
    /// Between a label and its line, and between a label and the ends of its leg.
    label_gap: i64,
    label_margin: i64,
    /// Least distance between two ports of a side.
    apart: i64,
    /// Between the centre lines of two tracks.
    pitch: i64,
}

impl Pen {
    fn new(style: &EdgeStyle, lane_pitch: i32, decl: &EdgeDecl, fallback: &EdgeStyle) -> Pen {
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
        let apart = up_whole(add(head_width.max(add(width, width)), 4 * UNIT));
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
    fn lead(self) -> i64 {
        up_whole(add(
            self.head_length.max(self.tail_length),
            add(self.radius, self.radius).max(add(self.width, 4 * UNIT)),
        ))
    }

    /// The least length of a leg that carries the arrowhead.
    fn head_leg(self, legs: usize) -> i64 {
        let turn = if legs > 1 { self.radius } else { 0 };
        add(self.head_length, add(turn, self.width))
    }

    /// The least length of the leg at `from`: with a head there, as for the other end.
    fn tail_leg(self) -> i64 {
        if self.tail_length > 0 {
            add(self.tail_length, add(self.radius, self.width))
        } else {
            add(self.radius, self.width)
        }
    }
}

/// One edge while it is being routed.
struct Plan<'a> {
    /// Routed without the preferences of [`place`]'s first attempt.
    plain: bool,
    /// A straight line may leave from as near a corner as a port may be: asked for only where
    /// keeping further off leaves a figure the checker refuses.
    hugs: bool,
    /// Whether an upright label gets no more room than keeps it clear.
    tight: bool,
    /// Where a route through waypoints meets its two boxes.
    met: Option<(overrides::Met, overrides::Met)>,
    number: usize,
    decl: &'a EdgeDecl,
    /// The line this one leaves or arrives as.
    trunk: Option<Trunk>,
    grid: Option<&'a Name>,
    /// The boxes of that grid that are or hold the two ends.
    outer: (&'a Area, &'a Area),
    pen: Pen,
    color: ColorRole,
    /// For an end that names a row, `from` first: how far below the top of the box its middle is.
    /// The end stands there and never moves.
    rows: [Option<i64>; 2],
    ways: Vec<Way>,
    chosen: usize,
}

/// What lines have in common that may run as one.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Trunk {
    /// The trunk that the figure names.
    Named(Name),
    /// A fork: the box it leaves, and the row if it leaves one.
    Fork(Name, Option<String>),
    /// A join: the box it arrives at.
    Join(Name),
    /// Lines that arrive at one row.
    Row(Arrival),
}

/// What lines that arrive at one row must have in common to do so as one: all that is drawn of
/// their last stretch.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Arrival {
    to: Name,
    row: String,
    style: Option<Name>,
    /// The head's name, if the figure names a head or none.
    head: Option<Option<&'static str>>,
}

impl Plan<'_> {
    fn way(&self) -> Option<Way> {
        self.ways.get(self.chosen).copied()
    }

    /// Where on `rect`, the frame of the box at one end, the row is that the end names.
    fn row_on(&self, target: bool, rect: Rect) -> Option<i64> {
        let row = if target { self.rows[1] } else { self.rows[0] };
        row.map(|row| add(i64::from(rect.y0), row))
    }

    /// Whether an end names a row.
    fn at_rows(&self) -> bool {
        self.rows.iter().any(Option::is_some)
    }

    /// Whether the line goes back to the side it comes from, as a C.
    fn returns(&self) -> bool {
        self.way()
            .is_some_and(|w| w.leave == w.enter && matches!(w.shape, Shape::Channel(_)))
    }

    /// The gap between the two boxes, when they are neighbours: by rows or columns, and which.
    fn boundaries(&self) -> impl Iterator<Item = (bool, usize)> {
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

/// Where a grid's two boxes lie from one another: the sides of the first that face the second.
fn facing(a: &Area, b: &Area) -> (Option<Side>, Option<Side>) {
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

/// Every way there is between two areas, the preferred first. `fork` says the source has more
/// edges than the target; `claimed` counts, for an elbow leaving and entering on two sides,
/// how many of those sides a straight line of another edge wants.
fn ways(a: &Area, b: &Area, fork: bool, claimed: &dyn Fn(Side, Side) -> usize) -> Vec<Way> {
    let (across, down) = facing(a, b);
    let mut found = Vec::new();
    let way = |shape, leave, enter| Way {
        shape,
        leave,
        enter,
    };
    match (across, down) {
        (Some(side), None) | (None, Some(side)) => {
            found.push(way(Shape::Straight, side, opposite(side)));
        }
        (Some(x), Some(y)) => {
            let vertical_first = way(Shape::Elbow, y, opposite(x));
            let sideways_first = way(Shape::Elbow, x, opposite(y));
            let mut elbows = if fork {
                [vertical_first, sideways_first]
            } else {
                [sideways_first, vertical_first]
            };
            elbows.sort_by_key(|w| claimed(w.leave, w.enter));
            found.extend(elbows);
        }
        (None, None) => {}
    }
    if let Some(side) = across {
        let (left, right) = if side == Side::E { (a, b) } else { (b, a) };
        if left.column.saturating_add(left.columns) == right.column
            && let Some(gap) = right.column.checked_sub(1)
        {
            found.push(way(Shape::Channel(gap), side, opposite(side)));
        }
    }
    if let Some(side) = down {
        let (upper, lower) = if side == Side::S { (a, b) } else { (b, a) };
        if upper.row.saturating_add(upper.rows) == lower.row
            && let Some(gap) = lower.row.checked_sub(1)
        {
            found.push(way(Shape::Channel(gap), side, opposite(side)));
        }
    }
    found
}

/// The ways of a line with an end at a row, between boxes above one another or in one box: a C on
/// the side towards the edge of the grid where their column is the first or the last, else on
/// the side whose gap `lines` counts fewer in, the right on a tie; then on the other.
fn row_ways(
    measured: &Measured<'_>,
    grid: Option<&Name>,
    (a, b): (&Area, &Area),
    lines: &dyn Fn(usize) -> usize,
) -> Vec<Way> {
    let way = |lane: Lane, side: Side| {
        let shape = match near_lane(measured, grid, [a, b], lane) {
            Some(Lane::Column(n)) => Shape::Channel(n.get().saturating_sub(1)),
            _ => Shape::Lane(lane),
        };
        Way {
            shape,
            leave: side,
            enter: side,
        }
    };
    let (left, right) = (way(Lane::Left, Side::W), way(Lane::Right, Side::E));
    // Nothing runs in a margin but such lines.
    let busy = |way: Way| {
        let Shape::Channel(gap) = way.shape else {
            return None;
        };
        Some(lines(gap))
    };
    if busy(left) < busy(right) {
        vec![left, right]
    } else {
        vec![right, left]
    }
}

/// A box's grid and its area there.
pub(crate) fn own_area<'a>(
    measured: &Measured<'a>,
    name: &'a Name,
) -> Option<(Option<&'a Name>, &'a Area)> {
    let grid = measured.figure.parent_of(name);
    let &(_, areas) = measured.grids.iter().find(|(c, _)| *c == grid)?;
    let area = areas.areas.value.areas().iter().find(|a| &a.name == name)?;
    Some((grid, area))
}

/// Whether the grid has the inner gap a lane names; outer lanes are always there.
fn has_gap(measured: &Measured<'_>, grid: Option<&Name>, lane: Lane) -> bool {
    let Some(&(_, grid)) = measured.grids.iter().find(|(c, _)| *c == grid) else {
        return false;
    };
    let areas = grid.areas.value.areas();
    let count = |ends: &dyn Fn(&Area) -> usize| areas.iter().map(ends).max().unwrap_or(0);
    match lane {
        Lane::Row(n) => n.get() < count(&|a| a.row.saturating_add(a.rows)),
        Lane::Column(n) => n.get() < count(&|a| a.column.saturating_add(a.columns)),
        Lane::Above | Lane::Below | Lane::Left | Lane::Right => true,
    }
}

/// Whether an area of the grid reaches into the rectangle from one area's middle to the
/// other's: something a straight line between the two would meet.
fn stands_between(measured: &Measured<'_>, grid: Option<&Name>, [a, b]: [&Area; 2]) -> bool {
    let Some(&(_, grid)) = measured.grids.iter().find(|(c, _)| *c == grid) else {
        return false;
    };
    let ends = |a: &Area| {
        (
            (a.column, a.column.saturating_add(a.columns)),
            (a.row, a.row.saturating_add(a.rows)),
        )
    };
    let (one, other) = (ends(a), ends(b));
    let over = |p: (usize, usize), q: (usize, usize)| p.0 < q.1 && q.0 < p.1;
    let hull = |p: (usize, usize), q: (usize, usize)| (p.0.min(q.0), p.1.max(q.1));
    let (columns, rows) = (hull(one.0, other.0), hull(one.1, other.1));
    grid.areas.value.areas().iter().any(|area| {
        let here = ends(area);
        here != one && here != other && over(here.0, columns) && over(here.1, rows)
    })
}

/// The inner gap that serves an outer lane: the nearest one beyond the two ends and the boxes
/// the line passes between them, on the side the lane names, that no box reaches across.
/// `None` when only the outer lane does.
fn near_lane(
    measured: &Measured<'_>,
    grid: Option<&Name>,
    ends: [&Area; 2],
    lane: Lane,
) -> Option<Lane> {
    let &(_, grid) = measured.grids.iter().find(|(c, _)| *c == grid)?;
    let level = match lane {
        Lane::Above | Lane::Below => true,
        Lane::Left | Lane::Right => false,
        Lane::Row(_) | Lane::Column(_) => return None,
    };
    let forward = matches!(lane, Lane::Below | Lane::Right);
    // An area as where it starts and ends along the lane, and across it, the far side up.
    let areas = grid.areas.value.areas();
    let count = |a: &Area| {
        if level {
            a.row.saturating_add(a.rows)
        } else {
            a.column.saturating_add(a.columns)
        }
    };
    let total = areas.iter().map(count).max()?;
    let spans = |a: &Area| {
        let across = (a.column, a.column.saturating_add(a.columns));
        let down = (a.row, a.row.saturating_add(a.rows));
        let (along, (start, end)) = if level {
            (across, down)
        } else {
            (down, across)
        };
        if forward {
            (along, (start, end))
        } else {
            (
                along,
                (total.saturating_sub(end), total.saturating_sub(start)),
            )
        }
    };
    let [(one, first), (other, second)] = ends.map(spans);
    let span = (one.0.min(other.0), one.1.max(other.1));
    let between = (one.1.min(other.1), one.0.max(other.0));
    let nearest = first.0.min(second.0);
    let mut gap = first.1.max(second.1);
    loop {
        let beyond = areas
            .iter()
            .map(spans)
            .filter(|&((lo, hi), (start, end))| {
                let passed = lo < between.1 && hi > between.0 && start < gap && end > nearest;
                let across = lo < span.1 && hi > span.0 && start < gap;
                (passed || across) && end > gap
            })
            .map(|(_, (_, end))| end)
            .max();
        match beyond {
            Some(end) => gap = end,
            None => break,
        }
    }
    if gap >= total {
        return None;
    }
    let after = NonZeroUsize::new(if forward {
        gap
    } else {
        total.saturating_sub(gap)
    })?;
    Some(if level {
        Lane::Row(after)
    } else {
        Lane::Column(after)
    })
}

/// A self-loop on the corner its lane names, the top right one without.
fn loop_way(lane: Option<Lane>) -> Way {
    let (leave, enter) = match lane {
        Some(Lane::Below) => (Side::S, Side::E),
        Some(Lane::Left) => (Side::N, Side::W),
        _ => (Side::N, Side::E),
    };
    Way {
        shape: Shape::Loop,
        leave,
        enter,
    }
}

/// Corners of boxes that a loop holds.
type Corners<'a> = BTreeSet<(&'a Name, (u8, u8))>;

/// A corner of a box, as something to keep a set of.
fn corner_key(way: Way) -> (u8, u8) {
    (side_key(way.leave), side_key(way.enter))
}

/// The two corners a self-loop into a lane may take, the usual one first.
fn lane_corners(lane: Lane) -> [Way; 2] {
    let other = |(leave, enter)| Way {
        shape: Shape::Loop,
        leave,
        enter,
    };
    let usual = loop_way(Some(lane));
    let second = match lane {
        Lane::Below => (Side::S, Side::W),
        Lane::Left => (Side::S, Side::W),
        Lane::Right => (Side::S, Side::E),
        Lane::Above | Lane::Row(_) | Lane::Column(_) => (Side::N, Side::W),
    };
    [usual, other(second)]
}

/// The corners of the self-loops with a lane, by edge, and the corners they hold, by box. They
/// are dealt before the free loops take theirs, each the first of its two that is left.
fn loop_corners<'a>(measured: &Measured<'a>) -> (BTreeMap<usize, Way>, Corners<'a>) {
    let (mut ways, mut taken) = (BTreeMap::new(), BTreeSet::new());
    for (number, edge) in measured.figure.edges.iter().enumerate() {
        let Some(lane) = edge
            .lane
            .as_ref()
            .filter(|_| edge.from.value == edge.to.value)
        else {
            continue;
        };
        let fits = |port: &Option<tympan_model::span::Located<Port>>, side: Side| {
            port.as_ref().is_none_or(|p| p.value.side == side)
        };
        let name = &edge.from.value;
        let [usual, second] = lane_corners(lane.value);
        let asked = |w: &Way| {
            fits(&edge.from_port, w.leave)
                && fits(&edge.to_port, w.enter)
                && outline::spread(measured, name, w.leave)
                && outline::spread(measured, name, w.enter)
        };
        let way = [usual, second]
            .into_iter()
            .filter(asked)
            .min_by_key(|w| taken.contains(&(name, corner_key(*w))));
        if let Some(way) = way {
            taken.insert((name, corner_key(way)));
            ways.insert(number, way);
        }
    }
    (ways, taken)
}

/// The corners for a self-loop whose lane names none, the preferred first: of those its ports
/// allow, those no other loop of the box holds, then those on whose two sides the fewest
/// straight lines end, from the top right.
fn free_corners(
    claimed: impl Fn(Side, Side) -> usize,
    held: impl Fn(Side, Side) -> bool,
    asked: impl Fn(&Way) -> bool,
) -> Vec<Way> {
    let corners = [
        (Side::N, Side::E),
        (Side::N, Side::W),
        (Side::S, Side::E),
        (Side::S, Side::W),
    ];
    let mut found: Vec<Way> = corners
        .into_iter()
        .map(|(leave, enter)| Way {
            shape: Shape::Loop,
            leave,
            enter,
        })
        .filter(asked)
        .collect();
    found.sort_by_key(|w| (held(w.leave, w.enter), claimed(w.leave, w.enter)));
    found
}

const SIDES: [Side; 4] = [Side::N, Side::E, Side::S, Side::W];

/// The ways into a lane: each end on the side that faces it, or else beside, to come at the
/// lane through the gap next to the box.
fn lane_ways(a: &Area, b: &Area, lane: Lane) -> Vec<Way> {
    let choices = |here: &Area, there: &Area| {
        let toward = |before: bool, low: Side, high: Side| if before { high } else { low };
        let first = match lane {
            Lane::Above => Side::N,
            Lane::Below => Side::S,
            Lane::Left => Side::W,
            Lane::Right => Side::E,
            Lane::Row(n) => toward(here.row < n.get(), Side::N, Side::S),
            Lane::Column(n) => toward(here.column < n.get(), Side::W, Side::E),
        };
        let second = if lanes::level(lane) {
            toward(here.column < there.column, Side::W, Side::E)
        } else {
            toward(here.row < there.row, Side::N, Side::S)
        };
        [first, second, opposite(second)]
    };
    let (from, to) = (choices(a, b), choices(b, a));
    let mut ranked = Vec::new();
    for (i, &leave) in from.iter().enumerate() {
        for (j, &enter) in to.iter().enumerate() {
            ranked.push((
                i.saturating_add(j),
                Way {
                    shape: Shape::Lane(lane),
                    leave,
                    enter,
                },
            ));
        }
    }
    ranked.sort_by_key(|r| r.0);
    ranked.into_iter().map(|r| r.1).collect()
}

/// The ways left when no simple shape serves, the sides that face the other end first.
fn detour_ways(a: &Area, b: &Area) -> Vec<Way> {
    let rank = |here: &Area, there: &Area, side: Side| {
        let (across, down) = facing(here, there);
        if across == Some(side) || down == Some(side) {
            0_usize
        } else if across == Some(opposite(side)) || down == Some(opposite(side)) {
            2
        } else {
            1
        }
    };
    // Past what stands between two boxes in line, the fewest bends are out of one side of
    // both and back.
    let (across, down) = facing(a, b);
    let in_line = across.is_none() || down.is_none();
    let beside = |side: Side| {
        across
            .or(down)
            .is_some_and(|f| sideways(f) != sideways(side))
    };
    let mut ranked = Vec::new();
    for leave in SIDES {
        for enter in SIDES {
            let order = if in_line && leave == enter && beside(leave) {
                0
            } else {
                rank(a, b, leave)
                    .saturating_add(rank(b, a, enter))
                    .saturating_add(1)
            };
            ranked.push((
                order,
                Way {
                    shape: Shape::Detour,
                    leave,
                    enter,
                },
            ));
        }
    }
    ranked.sort_by_key(|r| r.0);
    ranked.into_iter().take(DETOURS).map(|r| r.1).collect()
}

/// The box and everything that holds it, inside out.
fn chain<'a>(measured: &Measured<'a>, name: &'a Name) -> Vec<&'a Name> {
    std::iter::successors(Some(name), |n| measured.figure.parent_of(n)).collect()
}

/// The grid an edge is routed in and the two boxes of it that are or hold its ends; `None`
/// when one end holds the other or they are one box.
fn common<'a>(
    measured: &Measured<'a>,
    decl: &'a EdgeDecl,
) -> Option<(Option<&'a Name>, &'a Area, &'a Area)> {
    let (from, to) = (&decl.from.value, &decl.to.value);
    let (a, b) = (chain(measured, from), chain(measured, to));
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

fn diagnostic(
    measured: &Measured<'_>,
    number: usize,
    decl: &EdgeDecl,
    code: Code,
    message: String,
) -> Diagnostic {
    let mut diagnostic = Diagnostic::new(code, message);
    diagnostic.subjects.push(measured.figure.subject(
        Some(&ItemRef::Edge(number)),
        &measured.figure.edge_path(number),
        decl.span,
    ));
    diagnostic
}

/// The lanes that would take an edge between these areas.
fn names(outer: (&Area, &Area)) -> &'static str {
    match facing(outer.0, outer.1) {
        (Some(_), None) => "lane = \"above\" or \"below\"",
        (None, Some(_)) => "lane = \"left\" or \"right\"",
        _ => "a lane (\"above\", \"below\", \"left\" or \"right\")",
    }
}

/// An end as the source writes it: `loan`, or `loan.due` for a row.
fn end_name(decl: &EdgeDecl, target: bool) -> String {
    let name = if target { &decl.to } else { &decl.from };
    decl.row(target).map_or_else(
        || name.value.to_string(),
        |row| format!("{}.{row}", name.value),
    )
}

/// No way for a line that a row states: it has no key that could name another.
fn no_way_by_row(measured: &Measured<'_>, plan: &Plan<'_>) -> Diagnostic {
    let message = format!(
        "No route from '{}' to '{}': every way out of the sides of the two rows meets a box, a \
         heading or another edge. Arrange the areas so that the two boxes are neighbours, or \
         take the `->` off the row and write an [[edge]], which can have a lane.",
        end_name(plan.decl, false),
        end_name(plan.decl, true),
    );
    diagnostic(measured, plan.number, plan.decl, Code::G012, message)
}

fn no_route(measured: &Measured<'_>, plan: &Plan<'_>, blocked: bool) -> Diagnostic {
    if plan.decl.by_row {
        return no_way_by_row(measured, plan);
    }
    let (from, to) = (end_name(plan.decl, false), end_name(plan.decl, true));
    let ports = plan.decl.from_port.is_some() || plan.decl.to_port.is_some();
    if let Some(lane) = &plan.decl.lane {
        let why = if ports {
            "Remove from_port and to_port, or name another lane"
        } else {
            "Name another lane, or arrange the areas so that the way to this one is clear"
        };
        return diagnostic(
            measured,
            plan.number,
            plan.decl,
            Code::G012,
            format!(
                "No route from '{from}' to '{to}' by {}: every way into it meets a box, a heading \
                 or another edge. {why}{}.",
                lane.path,
                overrides::set_on(measured.figure, plan.decl)
            ),
        );
    }
    if from == to && ports {
        let message = format!(
            "No self-loop on '{from}' with these ports: it leaves from n or s and returns to e \
             or w{}.",
            overrides::set_on(measured.figure, plan.decl)
        );
        return diagnostic(measured, plan.number, plan.decl, Code::G012, message);
    }
    let why = if blocked {
        "every way through the gaps meets a box, a heading or another edge"
    } else if ports {
        "no way through the gaps leaves and arrives on the sides its ports name"
    } else {
        "they are neither in line nor in neighbouring columns or rows"
    };
    let instead = if ports {
        "Remove from_port and to_port, or give it"
    } else {
        "Arrange the areas so that they are neighbours, or give it"
    };
    diagnostic(
        measured,
        plan.number,
        plan.decl,
        Code::G012,
        format!(
            "No route from '{from}' to '{to}' without a lane: {why}. {instead} {}{}.",
            names(plan.outer),
            overrides::set_on(measured.figure, plan.decl)
        ),
    )
}

/// The colour of an edge: the one it names, else that of the box it enters; `None` when it
/// names one the kit does not have.
fn edge_color(measured: &Measured<'_>, decl: &EdgeDecl) -> Option<ColorRole> {
    let kit = measured.kit;
    match &decl.color {
        Some(name) => kit.colors.get(&name.value).copied(),
        // A container's quiet style colour is for its border, so only one the figure names
        // counts.
        None => Some(measured.boxes.get(&decl.to.value).map_or(kit.neutral, |b| {
            let own = b.decl.color.is_some() || (b.decl.container.is_none() && b.coloured);
            if own { b.color } else { kit.neutral }
        })),
    }
}

/// The kit roles and the ways of every edge.
fn plans<'a>(
    measured: &Measured<'a>,
    plain: bool,
    forks: &[Fork],
    apart: &BTreeSet<usize>,
) -> Result<Vec<Plan<'a>>, Vec<Diagnostic>> {
    let kit = measured.kit;
    let edges = &measured.figure.edges;
    let mut degree: BTreeMap<&Name, usize> = BTreeMap::new();
    for edge in edges {
        for end in [&edge.from.value, &edge.to.value] {
            let n = degree.entry(end).or_insert(0);
            *n = n.saturating_add(1);
        }
    }
    // The sides of every box that face the other end of one of its edges head on.
    let mut straight: BTreeSet<(&Name, u8)> = BTreeSet::new();
    for edge in edges.iter().filter(|e| e.via.is_none()) {
        if let Some((_, a, b)) = common(measured, edge)
            && let (Some(side), None) | (None, Some(side)) = facing(a, b)
        {
            straight.insert((&edge.from.value, side_key(side)));
            straight.insert((&edge.to.value, side_key(opposite(side))));
        }
    }
    // How many edges run through or into a gap between columns of a grid.
    let lines = |grid: Option<&Name>, gap: usize| {
        let over = |edge: &&EdgeDecl| {
            common(measured, edge).is_some_and(|(g, a, b)| {
                let reach = |x: &Area| (x.column, x.column.saturating_add(x.columns));
                let (a, b) = (reach(a), reach(b));
                g == grid && a.0.min(b.0) <= gap && gap.saturating_add(1) < a.1.max(b.1)
            })
        };
        edges.iter().filter(over).count()
    };
    // The lines that arrive at each row alike: more than one run as one at that end. Labelled
    // lines of different colours are different things, and then none of them does.
    let to_row = |number: usize, edge: &EdgeDecl| {
        let told = edge.from_port.is_some()
            || edge.to_port.is_some()
            || edge.lane.is_some()
            || edge.via.is_some()
            || edge.trunk.is_some()
            || forks.iter().any(|f| f.edges.contains(&number));
        let row = edge.row(true).filter(|_| !told)?;
        Some(Arrival {
            to: edge.to.value.clone(),
            row: row.to_owned(),
            style: edge.style.as_ref().map(|s| s.value.clone()),
            head: (edge.to_head.as_ref()).map(|h| h.value.map(HeadKind::name)),
        })
    };
    let mut arriving: BTreeMap<Arrival, Vec<&EdgeDecl>> = BTreeMap::new();
    for (number, edge) in edges.iter().enumerate() {
        if let Some(arrival) = to_row(number, edge) {
            arriving.entry(arrival).or_default().push(edge);
        }
    }
    arriving.retain(|_, lines| {
        let line = |edge: &EdgeDecl| edge_color(measured, edge).map(|c| c.line);
        let labelled = lines.iter().any(|edge| edge.label.is_some());
        let first = lines.first().map(|edge| line(edge));
        lines.len() > 1 && (!labelled || lines.iter().all(|edge| Some(line(edge)) == first))
    });
    let (lane_loops, mut taken) = loop_corners(measured);
    let mut found = Vec::new();
    let mut plans = Vec::new();
    for (number, decl) in edges.iter().enumerate() {
        let (from, to) = (&decl.from.value, &decl.to.value);
        let mut unknown = |kind: &str, name: &Name, ending: String, path: &str, span| {
            let mut d = Diagnostic::new(
                Code::K003,
                format!("The kit '{}' has no {kind} '{name}'{ending}", kit.name),
            );
            let item = ItemRef::Edge(number);
            d.subjects
                .push(measured.figure.subject(Some(&item), path, span));
            found.push(d);
        };
        let style = match &decl.style {
            Some(name) => kit.edge_style(name.value.as_str()).or_else(|| {
                let ending = near::ending(name.value.as_str(), kit.edge_style_names());
                unknown("edge style", &name.value, ending, &name.path, name.span);
                None
            }),
            None => Some(&kit.edge),
        };
        let color = edge_color(measured, decl);
        if color.is_none()
            && let Some(name) = &decl.color
        {
            let ending = kit.color_ending(name.value.as_str());
            unknown("colour", &name.value, ending, &name.path, name.span);
        }
        let (Some(style), Some(color)) = (style, color) else {
            continue;
        };
        let lane = decl.lane.as_ref().map(|l| l.value);
        let ends = if from == to {
            own_area(measured, from).map(|(grid, area)| (grid, area, area))
        } else {
            common(measured, decl)
        };
        let Some((grid, a, b)) = ends else {
            let message = format!(
                "No route from '{from}' to '{to}': one holds the other. Join '{to}' to a box \
                 beside '{from}' instead."
            );
            found.push(diagnostic(measured, number, decl, Code::G012, message));
            continue;
        };
        if let Some(l) = &decl.lane
            && !has_gap(measured, grid, l.value)
        {
            let mut d = Diagnostic::new(
                Code::S013,
                format!(
                    "{} names a gap the grid that holds '{from}' and '{to}' does not have.",
                    l.path
                ),
            );
            let item = ItemRef::Edge(number);
            d.subjects
                .push(measured.figure.subject(Some(&item), &l.path, l.span));
            found.push(d);
            continue;
        }
        let fork = degree.get(from) > degree.get(to);
        let fits = |port: &Option<tympan_model::span::Located<Port>>, side: Side| {
            port.as_ref().is_none_or(|p| p.value.side == side)
        };
        let claimed = |leave: Side, enter: Side| {
            usize::from(straight.contains(&(from, side_key(leave))))
                .saturating_add(usize::from(straight.contains(&(to, side_key(enter)))))
        };
        if let (Some(via), Some(l)) = (&decl.via, &decl.lane) {
            let message = format!(
                "{} has no effect: {} already says where the edge runs. Remove one.",
                l.path, via.path
            );
            let at = (l.path.as_str(), l.span);
            found.push(overrides::on_edge(
                measured.figure,
                number,
                Code::S013,
                at,
                message,
            ));
            continue;
        }
        // A row takes a line at its left and its right side.
        let rows = [false, true].map(|target| {
            let end = if target { to } else { from };
            measured.row_of(end, decl.row(target)?)
        });
        let at_rows = rows.iter().any(Option::is_some);
        let level = |row: Option<i64>, side: Side| row.is_none() || sideways(side);
        let asked = |w: &Way| {
            fits(&decl.from_port, w.leave)
                && fits(&decl.to_port, w.enter)
                && level(rows[0], w.leave)
                && level(rows[1], w.enter)
        };
        let fork_of = forks.iter().find(|f| f.edges.contains(&number));
        let ways: Vec<Way> = if decl.via.is_some() {
            // The sides follow from where the boxes are; see `steer`.
            vec![Way {
                shape: Shape::Via,
                leave: Side::N,
                enter: Side::N,
            }]
        } else if at_rows && (from == to || lane.is_none() && facing(a, b).0.is_none()) {
            let mut ways = row_ways(measured, grid, (a, b), &|gap| lines(grid, gap));
            match lane {
                Some(Lane::Left) => ways.retain(|w| w.leave == Side::W),
                Some(Lane::Right) => ways.retain(|w| w.leave == Side::E),
                Some(_) => ways.clear(),
                None => ways.extend(detour_ways(a, b)),
            }
            ways.into_iter().filter(asked).collect()
        } else if from == to {
            match lane {
                Some(_) => lane_loops.get(&number).copied().into_iter().collect(),
                None => {
                    let held =
                        |leave, enter| taken.contains(&(from, (side_key(leave), side_key(enter))));
                    let found = free_corners(claimed, held, asked);
                    // The next loop of this box takes another.
                    if let Some(&way) = found.first() {
                        taken.insert((from, corner_key(way)));
                    }
                    found
                }
            }
        } else if let Some(lane) = lane {
            near_lane(measured, grid, [a, b], lane)
                .filter(|_| !plain)
                .into_iter()
                .chain([lane])
                .flat_map(|lane| lane_ways(a, b, lane))
                .filter(asked)
                .collect()
        } else {
            let mut ways = ways(a, b, fork, &claimed);
            // Two boxes in line with something between them: round it as a lane would, below
            // or to the right first, with room made for the line and its label.
            let round: &[Lane] = match facing(a, b) {
                _ if plain || !stands_between(measured, grid, [a, b]) => &[],
                (Some(_), None) => &[Lane::Below, Lane::Above],
                (None, Some(_)) => &[Lane::Right, Lane::Left],
                _ => &[],
            };
            for &side in round {
                let lanes = near_lane(measured, grid, [a, b], side)
                    .into_iter()
                    .chain([side]);
                // The first of a lane's ways, or for a row the first that a row allows.
                ways.extend(lanes.filter_map(|lane| {
                    lane_ways(a, b, lane)
                        .into_iter()
                        .find(|w| !at_rows || asked(w))
                }));
            }
            ways.extend(detour_ways(a, b));
            // A trunk leaves one side as one line, so it turns in the gap, not at a corner.
            if decl.trunk.is_some() {
                ways.sort_by_key(|w| w.shape == Shape::Elbow);
            }
            ways.into_iter().filter(asked).collect()
        };
        // Only the sides where the outlines take a line; a loop, whose ends stand by a
        // corner, only those that take one anywhere along them.
        let mut ways = ways;
        // A branch of a fork runs on from the stem, straight or by one turn in the gap.
        if let Some(fork) = fork_of {
            ways.retain(|w| {
                matches!(w.shape, Shape::Straight | Shape::Channel(_))
                    && (w.leave, w.enter) == fork.sides()
            });
        }
        let routed = !ways.is_empty();
        let tried: Vec<(Side, Side)> = ways.iter().map(|w| (w.leave, w.enter)).collect();
        ways.retain(|w| {
            if decl.via.is_some() {
                true
            } else if from == to && !at_rows {
                outline::spread(measured, from, w.leave) && outline::spread(measured, from, w.enter)
            } else {
                outline::open(measured, from, w.leave) && outline::open(measured, to, w.enter)
            }
        });
        let shut = routed && ways.is_empty();
        let plan = Plan {
            plain,
            hugs: false,
            tight: false,
            met: None,
            number,
            decl,
            trunk: match (&decl.trunk, fork_of) {
                _ if apart.contains(&number) => None,
                (Some(t), _) => Some(Trunk::Named(t.value.clone())),
                (None, Some(fork)) if fork.joins => Some(Trunk::Join(fork.at.clone())),
                (None, Some(fork)) => Some(Trunk::Fork(fork.at.clone(), fork.row.clone())),
                (None, None) => to_row(number, decl)
                    .filter(|arrival| arriving.contains_key(arrival))
                    .map(Trunk::Row),
            },
            grid,
            outer: (a, b),
            pen: Pen::new(style, kit.spacing.lane_pitch, decl, &kit.edge),
            color,
            rows,
            ways,
            chosen: 0,
        };
        if shut {
            let why = shut_sides(measured, from, to, &tried);
            found.push(no_place(measured, &plan, &why));
        } else if plan.ways.is_empty() {
            found.push(no_route(measured, &plan, false));
        }
        plans.push(plan);
    }
    if found.is_empty() {
        Ok(plans)
    } else {
        Err(found)
    }
}

/// A gap of a grid: by the grid's container, columns or rows, and the gap's index.
type Gap<'a> = (Option<&'a Name>, bool, usize);

/// The routes of one arrangement.
struct Geometry {
    /// The corners of each plan's route, ends on the borders; `None` for one that has no
    /// route here.
    points: Vec<Option<Vec<(i64, i64)>>>,
    /// For each plan with a label: the leg with room for it, and the stretch it has there.
    homes: BTreeMap<usize, Home>,
    /// What the arrangement must have for them.
    need: Demand,
    /// Fixed gaps smaller than what turns in them: grid, columns or rows, gap, size, least.
    misfits: Vec<(Option<Name>, bool, usize, i64, i64)>,
}

/// One end of one plan's route on a side.
#[derive(Clone, Copy)]
struct End {
    bearing: Bearing,
    plan: usize,
    target: bool,
}

fn frame(arrangement: &Arrangement, name: &Name) -> Rect {
    arrangement
        .boxes
        .get(name)
        .map_or_else(|| rect(0, 0, 0, 0), |f| f.rect)
}

/// The ports of every side that has any, and for each plan the side and place in it of each
/// end.
struct Sides {
    /// For each plan, how many ports its two sides have.
    counts: Vec<[usize; 2]>,
    ports: Vec<SidePorts>,
    ends: Vec<[Option<(usize, usize)>; 2]>,
}

impl Sides {
    fn at(&self, plan: usize, target: bool) -> Option<i64> {
        let (side, i) = (*self.ends.get(plan)?.get(usize::from(target))?)?;
        Some(self.ports.get(side)?.ports.get(i)?.at)
    }

    /// Whether an end is already held where it is.
    fn fixed(&self, plan: usize, target: bool) -> bool {
        self.ends
            .get(plan)
            .and_then(|e| *e.get(usize::from(target))?)
            .and_then(|(side, i)| self.ports.get(side)?.ports.get(i))
            .is_some_and(|port| port.fixed)
    }

    /// Puts one end at `at`, for good.
    fn set(&mut self, plan: usize, target: bool, at: i64) {
        let found = self.ends.get(plan).and_then(|e| e.get(usize::from(target)));
        if let Some(&Some((side, i))) = found
            && let Some(port) = self.ports.get_mut(side).and_then(|s| s.ports.get_mut(i))
        {
            port.at = at;
            port.fixed = true;
        }
    }

    /// Moves one port to `step` from `from`, on either hand, where its side has room.
    fn shift(&mut self, plan: usize, target: bool, from: i64, step: i64) -> bool {
        self.shift_within(plan, target, from, step, None)
    }

    /// The same, with its neighbours let as near as `apart`.
    fn shift_within(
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
            // Not so near a corner that the line seems to leave from it.
            let (low, high) = ports.room(i)?;
            let (from, to) = ports.clear();
            (low.max(from), high.min(to))
        };
        Some((room, port.at, ports.ports.len(), ports.side))
    }

    /// Puts straight lines that run on through a box at one height (or at one x), where the
    /// sides of all their boxes allow it: each alone would take the middle of its own shorter
    /// side, and the two would meet the box between them a few units apart, which reads as a
    /// mistake. The height is the middle of the row: the one that most ends have at the middle
    /// of what their box's outline offers, and of equals that of the shortest, so that a tall
    /// box beside the row does not pull the lines off it.
    fn level(&mut self, chain: &BTreeSet<usize>, plans: &[Plan<'_>]) {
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
    fn align(&mut self, plan: usize, hugs: bool) -> bool {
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
}

/// What [`Sides::look`] finds of one end.
type Look = ((i64, i64), i64, usize, (i64, i64));

/// The straight lines that run on through a box: each set has two or more, and every two
/// neighbours in it are the only lines on two opposite sides of one box.
fn runs_through(plans: &[Plan<'_>], sides: &Sides) -> Vec<BTreeSet<usize>> {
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

/// Where a label goes: its leg, and the stretch of that leg it is centred on.
type Home = (usize, Option<(i64, i64)>);

/// A plan, the clear stretch of its leg, and its label's width.
type Stretch = (usize, i64, i64, i64);

/// Which end of a route its label is by: `None` for a straight line, which has one leg for
/// both. An elbow's label is on its level leg. A Z's is at the end whose box has fewer ports,
/// so that the labels of a fork or a join stand where the lines are apart.
fn label_end(way: Way, [from, to]: [usize; 2]) -> Option<bool> {
    match way.shape {
        Shape::Straight => None,
        Shape::Lane(_) | Shape::Loop | Shape::Detour | Shape::Via => Some(from > to),
        Shape::Elbow => Some(!sideways(way.leave)),
        Shape::Channel(_) => Some(from > to),
    }
}

/// The gap just after the first of a plan's two boxes, by columns or by rows.
fn gap_between(plan: &Plan<'_>, columns: bool) -> Option<usize> {
    let (a, b) = plan.outer;
    let span = |x: &Area| {
        if columns {
            (x.column, x.column.saturating_add(x.columns))
        } else {
            (x.row, x.row.saturating_add(x.rows))
        }
    };
    let (a, b) = (span(a), span(b));
    if a.1 <= b.0 {
        a.1.checked_sub(1)
    } else if b.1 <= a.0 {
        b.1.checked_sub(1)
    } else {
        None
    }
}

/// The length a label needs of the leg it is beside.
fn label_need(pen: Pen, text: &labels::Text, level: bool, head: bool) -> i64 {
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
fn air(measured: &Measured<'_>, plan: &Plan<'_>, gap: usize) -> i64 {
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
fn align_homes<'a>(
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
fn stretches(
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
fn gap_size(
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

fn sides(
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
                // Each end at the corner the loop is on.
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
        ends.sort_by(|a, b| a.bearing.order(b.bearing).then(a.plan.cmp(&b.plan)));
        let b = measured.boxes.get(name);
        let inset =
            up_whole(b.map_or(0, |b| i64::from(b.style.radius.max(b.style.stroke)))).max(CORNER);
        let apart = ends
            .iter()
            .filter_map(|e| plans.get(e.plan))
            .map(|p| p.pen.apart)
            .max()
            .unwrap_or(0);
        // Level lines that carry their labels here are far enough apart to take one between.
        let mut labelled: Vec<i64> = ends
            .iter()
            .filter_map(|end| {
                let plan = plans.get(end.plan)?;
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
        // Edges of one trunk share a port, but for ends at different rows: those that leave by
        // it one, those that arrive another. A head on the port a line leaves by would read as
        // that line's own.
        let box_frame = frame(arrangement, name);
        let row = |end: &End| plans.get(end.plan)?.row_on(end.target, box_frame);
        let mut shared: BTreeMap<(&Trunk, bool, Option<i64>), usize> = BTreeMap::new();
        let mut at = Vec::with_capacity(ends.len());
        let mut single = Vec::with_capacity(ends.len());
        for end in &ends {
            let trunk = plans.get(end.plan).and_then(|p| p.trunk.as_ref());
            let key = trunk.map(|trunk| (trunk, end.target, row(end)));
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
        let gaps = i64::try_from(free.len().saturating_sub(1)).unwrap_or(0);
        let side_of = extent(box_frame, side);
        let within = outline::within(measured, name, side, box_frame);
        // What the outline keeps from lines is room the box needs beside them.
        let kept = sub(sub(side_of.1, side_of.0), sub(within.1, within.0)).max(0);
        let room = add(add(inset, inset), apart.saturating_mul(gaps));
        let length = to_i32(even_up(add(room, kept)));
        if free.len() > 1 {
            let (w, h) = if sideways(side) {
                (0, length)
            } else {
                (length, 0)
            };
            demand.require_box(name, w, h);
        }
        let mut ports = SidePorts::spread((side_of, within), inset, apart, &wanted);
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

fn require_gap(demand: &mut Demand, grid: Option<&Name>, columns: bool, gap: usize, size: i64) {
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
fn part_mirrored(plans: &[Plan<'_>], sides: &mut Sides) {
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
fn part_jogs(plans: &[Plan<'_>], sides: &mut Sides) {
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

/// Puts the ends of each self-loop by their corner.
fn set_loops(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    plans: &[Plan<'_>],
    sides: &mut Sides,
) {
    for (p, plan) in plans.iter().enumerate() {
        let Some(way) = plan.way().filter(|w| w.shape == Shape::Loop) else {
            continue;
        };
        let r = frame(arrangement, &plan.decl.from.value);
        let (x0, x1) = (i64::from(r.x0), i64::from(r.x1));
        let (y0, y1) = (i64::from(r.y0), i64::from(r.y1));
        let (along, down) = loop_ends(measured, plan);
        let along = along.min(half(sub(x1, x0)));
        let x = if way.enter == Side::E {
            sub(x1, along)
        } else {
            add(x0, along)
        };
        let y = if way.leave == Side::S {
            sub(y1, down)
        } else {
            add(y0, down)
        };
        let name = &plan.decl.from.value;
        let (low, high) = outline::within(measured, name, way.leave, r);
        let x = x.clamp(low, high);
        let (low, high) = outline::within(measured, name, way.enter, r);
        let y = y.clamp(low, high);
        // A port that is already held, by the author or beside a straight line, stays.
        if !sides.fixed(p, false) {
            sides.set(p, false, floor_whole(x));
        }
        if !sides.fixed(p, true) {
            sides.set(p, true, floor_whole(y));
        }
    }
}

/// How far the ends of a self-loop stand from the corner of the box it is on: along the top or
/// bottom, and down the side.
fn loop_ends(measured: &Measured<'_>, plan: &Plan<'_>) -> (i64, i64) {
    let pen = plan.pen;
    let inset = add(
        measured
            .boxes
            .get(&plan.decl.from.value)
            .map_or(0, |b| i64::from(b.style.radius.max(b.style.stroke))),
        add(pen.head_width, pen.width),
    );
    // The leg beyond the box is as long as the label over it needs.
    let label = measured
        .labels
        .get(&plan.number)
        .map_or(0, |t| add(t.width, add(pen.label_margin, pen.label_margin)));
    let back = sub(label.max(add(pen.lead(), pen.lead())), pen.lead());
    (up_whole(back.max(inset)), up_whole(inset))
}

/// The index of the longest level leg, or of the first leg.
fn longest_level(corners: &[(i64, i64)]) -> usize {
    corners
        .windows(2)
        .enumerate()
        .filter_map(|(i, w)| match w {
            [a, b] if a.1 == b.1 => Some((sub(a.0, b.0).saturating_abs(), Reverse(i))),
            _ => None,
        })
        .max()
        .map_or(0, |(_, Reverse(i))| i)
}

/// A lane: the grid it is of, and which.
type LaneOf<'a> = (Option<&'a Name>, (u8, usize));

/// Draws the routes that are no simple shape: the lanes, track by track, then the self-loops and
/// the ways round, each kept off those before it.
fn around(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    plans: &[Plan<'_>],
    sides: &mut Sides,
    need: &mut Demand,
    points: &mut [Option<Vec<(i64, i64)>>],
    (homes, work): (&mut BTreeMap<usize, Home>, &mut u64),
) {
    let mut groups: BTreeMap<LaneOf, (Lane, Vec<lanes::Member>)> = BTreeMap::new();
    for (p, plan) in plans.iter().enumerate() {
        let Some(Shape::Lane(lane)) = plan.way().map(|w| w.shape) else {
            continue;
        };
        let pen = plan.pen;
        let label = measured.labels.get(&plan.number).map_or(0, |t| {
            if lanes::level(lane) {
                t.height()
            } else {
                t.width
            }
        });
        groups
            .entry((plan.grid, lanes::key(lane)))
            .or_insert_with(|| (lane, Vec::new()))
            .1
            .push(lanes::Member {
                plan: p,
                label,
                lead: pen.lead(),
                pitch: pen.pitch,
                stroke: pen.width,
                gap: pen.label_gap,
            });
    }
    let mut lines: BTreeMap<usize, (bool, i64)> = BTreeMap::new();
    for ((grid, _), (lane, mut members)) in groups {
        // Lines that go out of one side and back at rows nest, the shortest inside.
        let returns = |p: usize| {
            let plan = plans.get(p)?;
            let way = plan
                .way()
                .filter(|w| w.leave == w.enter && plan.at_rows())?;
            let reach = sub(sides.at(p, false)?, sides.at(p, true)?).saturating_abs();
            sideways(way.leave).then_some(reach)
        };
        if members.iter().all(|m| returns(m.plan).is_some()) {
            members.sort_by_key(|m| returns(m.plan));
        }
        // What refers to one row has the track of the furthest of them.
        let join = |p: usize| {
            let plan = plans.get(p)?;
            let trunk = plan
                .trunk
                .as_ref()
                .filter(|t| matches!(t, Trunk::Row(..)))?;
            returns(p).map(|_| trunk)
        };
        let last: BTreeMap<&Trunk, usize> = members
            .iter()
            .filter_map(|m| Some((join(m.plan)?, m.plan)))
            .collect();
        let after = |p: usize| join(p).and_then(|t| last.get(&t).copied()).unwrap_or(p);
        let all: Vec<usize> = members.iter().map(|m| m.plan).collect();
        members.retain(|m| after(m.plan) == m.plan);
        // How far the self-loops on the boxes along that edge of the grid reach out of it.
        let loops = plans
            .iter()
            .filter(|plan| plan.grid == grid)
            .filter(|plan| {
                plan.way().is_some_and(|w| {
                    w.shape == Shape::Loop
                        && match lane {
                            Lane::Above => w.leave == Side::N && plan.outer.0.row == 0,
                            Lane::Below => {
                                w.leave == Side::S
                                    && !has_gap_after(measured, grid, false, plan.outer.0)
                            }
                            Lane::Left => w.enter == Side::W && plan.outer.0.column == 0,
                            Lane::Right => {
                                w.enter == Side::E
                                    && !has_gap_after(measured, grid, true, plan.outer.0)
                            }
                            Lane::Row(_) | Lane::Column(_) => false,
                        }
                })
            })
            .map(|plan| loop_reach(measured, plan, lanes::level(lane)))
            .max()
            .unwrap_or(0);
        let tracks: BTreeMap<usize, i64> =
            lanes::tracks(arrangement, need, grid, lane, (&members, loops))
                .into_iter()
                .collect();
        for p in all {
            if let Some(&at) = tracks.get(&after(p)) {
                lines.insert(p, (lanes::level(lane), at));
            }
        }
    }

    let mut order: Vec<usize> = (0..plans.len()).collect();
    order.sort_by_key(|&p| {
        let shape = plans.get(p).and_then(Plan::way).map(|w| w.shape);
        match shape {
            Some(Shape::Lane(_)) => 0,
            Some(Shape::Loop) => 1,
            Some(
                Shape::Straight | Shape::Elbow | Shape::Channel(_) | Shape::Detour | Shape::Via,
            )
            | None => 2,
        }
    });
    for p in order {
        let Some((plan, way)) = plans.get(p).and_then(|plan| Some((plan, plan.way()?))) else {
            continue;
        };
        if !matches!(way.shape, Shape::Lane(_) | Shape::Loop | Shape::Detour) {
            continue;
        }
        let pen = plan.pen;
        let (from, to) = (&plan.decl.from.value, &plan.decl.to.value);
        let (Some(a), Some(b)) = (sides.at(p, false), sides.at(p, true)) else {
            continue;
        };
        let on = |name: &Name, side: Side, at: i64| {
            let line = border(frame(arrangement, name), side);
            if sideways(side) {
                (line, at)
            } else {
                (at, line)
            }
        };
        if way.shape == Shape::Loop {
            let reach = pen.lead();
            let corners = lanes::looped(
                on(from, way.leave, a),
                on(to, way.enter, b),
                way.leave,
                way.enter,
                reach,
            );
            loop_room(measured, plan, way, need);
            loops_apart(measured, plans, p, need);
            if let Some(slot) = points.get_mut(p) {
                *slot = long_enough(pen, way, corners);
            }
            if measured.labels.contains_key(&plan.number) {
                homes.insert(p, (1, None));
            }
            continue;
        }
        // A C at rows in a margin has nothing in its way but what the checker finds.
        if matches!(way.shape, Shape::Lane(Lane::Left | Lane::Right))
            && way.leave == way.enter
            && plan.at_rows()
            && let Some(&(_, x)) = lines.get(&p)
        {
            let (a, b) = (on(from, way.leave, a), on(to, way.enter, b));
            if let Some(slot) = points.get_mut(p) {
                *slot = long_enough(pen, way, vec![a, (x, a.1), (x, b.1), b])
                    .filter(|points| ends_apart(plan, way, points));
            }
            if measured.labels.contains_key(&plan.number) {
                homes.insert(p, (1, None));
            }
            continue;
        }
        let clear = up_whole(add(pen.radius, add(pen.width, pen.width)));
        let near = up_whole(add(pen.radius, pen.width)).max(half(pen.pitch));
        let Some(mut ground) = lanes::Around::new(measured, arrangement, from, to, clear, near)
        else {
            continue;
        };
        if plan.plain {
            ground.costs = Costs::PLAIN;
        }
        let stubs = (
            up_whole(pen.tail_leg()).max(clear),
            up_whole(pen.head_leg(2)).max(clear),
        );
        // A port under or close to a heading moves along its side until its line keeps the
        // kit's clearance from it, or at least what a label keeps from another line.
        let passing = [
            i64::from(measured.kit.spacing.clearance).max(0),
            add(pen.label_gap, UNIT),
            UNIT,
        ];
        let mut at = [a, b];
        for (i, (name, side, stub)) in [(from, way.leave, stubs.0), (to, way.enter, stubs.1)]
            .into_iter()
            .enumerate()
        {
            let asked = if i == 0 {
                &plan.decl.from_port
            } else {
                &plan.decl.to_port
            };
            let at_row = plan.rows.get(i).is_some_and(Option::is_some);
            let inset = add(pen.head_width, pen.radius);
            if let Some(at) = at.get_mut(i)
                && asked.is_none()
                && !at_row
                && let Some(moved) = ground.clear_port(
                    narrowed(measured, arrangement, name, side),
                    side,
                    *at,
                    stub,
                    (inset, &passing),
                )
            {
                *at = moved;
                sides.set(p, i == 1, moved);
            }
        }
        let drawn: Vec<((i64, i64), (i64, i64))> = points
            .iter()
            .flatten()
            .flat_map(|route| {
                route.windows(2).filter_map(|w| match w {
                    [a, b] => Some((*a, *b)),
                    _ => None,
                })
            })
            .collect();
        let via = lines.get(&p).copied();
        if matches!(way.shape, Shape::Lane(_)) && via.is_none() || *work > ROUTING_LIMIT {
            continue;
        }
        let [a, b] = at;
        let found = ground
            .route(
                (on(from, way.leave, a), way.leave, stubs.0),
                (on(to, way.enter, b), way.enter, stubs.1),
                via,
                &drawn,
                work,
            )
            .filter(|c| c.len() <= CORNERS)
            .and_then(|c| long_enough(pen, way, c))
            .filter(|points| ends_apart(plan, way, points));
        if let (Some(found), Some(slot)) = (found, points.get_mut(p)) {
            if let Some((level, line)) = via
                && measured.labels.contains_key(&plan.number)
            {
                let on_lane = found.windows(2).position(|w| {
                    matches!(w, [a, b] if if level {
                        a.1 == line && b.1 == line
                    } else {
                        a.0 == line && b.0 == line
                    })
                });
                homes.insert(p, (on_lane.unwrap_or(0), None));
            }
            *slot = Some(found);
        }
    }
}

/// How far a self-loop reaches out of its box: up or down with its label, or sideways.
fn loop_reach(measured: &Measured<'_>, plan: &Plan<'_>, vertical: bool) -> i64 {
    let pen = plan.pen;
    let label = measured
        .labels
        .get(&plan.number)
        .filter(|_| vertical)
        .map_or(0, |t| add(t.height(), add(pen.label_gap, pen.label_gap)));
    up_whole(add(pen.lead(), label))
}

/// Two loops that end on one side of their box need it long enough to keep their ends apart.
fn loops_apart(measured: &Measured<'_>, plans: &[Plan<'_>], p: usize, need: &mut Demand) {
    let Some((plan, way)) = plans.get(p).and_then(|plan| Some((plan, plan.way()?))) else {
        return;
    };
    let name = &plan.decl.from.value;
    let shares = |side: Side| {
        plans.iter().enumerate().any(|(q, other)| {
            q != p
                && &other.decl.from.value == name
                && other
                    .way()
                    .is_some_and(|w| w.shape == Shape::Loop && (w.leave == side || w.enter == side))
        })
    };
    let (along, down) = loop_ends(measured, plan);
    let least = |from_corner| to_i32(even_up(add(add(from_corner, from_corner), plan.pen.apart)));
    if shares(way.leave) {
        need.require_box(name, least(along), 0);
    }
    if shares(way.enter) {
        need.require_box(name, 0, least(down));
    }
}

/// A line that goes over the top row keeps the title's gap from the title, as the boxes do:
/// the grid moves down by what the line, and a label on it, reach above the first row. A line
/// through waypoints is the author's, and moves nothing.
fn room_below_title(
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

/// A box as far as a side's lines may move on it: its frame, cut along that side to what its
/// outline leaves.
fn narrowed(measured: &Measured<'_>, arrangement: &Arrangement, name: &Name, side: Side) -> Rect {
    let r = frame(arrangement, name);
    let (low, high) = outline::within(measured, name, side, r);
    if sideways(side) {
        rect(i64::from(r.x0), low, i64::from(r.x1), high)
    } else {
        rect(low, i64::from(r.y0), high, i64::from(r.y1))
    }
}

/// The room a self-loop needs beside its box: a wider gap, or a lane at the edge of its grid.
fn loop_room(measured: &Measured<'_>, plan: &Plan<'_>, way: Way, need: &mut Demand) {
    let pen = plan.pen;
    let (area, _) = plan.outer;
    let label = measured
        .labels
        .get(&plan.number)
        .map_or(0, |t| add(t.height(), add(pen.label_gap, pen.label_gap)));
    let vertical = up_whole(add(add(pen.lead(), label), pen.lead()));
    let across = up_whole(add(pen.lead(), pen.lead()));
    let mut lanes = Insets::default();
    let (before, after) = (way.leave == Side::N, way.enter == Side::E);
    let row = if before {
        area.row.checked_sub(1)
    } else {
        has_gap_after(measured, plan.grid, false, area)
            .then(|| area.row.saturating_add(area.rows).saturating_sub(1))
    };
    match row {
        Some(row) => need.require_row_gap(plan.grid, row, to_i32(vertical)),
        None if before => lanes.top = to_i32(up_whole(add(pen.lead(), label))),
        None => lanes.bottom = to_i32(up_whole(add(pen.lead(), label))),
    }
    let column = if after {
        has_gap_after(measured, plan.grid, true, area)
            .then(|| area.column.saturating_add(area.columns).saturating_sub(1))
    } else {
        area.column.checked_sub(1)
    };
    match column {
        Some(column) => need.require_column_gap(plan.grid, column, to_i32(across)),
        None if after => lanes.right = to_i32(pen.lead()),
        None => lanes.left = to_i32(pen.lead()),
    }
    need.require_lanes(plan.grid, lanes);
}

/// Whether the grid goes on past an area, to the right or downwards.
fn has_gap_after(measured: &Measured<'_>, grid: Option<&Name>, columns: bool, a: &Area) -> bool {
    let lane = |n: usize| {
        NonZeroUsize::new(n).map(|n| {
            if columns {
                Lane::Column(n)
            } else {
                Lane::Row(n)
            }
        })
    };
    let end = if columns {
        a.column.saturating_add(a.columns)
    } else {
        a.row.saturating_add(a.rows)
    };
    lane(end).is_some_and(|lane| has_gap(measured, grid, lane))
}

/// An upright leg of another route: where it is, from where to where, and how much of the room
/// to its right its label takes.
type Upright = (i64, i64, i64, i64);

fn upright(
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
fn room_beside(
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

/// A level line that passes under a box, inside a container or out, needs room above it for
/// its label: the row gap below that box grows until it has it.
fn room_between_rows(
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
                if !under || !over || *name == plan.decl.from.value || *name == plan.decl.to.value {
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

/// The routes this arrangement gives the chosen ways.
fn geometry(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    plans: &[Plan<'_>],
    work: &mut u64,
) -> Geometry {
    let routed = plans.iter().filter(|plan| plan.way().is_some()).count();
    *work = work.saturating_add(count(routed).saturating_mul(PLAN_STEPS));
    let (mut sides, mut need) = sides(measured, arrangement, plans);
    let mut unaligned = BTreeSet::new();
    for run in runs_through(plans, &sides) {
        sides.level(&run, plans);
    }
    for (p, plan) in plans.iter().enumerate() {
        if plan.way().is_some_and(|w| w.shape == Shape::Straight) && !sides.align(p, plan.hugs) {
            unaligned.insert(p);
        }
    }

    part_mirrored(plans, &mut sides);
    part_jogs(plans, &mut sides);
    set_loops(measured, arrangement, plans, &mut sides);

    let mut too_narrow = Vec::new();
    // The plans that turn in each gap, and where each would turn.
    let mut channels: BTreeMap<Gap, Vec<(usize, Run)>> = BTreeMap::new();
    for (p, plan) in plans.iter().enumerate() {
        let Some(way) = plan.way() else { continue };
        let simple = matches!(
            way.shape,
            Shape::Straight | Shape::Elbow | Shape::Channel(_)
        );
        for (columns, gap) in plan.boundaries().filter(|_| simple && !plan.returns()) {
            require_gap(&mut need, plan.grid, columns, gap, plan.pen.lead());
            let (start, end) = gap_size(arrangement, plan.grid, columns, gap);
            let size = sub(end, start);
            let least = up_whole(plan.pen.head_leg(1));
            if way.shape == Shape::Straight
                && sideways(way.leave) == columns
                && size < least
                && fixed_gap(measured, plan.grid, columns, gap).is_some()
            {
                too_narrow.push((plan.grid.cloned(), columns, gap, size, least));
            }
        }
        if let Shape::Channel(gap) = way.shape
            && let (Some(from), Some(to)) = (sides.at(p, false), sides.at(p, true))
            && from != to
        {
            let high = |side: Side| matches!(side, Side::W | Side::N);
            let legs = vec![
                Leg {
                    at: from,
                    high: high(way.leave),
                },
                Leg {
                    at: to,
                    high: high(way.enter),
                },
            ];
            channels
                .entry((plan.grid, sideways(way.leave), gap))
                .or_default()
                .push((p, Run { legs }));
        }
    }
    let mut turns: BTreeMap<usize, i64> = BTreeMap::new();
    let mut homes = BTreeMap::new();
    let mut misfits = too_narrow;
    for ((grid, columns, gap), routes) in channels {
        let pens = || {
            routes
                .iter()
                .filter_map(|(p, _)| plans.get(*p))
                .map(|p| p.pen)
        };
        let pitch = pens().map(|p| p.pitch).max().unwrap_or(0);
        let lead = pens().map(Pen::lead).max().unwrap_or(0);
        let near = pens().map(|p| add(p.width, p.radius)).max().unwrap_or(0);
        let least = pens()
            .map(|p| add(p.head_leg(2), p.tail_leg()))
            .max()
            .unwrap_or(0);
        // What refers to one row turns on one line, and is one run.
        let mut runs: Vec<Run> = Vec::new();
        let mut group = Vec::with_capacity(routes.len());
        let mut together: BTreeMap<(&Trunk, u8), usize> = BTreeMap::new();
        for (p, run) in &routes {
            let plan = plans.get(*p);
            let join = plan.and_then(|plan| match &plan.trunk {
                Some(trunk @ Trunk::Row(..)) => Some((trunk, side_key(plan.way()?.enter))),
                _ => None,
            });
            let known = join.and_then(|join| together.get(&join).copied());
            if let Some(joined) = known.and_then(|i| runs.get_mut(i)) {
                joined.legs.extend(&run.legs);
            } else {
                if let Some(join) = join {
                    together.insert(join, runs.len());
                }
                runs.push(run.clone());
            }
            group.push(known.unwrap_or(runs.len().saturating_sub(1)));
        }
        let at_rows = routes
            .iter()
            .any(|(p, _)| plans.get(*p).is_some_and(Plan::at_rows));
        let (track, count) = tracks(&runs, near, at_rows);
        let span = pitch.saturating_mul(i64::try_from(count.saturating_sub(1)).unwrap_or(0));
        let (start, end) = gap_size(arrangement, grid, columns, gap);

        // The room on each side of the tracks: a route's own, or more for a label there.
        let mut leads = (lead, lead);
        let mut ends = Vec::new();
        // Lines that go straight through the gap carry their labels beside the turns, so they
        // need the same room as those that turn.
        let through = plans.iter().enumerate().filter_map(|(p, plan)| {
            let way = plan.way()?;
            let here = way.shape == Shape::Straight
                && plan.grid == grid
                && sideways(way.leave) == columns
                && gap_between(plan, columns) == Some(gap);
            here.then_some((p, None))
        });
        let reach = |run: &Run| match run.legs.as_slice() {
            [a, b] => sub(a.at, b.at).saturating_abs(),
            _ => 0,
        };
        let turning = routes.iter().map(|(p, run)| (*p, Some(reach(run))));
        for (p, run) in turning.chain(through) {
            let Some((plan, way)) = plans.get(p).and_then(|plan| Some((plan, plan.way()?))) else {
                continue;
            };
            let Some(text) = measured.labels.get(&plan.number) else {
                continue;
            };
            let count = sides.counts.get(p).copied().unwrap_or_default();
            // A straight line has its label at the end a Z would.
            // A branch of a fork is labelled on its drop, where it is by itself.
            let branch = matches!(plan.trunk, Some(Trunk::Fork(..)));
            // And of a join on the leg from its source.
            let joins = matches!(plan.trunk, Some(Trunk::Join(_) | Trunk::Row(_)));
            let target = branch || !joins && label_end(way, count).unwrap_or(count[0] > count[1]);
            let pen = plan.pen;
            // The source is on the low side when the route leaves east or south.
            let side = if target { way.enter } else { way.leave };
            let low = matches!(side, Side::E | Side::S);
            let level_middle = !columns
                && !branch
                && run.is_some_and(|reach| reach >= label_need(pen, text, true, false));
            if level_middle {
                let above = add(add(pen.label_gap, pen.label_gap), pen.width);
                leads.0 = leads.0.max(add(text.height(), above));
                homes.insert(p, (1, None));
                continue;
            }
            let (name, side) = if target {
                (&plan.decl.to.value, way.enter)
            } else {
                (&plan.decl.from.value, way.leave)
            };
            let port = border(frame(arrangement, name), side);
            let edge = if low { start } else { end };
            // A label stands wholly inside a container or wholly outside it, so for a box
            // inside one only the gap itself counts.
            let nested = measured.figure.parent_of(name) != plan.grid;
            let outside = if nested {
                0
            } else {
                sub(port, edge).saturating_abs()
            };
            let air = if columns { 0 } else { air(measured, plan, gap) };
            // A branch that turns into a level drop has its label clear of that bend as well,
            // so that the labels of a fork all find room above their lines.
            let bend = if branch && columns { pen.radius } else { 0 };
            let taken = add(add(label_need(pen, text, columns, target), air), bend);
            let need = sub(taken, outside);
            if low {
                leads.0 = leads.0.max(up_whole(need));
            } else {
                leads.1 = leads.1.max(up_whole(need));
            }
            let from = if nested { edge } else { port };
            let leg = if target && run.is_some() { 2 } else { 0 };
            ends.push((p, leg, low, from));
        }
        require_gap(
            &mut need,
            grid,
            columns,
            gap,
            add(add(leads.0, leads.1), span),
        );
        let size = sub(end, start);
        if size < add(least, span) && fixed_gap(measured, grid, columns, gap).is_some() {
            misfits.push((grid.cloned(), columns, gap, size, add(least, span)));
        }
        let spare = sub(size, add(add(leads.0, leads.1), span));
        let first = if spare >= 0 {
            add(add(start, leads.0), half(spare))
        } else {
            add(start, half(sub(size, span)))
        };
        for (p, leg, low, port) in ends {
            let home = if low {
                (port, add(start, leads.0))
            } else {
                (sub(end, leads.1), port)
            };
            homes.insert(p, (leg, Some(home)));
        }
        // Edges of one trunk that share an end turn on one line.
        let mut trunks: BTreeMap<(&Trunk, &Name, bool), i64> = BTreeMap::new();
        for ((p, _), run) in routes.iter().zip(group) {
            let t = track.get(run).copied().unwrap_or(0);
            let t = i64::try_from(t).unwrap_or(0);
            let mut turn = floor_whole(add(first, pitch.saturating_mul(t)));
            if let Some(plan) = plans.get(*p)
                && let Some(trunk) = &plan.trunk
            {
                let keys = [
                    (trunk, &plan.decl.from.value, false),
                    (trunk, &plan.decl.to.value, true),
                ];
                if let Some(&known) = keys.iter().find_map(|k| trunks.get(k)) {
                    turn = known;
                }
                for key in keys {
                    trunks.entry(key).or_insert(turn);
                }
            }
            turns.insert(*p, turn);
        }
    }

    let mut points = plans
        .iter()
        .enumerate()
        .map(|(p, plan)| {
            if unaligned.contains(&p) {
                return None;
            }
            route(arrangement, plan, &sides, p, turns.get(&p).copied())
        })
        .collect::<Vec<_>>();
    around(
        measured,
        arrangement,
        plans,
        &mut sides,
        &mut need,
        &mut points,
        (&mut homes, work),
    );

    // Labels of the other routes: each on one leg, and a gap it crosses grows to hold it.
    for (p, plan) in plans.iter().enumerate() {
        let (Some(text), Some(way), Some(Some(corners))) =
            (measured.labels.get(&plan.number), plan.way(), points.get(p))
        else {
            continue;
        };
        if homes.contains_key(&p) {
            continue;
        }
        let legs = corners.len().saturating_sub(1);
        let level_leg = corners
            .windows(2)
            .position(|w| matches!(w, [a, b] if a.1 == b.1));
        let leg = match way.shape {
            Shape::Elbow => level_leg.unwrap_or(0),
            Shape::Loop => 1,
            Shape::Detour => longest_level(corners),
            Shape::Straight | Shape::Channel(_) | Shape::Lane(_) => 0,
            Shape::Via => longest_level(corners),
        };
        homes.insert(p, (leg, None));
        let Some(&[a, b]) = corners.windows(2).nth(leg) else {
            continue;
        };
        if way.shape == Shape::Via {
            continue;
        }
        let level = a.1 == b.1;
        if !level {
            let others = upright(measured, plans, &points, p);
            room_beside(
                measured,
                arrangement,
                plan,
                (a, b),
                (text, &others),
                &mut need,
            );
        }
        let head = leg.saturating_add(1) == legs;
        let air = match gap_between(plan, level) {
            Some(gap) if !level => air(measured, plan, gap),
            _ => 0,
        };
        let wanted = add(label_need(plan.pen, text, level, head), air);
        let (longest, middle) = stretches(measured, arrangement, plan, a, b);
        let short = if longest >= wanted {
            0
        } else {
            sub(wanted, middle)
        };
        if short > 0
            && let Some(gap) = gap_between(plan, level)
        {
            let (start, end) = gap_size(arrangement, plan.grid, level, gap);
            require_gap(
                &mut need,
                plan.grid,
                level,
                gap,
                up_whole(add(sub(end, start), short)),
            );
        }
    }
    align_homes(measured, plans, &points, &mut homes);
    room_between_rows(measured, arrangement, plans, &points, &mut need);
    room_for_ends(measured, arrangement, plans, &points, &mut need);
    room_below_title(measured, arrangement, plans, &points, &mut need);
    Geometry {
        points,
        homes,
        need,
        misfits,
    }
}

/// How far `to` lies from `from` in the direction out of a side.
fn outward(side: Side, from: (i64, i64), to: (i64, i64)) -> i64 {
    match side {
        Side::N => sub(from.1, to.1),
        Side::E => sub(to.0, from.0),
        Side::S => sub(to.1, from.1),
        Side::W => sub(from.0, to.0),
    }
}

/// The corners of one route, or `None` when a leg would be too short or run backwards.
fn route(
    arrangement: &Arrangement,
    plan: &Plan<'_>,
    sides: &Sides,
    p: usize,
    turn: Option<i64>,
) -> Option<Vec<(i64, i64)>> {
    let way = plan.way()?;
    let on = |name: &Name, side: Side, at: i64| {
        let line = border(frame(arrangement, name), side);
        if sideways(side) {
            (line, at)
        } else {
            (at, line)
        }
    };
    // A route through waypoints meets its boxes level with them, to the sub-unit.
    let (from, to) = match plan.met {
        Some((from, to)) => (from.at, to.at),
        None => (sides.at(p, false)?, sides.at(p, true)?),
    };
    let a = on(&plan.decl.from.value, way.leave, from);
    let b = on(&plan.decl.to.value, way.enter, to);
    let points = match (way.shape, turn) {
        (Shape::Elbow, _) if sideways(way.leave) => vec![a, (b.0, a.1), b],
        (Shape::Elbow, _) => vec![a, (a.0, b.1), b],
        (Shape::Channel(_), Some(t)) if sideways(way.leave) => vec![a, (t, a.1), (t, b.1), b],
        (Shape::Channel(_), Some(t)) => vec![a, (a.0, t), (b.0, t), b],
        (Shape::Straight | Shape::Channel(_), _) => vec![a, b],
        // Drawn once the simple routes are.
        (Shape::Lane(_) | Shape::Loop | Shape::Detour, _) => return None,
        (Shape::Via, _) => {
            let via = plan.decl.via.iter().flat_map(|v| &v.value);
            let through = via.map(|p| (i64::from(p.x), i64::from(p.y)));
            let all: Vec<_> = std::iter::once(a)
                .chain(through)
                .chain(std::iter::once(b))
                .collect();
            return Some(overrides::corners(&all));
        }
    };
    long_enough(plan.pen, way, points).filter(|points| ends_apart(plan, way, points))
}

/// Whether the two ends of a line that comes back to the side it left keep clear of one another,
/// each with its head. Rows are close, and the checker does not hold a line against itself.
fn ends_apart(plan: &Plan<'_>, way: Way, points: &[(i64, i64)]) -> bool {
    let (Some(a), Some(b)) = (points.first(), points.last()) else {
        return false;
    };
    let across = |head: Option<HeadKind>| {
        let width = if head.is_some() { plan.pen.size.1 } else { 0 };
        half(width.max(plan.pen.width))
    };
    let need = add(add(across(plan.pen.head), across(plan.pen.tail)), UNIT);
    way.leave != way.enter
        || !plan.at_rows()
        || !sideways(way.leave)
        || sub(a.1, b.1).saturating_abs() >= need
}

/// The corners, if every leg is long enough for what it carries.
fn long_enough(pen: Pen, way: Way, points: Vec<(i64, i64)>) -> Option<Vec<(i64, i64)>> {
    let (a, b) = (*points.first()?, *points.last()?);
    let legs = points.len().saturating_sub(1);
    let second = *points.get(1)?;
    let before_last = *points.get(legs.checked_sub(1)?)?;
    let both = if legs == 1 { pen.tail_length } else { 0 };
    let arrives = outward(way.enter, b, before_last) >= add(pen.head_leg(legs), both);
    let leaves = legs == 1 || outward(way.leave, a, second) >= pen.tail_leg();
    let straight = legs > 1 || a.0 == b.0 || a.1 == b.1;
    let middle = points
        .windows(2)
        .skip(1)
        .take(legs.saturating_sub(2))
        .all(|w| {
            let [p, q] = w else { return true };
            sub(p.0, q.0)
                .saturating_abs()
                .max(sub(p.1, q.1).saturating_abs())
                >= pen.width
        });
    (arrives && leaves && straight && middle).then_some(points)
}

fn fixed_gap<'a>(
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

fn point(p: (i64, i64)) -> Point {
    Point {
        x: to_i32(p.0),
        y: to_i32(p.1),
    }
}

/// The strip one leg paints: the centre line widened by the stroke, and half a stroke past the
/// point where it turns.
fn segment(from: (i64, i64), to: (i64, i64), width: i64, turns: (bool, bool)) -> Rect {
    let (low, high) = (half(width), sub(width, half(width)));
    let along = |a: i64, b: i64, turns: (bool, bool)| {
        let ((start, first), (end, second)) = if a <= b {
            ((a, turns.0), (b, turns.1))
        } else {
            ((b, turns.1), (a, turns.0))
        };
        (
            if first { sub(start, low) } else { start },
            if second { add(end, high) } else { end },
        )
    };
    if from.1 == to.1 {
        let (x0, x1) = along(from.0, to.0, turns);
        rect(x0, sub(from.1, low), x1, add(from.1, high))
    } else {
        let (y0, y1) = along(from.1, to.1, turns);
        rect(sub(from.0, low), y0, add(from.0, high), y1)
    }
}

/// Appends the items and drawing of every route, and returns the kernel's edges, one a plan in
/// plan order.
fn draw(
    out: &mut Out,
    indexes: &BTreeMap<&Name, usize>,
    plans: &[Plan<'_>],
    geometry: &Geometry,
    stem: Rgb8,
) -> Vec<Edge> {
    let mut edges = Vec::new();
    let mut ported = Vec::new();
    let mut branches = Vec::new();
    for (plan, points) in plans.iter().zip(&geometry.points) {
        let (Some(points), Some(way)) = (points, plan.way()) else {
            continue;
        };
        let (Some(&from), Some(&to)) = (
            indexes.get(&plan.decl.from.value),
            indexes.get(&plan.decl.to.value),
        ) else {
            continue;
        };
        let pen = plan.pen;
        let number = edges.len();
        let item = |role, r| Item {
            role,
            rect: r,
            slot: r,
            parent: None,
            edge: Some(number),
        };
        let first = out.items.len();
        let legs = points.len().saturating_sub(1);
        for (i, pair) in points.windows(2).enumerate() {
            let [a, b] = pair else { continue };
            let turns = (i > 0, i.saturating_add(1) < legs);
            let strip = segment(*a, *b, pen.width, turns);
            out.push(item(Role::Segment, strip), ItemRef::Edge(plan.number));
        }
        // The line stops short of each head; its segment runs on to the border.
        let mut drawn: Vec<Point> = points.iter().map(|&p| point(p)).collect();
        let size = |kind: HeadKind| HeadSize {
            length: kind.length(to_i32(pen.size.0)),
            width: to_i32(pen.size.1),
            stroke: to_i32(pen.width),
        };
        // The tip of the head at an end and the direction the line arrives in, one unit long.
        let arrival = |side: Side| match side {
            Side::N => (0, 1),
            Side::E => (-1, 0),
            Side::S => (0, -1),
            Side::W => (1, 0),
        };
        let ends = [
            (pen.head, points.last().copied(), arrival(way.enter)),
            (pen.tail, points.first().copied(), arrival(way.leave)),
        ];
        for (end, &(kind, tip, (dx, dy))) in ends.iter().enumerate() {
            let (Some(kind), Some(tip)) = (kind, tip) else {
                continue;
            };
            let inset = i64::from(kind.inset(size(kind)));
            let stop = (
                sub(tip.0, inset.saturating_mul(i64::from(dx))),
                sub(tip.1, inset.saturating_mul(i64::from(dy))),
            );
            let slot = if end == 0 {
                drawn.last_mut()
            } else {
                drawn.first_mut()
            };
            if let Some(slot) = slot {
                *slot = point(stop);
            }
        }
        let radius = to_i32(pen.radius);
        let width = to_i32(pen.width);
        for bend in bends(&drawn, radius, width).into_iter().flatten() {
            out.push(item(Role::Mark, bend.ink), ItemRef::Edge(plan.number));
        }
        if let Some(trunk) = &plan.trunk {
            branches.push(Branch {
                trunk,
                ends: [&plan.decl.from.value, &plan.decl.to.value],
                op: out.ops.len(),
                color: plan.color.line,
                radius: pen.radius,
                points: drawn.clone(),
            });
        }
        out.ops.push(Op {
            item: first,
            kind: OpKind::Route {
                points: drawn,
                radius,
                width,
                color: plan.color.line,
                dash: pen.dash.map(|(on, off)| Dash { on, off, grid: 1 }),
                stem: None,
            },
        });
        for &(kind, tip, (dx, dy)) in &ends {
            let (Some(kind), Some(tip)) = (kind, tip) else {
                continue;
            };
            // The mark is the head's box, whatever the head.
            let (length, reach) = (i64::from(size(kind).length), half(pen.size.1));
            let back = (
                sub(tip.0, length.saturating_mul(i64::from(dx))),
                sub(tip.1, length.saturating_mul(i64::from(dy))),
            );
            let wing = |p: (i64, i64), sign: i64| {
                (
                    add(
                        p.0,
                        reach.saturating_mul(sign).saturating_mul(i64::from(dy)),
                    ),
                    add(
                        p.1,
                        reach.saturating_mul(sign).saturating_mul(i64::from(dx)),
                    ),
                )
            };
            let (one, two) = (wing(back, 1), wing(back, -1));
            let bounds = rect(
                tip.0.min(one.0).min(two.0),
                tip.1.min(one.1).min(two.1),
                tip.0.max(one.0).max(two.0),
                tip.1.max(one.1).max(two.1),
            );
            let mark = out.push(item(Role::Mark, bounds), ItemRef::EdgeMark(plan.number));
            out.ops.push(Op {
                item: mark,
                kind: if kind == HeadKind::Triangle {
                    OpKind::Polygon {
                        points: vec![point(tip), point(one), point(two)],
                        fill: plan.color.line,
                    }
                } else {
                    OpKind::Head {
                        kind,
                        tip: point(tip),
                        direction: (dx, dy),
                        size: size(kind),
                        color: plan.color.line,
                    }
                },
            });
        }
        if let Some(trunk) = &plan.trunk {
            ported.push(Ported {
                edge: edges.len(),
                trunk,
                ends: [&plan.decl.from.value, &plan.decl.to.value],
                ports: [points.first().copied(), points.last().copied()],
            });
        }
        edges.push(Edge {
            from,
            to,
            first,
            count: legs,
            trunk: None,
        });
    }
    for (edge, trunk) in one_line(&ported) {
        if let Some(edge) = edges.get_mut(edge) {
            edge.trunk = Some(trunk);
        }
    }
    paint_stems(&mut out.ops, &branches, stem);
    edges
}

/// Where an edge of a trunk begins and ends.
struct Ported<'a> {
    edge: usize,
    trunk: &'a Trunk,
    /// The boxes it leaves and enters.
    ends: [&'a Name; 2],
    ports: [Option<(i64, i64)>; 2],
}

/// The trunk each edge is checked as part of. The lines of a trunk that do leave by one port, or
/// arrive by one, are one line, directly or through others; lines that only carry the same name
/// are not, and are judged like any two.
fn one_line(ported: &[Ported<'_>]) -> Vec<(usize, u32)> {
    let joined = |a: &Ported<'_>, b: &Ported<'_>| {
        a.trunk == b.trunk
            && [0, 1].iter().any(|&end| {
                a.ends.get(end) == b.ends.get(end) && a.ports.get(end) == b.ports.get(end)
            })
    };
    let mut lines: Vec<Vec<&Ported<'_>>> = Vec::new();
    for one in ported {
        let (with, apart): (Vec<_>, Vec<_>) = lines
            .into_iter()
            .partition(|line| line.iter().any(|other| joined(one, other)));
        let mut line: Vec<_> = with.into_iter().flatten().collect();
        line.push(one);
        lines = apart;
        lines.push(line);
    }
    (0u32..)
        .zip(lines)
        .flat_map(|(n, line)| line.into_iter().map(move |p| (p.edge, n)))
        .collect()
}

/// A route of a trunk, as drawn.
struct Branch<'a> {
    trunk: &'a Trunk,
    /// The boxes it leaves and enters.
    ends: [&'a Name; 2],
    /// Its entry in the drawing; its heads follow it.
    op: usize,
    color: Rgb8,
    radius: i64,
    points: Vec<Point>,
}

/// Where lines of one trunk in different colours run together, the shared stretch is painted in
/// `color`, up to where they part, and so is a head on it. Lines of one colour keep theirs.
fn paint_stems(ops: &mut [Op], branches: &[Branch<'_>], color: Rgb8) {
    for branch in branches {
        // The longer of what it shares from its start and to its end.
        let mut found: Option<(i64, Stem)> = None;
        for at_end in [false, true] {
            let end = usize::from(at_end);
            let along = |b: &Branch<'_>| {
                let mut points = b.points.clone();
                if at_end {
                    points.reverse();
                }
                points
            };
            let points = along(branch);
            let shared = branches
                .iter()
                .filter(|other| {
                    other.trunk == branch.trunk
                        && other.ends.get(end) == branch.ends.get(end)
                        && other.color != branch.color
                })
                .map(|other| together(&points, &along(other), branch.radius))
                .max()
                .unwrap_or(0);
            if shared > 0
                && found.is_none_or(|(length, _)| shared > length)
                && let Some(until) = point_at(&points, shared)
            {
                found = Some((
                    shared,
                    Stem {
                        until,
                        at_end,
                        color,
                    },
                ));
            }
        }
        let Some((_, stem)) = found else { continue };
        let Some(op) = ops.get_mut(branch.op) else {
            continue;
        };
        if let OpKind::Route { stem: of, .. } = &mut op.kind {
            *of = Some(stem);
        }
        // The head at the shared end is drawn once for all.
        let head = if stem.at_end {
            branch.points.last()
        } else {
            branch.points.first()
        };
        let Some(&head) = head else { continue };
        for op in ops.iter_mut().skip(branch.op.saturating_add(1)).take(2) {
            paint_head(&mut op.kind, head, color);
        }
    }
}

/// Paints the head whose tip is at `at`; any other entry is left.
fn paint_head(op: &mut OpKind, at: Point, color: Rgb8) {
    if let OpKind::Head { tip, color: of, .. } = op {
        if near_to(*tip, at) {
            *of = color;
        }
    } else if let OpKind::Polygon { points, fill } = op
        && points.first().is_some_and(|&tip| near_to(tip, at))
    {
        *fill = color;
    }
}

/// Whether a head's tip belongs to the line that stops at `stop`: a head is no longer than
/// this.
fn near_to(tip: Point, stop: Point) -> bool {
    let reach = 32 * UNIT;
    i64::from(tip.x)
        .saturating_sub(i64::from(stop.x))
        .saturating_abs()
        <= reach
        && i64::from(tip.y)
            .saturating_sub(i64::from(stop.y))
            .saturating_abs()
            <= reach
}

/// How far two routes run together from their starts: to where they part, less the corner
/// that begins there.
fn together(a: &[Point], b: &[Point], radius: i64) -> i64 {
    let way = |from: Point, to: Point| {
        let (dx, dy) = (
            i64::from(to.x).saturating_sub(i64::from(from.x)),
            i64::from(to.y).saturating_sub(i64::from(from.y)),
        );
        (
            (dx.signum(), dy.signum()),
            dx.saturating_abs().saturating_add(dy.saturating_abs()),
        )
    };
    if a.first() != b.first() {
        return 0;
    }
    let legs = |points: &[Point]| -> Vec<((i64, i64), i64)> {
        points
            .iter()
            .zip(points.iter().skip(1))
            .map(|(&from, &to)| way(from, to))
            .collect()
    };
    let (a, b) = (legs(a), legs(b));
    let mut shared = 0_i64;
    for (i, (&(one, length), &(two, other))) in a.iter().zip(&b).enumerate() {
        if one != two {
            // They part at a corner already passed.
            return if i == 0 {
                0
            } else {
                sub(shared, radius).max(0)
            };
        }
        shared = add(shared, length.min(other));
        if length != other {
            // One turns, or ends, on the other's leg.
            let turns = if length < other { &a } else { &b };
            let on = turns.len() > i.saturating_add(1);
            return if on {
                sub(shared, radius).max(0)
            } else {
                shared
            };
        }
    }
    shared
}

/// The point so far along a route from its start.
fn point_at(points: &[Point], distance: i64) -> Option<Point> {
    let mut left = distance;
    for (&from, &to) in points.iter().zip(points.iter().skip(1)) {
        let (dx, dy) = (
            i64::from(to.x).saturating_sub(i64::from(from.x)),
            i64::from(to.y).saturating_sub(i64::from(from.y)),
        );
        let length = dx.saturating_abs().saturating_add(dy.saturating_abs());
        if left <= length {
            return Some(point((
                add(i64::from(from.x), dx.signum().saturating_mul(left)),
                add(i64::from(from.y), dy.signum().saturating_mul(left)),
            )));
        }
        left = sub(left, length);
    }
    None
}

/// The first two plans (as indexes) whose routes break a rule of the checker; the second is
/// absent when one route breaks it against a box or a label.
fn conflict(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    out: &Out,
    edges: Vec<Edge>,
    routed: &[usize],
    plans: &[Plan<'_>],
) -> Result<Option<(usize, Option<usize>)>, Vec<Diagnostic>> {
    let scene = scene::scene(measured, arrangement, out.items.clone(), edges);
    let admitted = admit(scene).map_err(|refusal| {
        vec![of_file(
            measured.figure,
            Code::I001,
            format!("Routing built a scene that is not well formed: {refusal:?}."),
        )]
    })?;
    let plan_of = |item: usize| {
        let edge = out.items.get(item)?.edge?;
        routed.get(edge).copied()
    };
    let found = check(&admitted)
        .into_iter()
        .filter(|f| {
            matches!(
                f.rule,
                Rule::EdgeThroughBox | Rule::EdgeOverlap | Rule::EdgeOverLabel | Rule::RouteBroken
            )
        })
        .find_map(|f| {
            let a = plan_of(f.a);
            let b = f.b.and_then(plan_of).filter(|&b| Some(b) != a);
            let a = a?;
            // A route through waypoints stays as written: another moves out of its way if it
            // can, and the checker judges the rest.
            let written = |p: usize| plans.get(p).is_some_and(|plan| plan.met.is_some());
            let other = |p: usize| {
                plans.get(p).is_some_and(|plan| {
                    plan.met.is_none() && plan.chosen.saturating_add(1) < plan.ways.len()
                })
            };
            if written(a) || b.is_some_and(written) {
                let moved = [Some(a), b].into_iter().flatten().find(|&p| other(p));
                moved.map(|p| (p, None))
            } else {
                Some((a, b))
            }
        });
    Ok(found)
}

fn misfit(
    measured: &Measured<'_>,
    grid: Option<&Name>,
    columns: bool,
    gap: usize,
    size: i64,
    least: i64,
) -> Diagnostic {
    let axis = if columns { "Column" } else { "Row" };
    let of = grid.map_or_else(|| "the figure".to_owned(), |name| format!("'{name}'"));
    let short = sub(least, size);
    let mut diagnostic = Diagnostic::new(
        Code::G010,
        format!(
            "{axis} gap {} of {of} is fixed {} units short of what runs through it, \
             which needs {}.",
            gap.saturating_add(1),
            needed(short),
            needed(least),
        ),
    );
    if let Some(spec) = fixed_gap(measured, grid, columns, gap) {
        let set = format!(" (set here: {} = {})", spec.path, written(size));
        diagnostic.message = overrides::set_here(&diagnostic.message, &set);
        let item = grid.map(|name| ItemRef::Box(name.clone()));
        diagnostic.subjects.push(
            measured
                .figure
                .subject(item.as_ref(), &spec.path, spec.span),
        );
    }
    let measurements = &mut diagnostic.measurements;
    measurements.set("content", Units(to_i32(least)));
    measurements.set("fixed", Units(to_i32(size)));
    measurements.set("shortfall", Units(to_i32(short)));
    diagnostic
}

/// The items that are containers holding an end of `edge`: those its label may stand in, as its
/// line may run through them. Any other box is in its way.
fn containers(measured: &Measured<'_>, out: &Out, edge: &EdgeDecl) -> BTreeSet<usize> {
    let holders: BTreeSet<&Name> = [&edge.from.value, &edge.to.value]
        .into_iter()
        .flat_map(|end| {
            std::iter::successors(measured.figure.parent_of(end), |name| {
                measured.figure.parent_of(name)
            })
        })
        .collect();
    (0..out.items.len())
        .filter(|&i| {
            // A container's symbol goes by its name too, and holds nothing.
            out.items.get(i).is_some_and(|item| item.role == Role::Box)
                && matches!(out.what(i), Some(ItemRef::Box(name)) if holders.contains(name))
        })
        .collect()
}

/// What the labels of a plan's line keep out of. Where keeping out of the padding leaves a
/// figure the checker refuses, and for a label the author offsets from its place, they are
/// placed as if there were none.
fn border_of(arrangement: &Arrangement, plan: &Plan<'_>) -> Border {
    if plan.tight || plan.decl.label_offset.is_some() {
        Border::default()
    } else {
        arrangement.border
    }
}

/// The labels wanted next to the ends of a plan's route.
fn ends_of<'a>(
    measured: &'a Measured<'_>,
    arrangement: &Arrangement,
    plan: &Plan<'_>,
    (edge, points): (usize, &'a [(i64, i64)]),
) -> Vec<labels::Wanted<'a>> {
    let pen = plan.pen;
    [false, true]
        .into_iter()
        .filter_map(|to| {
            let text = measured.ends.get(&(plan.number, to))?;
            Some(labels::Wanted {
                text,
                color: plan.color.text,
                edge,
                number: plan.number,
                points,
                leg: 0,
                home: None,
                forced: None,
                end: Some(to),
                stroke: pen.width,
                gap: pen.label_gap,
                margin: pen.label_margin,
                head: pen.head_length,
                tail: pen.tail_length,
                border: border_of(arrangement, plan),
                side: None,
            })
        })
        .collect()
}

/// The canvas grown to keep the margin and padding right of and below the lines: a line round
/// the outside has them as a box does. A line through waypoints is given the margin alone, and a
/// waypoint outside the canvas does not grow it: it is more likely a slip than a wish, and the
/// checker reports it.
fn around_lines(
    arrangement: &Arrangement,
    margin: crate::place::Sides,
    plans: &[Plan<'_>],
    geometry: &Geometry,
) -> Rect {
    let canvas = arrangement.canvas;
    let (right, bottom) = (i64::from(canvas.x1), i64::from(canvas.y1));
    let mut grown = canvas;
    for (plan, points) in plans.iter().zip(&geometry.points) {
        let authored = plan.decl.via.is_some();
        let keep = if authored { margin } else { arrangement.border };
        for &(x, y) in points.iter().flatten() {
            if x < right || !authored {
                grown.x1 = grown.x1.max(to_i32(up_whole(add(x, keep.right))));
            }
            if y < bottom || !authored {
                grown.y1 = grown.y1.max(to_i32(up_whole(add(y, keep.bottom))));
            }
        }
    }
    grown
}

/// How far right and down the figure is moved, its title aside, so that no line and no label of
/// an edge stands in the margin or padding on the left or at the top. Nothing is moved where an
/// edge has waypoints, which are places on the canvas.
fn short_of_room(out: &Out, border: Border, plans: &[Plan<'_>], geometry: &Geometry) -> (i32, i32) {
    if plans.iter().any(|p| p.decl.via.is_some()) {
        return (0, 0);
    }
    let points = || geometry.points.iter().flatten().flatten();
    let labels = || {
        out.items
            .iter()
            .filter(|item| item.role == Role::Label && item.edge.is_some())
    };
    let reach = |line: Option<i64>, label: Option<i64>| {
        to_i32(up_whole(
            line.into_iter().chain(label).max().unwrap_or(0).max(0),
        ))
    };
    (
        reach(
            points().map(|&(x, _)| sub(border.left, x)).max(),
            labels()
                .map(|l| sub(border.left, i64::from(l.slot.x0)))
                .max(),
        ),
        reach(
            points().map(|&(_, y)| sub(border.top, y)).max(),
            labels()
                .map(|l| sub(border.top, i64::from(l.slot.y0)))
                .max(),
        ),
    )
}

/// The labels of a line's ends need legs long enough beside them: where a leg at a labelled end
/// is too short, the gap its box faces there grows. A straight line shares one leg between both
/// ends and the label in the middle; a bent one has about half the gap at each end.
fn room_for_ends(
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

/// Puts every edge's label beside its route, in the order of the edges.
fn label(
    measured: &Measured<'_>,
    arrangement: &mut Arrangement,
    out: &mut Out,
    plans: &[Plan<'_>],
    geometry: &Geometry,
    routed: &[usize],
) -> Result<(), Vec<Diagnostic>> {
    let mut found = Vec::new();
    let margin = crate::place::Sides::new(measured.kit.spacing.margin, 0);
    let mut canvas = around_lines(arrangement, margin, plans, geometry);
    let mut nudged = Vec::new();
    let mut sides: BTreeMap<usize, (Option<bool>, bool)> = BTreeMap::new();
    for (edge, &p) in routed.iter().enumerate() {
        let Some(plan) = plans.get(p) else { continue };
        let (Some(text), Some(Some(points)), Some(&(leg, home))) = (
            measured.labels.get(&plan.number),
            geometry.points.get(p),
            geometry.homes.get(&p),
        ) else {
            continue;
        };
        let count = points.len().saturating_sub(1);
        let forced = plan
            .decl
            .label_at
            .as_ref()
            .map(|at| (at, at.value.get().saturating_sub(1)));
        if let Some((at, leg)) = forced
            && leg >= count
        {
            let mut diagnostic = Diagnostic::new(
                Code::S013,
                format!(
                    "{} is {}, and the route has {count} leg{}, counted from 1 at 'from'.",
                    at.path,
                    at.value.get(),
                    if count == 1 { "" } else { "s" }
                ),
            );
            let item = ItemRef::EdgeLabel(plan.number);
            diagnostic
                .subjects
                .push(measured.figure.subject(Some(&item), &at.path, at.span));
            found.push(diagnostic);
            continue;
        }
        let pen = plan.pen;
        let wanted = labels::Wanted {
            text,
            color: plan.color.text,
            edge,
            number: plan.number,
            points,
            leg,
            home,
            forced: forced.map(|(_, leg)| leg),
            stroke: pen.width,
            gap: pen.label_gap,
            margin: pen.label_margin,
            head: pen.head_length,
            tail: pen.tail_length,
            end: None,
            border: border_of(arrangement, plan),
            side: None,
        };
        let containers = containers(measured, out, plan.decl);
        let ends = ends_of(measured, arrangement, plan, (edge, points));
        let mut wanted = wanted;
        if !ends.is_empty() && !plan.tight {
            let within = |i| containers.contains(&i);
            let (side, ends_first) = labels::together(out, &within, canvas, &wanted, &ends);
            sides.insert(plan.number, (side, ends_first));
            wanted.side = side;
            if ends_first {
                for end in &ends {
                    labels::place(out, &within, &mut canvas, end);
                }
            }
        }
        let index = out.items.len();
        labels::place(out, &|i| containers.contains(&i), &mut canvas, &wanted);
        if let Some(offset) = &plan.decl.label_offset
            && out.items.len() > index
        {
            let by = (i64::from(offset.value.x), i64::from(offset.value.y));
            nudged.push(((index, pen.label_margin), by, containers));
        }
    }
    // The labels of the ends go in once every edge's own label has its place, but for those of
    // a line whose ends had to go first.
    for (edge, &p) in routed.iter().enumerate() {
        let (Some(plan), Some(Some(points))) = (plans.get(p), geometry.points.get(p)) else {
            continue;
        };
        let chosen = sides.get(&plan.number).copied();
        for wanted in ends_of(measured, arrangement, plan, (edge, points)) {
            let wanted = match chosen {
                Some((_, true)) => continue,
                Some((side, false)) => labels::Wanted { side, ..wanted },
                None => wanted,
            };
            let containers = containers(measured, out, plan.decl);
            labels::place(out, &|i| containers.contains(&i), &mut canvas, &wanted);
        }
    }
    for (label, by, containers) in nudged {
        labels::nudge(out, &|i| containers.contains(&i), &mut canvas, label, by);
    }
    arrangement.canvas = canvas;
    if found.is_empty() { Ok(()) } else { Err(found) }
}

/// Places the figure with its edges. Return lines go round the nearest way and bends are
/// dear; where that leaves a figure the checker refuses and going without does not, the
/// figure is placed without. Then boxes with room in their rows are moved level with what
/// they are joined to, when that costs no crossing and no bend.
pub(crate) fn place(measured: &Measured<'_>, work: &mut u64) -> Result<Placed, Vec<Diagnostic>> {
    let placed = with_stems(measured, &BTreeSet::new(), work);
    // The checker lets the lines of a stem meet anywhere. Where they part and meet again, they
    // are drawn apart instead, if that draws clean.
    let apart = placed.as_ref().map(meeting_again).unwrap_or_default();
    if apart.is_empty() || *work > ROUTING_LIMIT {
        return placed;
    }
    let mut spent = *work;
    match with_stems(measured, &apart, &mut spent) {
        Ok(other) if passes(&other) && meeting_again(&other).is_empty() => {
            *work = spent;
            Ok(other)
        }
        _ => placed,
    }
}

/// The edges of stems whose lines, having left each other, meet again.
fn meeting_again(placed: &Placed) -> BTreeSet<usize> {
    let mut lines: Vec<(u32, usize, &[Point])> = Vec::new();
    for edge in &placed.scene().edges {
        let Some(trunk) = edge.trunk else { continue };
        let Some(&ItemRef::Edge(number)) = placed.items().get(edge.first) else {
            continue;
        };
        let route = placed.drawing().ops.iter().find_map(|op| {
            if let OpKind::Route { points, .. } = &op.kind
                && op.item == edge.first
            {
                Some(points.as_slice())
            } else {
                None
            }
        });
        if let Some(points) = route {
            lines.push((trunk, number, points));
        }
    }
    let mut found = BTreeSet::new();
    for (i, &(trunk, number, points)) in lines.iter().enumerate() {
        for &(of, other, others) in lines.iter().skip(i.saturating_add(1)) {
            if of == trunk && cross_after_parting(points, others) {
                found.extend([number, other]);
            }
        }
    }
    found
}

/// Whether two routes that may start or end together touch again after they part.
fn cross_after_parting(one: &[Point], other: &[Point]) -> bool {
    let whole = |p: &[Point]| -> Vec<(i64, i64)> {
        p.iter().map(|p| (i64::from(p.x), i64::from(p.y))).collect()
    };
    let (mut a, mut b) = (whole(one), whole(other));
    // Where they part, from the start they share or from the end.
    let mut partings = Vec::new();
    for _ in 0..2 {
        if a.first() == b.first() {
            part(&mut a, &mut b);
            partings.extend(a.first().filter(|&p| Some(p) == b.first()).copied());
        }
        a.reverse();
        b.reverse();
    }
    let legs = |p: &[(i64, i64)]| -> Vec<((i64, i64), (i64, i64))> {
        p.iter().copied().zip(p.iter().copied().skip(1)).collect()
    };
    let over = |(a, b): ((i64, i64), (i64, i64)), (c, d): ((i64, i64), (i64, i64))| {
        a.0.min(b.0) <= c.0.max(d.0)
            && c.0.min(d.0) <= a.0.max(b.0)
            && a.1.min(b.1) <= c.1.max(d.1)
            && c.1.min(d.1) <= a.1.max(b.1)
    };
    // Where they part they still touch: a shared corner is no meeting.
    let ends = |(from, to): ((i64, i64), (i64, i64)), p| from == p || to == p;
    legs(&a).into_iter().any(|x| {
        legs(&b)
            .into_iter()
            .any(|y| over(x, y) && !partings.iter().any(|&p| ends(x, p) && ends(y, p)))
    })
}

/// Takes off two routes that start together what they run together, leaving each to start
/// where they part.
fn part(a: &mut Vec<(i64, i64)>, b: &mut Vec<(i64, i64)>) {
    while let (Some(&from), Some(&x), Some(&y)) = (a.first(), a.get(1), b.get(1)) {
        let way = |to: (i64, i64)| (sub(to.0, from.0).signum(), sub(to.1, from.1).signum());
        if way(x) != way(y) {
            break;
        }
        let far = |to: (i64, i64)| add(sub(to.0, from.0).abs(), sub(to.1, from.1).abs());
        let near = if far(x) <= far(y) { x } else { y };
        for (route, end) in [(&mut *a, x), (&mut *b, y)] {
            if end == near {
                route.remove(0);
            } else if let Some(first) = route.first_mut() {
                *first = near;
            }
        }
    }
}

/// The layout, with the edges of `apart` in no stem.
fn with_stems(
    measured: &Measured<'_>,
    apart: &BTreeSet<usize>,
    work: &mut u64,
) -> Result<Placed, Vec<Diagnostic>> {
    let grids: Vec<_> = measured
        .grids
        .iter()
        .map(|&(container, grid)| (container, grid.areas.value.areas()))
        .collect();
    let mut forks = fork::find(
        measured.figure,
        &grids,
        |edge| edge_color(measured, edge).map(|c| c.line),
        |name| outline::shape_of(measured, name) == BoxShape::Diamond,
    );
    forks.retain(|fork| fork.edges.is_disjoint(apart));
    let joins: Vec<Fork>;
    (joins, forks) = forks.into_iter().partition(|fork| fork.joins);
    let mut placed = with_forks(measured, &mut forks, apart, work);
    let Some(mut fewest) = placed
        .as_ref()
        .ok()
        .filter(|p| passes(p))
        .map(|p| shape_of(p).0)
    else {
        // Without the joins the checker refuses the figure: with them it may not.
        forks.extend(joins);
        let mut spent = *work;
        return match choose(measured, &forks, apart, &mut spent) {
            Ok(joined) if passes(&joined) => {
                *work = spent;
                Ok(joined)
            }
            _ => placed,
        };
    };
    // A join makes a figure calmer or it is not made: one that costs a crossing is given up as a
    // whole. All of them are tried, and where that fails, one after the other.
    let mut one_by_one = Vec::new();
    if joins.len() > 1 {
        one_by_one.extend(joins.iter().map(|join| vec![join.clone()]));
    }
    for more in std::iter::once(joins).chain(one_by_one) {
        let all = more.len() > 1;
        if more.is_empty() {
            break;
        }
        let kept = forks.len();
        forks.extend(more);
        // What a refused attempt took is not held against the next.
        let mut spent = *work;
        let joined = choose(measured, &forks, apart, &mut spent);
        let crossings = joined
            .as_ref()
            .ok()
            .filter(|p| passes(p))
            .map(|p| shape_of(p).0);
        if let Some(crossings) = crossings.filter(|&n| n <= fewest) {
            (placed, fewest) = (joined, crossings);
            *work = spent;
            if all {
                break;
            }
        } else {
            forks.truncate(kept);
        }
    }
    placed
}

/// The layout with those of these forks that it can have, which are the ones left in `forks`.
fn with_forks(
    measured: &Measured<'_>,
    forks: &mut Vec<Fork>,
    apart: &BTreeSet<usize>,
    work: &mut u64,
) -> Result<Placed, Vec<Diagnostic>> {
    // Where a box covers every target of its fork and straight lines reach them all without
    // the stem, they stay as they are.
    if forks.iter().any(|f| f.beside) {
        let mut spent = *work;
        let apart = choose(measured, &[], apart, &mut spent);
        if let Ok(apart) = &apart
            && passes(apart)
        {
            forks.retain(|f| !(f.beside && straight(apart, &f.edges)));
        }
        if forks.is_empty() {
            *work = spent;
            return apart;
        }
    }
    // A fork shares its stem or does not: where the checker refuses the figure with all of
    // them, one is given up as a whole, and then all.
    for given_up in std::iter::once(None).chain((0..forks.len()).map(Some)) {
        if forks.is_empty() || (forks.len() == 1 && given_up.is_some()) {
            break;
        }
        let out = given_up.map(|i| forks.remove(i));
        // What a refused attempt took is not held against the next.
        let mut spent = *work;
        let placed = choose(measured, forks, apart, &mut spent);
        if placed.as_ref().is_ok_and(passes) {
            *work = spent;
            return placed;
        }
        if let (Some(i), Some(out)) = (given_up, out) {
            forks.insert(i, out);
        }
    }
    forks.clear();
    choose(measured, &[], apart, work)
}

/// Whether each of these edges is one straight line.
fn straight(placed: &Placed, edges: &BTreeSet<usize>) -> bool {
    let lines = placed.scene().edges.iter().filter(|edge| {
        edge.count == 1
            && matches!(
                placed.items().get(edge.first),
                Some(ItemRef::Edge(number)) if edges.contains(number)
            )
    });
    lines.count() == edges.len()
}

/// The layout of a figure with these forks.
fn choose(
    measured: &Measured<'_>,
    forks: &[Fork],
    apart: &BTreeSet<usize>,
    work: &mut u64,
) -> Result<Placed, Vec<Diagnostic>> {
    // Each way of choosing is tried with room and care for labels (air beside upright ones, the
    // padding kept, one side for the three of a line) and, where the checker refuses that,
    // without: none of these refuses a figure.
    let mut kind = Kind::default();
    let mut placed = place_as(measured, forks, apart, kind, None, work);
    let labelled = measured
        .figure
        .edges
        .iter()
        .any(|e| e.label.is_some() || e.from_label.is_some() || e.to_label.is_some());
    for (plain, hugs) in [(false, false), (false, true), (true, true)] {
        for tight in [false, true] {
            if placed.as_ref().is_ok_and(passes) || *work > ROUTING_LIMIT {
                break;
            }
            let other = Kind { plain, hugs, tight };
            if other == Kind::default() || (tight && !labelled) {
                continue;
            }
            match place_as(measured, forks, apart, other, None, work) {
                Ok(found) if passes(&found) => (placed, kind) = (Ok(found), other),
                _ => {}
            }
        }
    }
    if *work > ROUTING_LIMIT {
        return placed;
    }
    // Gaps pinned at the sizes of a figure whose boxes stand level may only fit that figure:
    // it is tried whether or not the other passes.
    let first = placed.as_ref().ok().filter(|p| passes(p));
    let mut moved = false;
    match place_as(measured, forks, apart, kind, Some(&mut moved), work) {
        Ok(level) if moved && passes(&level) && first.is_none_or(|f| no_worse(&level, f)) => {
            Ok(level)
        }
        _ => placed,
    }
}

/// How the ways of a figure are chosen.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
struct Kind {
    /// Without the preference for the side a line comes from.
    plain: bool,
    /// Straight lines may come as near a corner as a port may.
    hugs: bool,
    /// Labels get what keeps them clear, and no more.
    tight: bool,
}

/// Whether `a` has no more crossings than `b`, and no more legs.
fn no_worse(a: &Placed, b: &Placed) -> bool {
    let (crossings, legs) = shape_of(a);
    let (most, longest) = shape_of(b);
    crossings <= most && legs <= longest
}

/// A line that was to run straight between two boxes which are level no longer, one well
/// above the other, turns once instead: it leaves sideways and enters from below or above.
fn turn_up(arrangement: &Arrangement, plans: &mut [Plan<'_>]) {
    // A row takes no line from above or below.
    for plan in plans.iter_mut().filter(|plan| plan.rows[1].is_none()) {
        let straight = plan
            .ways
            .iter()
            .find(|w| w.shape == Shape::Straight && sideways(w.leave));
        let Some(&way) = straight else { continue };
        let from = frame(arrangement, &plan.decl.from.value);
        let to = frame(arrangement, &plan.decl.to.value);
        let enter = if to.y1 < from.y0 {
            Side::S
        } else if to.y0 > from.y1 {
            Side::N
        } else {
            continue;
        };
        plan.ways.insert(
            0,
            Way {
                leave: way.leave,
                enter,
                shape: Shape::Elbow,
            },
        );
    }
}

/// The crossings of different lines, and the legs of all of them. Lines of one stem do not
/// cross where they part.
fn shape_of(placed: &Placed) -> (usize, usize) {
    let stem = |item: &Item| {
        let edge = placed.scene().edges.get(item.edge?)?;
        edge.trunk
    };
    let legs: Vec<_> = placed
        .scene()
        .items
        .iter()
        .filter(|i| i.role == Role::Segment)
        .map(|i| ((i.edge, stem(i)), i.rect))
        .collect();
    let level = |r: Rect| sub(i64::from(r.x1), r.x0.into()) >= sub(i64::from(r.y1), r.y0.into());
    let crossings = legs
        .iter()
        .enumerate()
        .flat_map(|(n, a)| legs.iter().skip(n.saturating_add(1)).map(move |b| (a, b)))
        .filter(|(((edge, stem), a), ((other, of), b))| {
            edge != other
                && (stem.is_none() || stem != of)
                && level(*a) != level(*b)
                && a.x0 < b.x1
                && b.x0 < a.x1
                && a.y0 < b.y1
                && b.y0 < a.y1
        })
        .count();
    (crossings, legs.len())
}

/// Whether the checker finds nothing in a placed figure.
fn passes(placed: &Placed) -> bool {
    admit(placed.scene().clone()).is_ok_and(|scene| check(&scene).is_empty())
}

fn place_as(
    measured: &Measured<'_>,
    forks: &[Fork],
    apart: &BTreeSet<usize>,
    Kind { plain, hugs, tight }: Kind,
    level: Option<&mut bool>,
    work: &mut u64,
) -> Result<Placed, Vec<Diagnostic>> {
    let mut plans = plans(measured, plain, forks, apart)?;
    for plan in &mut plans {
        plan.hugs = hugs;
        plan.tight = tight;
    }
    // The boxes a straight level line could join, and whether any box is to move for it.
    let level_lines: Vec<settle::Joined<'_>> = plans
        .iter()
        .filter_map(|plan| {
            let way = plan
                .ways
                .iter()
                .find(|w| w.shape == Shape::Straight && sideways(w.leave))?;
            Some([
                (&plan.decl.from.value, side_key(way.leave), plan.rows[0]),
                (&plan.decl.to.value, side_key(way.enter), plan.rows[1]),
            ])
        })
        .collect();
    let mut moved = false;
    let settles = level.is_some();
    let arrange = |demand: &Demand, held| measured.arrange(demand, held);
    let mut least = Demand::default();
    if settles {
        let (natural, _) = measured.arrange_grown(&least, false)?;
        least = settle::room(measured, &natural, &level_lines);
        let (mut arrangement, _) = measured.arrange_grown(&least, false)?;
        if settle::settle(measured, &mut arrangement, &level_lines) {
            turn_up(&arrangement, &mut plans);
        }
    }
    let mut lost = Vec::new();
    // The ways are chosen, and the gaps and box sizes settled, with no box nudged; then the
    // offsets are applied with those sizes held, so that a nudge moves nothing it does not
    // name. Only an edge that no longer fits takes another way.
    let mut held: Option<Demand> = None;
    // Every turn of the loop returns, moves a plan on to its next way, or holds the sizes; a
    // plan moves only forward until the offsets are applied, which happens once.
    loop {
        let (arrangement, found, demand, short) = if let Some(demand) = &held {
            let mut arrangement = arrange(demand, true)?;
            if settles {
                moved |= settle::settle(measured, &mut arrangement, &level_lines);
            }
            steer(measured, &arrangement, &mut plans, true)?;
            let found = geometry(measured, &arrangement, &plans, work);
            (arrangement, found, demand.clone(), Vec::new())
        } else {
            let mut demand = least.clone();
            let mut round = 0_usize;
            loop {
                // What the ways tried here ask for may be more than a pinned size has. They
                // are judged at the size they ask for all the same: a way that is then given
                // up takes its demand with it, and the pinned size is refused only if the ways
                // that stay need more.
                let (mut arrangement, short) = measured.arrange_grown(&demand, false)?;
                if settles {
                    moved |= settle::settle(measured, &mut arrangement, &level_lines);
                }
                steer(measured, &arrangement, &mut plans, false)?;
                let found = geometry(measured, &arrangement, &plans, work);
                let mut more = demand.clone();
                more.cover(&found.need);
                round = round.saturating_add(1);
                if more == demand || round >= ROUNDS || *work > ROUTING_LIMIT {
                    break (arrangement, found, demand, short);
                }
                demand = more;
            }
        };
        if *work > ROUTING_LIMIT {
            return Err(over_limit(measured, lost));
        }
        // A waypoint may meet only the nudged box, so those are judged with the offsets.
        let waits = held.is_none() && nudged(measured);
        if !waits && held.is_none() {
            steer(measured, &arrangement, &mut plans, true)?;
        }
        if held.is_none() && !found.misfits.is_empty() {
            return Err(found
                .misfits
                .iter()
                .map(|(grid, columns, gap, size, least)| {
                    misfit(measured, grid.as_ref(), *columns, *gap, *size, *least)
                })
                .collect());
        }
        let judged = |plan: &Plan<'_>| {
            plan.way()
                .is_some_and(|w| !(waits && w.shape == Shape::Via))
        };

        let stuck: Vec<usize> = plans
            .iter()
            .enumerate()
            .filter(|(p, plan)| {
                judged(plan)
                    && found.points.get(*p).is_some_and(|points| {
                        points.as_ref().is_none_or(|points| {
                            held.is_some() && unroomed(plan, &arrangement, points)
                        })
                    })
            })
            .map(|(p, _)| p)
            .collect();
        if !stuck.is_empty() {
            for p in stuck {
                if !advance(measured, &mut plans, p, &mut lost) {
                    return Err(if short.is_empty() {
                        no_progress(measured)
                    } else {
                        short
                    });
                }
            }
            continue;
        }

        if let Some((early, late, name, side)) = crowded(measured, &plans) {
            let movable = |p: usize| {
                plans
                    .get(p)
                    .is_some_and(|plan| plan.chosen.saturating_add(1) < plan.ways.len())
            };
            let which = if movable(late) {
                Some(late)
            } else {
                Some(early).filter(|&p| movable(p))
            };
            if let Some(p) = which {
                if !advance(measured, &mut plans, p, &mut lost) {
                    return Err(no_progress(measured));
                }
            } else {
                let holder = plans.get(early).map_or(0, |plan| plan.number);
                if let Some(plan) = plans.get_mut(late) {
                    plan.chosen = plan.ways.len();
                    let why = Full::Held { name, side, holder };
                    lost.push(no_place(measured, plan, &why));
                }
            }
            continue;
        }

        let routed: Vec<usize> = plans
            .iter()
            .enumerate()
            .filter(|(_, plan)| plan.way().is_some())
            .map(|(p, _)| p)
            .collect();
        let (mut out, indexes) = scene::boxes(measured, &arrangement)?;
        let neutral = measured.kit.neutral.line;
        let edges = draw(&mut out, &indexes, &plans, &found, neutral);
        if out.items.len() > tympan_kernel::scene::ITEM_LIMIT {
            return Err(vec![of_file(
                measured.figure,
                Code::S016,
                format!(
                    "The figure draws {} items; the most is {}.",
                    out.items.len(),
                    tympan_kernel::scene::ITEM_LIMIT
                ),
            )]);
        }
        let clash = conflict(measured, &arrangement, &out, edges.clone(), &routed, &plans)?;
        if clash.is_none() && !short.is_empty() {
            return Err(short);
        }
        match clash {
            Some((a, b)) => {
                let movable = |p: usize| {
                    // A loop's other corners are for when it cannot be drawn: in a collision
                    // the other edge gives way first.
                    plans.get(p).is_some_and(|plan| {
                        plan.chosen.saturating_add(1) < plan.ways.len()
                            && plan.decl.from.value != plan.decl.to.value
                    })
                };
                let (early, late) = b.map_or((a, a), |b| (a.min(b), a.max(b)));
                let which = if !movable(late) && movable(early) {
                    early
                } else {
                    late
                };
                if !advance(measured, &mut plans, which, &mut lost) {
                    return Err(no_progress(measured));
                }
            }
            None if waits => {
                // An offset may open a way that was shut.
                for plan in &mut plans {
                    if plan.way().is_none() {
                        plan.chosen = 0;
                    }
                }
                lost.clear();
                held = Some(demand);
            }
            None if lost.is_empty() => {
                let mut arrangement = arrangement;
                label(
                    measured,
                    &mut arrangement,
                    &mut out,
                    &plans,
                    &found,
                    &routed,
                )?;
                let by = short_of_room(&out, arrangement.border, &plans, &found);
                if by != (0, 0) {
                    scene::moved(&mut arrangement, &mut out, by);
                }
                if let Some(level) = level {
                    *level = moved;
                }
                return scene::finish(measured, &arrangement, out, edges);
            }
            None => return without_edges(measured, &arrangement, lost),
        }
    }
}

/// Whether a route takes a lane the figure did not ask for and leaves the canvas: with the
/// sizes held, no room was made for it.
fn unroomed(plan: &Plan<'_>, arrangement: &Arrangement, points: &[(i64, i64)]) -> bool {
    let canvas = arrangement.canvas;
    plan.decl.lane.is_none()
        && plan
            .way()
            .is_some_and(|w| matches!(w.shape, Shape::Lane(_)))
        && points
            .iter()
            .any(|&(x, y)| x < 0 || y < 0 || x >= i64::from(canvas.x1) || y >= i64::from(canvas.y1))
}

/// The answer when finding the routes takes too long: what had no route by then, and that the
/// rest was not tried.
fn over_limit(measured: &Measured<'_>, mut lost: Vec<Diagnostic>) -> Vec<Diagnostic> {
    lost.push(of_file(
        measured.figure,
        Code::S016,
        format!(
            "Finding the routes of this figure takes more than the routing limit of {} million \
             steps, so routing stopped; edges not named here may have no route either. Split \
             the figure, or give long edges a lane or waypoints.",
            ROUTING_LIMIT.saturating_div(1_000_000)
        ),
    ));
    lost
}

/// Whether any box is nudged.
fn nudged(measured: &Measured<'_>) -> bool {
    measured.figure.boxes.iter().any(|b| b.offset.is_some())
}

/// The answer when edges have no route. If nudged boxes overlap or leave their place, that
/// is the fault to report, and the checker finds and measures it: the boxes alone are
/// returned, which cannot pass. Otherwise the lost edges are the answer.
fn without_edges(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    lost: Vec<Diagnostic>,
) -> Result<Placed, Vec<Diagnostic>> {
    if !nudged(measured) || !measured.figure.allows.is_empty() {
        return Err(lost);
    }
    let (out, _) = scene::boxes(measured, arrangement)?;
    let alone = scene::scene(measured, arrangement, out.items.clone(), Vec::new());
    let broken = admit(alone).is_ok_and(|scene| {
        check(&scene).iter().any(|f| {
            matches!(
                f.rule,
                Rule::OutsideCanvas | Rule::OutsideParent | Rule::BoxOverlap
            )
        })
    });
    if broken {
        scene::finish(measured, arrangement, out, Vec::new())
    } else {
        Err(lost)
    }
}

/// Finds where each route through waypoints meets its boxes in this arrangement, and when
/// `strict`, refuses what cannot be drawn: a waypoint that no straight leg reaches, a port
/// off its side, or a leg too short for what it carries.
fn steer(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    plans: &mut [Plan<'_>],
    strict: bool,
) -> Result<(), Vec<Diagnostic>> {
    let mut found = Vec::new();
    let figure = measured.figure;
    for plan in plans {
        let decl = plan.decl;
        let pen = plan.pen;
        let ends = [(&decl.from, &decl.from_port), (&decl.to, &decl.to_port)];
        let inset = |name: &Name| {
            let style = measured.boxes.get(name).map(|b| b.style);
            up_whole(style.map_or(0, |s| i64::from(s.radius.max(s.stroke)))).max(2 * UNIT)
        };
        // A port the figure places must be on its side, clear of the corners.
        for (end, port) in ends {
            let Some(port) = port.as_ref().filter(|_| strict) else {
                continue;
            };
            let r = frame(arrangement, &end.value);
            let Some(at) = overrides::port_at(extent(r, port.value.side), port.value.at) else {
                continue;
            };
            if let Err(beyond) = overrides::on_side(r, port.value.side, inset(&end.value), at) {
                let message = format!(
                    "{} = \"{}\" puts the port {} units past the part of that side of '{}' \
                     a line may meet; the corners are kept clear.",
                    port.path,
                    overrides::port_text(port.value),
                    needed(beyond),
                    end.value
                );
                let at = (port.path.as_str(), port.span);
                let mut d = overrides::on_edge(figure, plan.number, Code::G009, at, message);
                overrides::measure(&mut d, "beyond", beyond);
                found.push(d);
            }
        }
        let Some(via) = &decl.via else { continue };
        let (Some(first), Some(last)) = (via.value.first(), via.value.last()) else {
            continue;
        };
        let at = (via.path.as_str(), via.span);
        let mut meet = |target: bool, point: &Point| {
            let (end, port) = if target { ends[1] } else { ends[0] };
            let r = frame(arrangement, &end.value);
            let point = (i64::from(point.x), i64::from(point.y));
            let port = port.as_ref().map(|p| p.value);
            let met = match plan.row_on(target, r) {
                Some(row) => overrides::met_row(&end_name(decl, target), r, point, row, port),
                None => overrides::met(&end.value, r, point, port),
            };
            match met {
                Ok(met) => match overrides::on_side(r, met.side, inset(&end.value), met.at) {
                    Ok(()) => Some(met),
                    Err(beyond) => {
                        let message = format!(
                            "{} meets '{}' {} units too near a corner; the corners are kept \
                             clear.",
                            via.path,
                            end.value,
                            needed(beyond)
                        );
                        let mut d =
                            overrides::on_edge(figure, plan.number, Code::G009, at, message);
                        overrides::measure(&mut d, "beyond", beyond);
                        found.push(d);
                        None
                    }
                },
                Err((why, off)) => {
                    let message = format!("{} cannot be drawn: {why}.", via.path);
                    let mut d = overrides::on_edge(figure, plan.number, Code::S017, at, message);
                    overrides::measure(&mut d, "off", off);
                    found.push(d);
                    None
                }
            }
        };
        let (from, to) = (meet(false, first), meet(true, last));
        // Placeholders keep the plan routed while the gaps settle without offsets. A plan
        // that has been given up stays so: only the offsets coming in bring it back.
        let (Some(from), Some(to)) = (from, to) else {
            plan.met = None;
            if let Some(way) = plan.ways.first_mut() {
                way.shape = Shape::Via;
            }
            continue;
        };
        plan.met = Some((from, to));
        if let Some(way) = plan.ways.first_mut() {
            (way.leave, way.enter) = (from.side, to.side);
        }
        if !strict {
            continue;
        }
        let on = |name: &Name, met: overrides::Met| {
            let line = border(frame(arrangement, name), met.side);
            if sideways(met.side) {
                (line, met.at)
            } else {
                (met.at, line)
            }
        };
        let through = via.value.iter().map(|p| (i64::from(p.x), i64::from(p.y)));
        let all: Vec<_> = std::iter::once(on(&decl.from.value, from))
            .chain(through)
            .chain(std::iter::once(on(&decl.to.value, to)))
            .collect();
        let corners = overrides::corners(&all);
        let legs = corners.len().saturating_sub(1);
        let length = |pair: Option<&[(i64, i64)]>| match pair {
            Some([a, b]) => sub(a.0, b.0)
                .saturating_abs()
                .saturating_add(sub(a.1, b.1).saturating_abs()),
            _ => 0,
        };
        let head = (length(corners.windows(2).last()), pen.head_leg(legs));
        let tail = (length(corners.windows(2).next()), pen.tail_leg());
        let tail = (legs > 1).then_some(("first leg, where it turns,", tail));
        for (which, (has, needs)) in
            std::iter::once(("last leg, for the arrowhead,", head)).chain(tail)
        {
            if has < needs {
                let short = sub(needs, has);
                let message = format!(
                    "The {which} of {} is {} units, {} short of the {} it needs.",
                    via.path,
                    there(has),
                    needed(short),
                    needed(needs)
                );
                let mut d = overrides::on_edge(figure, plan.number, Code::G010, at, message);
                overrides::measure(&mut d, "shortfall", short);
                found.push(d);
            }
        }
    }
    // Before the offsets are applied nothing is refused: a waypoint may meet only the nudged
    // box.
    if strict && !found.is_empty() {
        Err(found)
    } else {
        Ok(())
    }
}

/// Two plans that end on a side that takes one line, the earlier first; lines of one trunk are
/// one line where both leave by it or both arrive.
fn crowded<'a>(
    measured: &Measured<'_>,
    plans: &[Plan<'a>],
) -> Option<(usize, usize, &'a Name, Side)> {
    let mut taken: BTreeMap<(&Name, u8, Option<i64>), (usize, bool)> = BTreeMap::new();
    for (p, plan) in plans.iter().enumerate() {
        let Some(way) = plan.way().filter(|w| w.shape != Shape::Via) else {
            continue;
        };
        for (name, side, arrives, row) in [
            (&plan.decl.from.value, way.leave, false, plan.rows[0]),
            (&plan.decl.to.value, way.enter, true, plan.rows[1]),
        ] {
            // A row takes one line on each side.
            if row.is_none() && !outline::single(measured, name, side) {
                continue;
            }
            let (first, first_arrives) = *taken
                .entry((name, side_key(side), row))
                .or_insert((p, arrives));
            let trunk = |q: usize| plans.get(q).and_then(|plan| plan.trunk.as_ref());
            let shared = matches!((trunk(first), trunk(p)), (Some(a), Some(b)) if a == b);
            // One end of one edge is no second line; both ends of a self-loop are.
            if (first, first_arrives) != (p, arrives) && !(shared && first_arrives == arrives) {
                return Some((first, p, name, side));
            }
        }
    }
    None
}

/// Why the outline of a box leaves a line nowhere to end.
enum Full<'a> {
    /// The side takes one line, and the edge of that number has it.
    Held {
        name: &'a Name,
        side: Side,
        holder: usize,
    },
    /// The sides the line could use, which take no line.
    Shut { name: &'a Name, sides: Vec<Side> },
}

/// The box and the sides that shut out every way of a line between `from` and `to`: the end
/// whose box refuses more of the sides tried.
fn shut_sides<'a>(
    measured: &Measured<'_>,
    from: &'a Name,
    to: &'a Name,
    tried: &[(Side, Side)],
) -> Full<'a> {
    let refused = |name: &Name, sides: &mut dyn Iterator<Item = Side>| {
        let mut shut: Vec<Side> = Vec::new();
        for side in sides {
            let takes = if from == to {
                outline::spread(measured, name, side)
            } else {
                outline::open(measured, name, side)
            };
            if !takes && !shut.contains(&side) {
                shut.push(side);
            }
        }
        shut.sort_by_key(|&side| side_key(side));
        shut
    };
    let leaving = refused(from, &mut tried.iter().map(|way| way.0));
    let entering = refused(to, &mut tried.iter().map(|way| way.1));
    let (name, sides) = if entering.len() >= leaving.len() {
        (to, entering)
    } else {
        (from, leaving)
    };
    Full::Shut { name, sides }
}

fn worded(side: Side) -> &'static str {
    match side {
        Side::N => "top (`n`)",
        Side::E => "right (`e`)",
        Side::S => "bottom (`s`)",
        Side::W => "left (`w`)",
    }
}

/// The outlines of an edge's boxes leave its line nowhere to end.
fn no_place(measured: &Measured<'_>, plan: &Plan<'_>, why: &Full<'_>) -> Diagnostic {
    let name = match why {
        Full::Held { name, .. } | Full::Shut { name, .. } => *name,
    };
    let end = if *name == plan.decl.from.value {
        &plan.decl.from
    } else {
        &plan.decl.to
    };
    let target = *name != plan.decl.from.value;
    let row = plan.decl.row(target);
    let shape = if row.is_some() {
        "row"
    } else {
        outline::shape_of(measured, name).name()
    };
    let id = |n: usize| measured.figure.report_id(&ItemRef::Edge(n));
    let (reason, trunk) = match why {
        Full::Held { side, holder, .. } => (
            format!(
                "its {} side takes one line, {} has it, and no other side is left",
                worded(*side),
                id(*holder)
            ),
            format!(" share a trunk with {},", id(*holder)),
        ),
        Full::Shut { sides, .. } => {
            let named: Vec<&str> = sides.iter().map(|&side| worded(side)).collect();
            let what = match named.as_slice() {
                [one] => format!("its {one} side takes"),
                many => format!("its {} sides take", many.join(" and ")),
            };
            (format!("{what} no such line"), String::new())
        }
    };
    let advice = if plan.decl.by_row {
        "Arrange the areas so that another side faces the other box, or take the `->` off the \
         row and write an [[edge]], which can have a trunk."
            .to_owned()
    } else if plan.decl.from.value == plan.decl.to.value {
        "A loop's ends stand by a corner: give the box another shape, or leave the loop out."
            .to_owned()
    } else {
        format!(
            "Give another side by from_port or to_port,{trunk} or arrange the areas so that \
             another side faces the other box."
        )
    };
    let message = format!(
        "No place for {} on the {shape} '{}': {reason}. {advice}",
        id(plan.number),
        end_name(plan.decl, target)
    );
    let mut diagnostic = Diagnostic::new(Code::G017, message);
    let item = ItemRef::Edge(plan.number);
    diagnostic
        .subjects
        .push(measured.figure.subject(Some(&item), &end.path, end.span));
    diagnostic
}

/// Moves a plan to its next way, or gives it up: false if it had been given up already, which
/// no caller picks.
fn advance(
    measured: &Measured<'_>,
    plans: &mut [Plan<'_>],
    p: usize,
    lost: &mut Vec<Diagnostic>,
) -> bool {
    let Some(plan) = plans.get_mut(p).filter(|plan| plan.way().is_some()) else {
        return false;
    };
    plan.chosen = plan.chosen.saturating_add(1);
    if plan.way().is_none() {
        lost.push(no_route(measured, plan, true));
    }
    true
}

/// A turn of the placing loop that would leave everything as it was: it would be taken again
/// and again, so it ends the run instead.
fn no_progress(measured: &Measured<'_>) -> Vec<Diagnostic> {
    vec![of_file(
        measured.figure,
        Code::I001,
        "Routing picked a line it had already given up.".to_owned(),
    )]
}
