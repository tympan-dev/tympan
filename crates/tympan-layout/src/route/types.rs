//! Shared routing data structures, constants and port-table operations.
//!
//! - **Inputs:** edge declarations, kit edge styles and arranged box frames.
//! - **Outputs:** [`Plan`], [`Way`], [`Pen`], [`Sides`], [`Geometry`] and [`ROUTING_LIMIT`].
//! - **Preconditions:** none; every later routing phase builds on these types.

mod sides;

use std::collections::BTreeMap;

use tympan_kernel::Rect;
use tympan_model::figure::{Area, EdgeDecl, Lane, Side, TrackSpec};
use tympan_model::head::HeadKind;
use tympan_model::id::Name;
use tympan_model::kit::{ColorRole, EdgeStyle};

use crate::block::{add, even_up, rect, to_i32, up_whole};
use crate::grid::Demand;
use crate::overrides;
use crate::place::{Arrangement, Measured};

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

pub(super) use sides::Sides;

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
            .to_end
            .head
            .as_ref()
            .map_or_else(|| real(style).map(|_| HeadKind::Triangle), |h| h.value);
        let tail = decl.from_end.head.as_ref().and_then(|h| h.value);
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
