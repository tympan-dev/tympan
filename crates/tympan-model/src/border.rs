//! A box's border that is not solid ([borders RFC, "`border`"]): what is painted of an outline
//! whose dashes are fitted to it.
//!
//! The rules are those of a dashed edge ([`crate::drawing::dashes`]). An outline is taken side by
//! side, where a side is one straight or curved part of it:
//!
//! - a side begins and ends with a dash, and the dashes at a sharp corner are joined, so no corner
//!   is a hole; the round corner of a rectangle is solid;
//! - where one side runs on smoothly into the next, as the quarters of an oval do, one dash lies
//!   across the joint, so that a whole number of dashes goes round;
//! - the gaps of a side are stretched or shrunk to fit, and a side too short for dash, gap, dash
//!   is solid;
//! - a gap that a line would end in is closed ([`Broken::ends`]);
//! - round the heading of a table it is solid ([`Broken::solid_to`]).
//!
//! [borders RFC, "`border`"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-25-borders-and-words.md#border

use tympan_kernel::Rect;

use crate::drawing::{Dash, Op, OpKind, fitted};
use crate::geom::{PathCommand, Point};
use crate::kit::{Rgb8, Shape, Stroke};
use crate::outline::quarter;

/// A curve is measured along this many chords.
const CHORDS: i64 = 64;
/// How finely a place on a curve is told.
const FINE: i64 = 1 << 16;

/// The pattern of a border that is not solid.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Broken {
    /// Dash and gap. Dash ends on a level or an upright side fall on multiples of its grid.
    pub dash: Dash,
    /// Where lines end at the box: each as wide as its line and as deep as the border. No gap is
    /// left there ([`join`]).
    pub ends: Vec<Rect>,
    /// The level a rectangle's border is solid down to, the first gap of its sides under it: the
    /// foot of a table's heading.
    pub solid_to: Option<i32>,
}

impl Broken {
    /// The pattern of a box style's dash and gap.
    #[must_use]
    pub fn of(dash: Option<(i32, i32)>) -> Option<Broken> {
        let (on, off) = dash?;
        Some(Broken::new(Dash { on, off, grid: 1 }))
    }

    /// The pattern, before it is known where lines end.
    #[must_use]
    pub fn new(dash: Dash) -> Broken {
        Broken {
            dash,
            ends: Vec::new(),
            solid_to: None,
        }
    }
}

impl Broken {
    /// Leaves no gap in the border `width` wide of the box `rect` where one of these lines ends:
    /// each is the point it ends at, on any box, and how wide it is.
    pub fn end_at(&mut self, rect: Rect, width: i32, lines: &[(Point, i32)]) {
        self.ends = lines
            .iter()
            .flat_map(|&(at, wide)| strips(rect, at, wide, width))
            .collect();
    }
}

/// Closes the gaps that lines end in: tells every broken border of a drawing where they are. The
/// end of a line is where it stops, or the tip of the head there.
pub fn join(ops: &mut [Op]) {
    if !ops.iter().any(|op| broken(&op.kind).is_some()) {
        return;
    }
    let mut ends: Vec<(Point, i32)> = Vec::new();
    let mut wide = 0;
    for op in &*ops {
        match &op.kind {
            OpKind::Route { points, width, .. } => {
                // The heads of a line follow it.
                wide = *width;
                ends.extend(
                    points
                        .first()
                        .into_iter()
                        .chain(points.last())
                        .map(|&p| (p, wide)),
                );
            }
            OpKind::Curve { pieces, width, .. } => {
                wide = *width;
                if let Some(first) = pieces.first() {
                    ends.push((first.p0, wide));
                }
                if let Some(last) = pieces.last() {
                    ends.push((last.p3, wide));
                }
            }
            OpKind::Head { tip, .. } => ends.push((*tip, wide)),
            OpKind::Polygon { points, .. } => ends.extend(points.first().map(|&p| (p, wide))),
            OpKind::Rect { .. }
            | OpKind::Outline { .. }
            | OpKind::Area { .. }
            | OpKind::Glyphs { .. }
            | OpKind::Rule { .. }
            | OpKind::Line { .. }
            | OpKind::Dot { .. }
            | OpKind::Symbol { .. } => {}
        }
    }
    for op in ops {
        let (OpKind::Rect {
            rect, stroke, dash, ..
        }
        | OpKind::Outline {
            rect, stroke, dash, ..
        }) = &mut op.kind
        else {
            continue;
        };
        if let (Some(broken), Some(stroke)) = (dash, stroke) {
            broken.end_at(*rect, stroke.width, &ends);
        }
    }
}

