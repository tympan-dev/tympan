//! A shortest orthogonal path between two points on lines laid through the gaps of a figure,
//! for the routes no simple shape gives: round a sibling, or out to a lane and back.
//!
//! The cost of a path is its length, a large charge for each turn and a larger one for each
//! line it crosses. It never enters an obstacle, and never runs along a wall or another route. Ties are
//! broken by the order of the states, so the same figure gives the same path.

use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

use crate::block::{add, sub};

pub(crate) type Point = (i64, i64);

/// What a turn costs, and a crossing, in sub-units of length.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Costs {
    turn: i64,
    crossing: i64,
}

impl Costs {
    /// A turn outweighs any likely difference of length, and a crossing outweighs a turn.
    pub(crate) const NATURAL: Costs = Costs {
        turn: 2000 * 1024,
        crossing: 3000 * 1024,
    };
    /// Length counts too: what a figure that fails with [`Costs::NATURAL`] may still take.
    pub(crate) const PLAIN: Costs = Costs {
        turn: 200 * 1024,
        crossing: 150 * 1024,
    };
}

impl Default for Costs {
    fn default() -> Costs {
        Costs::NATURAL
    }
}
/// The most points the lines may make; a figure with more is not searched.
const POINTS: usize = 60_000;

/// Right, down, left, up.
pub(crate) const HEADINGS: [(i64, i64); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

/// What a path keeps clear of.
#[derive(Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Ground {
    /// Rectangles no leg may enter, as `(x0, y0, x1, y1)`; their borders are free.
    pub obstacles: Vec<(i64, i64, i64, i64)>,
    /// Borders of containers: crossed freely, never run along.
    pub walls: Vec<(Point, Point)>,
    /// Legs of other routes: never run along, and crossed at a cost by a path that is not asked
    /// to run along a line.
    pub routes: Vec<(Point, Point)>,
    /// How close two parallel strokes may come.
    pub near: i64,
    pub costs: Costs,
}

impl Ground {
    /// What each step of the lattice `xs` by `ys` costs beyond its length, worked out once: an
    /// obstacle, wall or route is looked up among the lines it can bear on, not asked again of
    /// every step of every search.
    fn steps<'a>(&self, xs: &'a [i64], ys: &'a [i64], charged: bool) -> (Steps<'a>, Steps<'a>) {
        let mut level = Steps::new(ys, xs);
        let mut upright = Steps::new(xs, ys);
        for &(left, top, right, bottom) in &self.obstacles {
            level.block((top, bottom), (left, right));
            upright.block((left, right), (top, bottom));
        }
        let drawn = self.walls.iter().map(|w| (w, false));
        for (&(p, q), route) in drawn.chain(self.routes.iter().map(|r| (r, true))) {
            let flat = p.1 == q.1;
            let (along, across) = if flat {
                (&mut level, &mut upright)
            } else {
                (&mut upright, &mut level)
            };
            let (at, (start, end)) = split_across(p, q, !flat);
            along.block((sub(at, self.near), add(at, self.near)), (start, end));
            if route && charged {
                across.cross(at, (start, end), self.costs.crossing);
            }
        }
        (level, upright)
    }
}

/// Whether a level or upright leg enters the rectangle `(x0, y0, x1, y1)`.
pub(crate) fn enters((left, top, right, bottom): (i64, i64, i64, i64), a: Point, b: Point) -> bool {
    let (x0, x1) = (a.0.min(b.0), a.0.max(b.0));
    let (y0, y1) = (a.1.min(b.1), a.1.max(b.1));
    x0 < right && x1 > left && y0 < bottom && y1 > top
}

/// The cost of each step along one of the two directions of a lattice; `None` where it may not
/// be taken.
struct Steps<'a> {
    /// The lines the steps lie on.
    lines: &'a [i64],
    /// The points along each line.
    stops: &'a [i64],
    cost: Vec<Option<i64>>,
}

