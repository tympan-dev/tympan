//! A shortest orthogonal path between points on lines laid through the gaps of a figure, for
//! the routes no simple shape gives. The stages that draw routes share it, each laying its own
//! lines and obstacles.
//!
//! The cost of a path is its length, a charge for each turn and one for each line it crosses.
//! It never enters an obstacle, and never runs along a wall or another route. Ties are broken by
//! the order of the states, so the same figure gives the same path.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// A point as `(x, y)`, in sub-units.
pub type Point = (i64, i64);

/// What a turn costs, and a crossing, in sub-units of length.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Costs {
    /// What each turn of a path adds to its length.
    pub turn: i64,
    /// What each route crossed adds to its length.
    pub crossing: i64,
}

impl Costs {
    /// A turn outweighs any likely difference of length, and a crossing outweighs a turn.
    pub const NATURAL: Costs = Costs {
        turn: 2000 * 1024,
        crossing: 3000 * 1024,
    };
    /// Length counts too: what a figure that fails with [`Costs::NATURAL`] may still take.
    pub const PLAIN: Costs = Costs {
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
pub const POINTS: usize = 60_000;

/// Right, down, left, up.
pub const HEADINGS: [(i64, i64); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

/// What a path keeps clear of.
#[derive(Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Ground {
    /// Rectangles no leg may enter, as `(x0, y0, x1, y1)`; their borders are free.
    pub obstacles: Vec<(i64, i64, i64, i64)>,
    /// Borders of containers: crossed freely, never run along.
    pub walls: Vec<(Point, Point)>,
    /// How close a stroke may come to a wall it runs beside; `near` where not said.
    pub walls_near: Option<i64>,
    /// Legs of other routes: never run along, and crossed at a cost by a path that is not asked
    /// to run along a line.
    pub routes: Vec<(Point, Point)>,
    /// How close two parallel strokes may come.
    pub near: i64,
    /// What turns and crossings cost a path through this ground.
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
            let near = match self.walls_near {
                Some(walls) if !route => walls,
                _ => self.near,
            };
            along.block(
                (at.saturating_sub(near), at.saturating_add(near)),
                (start, end),
            );
            if route && charged {
                across.cross(at, (start, end), self.costs.crossing);
            }
        }
        (level, upright)
    }
}

/// Whether a level or upright leg enters the rectangle `(x0, y0, x1, y1)`.
#[must_use]
pub fn enters((left, top, right, bottom): (i64, i64, i64, i64), a: Point, b: Point) -> bool {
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
pub struct Wanted {
    /// Where the path begins.
    pub start: Point,
    /// The heading the path arrives at `start` with, and must leave `goal` with.
    pub start_heading: usize,
    /// Where the path ends.
    pub goal: Point,
    /// The heading the path must have as it reaches `goal`.
    pub goal_heading: usize,
    /// `(level, coordinate)`.
    pub via: Option<(bool, i64)>,
}

/// The corners of the cheapest path on the lines `xs` by `ys`, ends included, and its cost. A
/// leg's length is taken between the `measures` of its lines, one for each x and each y.
#[must_use]
pub fn path(
    ground: &Ground,
    xs: &[i64],
    ys: &[i64],
    measures: (&[i64], &[i64]),
    wanted: &Wanted,
) -> Option<(Vec<Point>, i64)> {
    let ends = Ends {
        starts: &[(wanted.start, wanted.start_heading)],
        goals: &[(wanted.goal, wanted.goal_heading)],
        via: wanted.via,
    };
    let mut steps = usize::MAX;
    between(ground, (xs, ys), measures, &ends, &mut steps)
}

/// The places a path may leave from and arrive at, each with the heading it has there.
pub struct Ends<'a> {
    /// Where a path may begin, each with its heading there.
    pub starts: &'a [(Point, usize)],
    /// Where a path may end, each with its heading there.
    pub goals: &'a [(Point, usize)],
    /// `(level, coordinate)` of a line the path must run along on its way.
    pub via: Option<(bool, i64)>,
}