fn broken(kind: &OpKind) -> Option<&Broken> {
    match kind {
        OpKind::Rect { dash, .. } | OpKind::Outline { dash, .. } => dash.as_ref(),
        OpKind::Route { .. }
        | OpKind::Curve { .. }
        | OpKind::Head { .. }
        | OpKind::Polygon { .. }
        | OpKind::Area { .. }
        | OpKind::Glyphs { .. }
        | OpKind::Rule { .. }
        | OpKind::Line { .. }
        | OpKind::Dot { .. }
        | OpKind::Symbol { .. } => None,
    }
}

/// What a line `wide` that ends at `at` would cover of the border of `rect`: nothing unless it is
/// on one of its sides.
fn strips(rect: Rect, at: Point, wide: i32, border: i32) -> Vec<Rect> {
    let low = wide.max(0) >> 1;
    let high = wide.max(0).saturating_sub(low);
    let (level, upright) = (
        at.x >= rect.x0 && at.x <= rect.x1,
        at.y >= rect.y0 && at.y <= rect.y1,
    );
    let (x0, x1) = (at.x.saturating_sub(low), at.x.saturating_add(high));
    let (y0, y1) = (at.y.saturating_sub(low), at.y.saturating_add(high));
    let mut found = Vec::new();
    if level && at.y == rect.y0 {
        let y1 = rect.y0.saturating_add(border);
        found.push(Rect {
            x0,
            y0: rect.y0,
            x1,
            y1,
        });
    }
    if level && at.y == rect.y1 {
        let y0 = rect.y1.saturating_sub(border);
        found.push(Rect {
            x0,
            y0,
            x1,
            y1: rect.y1,
        });
    }
    if upright && at.x == rect.x0 {
        let x1 = rect.x0.saturating_add(border);
        found.push(Rect {
            x0: rect.x0,
            y0,
            x1,
            y1,
        });
    }
    if upright && at.x == rect.x1 {
        let x0 = rect.x1.saturating_sub(border);
        found.push(Rect {
            x0,
            y0,
            x1: rect.x1,
            y1,
        });
    }
    found
}

/// The dashed or crossing-cut border of a rectangle as something to paint over its inside, with
/// butt ends and mitred joins; `None` where the border is solid with no crossing cutouts, or no
/// inside for a gap to show.
#[must_use]
pub fn dashed(
    rect: Rect,
    radius: i32,
    stroke: Option<Stroke<Rgb8>>,
    broken: Option<&Broken>,
) -> Option<Shape<Rgb8>> {
    border_ring(rect, radius, stroke, broken, &[])
}

/// As [`dashed`], also omitting `gaps` where crossing routes pass through the border (whether
/// the border is solid or dashed).
#[must_use]
pub fn border_ring(
    rect: Rect,
    radius: i32,
    stroke: Option<Stroke<Rgb8>>,
    broken: Option<&Broken>,
    gaps: &[Rect],
) -> Option<Shape<Rgb8>> {
    let stroke = stroke.filter(|s| s.width > 0)?;
    if broken.is_none() && gaps.is_empty() {
        return None;
    }
    let least = rect
        .x1
        .saturating_sub(rect.x0)
        .min(rect.y1.saturating_sub(rect.y0));
    (stroke.width.saturating_mul(2) < least).then(|| Shape {
        path: ring_cut(rect, radius, stroke.width, broken, gaps),
        fill: None,
        stroke: Some(stroke),
        round_caps: false,
        round_joins: false,
    })
}

/// The dashes of the border `width` wide of a rectangle whose corners have `radius`, as one path
/// of many subpaths to be stroked with butt ends and mitred joins. All of its ink is inside
/// `rect`.
#[must_use]
pub fn ring(rect: Rect, radius: i32, width: i32, broken: &Broken) -> Vec<PathCommand> {
    ring_cut(rect, radius, width, Some(broken), &[])
}

