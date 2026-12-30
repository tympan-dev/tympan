//! The search that takes one edge's route round what is in its way.

use std::collections::BTreeSet;

use tympan_kernel::Rect;
use tympan_model::figure::Side;
use tympan_model::id::Name;

use crate::block::{add, floor_whole, half, sub, up_whole};
use crate::place::{Arrangement, Measured};
use crate::ports::sideways;
use crate::route::count;
use crate::search::{self, Asked, Costs, Ground, Memo, Point, Wanted};

/// What a column or a row counts for in the length of a route, and a gap between two.
const COLUMN: (i64, i64) = (128 * 1024, 64 * 1024);

const ROW: (i64, i64) = (64 * 1024, 48 * 1024);

/// The places `at` by the grid rather than by size: every track of the figure's grid counts the
/// same, and every gap, so that which way is shorter follows from the arrangement and not from
/// how long a label is. `ends` are the starts and ends of the tracks, in order; beyond them,
/// and without them, distances count as they are.
fn measure(ends: &[i64], at: &[i64], (track, gap): (i64, i64)) -> Vec<i64> {
    // Where each end stands by the grid.
    let mut stands = Vec::with_capacity(ends.len());
    let mut here = 0;
    for i in 0..ends.len() {
        stands.push(here);
        here = add(here, if i % 2 == 0 { track } else { gap });
    }
    at.iter()
        .map(|&v| {
            let next = ends.partition_point(|&end| end <= v);
            let before = next.checked_sub(1);
            let low = before.and_then(|i| Some((*ends.get(i)?, *stands.get(i)?)));
            let high = ends.get(next).copied().zip(stands.get(next).copied());
            match (low, high) {
                (Some((a, sa)), Some((b, sb))) => add(
                    sa,
                    sub(v, a)
                        .saturating_mul(sub(sb, sa))
                        .checked_div(sub(b, a))
                        .unwrap_or(0),
                ),
                (Some((end, stand)), None) | (None, Some((end, stand))) => add(stand, sub(v, end)),
                (None, None) => v,
            }
        })
        .collect()
}

/// The boxes that hold `name`, inside out.
fn holders<'a>(measured: &Measured<'a>, name: &'a Name) -> impl Iterator<Item = &'a Name> {
    std::iter::successors(measured.figure.parent_of(name), |n| {
        measured.figure.parent_of(n)
    })
}

fn sides_of(r: Rect) -> (i64, i64, i64, i64) {
    (
        i64::from(r.x0),
        i64::from(r.y0),
        i64::from(r.x1),
        i64::from(r.y1),
    )
}

fn grown((x0, y0, x1, y1): (i64, i64, i64, i64), by: i64) -> (i64, i64, i64, i64) {
    (sub(x0, by), sub(y0, by), add(x1, by), add(y1, by))
}

/// What the searches of one edge keep clear of, but for the other routes.
pub(crate) struct Around<'m> {
    /// Searches made before, of this edge or another.
    memo: &'m Memo,
    /// The two boxes of the edge.
    own: (Rect, Rect),
    /// Every other box that does not hold an end, and the headings of those that do.
    others: Vec<(i64, i64, i64, i64)>,
    /// The borders of the containers.
    walls: Vec<(Point, Point)>,
    /// The headings of the containers that hold an end.
    pub headings: Vec<Rect>,
    /// Lines a path may take, sideways positions and heights.
    xs: Vec<i64>,
    ys: Vec<i64>,
    /// The strip of the figure's title, which no route enters.
    title: Option<(i64, i64, i64, i64)>,
    /// Where the route's own heads lie, if they are wider than it keeps from its boxes: only
    /// its ends run there.
    pub heads: Vec<(i64, i64, i64, i64)>,
    /// Where the figure's columns and rows start and end, for [`Around::measure`].
    columns: Vec<i64>,
    rows: Vec<i64>,
    /// How far a route keeps from a box.
    clear: i64,
    near: i64,
    /// What a turn and a crossing cost the searches.
    pub costs: Costs,
}