impl<'a> Steps<'a> {
    fn new(lines: &'a [i64], stops: &'a [i64]) -> Steps<'a> {
        let count = lines.len().saturating_mul(stops.len().saturating_sub(1));
        Steps {
            lines,
            stops,
            cost: vec![Some(0); count],
        }
    }

    fn index(&self, line: usize, step: usize) -> usize {
        line.saturating_mul(self.stops.len().saturating_sub(1))
            .saturating_add(step)
    }

    fn get(&self, line: usize, step: usize) -> Option<i64> {
        self.cost.get(self.index(line, step)).copied().flatten()
    }

    /// Closes the steps of the lines strictly between `lines` that overlap `along`.
    fn block(&mut self, lines: (i64, i64), along: (i64, i64)) {
        let first = self.lines.partition_point(|&at| at <= lines.0);
        let beyond = self.lines.partition_point(|&at| at < lines.1);
        // A step from stop `i` to `i + 1` overlaps when it starts before the end of `along`
        // and ends after its start.
        let from = self
            .stops
            .partition_point(|&at| at <= along.0)
            .saturating_sub(1);
        let to = self
            .stops
            .partition_point(|&at| at < along.1)
            .min(self.stops.len().saturating_sub(1));
        for line in first..beyond {
            for step in from..to {
                let i = self.index(line, step);
                if let Some(cost) = self.cost.get_mut(i) {
                    *cost = None;
                }
            }
        }
    }

    /// Charges the step that passes `at` on every line within `span`. Half open, so that a path
    /// through a point counts a crossing once.
    fn cross(&mut self, at: i64, span: (i64, i64), by: i64) {
        let reached = self.stops.partition_point(|&stop| stop < at);
        if reached == 0 || reached >= self.stops.len() {
            return;
        }
        let step = reached.saturating_sub(1);
        let first = self.lines.partition_point(|&line| line < span.0);
        let beyond = self.lines.partition_point(|&line| line <= span.1);
        for line in first..beyond {
            let i = self.index(line, step);
            if let Some(Some(cost)) = self.cost.get_mut(i) {
                *cost = cost.saturating_add(by);
            }
        }
    }
}

/// For a leg across one that runs `level`: where it lies along, and what it spans.
fn split_across(p: Point, q: Point, level: bool) -> (i64, (i64, i64)) {
    if level {
        (p.0, (p.1.min(q.1), p.1.max(q.1)))
    } else {
        (p.1, (p.0.min(q.0), p.0.max(q.0)))
    }
}

/// The ends of a search, and the line the path must run along on its way, if any.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Wanted {
    pub start: Point,
    /// The heading the path arrives at `start` with, and must leave `goal` with.
    pub start_heading: usize,
    pub goal: Point,
    pub goal_heading: usize,
    /// `(level, coordinate)`.
    pub via: Option<(bool, i64)>,
}

/// All that a search reads.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Asked {
    pub ground: Ground,
    pub xs: Vec<i64>,
    pub ys: Vec<i64>,
    pub measures: (Vec<i64>, Vec<i64>),
    pub wanted: Wanted,
}

/// How many answers are kept: twice what the gallery's busiest figure asks. A figure near the
/// routing limit would otherwise hold hundreds of megabytes of them.
const REMEMBERED: usize = 4096;

/// What [`path`] found, by all that it read. Routing tries one arrangement after another and
/// asks most searches again unchanged: three in four on a figure of many routes ([#240]).
/// Looked up, never walked, so its order shows nowhere.
///
/// [#240]: https://github.com/tympan-dev/tympan/issues/240
#[derive(Default)]
pub(crate) struct Memo(RefCell<BTreeMap<Asked, Found>>);

/// The corners of a path and its cost, where there is one.
type Found = Option<(Vec<Point>, i64)>;