/// Perimeter path of a rectangle's border, supporting dashed borders (`broken`), crossing cutouts
/// (`gaps`), or both.
fn ring_cut(
    rect: Rect,
    radius: i32,
    width: i32,
    broken: Option<&Broken>,
    gaps: &[Rect],
) -> Vec<PathCommand> {
    let inset = width.max(0).saturating_add(1) >> 1;
    let (x0, y0) = (rect.x0.saturating_add(inset), rect.y0.saturating_add(inset));
    let (x1, y1) = (rect.x1.saturating_sub(inset), rect.y1.saturating_sub(inset));
    let least = x1.saturating_sub(x0).min(y1.saturating_sub(y0)).max(0);
    let round = radius.saturating_sub(inset).min(least >> 1).max(0);
    let at = |x: i32, y: i32| Point { x, y };
    let (left, right) = (x0.saturating_add(round), x1.saturating_sub(round));
    let (upper, lower) = (y0.saturating_add(round), y1.saturating_sub(round));
    let corners = [
        (at(right, y0), at(x1, y0), at(x1, upper)),
        (at(x1, lower), at(x1, y1), at(right, y1)),
        (at(left, y1), at(x0, y1), at(x0, lower)),
        (at(x0, upper), at(x0, y0), at(left, y0)),
    ];
    let mut sides = Vec::new();
    let mut from = at(left, y0);
    for (enter, corner, leave) in corners {
        match broken {
            Some(b) => sides.extend(headed(from, enter, b)),
            None => sides.push(Side {
                solid: true,
                ..Side::straight(from, enter)
            }),
        }
        if round > 0 {
            sides.push(Side {
                solid: true,
                ..Side::curved(enter, round_off(enter, corner, leave))
            });
        }
        from = leave;
    }
    let sides = sides.into_iter().filter(|side| side.length > 0).collect();
    painted_cut(&[(sides, true)], broken, gaps)
}

/// A straight side of a rectangle, in two where it is solid down to a level: the part under it
/// starts with the last dash above it, so that a gap follows.
fn headed(from: Point, to: Point, broken: &Broken) -> Vec<Side> {
    let whole = Side::straight(from, to);
    let Some(level) = broken.solid_to else {
        return vec![whole];
    };
    let solid = |side: Side| Side {
        solid: true,
        ..side
    };
    let (upper, lower) = (from.y.min(to.y), from.y.max(to.y));
    if lower <= level {
        return vec![solid(whole)];
    }
    let cut = level.saturating_sub(broken.dash.on);
    if upper >= cut {
        return vec![whole];
    }
    let at = Point { x: from.x, y: cut };
    if from.y < to.y {
        vec![solid(Side::straight(from, at)), Side::straight(at, to)]
    } else {
        vec![Side::straight(from, at), solid(Side::straight(at, to))]
    }
}

fn round_off(enter: Point, corner: Point, leave: Point) -> PathCommand {
    let of = |p: Point| (i64::from(p.x), i64::from(p.y));
    quarter(of(enter), of(corner), of(leave))
}

/// The dashes along a path of straight lines and cubic curves, to be stroked with butt ends and
/// round joins.
#[must_use]
pub fn along(path: &[PathCommand], broken: &Broken) -> Vec<PathCommand> {
    let mut parts: Vec<(Vec<Side>, bool)> = Vec::new();
    let mut sides: Vec<Side> = Vec::new();
    let mut start = Point { x: 0, y: 0 };
    let mut from = start;
    for command in path {
        match *command {
            PathCommand::MoveTo(to) => {
                parts.push((std::mem::take(&mut sides), false));
                (start, from) = (to, to);
            }
            PathCommand::LineTo(to) => {
                sides.push(Side::straight(from, to));
                from = to;
            }
            PathCommand::CubicTo(_, _, to) => {
                sides.push(Side::curved(from, *command));
                from = to;
            }
            PathCommand::QuadTo(control, to) => {
                // Both controls of the cubic are two thirds of the way to this one.
                let towards = |a: i32, c: i32| {
                    let way = i64::from(c).saturating_sub(i64::from(a)).saturating_mul(2);
                    a.saturating_add(narrow(way.checked_div(3).unwrap_or(0)))
                };
                let near = |a: Point| Point {
                    x: towards(a.x, control.x),
                    y: towards(a.y, control.y),
                };
                let cubic = PathCommand::CubicTo(near(from), near(to), to);
                sides.push(Side::curved(from, cubic));
                from = to;
            }
            PathCommand::Close => {
                sides.push(Side::straight(from, start));
                parts.push((std::mem::take(&mut sides), true));
                from = start;
            }
        }
    }
    parts.push((sides, false));
    for (sides, _) in &mut parts {
        sides.retain(|side| side.length > 0);
    }
    painted(&parts, broken)
}

