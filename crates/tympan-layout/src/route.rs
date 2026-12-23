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

use std::collections::{BTreeMap, BTreeSet};

use tympan_kernel::{Edge, Item, Rect, Role, Rule, admit, check};
use tympan_model::diag::{Code, Diagnostic, Units};
use tympan_model::drawing::{Op, OpKind, bends};
use tympan_model::figure::{Area, EdgeDecl, Port, Side, TrackSpec};
use tympan_model::geom::Point;
use tympan_model::id::{ItemRef, Name};
use tympan_model::kit::{EdgeStyle, Rgb8};
use tympan_model::placed::Placed;

use crate::block::{add, even_up, floor_whole, half, rect, sub, to_i32, up_whole};
use crate::channel::{Run, tracks};
use crate::grid::Demand;
use crate::of_file;
use crate::place::{Arrangement, Measured, shown};
use crate::ports::{Bearing, SidePorts, border, extent, opposite, side_key, sideways};
use crate::scene::{self, Out};

const UNIT: i64 = 1024;
/// How often the figure is arranged again before the demand is taken as settled.
const ROUNDS: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    Straight,
    Elbow,
    /// Through the gap with this index of the edge's grid.
    Channel(usize),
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
    /// Least distance between two ports of a side.
    apart: i64,
    /// Between the centre lines of two tracks.
    pitch: i64,
}

impl Pen {
    fn new(style: &EdgeStyle, lane_pitch: i32) -> Pen {
        let width = i64::from(style.stroke).max(1);
        let radius = i64::from(style.corner).max(0);
        let (head_length, head_width) = style
            .head
            .filter(|h| h.length > 0 && h.width > 0)
            .map_or((0, 0), |h| (i64::from(h.length), i64::from(h.width)));
        let apart = up_whole(add(head_width.max(add(width, width)), 4 * UNIT));
        let pitch = i64::from(lane_pitch)
            .max(add(add(radius, width), UNIT))
            .max(add(head_width, add(width, UNIT)));
        Pen {
            width,
            radius,
            head_length,
            head_width,
            apart,
            pitch: even_up(pitch),
        }
    }

    /// The room a route would like between a box and its first turn.
    fn lead(self) -> i64 {
        up_whole(add(
            self.head_length,
            add(self.radius, self.radius).max(add(self.width, 4 * UNIT)),
        ))
    }

    /// The least length of a leg that carries the arrowhead.
    fn head_leg(self, legs: usize) -> i64 {
        let turn = if legs > 1 { self.radius } else { 0 };
        add(self.head_length, add(turn, self.width))
    }

    /// The least length of any other end leg.
    fn tail_leg(self) -> i64 {
        add(self.radius, self.width)
    }
}

/// One edge while it is being routed.
struct Plan<'a> {
    number: usize,
    decl: &'a EdgeDecl,
    grid: Option<&'a Name>,
    /// The boxes of that grid that are or hold the two ends.
    outer: (&'a Area, &'a Area),
    pen: Pen,
    color: Rgb8,
    ways: Vec<Way>,
    chosen: usize,
}

impl Plan<'_> {
    fn way(&self) -> Option<Way> {
        self.ways.get(self.chosen).copied()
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
        &format!("edge[{number}]"),
        decl.span,
    ));
    diagnostic
}

/// The lanes that would take an edge between these areas.
fn lanes(outer: (&Area, &Area)) -> &'static str {
    match facing(outer.0, outer.1) {
        (Some(_), None) => "lane = \"above\" or \"below\"",
        (None, Some(_)) => "lane = \"left\" or \"right\"",
        _ => "a lane (\"above\", \"below\", \"left\" or \"right\")",
    }
}

fn no_route(measured: &Measured<'_>, plan: &Plan<'_>, blocked: bool) -> Diagnostic {
    let (from, to) = (&plan.decl.from.value, &plan.decl.to.value);
    let ports = plan.decl.from_port.is_some() || plan.decl.to_port.is_some();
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
            "No route from '{from}' to '{to}' without a lane: {why}. {instead} {}.",
            lanes(plan.outer)
        ),
    )
}