impl<'m> Around<'m> {
    pub(crate) fn new(
        measured: &'m Measured<'_>,
        arrangement: &Arrangement,
        from: &Name,
        to: &Name,
        clear: i64,
        near: i64,
    ) -> Option<Around<'m>> {
        let held: BTreeSet<&Name> = [from, to]
            .into_iter()
            .filter_map(|n| measured.boxes.get_key_value(n))
            .flat_map(|(&n, _)| holders(measured, n))
            .collect();
        let own = (
            arrangement.boxes.get(from)?.rect,
            arrangement.boxes.get(to)?.rect,
        );
        let mut around = Around {
            memo: &measured.paths,
            own,
            others: Vec::new(),
            walls: Vec::new(),
            headings: Vec::new(),
            xs: Vec::new(),
            ys: Vec::new(),
            title: None,
            heads: Vec::new(),
            columns: Vec::new(),
            rows: Vec::new(),
            clear,
            near,
            costs: Costs::NATURAL,
        };
        for (name, frame) in &arrangement.boxes {
            let (x0, y0, x1, y1) = sides_of(frame.rect);
            let container = measured
                .boxes
                .get(name)
                .is_some_and(|b| b.decl.inside.container.is_some());
            if container {
                around.walls.extend([
                    ((x0, y0), (x1, y0)),
                    ((x0, y1), (x1, y1)),
                    ((x0, y0), (x0, y1)),
                    ((x1, y0), (x1, y1)),
                ]);
                // Inside the border, where a container has room for a line.
                around.xs.extend([add(x0, clear), sub(x1, clear)]);
                around.ys.extend([add(y0, clear), sub(y1, clear)]);
            }
            if held.contains(name) {
                if let Some(heading) = frame.heading {
                    around.headings.push(heading);
                }
            } else if name != from && name != to {
                around.others.push((x0, y0, x1, y1));
            }
            around.xs.extend([sub(x0, clear), add(x1, clear)]);
            around.ys.extend([sub(y0, clear), add(y1, clear)]);
        }
        for tracks in arrangement.grids.values() {
            let middles = |list: &[tympan_kernel::tracks::Placed]| {
                list.windows(2)
                    .filter_map(|w| match w {
                        [a, b] => Some(half(add(i64::from(a.end), i64::from(b.start)))),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            };
            around.xs.extend(middles(&tracks.columns));
            around.ys.extend(middles(&tracks.rows));
        }
        if let Some(root) = arrangement.grids.get(&None) {
            let ends = |list: &[tympan_kernel::tracks::Placed]| {
                list.iter()
                    .flat_map(|t| [i64::from(t.start), i64::from(t.end)])
                    .collect::<Vec<_>>()
            };
            (around.columns, around.rows) = (ends(&root.columns), ends(&root.rows));
        }
        let (_, _, width, height) = sides_of(arrangement.canvas);
        if arrangement.title > 0 {
            around.title = Some((0, 0, width, arrangement.title));
        }
        around.xs.extend([clear, sub(width, clear)]);
        around.ys.extend([clear, sub(height, clear)]);
        Some(around)
    }

    /// Whether a straight stub from a box's port to `to` runs into something.
    pub(crate) fn stub_blocked(&self, port: Point, to: Point) -> bool {
        self.stub_within(port, to, 1024)
    }

    /// Whether the stub meets a box, or comes within `passing` of a heading.
    fn stub_within(&self, port: Point, to: Point, passing: i64) -> bool {
        let headings = self.headings.iter();
        self.others
            .iter()
            .copied()
            .chain(headings.map(|&h| grown(sides_of(h), passing)))
            .any(|obstacle| search::enters(obstacle, port, to))
    }

    /// The corners of the best route from `a` to `b`, leaving and entering as given, over the
    /// lines of this figure and `via`, kept off the routes already drawn.
    pub(crate) fn route(
        &self,
        a: (Point, Side, i64),
        b: (Point, Side, i64),
        via: Option<(bool, i64)>,
        routes: &[(Point, Point)],
        work: &mut u64,
    ) -> Option<Vec<Point>> {
        let (from, leave, first) = a;
        let (to, enter, last) = b;
        let out = |p: Point, side: Side, by: i64| match side {
            Side::N => (p.0, sub(p.1, by)),
            Side::E => (add(p.0, by), p.1),
            Side::S => (p.0, add(p.1, by)),
            Side::W => (sub(p.0, by), p.1),
        };
        let heading = |side: Side| match side {
            Side::E => 0,
            Side::S => 1,
            Side::W => 2,
            Side::N => 3,
        };
        let start = out(from, leave, first);
        let goal = out(to, enter, last);
        if self.stub_blocked(from, start) || self.stub_blocked(to, goal) {
            return None;
        }
        // When title_gap is narrower than a top-row north stub, let the first pass use the
        // stub's height so `room_below_title` can shift the grid down below the title band.
        let title = self
            .title
            .map(|(x0, y0, x1, bottom)| (x0, y0, x1, bottom.min(start.1).min(goal.1).max(y0)));
        let ground = Ground {
            obstacles: self
                .others
                .iter()
                .copied()
                .chain([sides_of(self.own.0), sides_of(self.own.1)])
                .map(|r| grown(r, self.clear))
                .chain(
                    self.headings
                        .iter()
                        .map(|&h| grown(sides_of(h), self.near.max(4 * 1024))),
                )
                .chain(title)
                .chain(self.heads.iter().copied())
                .collect(),
            walls: self.walls.clone(),
            walls_near: None,
            routes: routes.to_vec(),
            near: self.near,
            costs: self.costs,
        };
        // The lines the path must have come first; others too close to one kept are dropped.
        let lines = |must: [i64; 2], line: Option<i64>, others: &[i64]| {
            let mut kept: BTreeSet<i64> = must.into_iter().chain(line).collect();
            for &at in others {
                let at = floor_whole(at);
                let crowded = kept
                    .range(sub(at, self.near)..=add(at, self.near))
                    .next()
                    .is_some();
                if at >= 0 && !crowded {
                    kept.insert(at);
                }
            }
            kept.into_iter().collect::<Vec<_>>()
        };
        let line_of = |level: bool| via.and_then(|(l, at)| (l == level).then_some(at));
        let xs = lines([start.0, goal.0], line_of(false), &self.xs);
        let ys = lines([start.1, goal.1], line_of(true), &self.ys);
        let wanted = Wanted {
            start,
            start_heading: heading(leave),
            goal,
            // Into the box.
            goal_heading: heading(match enter {
                Side::N => Side::S,
                Side::E => Side::W,
                Side::S => Side::N,
                Side::W => Side::E,
            }),
            via,
        };
        *work = work.saturating_add(count(xs.len().saturating_mul(ys.len())));
        let measures = (
            measure(&self.columns, &xs, COLUMN),
            measure(&self.rows, &ys, ROW),
        );
        let (path, _) = self.memo.path(Asked {
            ground,
            xs,
            ys,
            measures,
            wanted,
        })?;
        let all: Vec<Point> = std::iter::once(from)
            .chain(path)
            .chain(std::iter::once(to))
            .collect();
        Some(search::corners(&all))
    }

    /// A place along a side of `r`, near `at`, from which a stub passes the headings by the
    /// first of the distances `passing` that the side has a place for. `None` when `at` will
    /// do, or nothing is better.
    pub(crate) fn clear_port(
        &self,
        r: Rect,
        side: Side,
        at: i64,
        stub: i64,
        (inset, passing): (i64, &[i64]),
    ) -> Option<i64> {
        let (x0, y0, x1, y1) = sides_of(r);
        let along_x = !sideways(side);
        let (low, high) = if along_x {
            (add(x0, inset), sub(x1, inset))
        } else {
            (add(y0, inset), sub(y1, inset))
        };
        let blocked = |at: i64, by: i64| {
            let port = match side {
                Side::N => (at, y0),
                Side::E => (x1, at),
                Side::S => (at, y1),
                Side::W => (x0, at),
            };
            let to = match side {
                Side::N => (at, sub(y0, stub)),
                Side::E => (add(x1, stub), at),
                Side::S => (at, add(y1, stub)),
                Side::W => (sub(x0, stub), at),
            };
            self.stub_within(port, to, by)
        };
        for &by in passing {
            if !blocked(at, by) {
                return None;
            }
            let found = self
                .headings
                .iter()
                .flat_map(|&h| {
                    let (hx0, hy0, hx1, hy1) = sides_of(h);
                    let (from, to) = if along_x { (hx0, hx1) } else { (hy0, hy1) };
                    // The search that follows wants 4 units, so no nearer than 5.
                    let off = by.max(5 * 1024);
                    [up_whole(add(to, off)), floor_whole(sub(from, off))]
                })
                .chain([floor_whole(high), up_whole(low)])
                .filter(|&c| low <= c && c <= high && !blocked(c, by))
                .min_by_key(|&c| sub(c, at).saturating_abs());
            if found.is_some() {
                return found;
            }
        }
        None
    }
}