/// One straight or curved part of an outline.
#[derive(Clone, Debug)]
struct Side {
    /// Its four points: a straight one has its controls on its ends.
    points: [Point; 4],
    straight: bool,
    /// Whether it has no gaps whatever its length.
    solid: bool,
    length: i64,
    /// How far along it each chord of a curve ends.
    marks: Vec<i64>,
}

fn narrow(value: i64) -> i32 {
    i32::try_from(value).unwrap_or(if value < 0 { i32::MIN } else { i32::MAX })
}

/// The way from one point to another.
fn way(from: Point, to: Point) -> (i64, i64) {
    (
        i64::from(to.x).saturating_sub(i64::from(from.x)),
        i64::from(to.y).saturating_sub(i64::from(from.y)),
    )
}

/// The length of a way given in `1 / 2^shift` of a sub-unit, to the nearest sub-unit below.
fn length((x, y): (i64, i64)) -> i64 {
    let square = |v: i64| {
        let v = u128::from(v.unsigned_abs());
        v.saturating_mul(v)
    };
    i64::try_from(square(x).saturating_add(square(y)).isqrt()).unwrap_or(i64::MAX)
}

impl Side {
    fn straight(from: Point, to: Point) -> Side {
        Side {
            points: [from, from, to, to],
            straight: true,
            solid: false,
            length: length(way(from, to)),
            marks: Vec::new(),
        }
    }

    fn curved(from: Point, command: PathCommand) -> Side {
        let points = match command {
            PathCommand::CubicTo(one, two, to) => [from, one, two, to],
            PathCommand::MoveTo(to) | PathCommand::LineTo(to) | PathCommand::QuadTo(_, to) => {
                return Side::straight(from, to);
            }
            PathCommand::Close => return Side::straight(from, from),
        };
        // Places on the curve in 1 / 64^3 of a sub-unit, where they are exact.
        let place = |k: i64| {
            let l = CHORDS.saturating_sub(k);
            let part = |a: i64, b: i64, c: i64| a.saturating_mul(b).saturating_mul(c);
            let weights = [
                part(l, l, l),
                part(l, l, k).saturating_mul(3),
                part(l, k, k).saturating_mul(3),
                part(k, k, k),
            ];
            let on = |of: fn(Point) -> i32| {
                points.iter().zip(weights).fold(0_i64, |sum, (&p, w)| {
                    sum.saturating_add(i64::from(of(p)).saturating_mul(w))
                })
            };
            (on(|p| p.x), on(|p| p.y))
        };
        let mut marks = Vec::new();
        let mut gone = 0_i64;
        let mut last = place(0);
        for k in 1..=CHORDS {
            let next = place(k);
            let chord = (next.0.saturating_sub(last.0), next.1.saturating_sub(last.1));
            gone = gone.saturating_add(length(chord));
            marks.push(gone >> 18);
            last = next;
        }
        Side {
            points,
            straight: false,
            solid: false,
            length: gone >> 18,
            marks,
        }
    }

    /// The way it leaves its start, or arrives at its end.
    fn heading(&self, at_end: bool) -> (i64, i64) {
        let [a, b, c, d] = self.points;
        let tries = if at_end {
            [(c, d), (b, d), (a, d)]
        } else {
            [(a, b), (a, c), (a, d)]
        };
        let mut ways = tries.into_iter().map(|(from, to)| way(from, to));
        ways.find(|&w| w != (0, 0)).unwrap_or((0, 0))
    }

    /// How far along the curve, in `FINE`ths of its parameter, `distance` along it is.
    fn parameter(&self, distance: i64) -> i64 {
        let step = FINE.checked_div(CHORDS).unwrap_or(1);
        let mut before = 0_i64;
        let mut base = 0_i64;
        for &mark in &self.marks {
            if distance <= mark {
                let chord = mark.saturating_sub(before).max(1);
                let over = distance.saturating_sub(before).max(0);
                let part = over.saturating_mul(step).checked_div(chord);
                return base.saturating_add(part.unwrap_or(0)).min(FINE);
            }
            before = mark;
            base = base.saturating_add(step);
        }
        FINE
    }

    /// The part of it from one distance to another, as the point it starts at and one command.
    fn part(&self, from: i64, to: i64) -> (Point, PathCommand) {
        if self.straight {
            return (self.on(from), PathCommand::LineTo(self.on(to)));
        }
        if from <= 0 && to >= self.length {
            let [a, b, c, d] = self.points;
            return (a, PathCommand::CubicTo(b, c, d));
        }
        let (s, t) = (self.parameter(from), self.parameter(to));
        let one = self.blossom([s, s, t]);
        let two = self.blossom([s, t, t]);
        (self.on(from), PathCommand::CubicTo(one, two, self.on(to)))
    }