impl Memo {
    /// [`path`] of what is `asked`, searched for only the first time, while there is room to
    /// remember it.
    pub(crate) fn path(&self, asked: Asked) -> Found {
        if let Some(found) = self.0.borrow().get(&asked) {
            return found.clone();
        }
        let (mx, my) = &asked.measures;
        let found = path(&asked.ground, &asked.xs, &asked.ys, (mx, my), &asked.wanted);
        let mut kept = self.0.borrow_mut();
        if kept.len() < REMEMBERED {
            kept.insert(asked, found.clone());
        }
        found
    }
}

/// The corners of the cheapest path on the lines `xs` by `ys`, ends included, and its cost. A
/// leg's length is taken between the `measures` of its lines, one for each x and each y.
pub(crate) fn path(
    ground: &Ground,
    xs: &[i64],
    ys: &[i64],
    (mx, my): (&[i64], &[i64]),
    wanted: &Wanted,
) -> Option<(Vec<Point>, i64)> {
    let (nx, ny) = (xs.len(), ys.len());
    let count = nx.saturating_mul(ny);
    if count == 0 || count > POINTS {
        return None;
    }
    let find = |lines: &[i64], at: i64| lines.binary_search(&at).ok();
    let start = (find(xs, wanted.start.0)?, find(ys, wanted.start.1)?);
    let goal = (find(xs, wanted.goal.0)?, find(ys, wanted.goal.1)?);
    // A state is a point, the heading it was reached with, and whether `via` has been run.
    let state = |x: usize, y: usize, heading: usize, seen: usize| {
        y.saturating_mul(nx)
            .saturating_add(x)
            .saturating_mul(8)
            .saturating_add(heading.saturating_mul(2))
            .saturating_add(seen)
    };
    let mut best = vec![i64::MAX; count.saturating_mul(8)];
    let mut before = vec![usize::MAX; count.saturating_mul(8)];
    let seen = usize::from(wanted.via.is_none());
    let first = state(start.0, start.1, wanted.start_heading, seen);
    let mut queue = BinaryHeap::new();
    *best.get_mut(first)? = 0;
    queue.push(Reverse((0_i64, first)));
    let decode = |s: usize| {
        let point = s.checked_div(8).unwrap_or(0);
        (
            point.checked_rem(nx).unwrap_or(0),
            point.checked_div(nx).unwrap_or(0),
            s.checked_rem(8).and_then(|r| r.checked_div(2)).unwrap_or(0),
            s.checked_rem(2).unwrap_or(0),
        )
    };
    let at = |x: usize, y: usize| Some((*xs.get(x)?, *ys.get(y)?));
    // Which side of another edge a lane edge passes would follow that edge's every move.
    let (level, upright) = ground.steps(xs, ys, wanted.via.is_none());
    while let Some(Reverse((cost, s))) = queue.pop() {
        if best.get(s).is_some_and(|&b| cost > b) {
            continue;
        }
        let (x, y, heading, seen) = decode(s);
        if (x, y) == goal && heading == wanted.goal_heading && seen == 1 {
            let mut points = Vec::new();
            let mut here = s;
            while here != usize::MAX {
                let (x, y, ..) = decode(here);
                points.push(at(x, y)?);
                here = *before.get(here)?;
            }
            points.reverse();
            return Some((corners(&points), cost));
        }
        let from = at(x, y)?;
        for next in 0..4_usize {
            // Never straight back.
            if next == heading.saturating_add(2).checked_rem(4).unwrap_or(0) {
                continue;
            }
            let turn = if next == heading {
                0
            } else {
                ground.costs.turn
            };
            // At the goal only the arriving heading is left to take, by turning in place.
            let (dx, dy) = HEADINGS.get(next).copied()?;
            let step = |i: usize, d: i64| match d {
                1 => i.checked_add(1),
                -1 => i.checked_sub(1),
                _ => Some(i),
            };
            let mut relax = |to: usize, total: i64| {
                if best.get(to).is_some_and(|&b| total < b) {
                    if let Some(b) = best.get_mut(to) {
                        *b = total;
                    }
                    if let Some(b) = before.get_mut(to) {
                        *b = s;
                    }
                    queue.push(Reverse((total, to)));
                }
            };
            if (x, y) == goal && next == wanted.goal_heading && next != heading {
                relax(state(x, y, next, seen), add(cost, turn));
                continue;
            }
            let (Some(tx), Some(ty)) = (step(x, dx), step(y, dy)) else {
                continue;
            };
            let Some(to) = at(tx, ty) else { continue };
            let charge = if dy == 0 {
                level.get(y, x.min(tx))
            } else {
                upright.get(x, y.min(ty))
            };
            let Some(charge) = charge else {
                continue;
            };
            let along = |m: &[i64], a: usize, b: usize| {
                let at = |i: usize| m.get(i).copied().unwrap_or(0);
                sub(at(b), at(a)).saturating_abs()
            };
            let length = along(mx, x, tx).saturating_add(along(my, y, ty));
            let ran = wanted.via.is_some_and(|(level, line)| {
                if level {
                    from.1 == line && to.1 == line
                } else {
                    from.0 == line && to.0 == line
                }
            });
            relax(
                state(tx, ty, next, seen.max(usize::from(ran))),
                add(cost, add(length, add(turn, charge))),
            );
        }
    }
    None
}