/// The kit roles and the ways of every edge.
fn plans<'a>(measured: &Measured<'a>) -> Result<Vec<Plan<'a>>, Vec<Diagnostic>> {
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
    for edge in edges {
        if let Some((_, a, b)) = common(measured, edge)
            && let (Some(side), None) | (None, Some(side)) = facing(a, b)
        {
            straight.insert((&edge.from.value, side_key(side)));
            straight.insert((&edge.to.value, side_key(opposite(side))));
        }
    }
    let mut found = Vec::new();
    let mut plans = Vec::new();
    for (number, decl) in edges.iter().enumerate() {
        let (from, to) = (&decl.from.value, &decl.to.value);
        let mut unknown = |kind: &str, name: &Name, path: &str, span| {
            let mut d = Diagnostic::new(
                Code::K003,
                format!("The kit '{}' has no {kind} '{name}'.", kit.name),
            );
            let item = ItemRef::Edge(number);
            d.subjects
                .push(measured.figure.subject(Some(&item), path, span));
            found.push(d);
        };
        let style = match &decl.style {
            Some(name) => kit.edge_style(name.value.as_str()).or_else(|| {
                unknown("edge style", &name.value, &name.path, name.span);
                None
            }),
            None => Some(&kit.edge),
        };
        let color = match &decl.color {
            Some(name) => kit.colors.get(&name.value).map(|c| c.line).or_else(|| {
                unknown("colour", &name.value, &name.path, name.span);
                None
            }),
            // The colour of the box it enters. A container's quiet style colour is for its
            // border, so only one the figure names counts.
            None => Some(measured.boxes.get(to).map_or(kit.neutral.line, |b| {
                let own = b.decl.color.is_some() || (b.decl.container.is_none() && b.coloured);
                if own { b.color.line } else { kit.neutral.line }
            })),
        };
        let (Some(style), Some(color)) = (style, color) else {
            continue;
        };
        let Some((grid, a, b)) = common(measured, decl) else {
            let message = if from == to {
                format!(
                    "No route from '{from}' to itself: this version does not draw self-loops. \
                     Draw the loop as an edge through a second box."
                )
            } else {
                format!(
                    "No route from '{from}' to '{to}': one holds the other. Join '{to}' to a \
                     box beside '{from}' instead."
                )
            };
            found.push(diagnostic(measured, number, decl, Code::G012, message));
            continue;
        };
        let fork = degree.get(from) > degree.get(to);
        let fits = |port: &Option<tympan_model::span::Located<Port>>, side: Side| {
            port.as_ref().is_none_or(|p| p.value.side == side)
        };
        let claimed = |leave: Side, enter: Side| {
            usize::from(straight.contains(&(from, side_key(leave))))
                .saturating_add(usize::from(straight.contains(&(to, side_key(enter)))))
        };
        let ways: Vec<Way> = ways(a, b, fork, &claimed)
            .into_iter()
            .filter(|w| fits(&decl.from_port, w.leave) && fits(&decl.to_port, w.enter))
            .collect();
        let plan = Plan {
            number,
            decl,
            grid,
            outer: (a, b),
            pen: Pen::new(style, kit.spacing.lane_pitch),
            color,
            ways,
            chosen: 0,
        };
        if plan.ways.is_empty() {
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
    ports: Vec<SidePorts>,
    ends: Vec<[Option<(usize, usize)>; 2]>,
}

impl Sides {
    fn at(&self, plan: usize, target: bool) -> Option<i64> {
        let (side, i) = (*self.ends.get(plan)?.get(usize::from(target))?)?;
        Some(self.ports.get(side)?.ports.get(i)?.at)
    }

    /// Moves one port to `step` from `from`, on either hand, where its side has room.
    fn shift(&mut self, plan: usize, target: bool, from: i64, step: i64) -> bool {
        let Some(&Some((side, i))) = self.ends.get(plan).and_then(|e| e.get(usize::from(target)))
        else {
            return false;
        };
        let Some(ports) = self.ports.get_mut(side) else {
            return false;
        };
        let Some((low, high)) = ports.room(i) else {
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

    /// Moves the two ports of a plan to one coordinate, when both have room for it.
    fn align(&mut self, plan: usize) -> bool {
        let Some(&[Some(a), Some(b)]) = self.ends.get(plan) else {
            return false;
        };
        let look = |(side, i): (usize, usize)| {
            let ports = self.ports.get(side)?;
            let port = ports.ports.get(i)?;
            Some((ports.room(i)?, port.at, ports.ports.len(), ports.side))
        };
        let (Some((ra, pa, na, sa)), Some((rb, pb, nb, sb))) = (look(a), look(b)) else {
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
            let bearing = Bearing::new(frame(arrangement, here), side, frame(arrangement, there));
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
    let mut made = Sides {
        ports: Vec::new(),
        ends: vec![[None, None]; plans.len()],
    };
    for ((name, _), (side, mut ends)) in groups {
        ends.sort_by(|a, b| a.bearing.order(b.bearing).then(a.plan.cmp(&b.plan)));
        let b = measured.boxes.get(name);
        let inset =
            up_whole(b.map_or(0, |b| i64::from(b.style.radius.max(b.style.stroke)))).max(2 * UNIT);
        let apart = ends
            .iter()
            .filter_map(|e| plans.get(e.plan))
            .map(|p| p.pen.apart)
            .max()
            .unwrap_or(0);
        let wanted: Vec<_> = ends
            .iter()
            .map(|e| {
                let decl = plans.get(e.plan)?.decl;
                let port = if e.target {
                    &decl.to_port
                } else {
                    &decl.from_port
                };
                port.as_ref().map(|p| p.value.at)
            })
            .collect();
        let gaps = i64::try_from(ends.len().saturating_sub(1)).unwrap_or(0);
        let length = to_i32(even_up(add(add(inset, inset), apart.saturating_mul(gaps))));
        if ends.len() > 1 {
            let (w, h) = if sideways(side) {
                (0, length)
            } else {
                (length, 0)
            };
            demand.require_box(name, w, h);
        }
        let ports = SidePorts::spread(
            extent(frame(arrangement, name), side),
            inset,
            apart,
            &wanted,
        );
        for (i, end) in ends.iter().enumerate() {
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
        .filter(|(_, _, way)| matches!(way.shape, Shape::Channel(_)))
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

/// The routes this arrangement gives the chosen ways.
fn geometry(measured: &Measured<'_>, arrangement: &Arrangement, plans: &[Plan<'_>]) -> Geometry {
    let (mut sides, mut need) = sides(measured, arrangement, plans);
    let mut unaligned = BTreeSet::new();
    for (p, plan) in plans.iter().enumerate() {
        if plan.way().is_some_and(|w| w.shape == Shape::Straight) && !sides.align(p) {
            unaligned.insert(p);
        }
    }

    part_mirrored(plans, &mut sides);

    // The plans that turn in each gap, and where each would turn.
    let mut channels: BTreeMap<Gap, Vec<(usize, Run)>> = BTreeMap::new();
    for (p, plan) in plans.iter().enumerate() {
        let Some(way) = plan.way() else { continue };
        for (columns, gap) in plan.boundaries() {
            require_gap(&mut need, plan.grid, columns, gap, plan.pen.lead());
        }
        if let Shape::Channel(gap) = way.shape
            && let (Some(from), Some(to)) = (sides.at(p, false), sides.at(p, true))
            && from != to
        {
            let (low, high) = if matches!(way.leave, Side::E | Side::S) {
                (from, to)
            } else {
                (to, from)
            };
            channels
                .entry((plan.grid, sideways(way.leave), gap))
                .or_default()
                .push((p, Run { low, high }));
        }
    }
    let mut turns: BTreeMap<usize, i64> = BTreeMap::new();
    let mut misfits = Vec::new();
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
        let runs: Vec<Run> = routes.iter().map(|(_, run)| *run).collect();
        let (track, count) = tracks(&runs, near);
        let span = pitch.saturating_mul(i64::try_from(count.saturating_sub(1)).unwrap_or(0));
        require_gap(&mut need, grid, columns, gap, add(add(lead, lead), span));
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
        let size = sub(end, start);
        if size < add(least, span) && fixed_gap(measured, grid, columns, gap).is_some() {
            misfits.push((grid.cloned(), columns, gap, size, add(least, span)));
        }
        let first = add(start, half(sub(size, span)));
        for ((p, _), t) in routes.iter().zip(track) {
            let t = i64::try_from(t).unwrap_or(0);
            turns.insert(*p, floor_whole(add(first, pitch.saturating_mul(t))));
        }
    }

    let points = plans
        .iter()
        .enumerate()
        .map(|(p, plan)| {
            if unaligned.contains(&p) {
                return None;
            }
            route(arrangement, plan, &sides, p, turns.get(&p).copied())
        })
        .collect();
    Geometry {
        points,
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
    let a = on(&plan.decl.from.value, way.leave, sides.at(p, false)?);
    let b = on(&plan.decl.to.value, way.enter, sides.at(p, true)?);
    let points = match (way.shape, turn) {
        (Shape::Elbow, _) if sideways(way.leave) => vec![a, (b.0, a.1), b],
        (Shape::Elbow, _) => vec![a, (a.0, b.1), b],
        (Shape::Channel(_), Some(t)) if sideways(way.leave) => vec![a, (t, a.1), (t, b.1), b],
        (Shape::Channel(_), Some(t)) => vec![a, (a.0, t), (b.0, t), b],
        (Shape::Straight | Shape::Channel(_), _) => vec![a, b],
    };
    let pen = plan.pen;
    let legs = points.len().saturating_sub(1);
    let second = *points.get(1)?;
    let before_last = *points.get(legs.checked_sub(1)?)?;
    let arrives = outward(way.enter, b, before_last) >= pen.head_leg(legs);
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
) -> Vec<Edge> {
    let mut edges = Vec::new();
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
        // The line stops at the base of the head; its segment runs on to the border.
        let mut drawn: Vec<Point> = points.iter().map(|&p| point(p)).collect();
        let head = (pen.head_length > 0).then(|| {
            let tip = points.last().copied().unwrap_or_default();
            // One unit into the box, and one unit across the line.
            let (ix, iy) = match way.enter {
                Side::N => (0, 1),
                Side::E => (-1, 0),
                Side::S => (0, -1),
                Side::W => (1, 0),
            };
            let base = (
                sub(tip.0, pen.head_length.saturating_mul(ix)),
                sub(tip.1, pen.head_length.saturating_mul(iy)),
            );
            if let Some(end) = drawn.last_mut() {
                *end = point(base);
            }
            let reach = half(pen.head_width);
            let wing = |sign: i64| {
                (
                    add(base.0, reach.saturating_mul(sign).saturating_mul(iy)),
                    add(base.1, reach.saturating_mul(sign).saturating_mul(ix)),
                )
            };
            [tip, wing(1), wing(-1)]
        });
        let radius = to_i32(pen.radius);
        let width = to_i32(pen.width);
        for bend in bends(&drawn, radius, width).into_iter().flatten() {
            out.push(item(Role::Mark, bend.ink), ItemRef::Edge(plan.number));
        }
        out.ops.push(Op {
            item: first,
            kind: OpKind::Route {
                points: drawn,
                radius,
                width,
                color: plan.color,
            },
        });
        if let Some(head) = head {
            let xs = head.map(|p| p.0);
            let ys = head.map(|p| p.1);
            let least = |v: [i64; 3]| v.into_iter().min().unwrap_or(0);
            let most = |v: [i64; 3]| v.into_iter().max().unwrap_or(0);
            let bounds = rect(least(xs), least(ys), most(xs), most(ys));
            let mark = out.push(item(Role::Mark, bounds), ItemRef::EdgeMark(plan.number));
            out.ops.push(Op {
                item: mark,
                kind: OpKind::Polygon {
                    points: head.iter().map(|&p| point(p)).collect(),
                    fill: plan.color,
                },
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
    edges
}

/// The first two plans (as indexes) whose routes break a rule of the checker; the second is
/// absent when one route breaks it against a box or a label.
fn conflict(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    out: &Out,
    edges: Vec<Edge>,
    routed: &[usize],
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
            a.map(|a| (a, b))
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
            "{axis} gap {} of {of} is fixed {} units short of the edges that turn in it, \
             which need {}.",
            gap.saturating_add(1),
            shown(short),
            shown(least),
        ),
    );
    if let Some(spec) = fixed_gap(measured, grid, columns, gap) {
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

/// Places the figure with its edges.
pub(crate) fn place(measured: &Measured<'_>) -> Result<Placed, Vec<Diagnostic>> {
    let mut plans = plans(measured)?;
    let mut lost = Vec::new();
    // Every turn of the loop either returns or moves one plan on to its next way.
    loop {
        let mut demand = Demand::default();
        let mut round = 0_usize;
        let (arrangement, found) = loop {
            let arrangement = measured.arrange(&demand)?;
            let found = geometry(measured, &arrangement, &plans);
            let mut more = demand.clone();
            more.cover(&found.need);
            round = round.saturating_add(1);
            if more == demand || round >= ROUNDS {
                break (arrangement, found);
            }
            demand = more;
        };
        if !found.misfits.is_empty() {
            return Err(found
                .misfits
                .iter()
                .map(|(grid, columns, gap, size, least)| {
                    misfit(measured, grid.as_ref(), *columns, *gap, *size, *least)
                })
                .collect());
        }

        let stuck: Vec<usize> = plans
            .iter()
            .enumerate()
            .filter(|(p, plan)| {
                plan.way().is_some() && found.points.get(*p).is_some_and(Option::is_none)
            })
            .map(|(p, _)| p)
            .collect();
        if !stuck.is_empty() {
            for p in stuck {
                advance(measured, &mut plans, p, &mut lost);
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
        let edges = draw(&mut out, &indexes, &plans, &found);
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
        match conflict(measured, &arrangement, &out, edges.clone(), &routed)? {
            Some((a, b)) => {
                let movable = |p: usize| {
                    plans
                        .get(p)
                        .is_some_and(|plan| plan.chosen.saturating_add(1) < plan.ways.len())
                };
                let (early, late) = b.map_or((a, a), |b| (a.min(b), a.max(b)));
                let which = if !movable(late) && movable(early) {
                    early
                } else {
                    late
                };
                advance(measured, &mut plans, which, &mut lost);
            }
            None if lost.is_empty() => {
                return scene::finish(measured, &arrangement, out, edges);
            }
            None => return Err(lost),
        }
    }
}

/// Moves a plan to its next way, or gives it up.
fn advance(measured: &Measured<'_>, plans: &mut [Plan<'_>], p: usize, lost: &mut Vec<Diagnostic>) {
    if let Some(plan) = plans.get_mut(p) {
        plan.chosen = plan.chosen.saturating_add(1);
        if plan.chosen == plan.ways.len() {
            lost.push(no_route(measured, plan, true));
        }
    }
}