    /// The point `distance` along it.
    fn on(&self, distance: i64) -> Point {
        let [from, _, _, to] = self.points;
        if distance <= 0 {
            return from;
        }
        if distance >= self.length {
            return to;
        }
        if self.straight {
            let (x, y) = way(from, to);
            let on = |start: i32, whole: i64| {
                let gone = i128::from(whole).saturating_mul(i128::from(distance));
                let gone = gone.checked_div(i128::from(self.length)).unwrap_or(0);
                start.saturating_add(i32::try_from(gone).unwrap_or(0))
            };
            return Point {
                x: on(from.x, x),
                y: on(from.y, y),
            };
        }
        let t = self.parameter(distance);
        self.blossom([t, t, t])
    }

    /// The blossom of the curve, whose values are the points and controls of its parts.
    fn blossom(&self, at: [i64; 3]) -> Point {
        // Kept in 1 / 256 of a sub-unit until the end.
        let fine = |p: Point| (i64::from(p.x) << 8, i64::from(p.y) << 8);
        let [mut a, mut b, mut c, d] = self.points.map(fine);
        let between = |p: (i64, i64), q: (i64, i64), t: i64| {
            let one = |p: i64, q: i64| {
                let step = q.saturating_sub(p).saturating_mul(t);
                p.saturating_add(step.checked_div(FINE).unwrap_or(0))
            };
            (one(p.0, q.0), one(p.1, q.1))
        };
        let [first, second, third] = at;
        (a, b, c) = (
            between(a, b, first),
            between(b, c, first),
            between(c, d, first),
        );
        (a, b) = (between(a, b, second), between(b, c, second));
        let (x, y) = between(a, b, third);
        let whole = |v: i64| narrow(v.saturating_add(128) >> 8);
        Point {
            x: whole(x),
            y: whole(y),
        }
    }

    /// Its gaps, each from where the dash before it ends to where the next starts. `into` is how
    /// much of a dash it has at each end: the whole of one, or half of one across a joint.
    fn gaps(&self, dash: Dash, [first, last]: [i64; 2]) -> Vec<(i64, i64)> {
        if self.solid {
            return Vec::new();
        }
        let on = i64::from(dash.on);
        // Longer by what the dashes at its ends have on the other side of the joints.
        let before = on.saturating_sub(first);
        let whole = self
            .length
            .saturating_add(before)
            .saturating_add(on.saturating_sub(last));
        fitted(whole, dash)
            .into_iter()
            .map(|(from, to)| {
                (
                    self.gridded(from, before, dash.grid),
                    self.gridded(to, before, dash.grid),
                )
            })
            .filter(|&(from, to)| from > 0 && from < to && to < self.length)
            .collect()
    }

    /// A distance along the pattern as one along the side, its place on a multiple of `grid` when
    /// the side is level or upright.
    fn gridded(&self, along: i64, before: i64, grid: i32) -> i64 {
        let along = along.saturating_sub(before);
        let grid = i64::from(grid.max(1));
        let [from, _, _, to] = self.points;
        let (start, forward) = match way(from, to) {
            _ if !self.straight => return along,
            (x, 0) => (i64::from(from.x), x > 0),
            (0, y) => (i64::from(from.y), y > 0),
            _ => return along,
        };
        let start = if forward {
            start
        } else {
            start.saturating_neg()
        };
        let place = start.saturating_add(along).saturating_add(grid >> 1);
        let place = place
            .checked_div_euclid(grid)
            .unwrap_or(0)
            .saturating_mul(grid);
        place.saturating_sub(start)
    }

    /// Whether a line ends in the gap between these distances: whether what holds the gap meets
    /// one of `ends`.
    fn met(&self, (from, to): (i64, i64), ends: &[Rect]) -> bool {
        let middle = from.saturating_add(to) >> 1;
        let points = [from, middle, to].map(|d| self.on(d));
        let fold = |of: fn(Point) -> i32| {
            points.iter().fold((i32::MAX, i32::MIN), |(low, high), &p| {
                (low.min(of(p)), high.max(of(p)))
            })
        };
        let ((x0, x1), (y0, y1)) = (fold(|p| p.x), fold(|p| p.y));
        ends.iter().any(|end| {
            x0 < end.x1
                && end.x0 < x1.max(x0.saturating_add(1))
                && y0 < end.y1
                && end.y0 < y1.max(y0.saturating_add(1))
        })
    }
}