/// The path without the points it goes straight through.
pub(crate) fn corners(points: &[Point]) -> Vec<Point> {
    let mut found: Vec<Point> = Vec::new();
    for &p in points {
        if found.last() == Some(&p) {
            continue;
        }
        if let [.., a, b] = found.as_slice()
            && ((a.0 == b.0 && b.0 == p.0) || (a.1 == b.1 && b.1 == p.1))
        {
            found.pop();
        }
        found.push(p);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const XS: &[i64] = &[0, 5, 25, 30];
    const YS: &[i64] = &[0, 8];

    fn wanted(start: Point, goal: Point) -> Wanted {
        Wanted {
            start,
            start_heading: 0,
            goal,
            goal_heading: 0,
            via: None,
        }
    }

    #[test]
    fn it_goes_round_what_stands_in_the_way() {
        let ground = Ground {
            obstacles: vec![(10, -5, 20, 5)],
            near: 1,
            ..Ground::default()
        };
        let found = path(&ground, XS, YS, (XS, YS), &wanted((0, 0), (30, 0)));
        let corners = found.map(|f| f.0);
        assert_eq!(
            corners,
            Some(vec![(0, 0), (5, 0), (5, 8), (25, 8), (25, 0), (30, 0)])
        );
    }

    /// An answer remembered is the one searched for, and only for the same question.
    #[test]
    fn what_is_remembered_is_what_would_be_found() {
        let memo = Memo::default();
        let asked = |routes: Vec<(Point, Point)>| Asked {
            ground: Ground {
                routes,
                near: 1,
                ..Ground::default()
            },
            xs: XS.to_vec(),
            ys: YS.to_vec(),
            measures: (XS.to_vec(), YS.to_vec()),
            wanted: wanted((0, 0), (30, 0)),
        };
        let straight = memo.path(asked(Vec::new()));
        let kept_off = memo.path(asked(vec![((10, 0), (20, 0))]));
        assert_eq!(straight.as_ref().map(|f| f.0.len()), Some(2));
        assert_ne!(straight, kept_off);
        assert_eq!(memo.path(asked(Vec::new())), straight);
        assert_eq!(memo.path(asked(vec![((10, 0), (20, 0))])), kept_off);
    }

    #[test]
    fn it_runs_along_the_line_it_is_asked_to() {
        let mut ask = wanted((0, 0), (30, 0));
        ask.via = Some((true, 8));
        let ground = Ground {
            near: 1,
            ..Ground::default()
        };
        let found = path(&ground, XS, YS, (XS, YS), &ask);
        assert_eq!(found.map(|f| f.0.len()), Some(6));
    }
}