/// The cheapest [`path`] from any of the starts to any of the goals. A start or goal on no line
/// is passed over. Each state taken up uses one of `steps`; when none is left there is no path.
#[must_use]
pub fn between(
    ground: &Ground,
    (xs, ys): (&[i64], &[i64]),
    (mx, my): (&[i64], &[i64]),
    wanted: &Ends<'_>,
    steps: &mut usize,
) -> Option<(Vec<Point>, i64)> {
    let count = xs.len().saturating_mul(ys.len());
    if count == 0 || count > POINTS {
        return None;
    }
    let lattice = Lattice { xs, ys, mx, my };
    let find = |lines: &[i64], at: i64| lines.binary_search(&at).ok();
    let found = |&(p, heading): &(Point, usize)| Some((find(xs, p.0)?, find(ys, p.1)?, heading));
    let goals: Vec<(usize, usize, usize)> = wanted.goals.iter().filter_map(found).collect();
    let mut frontier = Frontier::new(count.saturating_mul(8));
    let seen = usize::from(wanted.via.is_none());
    for (x, y, heading) in wanted.starts.iter().filter_map(found) {
        let first = lattice.number(State {
            x,
            y,
            heading,
            seen,
        });
        *frontier.best.get_mut(first)? = 0;
        frontier.queue.push(Reverse((0_i64, first)));
    }
    if goals.is_empty() {
        return None;
    }
    // Which side of another edge a lane edge passes would follow that edge's every move.
    let charges = ground.steps(xs, ys, wanted.via.is_none());
    let search = Search {
        lattice,
        charges,
        goals,
        turn: ground.costs.turn,
        via: wanted.via,
    };
    while let Some((cost, s)) = frontier.pop() {
        *steps = steps.checked_sub(1)?;
        let here = search.lattice.state(s);
        if search.arrives(here) {
            return Some((corners(&search.lattice.trace(&frontier.before, s)?), cost));
        }
        search.expand(here, (cost, s), &mut frontier)?;
    }
    None
}

/// The lines a search runs on, and the measures that give a leg its length.
#[derive(Clone, Copy)]
struct Lattice<'a> {
    xs: &'a [i64],
    ys: &'a [i64],
    mx: &'a [i64],
    my: &'a [i64],
}

/// A point, the heading it was reached with, and whether `via` has been run (0 or 1).
#[derive(Clone, Copy)]
struct State {
    x: usize,
    y: usize,
    heading: usize,
    seen: usize,
}

impl Lattice<'_> {
    fn number(&self, at: State) -> usize {
        at.y.saturating_mul(self.xs.len())
            .saturating_add(at.x)
            .saturating_mul(8)
            .saturating_add(at.heading.saturating_mul(2))
            .saturating_add(at.seen)
    }

    fn state(&self, s: usize) -> State {
        let point = s.checked_div(8).unwrap_or(0);
        State {
            x: point.checked_rem(self.xs.len()).unwrap_or(0),
            y: point.checked_div(self.xs.len()).unwrap_or(0),
            heading: s.checked_rem(8).and_then(|r| r.checked_div(2)).unwrap_or(0),
            seen: s.checked_rem(2).unwrap_or(0),
        }
    }

    fn point(&self, x: usize, y: usize) -> Option<Point> {
        Some((*self.xs.get(x)?, *self.ys.get(y)?))
    }

    /// The length of a leg between two points of the lattice.
    fn length(&self, (x, y): (usize, usize), (tx, ty): (usize, usize)) -> i64 {
        let along = |m: &[i64], a: usize, b: usize| {
            let at = |i: usize| m.get(i).copied().unwrap_or(0);
            at(b).saturating_sub(at(a)).saturating_abs()
        };
        along(self.mx, x, tx).saturating_add(along(self.my, y, ty))
    }

    /// The points of the way to `last`, from its start.
    fn trace(&self, before: &[usize], last: usize) -> Option<Vec<Point>> {
        let mut points = Vec::new();
        let mut here = last;
        while here != usize::MAX {
            let State { x, y, .. } = self.state(here);
            points.push(self.point(x, y)?);
            here = *before.get(here)?;
        }
        points.reverse();
        Some(points)
    }
}

/// What the search has found so far: the cheapest way to each state, and what is left to take up.
struct Frontier {
    best: Vec<i64>,
    before: Vec<usize>,
    queue: BinaryHeap<Reverse<(i64, usize)>>,
}