/// Whether one side runs on into the next: they turn by less than a sixteenth at the joint.
fn smooth(before: &Side, after: &Side) -> bool {
    let ((ax, ay), (bx, by)) = (before.heading(true), after.heading(false));
    let product = |a: i64, b: i64| i128::from(a).saturating_mul(i128::from(b));
    let turn = product(ax, by).saturating_sub(product(ay, bx));
    let on = product(ax, bx).saturating_add(product(ay, by));
    on > 0 && turn.saturating_abs().saturating_mul(16) <= on
}

/// The dashes of paths, each given as its sides and whether it is closed.
fn painted(parts: &[(Vec<Side>, bool)], broken: &Broken) -> Vec<PathCommand> {
    painted_cut(parts, Some(broken), &[])
}

/// Like [`painted`], supporting optional dash `broken` and crossing `gaps`.
fn painted_cut(
    parts: &[(Vec<Side>, bool)],
    broken: Option<&Broken>,
    gaps: &[Rect],
) -> Vec<PathCommand> {
    let mut path = Vec::new();
    for (sides, closed) in parts {
        let mut pieces = pieces_cut(sides, *closed, broken, gaps);
        // One that nothing breaks is closed as it was, for its last join.
        let whole = *closed && pieces.len() == 1;
        // The last dash of a closed path runs on into the first.
        if *closed
            && pieces.len() > 1
            && let Some((start, mut commands)) = pieces.pop()
            && let Some(first) = pieces.first_mut()
        {
            commands.append(&mut first.1);
            *first = (start, commands);
        }
        for (start, commands) in pieces {
            if !commands.is_empty() {
                path.push(PathCommand::MoveTo(start));
                path.extend(commands);
            }
        }
        if whole {
            path.push(PathCommand::Close);
        }
    }
    path
}

/// Intervals along straight `side` covered by crossing `gaps`.
fn crossing_intervals(side: &Side, gaps: &[Rect]) -> Vec<(i64, i64)> {
    if !side.straight || gaps.is_empty() || side.length <= 0 {
        return Vec::new();
    }
    let [from, _, _, to] = side.points;
    let mut out = Vec::new();
    for gap in gaps {
        let cut = if from.y == to.y {
            if gap.y0 <= from.y && from.y <= gap.y1 {
                let lo = from.x.min(to.x).max(gap.x0);
                let hi = from.x.max(to.x).min(gap.x1);
                if lo < hi {
                    let d0 = i64::from(lo).saturating_sub(i64::from(from.x)).abs();
                    let d1 = i64::from(hi).saturating_sub(i64::from(from.x)).abs();
                    Some((d0.min(d1), d0.max(d1)))
                } else {
                    None
                }
            } else {
                None
            }
        } else if from.x == to.x {
            if gap.x0 <= from.x && from.x <= gap.x1 {
                let lo = from.y.min(to.y).max(gap.y0);
                let hi = from.y.max(to.y).min(gap.y1);
                if lo < hi {
                    let d0 = i64::from(lo).saturating_sub(i64::from(from.y)).abs();
                    let d1 = i64::from(hi).saturating_sub(i64::from(from.y)).abs();
                    Some((d0.min(d1), d0.max(d1)))
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        };
        if let Some((a, b)) = cut {
            let a = a.clamp(0, side.length);
            let b = b.clamp(0, side.length);
            if a < b {
                out.push((a, b));
            }
        }
    }
    out
}

/// Merges overlapping or touching gap intervals.
fn merge_intervals(mut intervals: Vec<(i64, i64)>) -> Vec<(i64, i64)> {
    intervals.sort_unstable();
    let mut merged: Vec<(i64, i64)> = Vec::new();
    for (a, b) in intervals {
        if a >= b {
            continue;
        }
        if let Some(last) = merged.last_mut()
            && a <= last.1
        {
            last.1 = last.1.max(b);
        } else {
            merged.push((a, b));
        }
    }
    merged
}

/// The unbroken pieces of a path from its start to its end, each as where it starts and what
/// follows.
fn pieces_cut(
    sides: &[Side],
    closed: bool,
    broken: Option<&Broken>,
    gaps: &[Rect],
) -> Vec<(Point, Vec<PathCommand>)> {
    let Some(first) = sides.first() else {
        return Vec::new();
    };
    let on = broken.map_or(0, |b| i64::from(b.dash.on));
    // How much of a dash the side after a joint begins with: half where the two run on.
    let into = |before: Option<&Side>, after: Option<&Side>| match (before, after) {
        (Some(a), Some(b)) if !a.solid && !b.solid && smooth(a, b) => on >> 1,
        _ => on,
    };
    let last = sides.last().filter(|_| closed);
    let mut done = Vec::new();
    let mut open = (first.on(0), Vec::new());
    for (n, side) in sides.iter().enumerate() {
        let mut side_gaps = crossing_intervals(side, gaps);
        if let Some(broken) = broken {
            let before = n.checked_sub(1).map_or(last, |m| sides.get(m));
            let next = sides.get(n.saturating_add(1));
            let after = next.or_else(|| sides.first().filter(|_| closed));
            let ends = [into(before, Some(side)), into(Some(side), after)];
            for (stop, start) in side.gaps(broken.dash, ends) {
                if !side.met((stop, start), &broken.ends) {
                    side_gaps.push((stop, start));
                }
            }
        }
        let side_gaps = merge_intervals(side_gaps);
        let mut from = 0;
        for (stop, start) in side_gaps {
            if stop > from {
                open.1.push(side.part(from, stop).1);
            }
            if !open.1.is_empty() {
                done.push(std::mem::replace(&mut open, (side.on(start), Vec::new())));
            } else {
                open = (side.on(start), Vec::new());
            }
            from = start;
        }
        if from < side.length {
            open.1.push(side.part(from, side.length).1);
        }
    }
    if !open.1.is_empty() {
        done.push(open);
    }
    done
}

#[cfg(test)]
mod tests {
    use super::{Broken, along, join, ring};
    use crate::drawing::{Dash, Op, OpKind};
    use crate::geom::{PathCommand, Point};
    use crate::kit::{Rgb8, Stroke};
    use crate::outline::BoxShape;
    use tympan_kernel::Rect;

    const U: i32 = 1024;
    const INK: Rgb8 = Rgb8 { r: 0, g: 0, b: 0 };

    fn dashed() -> Broken {
        Broken::new(Dash {
            on: 6 * U,
            off: 4 * U,
            grid: 1,
        })
    }

    fn a_box(w: i32, h: i32) -> Rect {
        Rect {
            x0: 0,
            y0: 0,
            x1: w * U,
            y1: h * U,
        }
    }

    /// The ends of every subpath.
    fn dashes(path: &[PathCommand]) -> Vec<(Point, Point)> {
        let mut all: Vec<(Point, Point)> = Vec::new();
        for command in path {
            match *command {
                PathCommand::MoveTo(p) => all.push((p, p)),
                PathCommand::LineTo(p)
                | PathCommand::QuadTo(_, p)
                | PathCommand::CubicTo(_, _, p) => {
                    if let Some(last) = all.last_mut() {
                        last.1 = p;
                    }
                }
                PathCommand::Close => {}
            }
        }
        all
    }

    /// Whether some dash on the level `y` holds all of `x0` to `x1`.
    fn inked(path: &[PathCommand], y: i32, (x0, x1): (i32, i32)) -> bool {
        let mut at = Point { x: 0, y: 0 };
        let mut spans: Vec<(i32, i32)> = Vec::new();
        for command in path {
            match *command {
                PathCommand::LineTo(p) => {
                    if at.y == y && p.y == y {
                        spans.push((at.x.min(p.x), at.x.max(p.x)));
                    }
                    at = p;
                }
                PathCommand::MoveTo(p)
                | PathCommand::QuadTo(_, p)
                | PathCommand::CubicTo(_, _, p) => {
                    at = p;
                }
                PathCommand::Close => {}
            }
        }
        spans.iter().any(|&(a, b)| a <= x0 && x1 <= b)
    }

    #[test]
    fn every_corner_of_a_rectangle_is_solid_and_leads_into_a_dash() {
        for (w, h) in [(80, 40), (101, 57), (64, 33), (200, 48)] {
            for radius in [0, 8] {
                let path = ring(a_box(w, h), radius * U, U, &dashed());
                let half = U / 2;
                let (left, right) = (radius.max(0) * U, (w - radius) * U);
                // A whole dash beside each corner, above and below.
                for y in [half, h * U - half] {
                    let (from, to) = (left.max(half), right.min(w * U - half));
                    assert!(
                        inked(&path, y, (from, from + 6 * U - half)),
                        "{w} {h} {radius}"
                    );
                    assert!(inked(&path, y, (to - 6 * U + half, to)), "{w} {h} {radius}");
                }
                assert!(dashes(&path).len() > 8, "it is dashed at all");
            }
        }
    }

    #[test]
    fn a_whole_number_of_dashes_goes_round_an_oval_with_one_on_each_middle() {
        let path = BoxShape::Oval.paint(
            a_box(120, 60),
            U,
            0,
            INK,
            Some(Stroke {
                color: INK,
                width: U,
            }),
        );
        let dashes = dashes(&along(&path[0].path, &dashed()));
        assert_eq!(dashes.len() % 4, 0);
        // The dash across the left middle starts as far under it as it ends above it.
        let left = dashes
            .iter()
            .find(|(a, b)| a.y > 30 * U && b.y < 30 * U && a.x < 10 * U);
        let &(a, b) = left.expect("a dash across the left middle");
        assert!((a.y - 30 * U - (30 * U - b.y)).abs() <= 8, "{a:?} {b:?}");
    }

    #[test]
    fn a_short_side_is_solid() {
        let path = ring(a_box(15, 15), 0, U, &dashed());
        assert_eq!(dashes(&path).len(), 1);
        assert_eq!(path.last(), Some(&PathCommand::Close));
    }

    #[test]
    fn a_line_never_ends_in_a_gap() {
        let rect = a_box(100, 40);
        let stroke = Stroke {
            color: INK,
            width: U,
        };
        for x in 10..90 {
            let mut ops = [
                Op {
                    item: 0,
                    parts: false,
                    kind: OpKind::Rect {
                        rect,
                        radius: 8 * U,
                        fill: Some(INK),
                        stroke: Some(stroke),
                        dash: Some(dashed()),
                        gaps: Vec::new(),
                    },
                },
                Op {
                    item: 1,
                    parts: false,
                    kind: OpKind::Route {
                        points: vec![
                            Point {
                                x: x * U,
                                y: -40 * U,
                            },
                            Point { x: x * U, y: 0 },
                        ],
                        radius: 0,
                        width: 2 * U,
                        color: INK,
                        dash: None,
                        stem: None,
                        gaps: Vec::new(),
                    },
                },
            ];
            join(&mut ops);
            let OpKind::Rect {
                dash: Some(broken), ..
            } = &ops[0].kind
            else {
                panic!("a dashed box");
            };
            let path = ring(rect, 8 * U, U, broken);
            assert!(inked(&path, U / 2, ((x - 1) * U, (x + 1) * U)), "{x}");
            // The other side keeps its gaps.
            assert!(dashes(&path).len() >= dashes(&ring(rect, 8 * U, U, &dashed())).len() - 1);
        }
    }

    /// The dashes of a side under a heading start with a gap at its foot, on both sides, and
    /// what is above is one piece: the last dash and the first are joined by it.
    #[test]
    fn a_border_is_solid_down_to_a_level_and_opens_there() {
        for (radius, level) in [(0, 34), (8, 34), (8, 28)] {
            let rect = a_box(140, 100);
            let broken = Broken {
                solid_to: Some(level * U),
                ..dashed()
            };
            let pieces = dashes(&ring(rect, radius * U, U, &broken));
            let half = U / 2;
            let above: Vec<_> = pieces
                .iter()
                .filter(|(a, b)| a.y <= level * U || b.y <= level * U)
                .collect();
            // Up the left side, over the top and down the right, from the foot to the foot.
            let foot = |x: i32| Point { x, y: level * U };
            assert_eq!(
                above,
                [&(foot(half), foot(140 * U - half))],
                "{radius} {level}"
            );
            assert!(pieces.len() > 20, "the rest is dashed");
        }
    }

    #[test]
    fn dash_ends_fall_on_the_grid() {
        let snapped = Broken::new(Dash {
            on: 6 * U,
            off: 4 * U,
            grid: U,
        });
        // One pixel wide, so the sides run along the middles of pixels.
        for (from, to) in dashes(&ring(a_box(83, 47), 0, U, &snapped)) {
            for p in [from, to] {
                let half = U / 2;
                let across = p.x == half || p.x == 83 * U - half;
                assert_eq!(if across { p.y } else { p.x } % U, 0, "{p:?}");
            }
        }
    }
}