impl Frontier {
    fn new(states: usize) -> Frontier {
        Frontier {
            best: vec![i64::MAX; states],
            before: vec![usize::MAX; states],
            queue: BinaryHeap::new(),
        }
    }

    /// The cheapest state not yet taken up, passing over those since reached more cheaply.
    fn pop(&mut self) -> Option<(i64, usize)> {
        while let Some(Reverse((cost, s))) = self.queue.pop() {
            if self.best.get(s).is_none_or(|&b| cost <= b) {
                return Some((cost, s));
            }
        }
        None
    }

    /// Takes the way through `from` to `to` if it is cheaper than any so far.
    fn relax(&mut self, from: usize, to: usize, total: i64) {
        if self.best.get(to).is_some_and(|&b| total < b) {
            if let Some(b) = self.best.get_mut(to) {
                *b = total;
            }
            if let Some(b) = self.before.get_mut(to) {
                *b = from;
            }
            self.queue.push(Reverse((total, to)));
        }
    }
}

/// One search over a lattice.
struct Search<'a> {
    lattice: Lattice<'a>,
    /// What each level step costs beyond its length, and each upright one.
    charges: (Steps<'a>, Steps<'a>),
    /// The goals as `(x, y, heading)`.
    goals: Vec<(usize, usize, usize)>,
    turn: i64,
    via: Option<(bool, i64)>,
}

impl Search<'_> {
    fn arrives(&self, at: State) -> bool {
        self.goals.contains(&(at.x, at.y, at.heading)) && at.seen == 1
    }

    /// Takes every way on from a state reached at `cost`; `None` off the lattice.
    fn expand(&self, here: State, (cost, s): (i64, usize), frontier: &mut Frontier) -> Option<()> {
        let State { x, y, heading, .. } = here;
        let from = self.lattice.point(x, y)?;
        for next in 0..4_usize {
            // Never straight back.
            if next == heading.saturating_add(2).checked_rem(4).unwrap_or(0) {
                continue;
            }
            let turn = if next == heading { 0 } else { self.turn };
            // At the goal only the arriving heading is left to take, by turning in place.
            let towards = HEADINGS.get(next).copied()?;
            if next != heading && self.goals.contains(&(x, y, next)) {
                let turned = State {
                    heading: next,
                    ..here
                };
                frontier.relax(
                    s,
                    self.lattice.number(turned),
                    i64::saturating_add(cost, turn),
                );
                // The way on stays open: another goal may lie further along.
                if self.goals.len() == 1 {
                    continue;
                }
            }
            let Some((tx, ty, charge)) = self.step(x, y, towards) else {
                continue;
            };
            let Some(to) = self.lattice.point(tx, ty) else {
                continue;
            };
            let length = self.lattice.length((x, y), (tx, ty));
            let reached = State {
                x: tx,
                y: ty,
                heading: next,
                seen: here.seen.max(usize::from(self.runs_via(from, to))),
            };
            frontier.relax(
                s,
                self.lattice.number(reached),
                i64::saturating_add(
                    cost,
                    i64::saturating_add(length, i64::saturating_add(turn, charge)),
                ),
            );
        }
        Some(())
    }

    /// The next point towards `(dx, dy)` and what the step to it costs beyond its length, where
    /// it may be taken.
    fn step(&self, x: usize, y: usize, (dx, dy): (i64, i64)) -> Option<(usize, usize, i64)> {
        let step = |i: usize, d: i64| match d {
            1 => i.checked_add(1),
            -1 => i.checked_sub(1),
            _ => Some(i),
        };
        let (tx, ty) = (step(x, dx)?, step(y, dy)?);
        self.lattice.point(tx, ty)?;
        let (level, upright) = &self.charges;
        let charge = if dy == 0 {
            level.get(y, x.min(tx))
        } else {
            upright.get(x, y.min(ty))
        };
        Some((tx, ty, charge?))
    }

    /// Whether the leg runs along the line the path was asked to run.
    fn runs_via(&self, from: Point, to: Point) -> bool {
        self.via.is_some_and(|(level, line)| {
            if level {
                from.1 == line && to.1 == line
            } else {
                from.0 == line && to.0 == line
            }
        })
    }
}

/// The path without the points it goes straight through.
#[must_use]
pub fn corners(points: &[Point]) -> Vec<Point> {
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
