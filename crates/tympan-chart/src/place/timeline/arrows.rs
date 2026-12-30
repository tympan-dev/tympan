//! The arrows of `after`. A few forms are tried first, in a set order: straight along a row,
//! else one bend into the later item's side, else straight into its top or bottom. An arrow
//! that none of them leaves clear is searched for ([`super::search`]) once every other has its
//! form, so that a plain plan looks plain and the same plan gives the same arrows.

use super::model::Looks;
use super::search;
use crate::place::geometry::{U, mix, up};
use crate::place::sheet::Sheet;
use tympan_kernel::{Edge, Item, Role};
use tympan_model::contrast::{APCA_NON_TEXT, apca_lc};
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::drawing::{Op, OpKind, bends};
use tympan_model::figure::Figure;
use tympan_model::geom::{Point, Rect};
use tympan_model::id::{ChartPart, ItemRef};
use tympan_model::kit::{Kit, Rgb8};
use tympan_model::timeline::Timeline;

/// The paper an arrow keeps from a bar or words it passes.
pub(super) const AIR: i32 = 3 * U;
/// How far in from an end of a bar an arrow leaves it, or comes into it.
pub(super) const IN: i32 = 8 * U;
/// How far from a corner a way that was searched for crosses another arrow.
pub(super) const CROSSED: i32 = 4 * U;
/// How far off a bar an arrow runs along, where it cannot go straight down.
const OFF: i32 = 5 * U;
/// The radius a bar's corner takes off each end of its side.
const CORNER: i32 = 4 * U;
/// The line left before the head of an arrow that has turned.
const LAST: i32 = 6 * U;
/// How many orders the arrows are placed in before a plan is refused.
const ROUNDS: u32 = 4;
/// The paper between an arrow's corners or head and what they pass: a unit, as the check asks,
/// and one more for what snapping to pixels moves.
const CLOSE: i32 = 2 * U;
/// What a head keeps from the rest of its own line, and one sub-unit more. A picture at its own
/// size or larger moves a side of a head by at most a pixel (its place and its width are each
/// rounded by half), and a side of a leg or of a bend by at most another, a pixel being at most
/// a unit there: more than two units apart stays apart. Along the last leg the head and the
/// last corner are rounded together and need less.
const OWN: i32 = 2 * U + 1;
/// What a line needs against the paper, in tenths of APCA `|L^c|`.
const LINE_CONTRAST: u32 = APCA_NON_TEXT;
/// The most corners an arrow turns and is still followed at a glance.
const MANY: usize = 4;
/// The head of an edge that states none.
const HEAD: (i32, i32) = (6 * U, 6 * U);

/// An item as an arrow sees it.
#[derive(Clone, Copy)]
pub(super) struct End {
    /// Its bar or diamond among the scene's items.
    pub index: usize,
    pub rect: Rect,
    /// A diamond, which a line meets at its tips only.
    pub point: bool,
}

/// An arrow that has found its way.
pub(super) struct Way {
    /// Which of the plan's arrows it is.
    n: usize,
    pub from: usize,
    pub to: usize,
    pub points: Vec<Point>,
}

/// The measures of an arrow's line and head.
#[derive(Clone, Copy)]
pub(super) struct Shape<'a> {
    pub width: i32,
    pub length: i32,
    pub across: i32,
    /// The paper it keeps from what it passes.
    pub air: i32,
    /// The least last leg of one that has turned.
    pub last: i32,
    /// The usual radius of a corner.
    pub corner: i32,
    /// Where an arrow may run: from the axis's beginning to the chart's edge, between the
    /// first lane and the axis.
    pub plot: Rect,
    /// Where the rules across the plot are: a line may cross one and not run along it.
    pub rules: &'a [i32],
}

/// An arrow to be drawn.
#[derive(Clone, Copy)]
struct Wanted {
    /// Which of the plan's arrows it is.
    n: usize,
    from: usize,
    to: usize,
    a: End,
    b: End,
}

/// An arrow with no way, and why.
pub(super) struct Lost {
    pub from: usize,
    pub to: usize,
    pub why: Diagnostic,
}

/// Finds ways for `all`: those of `first` before the others, each by its own forms or a search;
/// then, of the others, every one a form leaves clear and last those that are searched for.
/// Returns the ways and, of each arrow without one, the item in its most direct way.
fn lay(
    sheet: &Sheet<'_>,
    all: &[Wanted],
    first: &[usize],
    shape: Shape<'_>,
    steps: &mut usize,
) -> (Vec<Way>, Vec<(usize, Option<usize>)>) {
    let mut ways: Vec<Way> = Vec::new();
    let mut lost = Vec::new();
    let formed = |ways: &[Way], w: &Wanted| {
        let mut blocked = None;
        let found = paths(w.a, w.b).into_iter().find(|path| {
            match obstacle(sheet, ways, (w.from, w.to), (w.a, w.b), path, (shape, true)) {
                None => true,
                Some((by, _)) => {
                    blocked.get_or_insert(by);
                    false
                }
            }
        });
        (found, blocked)
    };
    let searched = |ways: &[Way], w: &Wanted, steps: &mut usize| {
        let judge = |path: &[Point]| {
            obstacle(
                sheet,
                ways,
                (w.from, w.to),
                (w.a, w.b),
                path,
                (shape, false),
            )
            .map(|(_, spot)| spot)
        };
        search::way(
            sheet,
            ways,
            (w.from, w.to),
            (w.a, w.b),
            shape,
            steps,
            &judge,
        )
    };
    let way = |w: &Wanted, points| Way {
        n: w.n,
        from: w.from,
        to: w.to,
        points,
    };
    for w in first.iter().filter_map(|&n| all.iter().find(|w| w.n == n)) {
        let (found, blocked) = formed(&ways, w);
        match found.or_else(|| searched(&ways, w, steps)) {
            Some(points) => ways.push(way(w, points)),
            None => lost.push((w.n, blocked)),
        }
    }
    let mut rest = Vec::new();
    for w in all.iter().filter(|w| !first.contains(&w.n)) {
        match formed(&ways, w) {
            (Some(points), _) => ways.push(way(w, points)),
            (None, blocked) => rest.push((w, blocked)),
        }
    }
    for (w, blocked) in rest {
        match searched(&ways, w, steps) {
            Some(points) => ways.push(way(w, points)),
            None => lost.push((w.n, blocked)),
        }
    }
    (ways, lost)
}

/// Draws every arrow and returns the kernel's edges.
///
/// # Errors
///
/// G018 for each arrow that none of the places leaves clear.
pub(super) fn draw(
    sheet: &mut Sheet<'_>,
    figure: &Figure,
    timeline: &Timeline,
    kit: &Kit,
    (ends, plot, rules): (&[Option<End>], Rect, &[i32]),
    steps: &mut usize,
) -> Result<(Vec<Edge>, Looks), Vec<Lost>> {
    let width = kit.timeline.arrow;
    // Four fifths of a diagram's head, its width an even number of units so that the tip is
    // on the line's middle.
    let (length, across) = kit.edge.head.map_or(HEAD, |h| (h.length, h.width));
    let length = four_fifths(length);
    let across = four_fifths(across >> 1).saturating_mul(2);
    let shape = Shape {
        width,
        length,
        across,
        air: AIR,
        last: length.saturating_add(CROSSED),
        corner: kit.edge.corner,
        plot,
        rules,
    };
    let all: Vec<Wanted> = timeline
        .arrows()
        .into_iter()
        .enumerate()
        .filter_map(|(n, (from, to))| {
            let (a, b) = ((*ends.get(from)?)?, (*ends.get(to)?)?);
            Some(Wanted { n, from, to, a, b })
        })
        .collect();
    // In the order written; then, while some have no way, again with those placed before all
    // the others, so that they choose first. A plan whose arrows all find a way at once is
    // never placed any other way.
    let mut first: Vec<usize> = Vec::new();
    let mut turns: u32 = 0;
    let mut ways = loop {
        let (ways, lost) = lay(sheet, &all, &first, shape, steps);
        if lost.is_empty() {
            break ways;
        }
        turns = turns.saturating_add(1);
        let again = lost.iter().any(|(n, _)| !first.contains(n));
        if turns >= ROUNDS || !again {
            let lost = lost.into_iter().filter_map(|(n, blocked)| {
                let wanted = all.iter().find(|w| w.n == n)?;
                let by = blocked.and_then(|at| sheet.items.get(at).map(|_| at));
                let by = by.and_then(|at| sheet.table.get(at));
                Some(Lost {
                    from: wanted.from,
                    to: wanted.to,
                    why: no_way(figure, timeline, (wanted.from, wanted.to), by),
                })
            });
            return Err(lost.collect());
        }
        // The latest lost go to the front.
        let mut next: Vec<usize> = lost.iter().map(|&(n, _)| n).collect();
        next.extend(first.iter().filter(|n| !lost.iter().any(|l| l.0 == **n)));
        first = next;
    };
    ways.sort_by_key(|way| way.n);
    let corners = |way: &Way| way.points.len().saturating_sub(2);
    let in_the_way = ways
        .iter()
        .filter(|way| corners(way) > MANY)
        .filter_map(|way| {
            let wanted = all.iter().find(|w| w.n == way.n)?;
            let direct = paths(wanted.a, wanted.b).into_iter().next()?;
            let ways: &[Way] = &[];
            let (at, _) = obstacle(
                sheet,
                ways,
                (way.from, way.to),
                (wanted.a, wanted.b),
                &direct,
                (shape, true),
            )?;
            sheet.items.get(at)?;
            let ItemRef::Chart(_, ChartPart::ItemLabel(n)) = sheet.table.get(at)? else {
                return None;
            };
            Some(*n)
        })
        .collect();
    let long_lanes: Vec<(usize, usize)> = ways
        .iter()
        .filter(|way| corners(way) > MANY)
        .filter_map(|way| {
            let a = timeline.items.get(way.from)?.lane;
            let b = timeline.items.get(way.to)?.lane;
            Some((a.min(b), a.max(b)))
        })
        .collect();
    let looks = Looks {
        over4: long_lanes.len(),
        corners: ways.iter().map(corners).sum(),
        in_the_way,
        long_lanes,
        long: ways.iter().any(|way| corners(way) > MANY),
        room: Vec::new(),
        apart: false,
    };

    let trunks = shared(&ways);
    // Lighter than a line of a diagram: the bars are what is read, the arrows their order.
    let color = legible(kit.paper, kit.neutral.line);
    let mut edges = Vec::new();
    for (n, way) in ways.iter().enumerate() {
        let (Some(&Some(a)), Some(&Some(b))) = (ends.get(way.from), ends.get(way.to)) else {
            continue;
        };
        let item = |role, rect| Item {
            role,
            rect,
            slot: rect,
            parent: None,
            edge: Some(edges.len()),
        };
        let first = sheet.items.len();
        let legs = way.points.len().saturating_sub(1);
        for (i, pair) in way.points.windows(2).enumerate() {
            let [p, q] = pair else { continue };
            let turns = (i > 0, i.saturating_add(1) < legs);
            sheet.table.push(ItemRef::Edge(n));
            sheet
                .items
                .push(item(Role::Segment, strip(*p, *q, width, turns)));
        }
        // The line stops at the base of its head; its segment runs on to the border.
        let drawn = line(&way.points, length);
        let (Some(&tip), Some(&back)) = (way.points.last(), drawn.last()) else {
            continue;
        };
        let (Some(&before), dir) = (way.points.iter().rev().nth(1), |a: i32, b: i32| {
            a.saturating_sub(b).signum()
        }) else {
            continue;
        };
        let (dx, dy) = (dir(tip.x, before.x), dir(tip.y, before.y));
        let radius = kit.edge.corner;
        for bend in bends(&drawn, radius, width).into_iter().flatten() {
            sheet.table.push(ItemRef::Edge(n));
            sheet.items.push(item(Role::Mark, bend.ink));
        }
        sheet.ops.push(Op {
            item: first,
            parts: false,
            kind: OpKind::Route {
                points: drawn,
                radius,
                width,
                color,
                dash: None,
                stem: None,
                gaps: Vec::new(),
            },
        });
        let half = across >> 1;
        let wing = |sign: i32| Point {
            x: back
                .x
                .saturating_add(half.saturating_mul(sign).saturating_mul(dy)),
            y: back
                .y
                .saturating_add(half.saturating_mul(sign).saturating_mul(dx)),
        };
        let corners = [tip, wing(1), wing(-1)];
        let mark = sheet.table.push(ItemRef::EdgeMark(n));
        sheet.items.push(item(Role::Mark, bounds(&corners)));
        sheet.ops.push(Op {
            item: mark,
            parts: false,
            kind: OpKind::Polygon {
                points: corners.to_vec(),
                fill: color,
            },
        });
        edges.push(Edge {
            from: a.index,
            to: b.index,
            first,
            count: legs,
            trunk: trunks.get(n).copied().flatten(),
        });
    }
    Ok((edges, looks))
}

/// The line of an arrow along `path`: it stops at the base of its head.
fn line(path: &[Point], length: i32) -> Vec<Point> {
    let mut drawn = path.to_vec();
    let (Some(&tip), Some(&before)) = (path.last(), path.iter().rev().nth(1)) else {
        return drawn;
    };
    if let Some(last) = drawn.last_mut() {
        *last = Point {
            x: tip
                .x
                .saturating_sub(length.saturating_mul(tip.x.saturating_sub(before.x).signum())),
            y: tip
                .y
                .saturating_sub(length.saturating_mul(tip.y.saturating_sub(before.y).signum())),
        };
    }
    drawn
}

/// The boxes of the rounded corners of an arrow along `path`, each corner clamped to its own
/// adjoining legs by [`bends`].
fn rounds(path: &[Point], shape: Shape) -> Vec<Rect> {
    let drawn = line(path, shape.length);
    let all = bends(&drawn, shape.corner, shape.width)
        .into_iter()
        .flatten();
    all.map(|bend| bend.ink).collect()
}

/// The line's colour: the lightest mix of the neutral line and the paper, from seven tenths of
/// the line up, that stands against the paper as a line must, and else the line itself.
/// Mixes `line` toward `paper` as quietly as possible while keeping enough headroom over
/// `LINE_CONTRAST` to clear APCA Lc 30 across tinted timeline bands as well as bare paper.
fn legible(paper: Rgb8, line: Rgb8) -> Rgb8 {
    let target = LINE_CONTRAST.saturating_add(40);
    (70..100)
        .map(|percent| mix(paper, line, percent))
        .find(|&color| apca_lc(color, paper).unsigned_abs() >= target)
        .unwrap_or(line)
}

/// Four fifths of a length, to the next whole unit.
fn four_fifths(length: i32) -> i32 {
    up(length.saturating_mul(4).div_euclid(5))
}

fn middle(a: i32, b: i32) -> i32 {
    a.midpoint(b)
}

/// The places to try, the most natural first.
fn paths(a: End, b: End) -> Vec<Vec<Point>> {
    let (e, l) = (a.rect, b.rect);
    let (ey, ly) = (middle(e.y0, e.y1), middle(l.y0, l.y1));
    let at = |x, y| Point { x, y };
    let mut all = Vec::new();
    if ey == ly {
        all.push(vec![at(e.x1, ey), at(l.x0, ly)]);
        return all;
    }
    let below = ly > ey;
    let leave = if below { e.y1 } else { e.y0 };
    let arrive = if below { l.y0 } else { l.y1 };
    let centre = middle(e.x0, e.x1);
    // Where a line may stand on a side of `r`: clear of its round corners.
    let on = |x: i32, r: Rect| x >= r.x0.saturating_add(CORNER) && x <= r.x1.saturating_sub(CORNER);
    let from: Vec<i32> = if a.point {
        vec![centre]
    } else {
        let places = [e.x1.saturating_sub(IN), centre, e.x0.saturating_add(IN)];
        places.into_iter().filter(|&x| on(x, e)).collect()
    };
    // Down or up from the earlier item, then level into the later one.
    for &x in &from {
        all.push(vec![at(x, leave), at(x, ly), at(l.x0, ly)]);
    }
    // Straight down or up, where one stands over the other.
    let low = e.x0.max(l.x0).saturating_add(IN);
    let high = e.x1.min(l.x1).saturating_sub(IN);
    let straight = match (a.point, b.point) {
        (true, _) => vec![centre],
        (false, true) => vec![middle(l.x0, l.x1)],
        (false, false) => vec![middle(low, high), high, low],
    };
    for x in straight {
        let within = |r: Rect, point: bool| {
            if point {
                x == middle(r.x0, r.x1)
            } else {
                x >= r.x0.saturating_add(IN) && x <= r.x1.saturating_sub(IN)
            }
        };
        if within(e, a.point) && within(l, b.point) {
            all.push(vec![at(x, leave), at(x, arrive)]);
        }
    }
    // Level out of the earlier item, then down or up into the later one.
    let turn: Vec<i32> = if b.point {
        vec![middle(l.x0, l.x1)]
    } else {
        let least = e.x1.max(l.x0).saturating_add(IN);
        let places = [least, middle(l.x0, l.x1).max(least)];
        places.into_iter().filter(|&x| on(x, l)).collect()
    };
    for &x in &turn {
        if x > e.x1 {
            all.push(vec![at(e.x1, ey), at(x, ey), at(x, arrive)]);
        }
    }
    // Where the earlier item's own words stand in that way: off its row, along, and into the
    // later item from above or below. Try roomier offsets first so corners keep their radius.
    let offsets = [
        middle(leave, arrive),
        if below {
            leave.saturating_add(IN)
        } else {
            leave.saturating_sub(IN)
        },
        if below {
            leave.saturating_add(OFF)
        } else {
            leave.saturating_sub(OFF)
        },
    ];
    for by in offsets {
        let between = if below {
            by > leave && by < arrive
        } else {
            by < leave && by > arrive
        };
        if !between {
            continue;
        }
        for &x in &from {
            for &into in &turn {
                if into > x {
                    all.push(vec![
                        at(x, leave),
                        at(x, by),
                        at(into, by),
                        at(into, arrive),
                    ]);
                }
            }
        }
    }
    all
}

/// The ink of one leg: the line widened by its stroke, and half a stroke past a turn.
pub(super) fn strip(p: Point, q: Point, width: i32, turns: (bool, bool)) -> Rect {
    let low = width >> 1;
    let high = width.saturating_sub(low);
    let along = |a: i32, b: i32, turns: (bool, bool)| {
        let ((start, first), (end, second)) = if a <= b {
            ((a, turns.0), (b, turns.1))
        } else {
            ((b, turns.1), (a, turns.0))
        };
        (
            if first {
                start.saturating_sub(low)
            } else {
                start
            },
            if second {
                end.saturating_add(high)
            } else {
                end
            },
        )
    };
    if p.y == q.y {
        let (x0, x1) = along(p.x, q.x, turns);
        Rect {
            x0,
            y0: p.y.saturating_sub(low),
            x1,
            y1: p.y.saturating_add(high),
        }
    } else {
        let (y0, y1) = along(p.y, q.y, turns);
        Rect {
            x0: p.x.saturating_sub(low),
            y0,
            x1: p.x.saturating_add(high),
            y1,
        }
    }
}

fn bounds(points: &[Point]) -> Rect {
    let mut all = Rect {
        x0: i32::MAX,
        y0: i32::MAX,
        x1: i32::MIN,
        y1: i32::MIN,
    };
    for p in points {
        all = Rect {
            x0: all.x0.min(p.x),
            y0: all.y0.min(p.y),
            x1: all.x1.max(p.x),
            y1: all.y1.max(p.y),
        };
    }
    all
}

pub(super) fn meets(a: Rect, b: Rect, air: i32) -> bool {
    a.x0 < b.x1.saturating_add(air)
        && b.x0 < a.x1.saturating_add(air)
        && a.y0 < b.y1.saturating_add(air)
        && b.y0 < a.y1.saturating_add(air)
}

/// The first of `turns` that touches a leg of `points` which is neither its first, where the
/// two leave as one, nor its last, where they arrive as one.
fn off_end(
    points: &[Point],
    turns: &[Rect],
    (out, into): (bool, bool),
    width: i32,
) -> Option<Rect> {
    let legs = points.len().saturating_sub(1);
    turns.iter().copied().find(|&turn| {
        points.windows(2).enumerate().any(|(i, leg)| match leg {
            [p, q] => {
                let shared = (out && i == 0) || (into && i.saturating_add(1) == legs);
                !shared && meets(strip(*p, *q, width, (false, false)), turn, U)
            }
            _ => false,
        })
    })
}

/// Where the head of an arrow stands so near a leg or a bend of its own line, other than the
/// ones it stands on, that a picture snapped to pixels could put the one onto the other (X002).
fn crowded_head(path: &[Point], shape: Shape) -> Option<Rect> {
    let head = head(path, shape.length, shape.across)?;
    let drawn = line(path, shape.length);
    let legs = drawn
        .windows(2)
        .zip(0_usize..)
        .filter_map(|(leg, i)| match leg {
            [p, q] if i.saturating_add(2) < drawn.len() => {
                Some(strip(*p, *q, shape.width, (i > 0, true)))
            }
            _ => None,
        });
    let turns = bends(&drawn, shape.corner, shape.width);
    let before_last = turns.len().saturating_sub(1);
    let turns = turns.into_iter().take(before_last).flatten().map(|b| b.ink);
    legs.chain(turns).find(|&part| meets(part, head, OWN))
}

/// Where a line turns back on itself just before its head, within less than two of its corners'
/// radii: a hook, which reads as a fault in the line, and whose bend the head lands on where
/// the picture is snapped to pixels.
pub(super) fn hook(path: &[Point], radius: i32) -> Option<Rect> {
    let [.., a, b, c, d] = path else { return None };
    let short = radius.saturating_mul(2).unsigned_abs();
    let back = (b.x.cmp(&a.x), b.y.cmp(&a.y)) == (c.x.cmp(&d.x), c.y.cmp(&d.y));
    let narrow = b.x.abs_diff(c.x) < short && b.y.abs_diff(c.y) < short;
    // A long leg that turns round and comes back is a way round, not a hook.
    let small = a.x.abs_diff(b.x) < short && a.y.abs_diff(b.y) < short;
    (back && narrow && small).then(|| Rect {
        x0: b.x.min(c.x),
        y0: b.y.min(c.y),
        x1: b.x.max(c.x).saturating_add(1),
        y1: b.y.max(c.y).saturating_add(1),
    })
}

/// Where a corner of `path` comes near a corner of `theirs` that is not the same corner.
fn corners_apart(path: &[Point], theirs: &[Point], radius: i32) -> Option<Rect> {
    let near = radius.saturating_mul(2).unsigned_abs();
    path.windows(3).find_map(|mine| {
        let [a, p, b] = mine else { return None };
        let other = theirs.windows(3).any(|leg| match leg {
            [c, q, d] => {
                let close = p.x.abs_diff(q.x) < near && p.y.abs_diff(q.y) < near;
                let towards = |u: &Point, v: &Point| {
                    (
                        v.x.saturating_sub(u.x).signum(),
                        v.y.saturating_sub(u.y).signum(),
                    )
                };
                let same =
                    p == q && towards(a, p) == towards(c, q) && towards(p, b) == towards(q, d);
                close && !same
            }
            _ => false,
        });
        other.then(|| bounds(&[*p]))
    })
}

/// Where a path meets itself.
fn tangle(path: &[Point], width: i32) -> Option<Rect> {
    let legs: Vec<Rect> = path
        .windows(2)
        .filter_map(|leg| match leg {
            [p, q] => Some(strip(*p, *q, width, (false, false))),
            _ => None,
        })
        .collect();
    legs.iter().enumerate().find_map(|(i, &a)| {
        let later = legs.iter().skip(i.saturating_add(2));
        later
            .copied()
            .find(|&b| meets(a, b, U))
            .map(|b| common(a, b, U))
    })
}

/// Where `ink` is within `air` of `other`.
fn common(ink: Rect, other: Rect, air: i32) -> Rect {
    Rect {
        x0: ink.x0.max(other.x0.saturating_sub(air)),
        y0: ink.y0.max(other.y0.saturating_sub(air)),
        x1: ink.x1.min(other.x1.saturating_add(air)),
        y1: ink.y1.min(other.y1.saturating_add(air)),
    }
}

/// The box of the head an arrow along `path` ends in.
pub(super) fn head(path: &[Point], length: i32, across: i32) -> Option<Rect> {
    let (&tip, &before) = (path.last()?, path.iter().rev().nth(1)?);
    let back = |from: i32, to: i32| {
        from.saturating_sub(length.saturating_mul(from.saturating_sub(to).signum()))
    };
    let base = Point {
        x: back(tip.x, before.x),
        y: back(tip.y, before.y),
    };
    let wide = across >> 1;
    let (dx, dy) = if tip.y == before.y {
        (0, wide)
    } else {
        (wide, 0)
    };
    Some(bounds(&[
        tip,
        Point {
            x: base.x.saturating_add(dx),
            y: base.y.saturating_add(dy),
        },
        Point {
            x: base.x.saturating_sub(dx),
            y: base.y.saturating_sub(dy),
        },
    ]))
}

/// What stands in the way of `path`: the index of a scene item, or `usize::MAX` where it is
/// another arrow or the path's own shape, and the spot where it stands.
fn obstacle(
    sheet: &Sheet<'_>,
    ways: &[Way],
    (from, to): (usize, usize),
    (a, b): (End, End),
    path: &[Point],
    (shape, forward_only): (Shape<'_>, bool),
) -> Option<(usize, Rect)> {
    let Shape {
        width,
        length,
        across,
        ..
    } = shape;
    // A head is wider than its line, so it is kept off the other arrows as they are off it.
    let mine = head(path, length, across);
    for way in ways {
        // Into one item at one place, two arrows have one head.
        if way.to == to && way.points.last() == path.last() {
            continue;
        }
        let theirs = head(&way.points, length, across);
        let near = |points: &[Point], head: Option<Rect>| {
            head.is_some_and(|head| {
                points.windows(2).any(|leg| match leg {
                    [p, q] => meets(strip(*p, *q, width, (true, true)), head, CLOSE),
                    _ => false,
                })
            })
        };
        if let (Some(mine), Some(theirs)) = (mine, theirs)
            && meets(mine, theirs, CLOSE)
        {
            return Some((usize::MAX, theirs));
        }
        if near(path, theirs) {
            return theirs.map(|spot| (usize::MAX, spot));
        }
        if near(&way.points, mine) {
            return mine.map(|spot| (usize::MAX, spot));
        }
    }
    // Every rounded corner is clear of what it passes and of the arrows that are not one
    // line with this one.
    let turns = rounds(path, shape);
    if let Some(head) = mine {
        for (n, item) in sheet.items.iter().enumerate().skip(1) {
            let words = item.role == Role::Label || (item.role == Role::Box && n != b.index);
            if words && meets(head, item.rect, CLOSE) {
                return Some((n, head));
            }
        }
    }
    for (n, item) in sheet.items.iter().enumerate().skip(1) {
        let kept = matches!(item.role, Role::Box | Role::Label);
        if kept && let Some(&turn) = turns.iter().find(|&&turn| meets(turn, item.rect, CLOSE)) {
            return Some((n, turn));
        }
    }
    for way in ways {
        let joined = (way.from == from && way.points.first() == path.first())
            || (way.to == to && way.points.last() == path.last());
        if joined {
            // One line with them, it may turn off theirs or share a corner whole; it may not
            // round a corner of its own where theirs rounds another.
            // Nor may a corner of one touch a leg of the other that is not at the end they
            // share.
            let out = way.from == from && way.points.first() == path.first();
            let into = way.to == to && way.points.last() == path.last();
            let theirs = rounds(&way.points, shape);
            let spot = corners_apart(path, &way.points, shape.corner)
                .or_else(|| off_end(&way.points, &turns, (out, into), width))
                .or_else(|| off_end(path, &theirs, (out, into), width));
            if let Some(spot) = spot {
                return Some((usize::MAX, spot));
            }
            continue;
        }
        let theirs = rounds(&way.points, shape);
        let on = |points: &[Point], turns: &[Rect]| {
            turns.iter().copied().find(|&turn| {
                points.windows(2).any(|leg| match leg {
                    [p, q] => meets(strip(*p, *q, width, (false, false)), turn, CLOSE),
                    _ => false,
                })
            })
        };
        let both = turns
            .iter()
            .copied()
            .find(|&a| theirs.iter().any(|&b| meets(a, b, CLOSE)));
        let tip = head(&way.points, length, across);
        let capped = turns
            .iter()
            .copied()
            .find(|&a| tip.is_some_and(|b| meets(a, b, CLOSE)));
        let capping = theirs
            .iter()
            .copied()
            .find(|&a| mine.is_some_and(|b| meets(a, b, CLOSE)));
        let spot = both
            .or(capped)
            .or(capping)
            .or_else(|| on(&way.points, &turns))
            .or_else(|| on(path, &theirs));
        if let Some(spot) = spot {
            return Some((usize::MAX, spot));
        }
    }
    if let Some(spot) = tangle(path, width) {
        return Some((usize::MAX, spot));
    }
    let legs = path.len().saturating_sub(1);
    for (i, pair) in path.windows(2).enumerate() {
        let [p, q] = pair else { continue };
        // Each leg is long enough to be seen, the last to carry its head, and none turns back
        // into the item it leaves. A last leg after a corner also holds the corner: where two
        // arrows come into one item, the one that turns does so well before the head.
        let run = p.x.abs_diff(q.x).max(p.y.abs_diff(q.y));
        let least = if i.saturating_add(1) == legs {
            if legs == 1 {
                length
            } else if forward_only {
                length.saturating_add(LAST)
            } else {
                shape.last
            }
        } else if forward_only {
            2 * U
        } else {
            CROSSED
        };
        let forward = !forward_only || p.y != q.y || q.x > p.x;
        if run < least.unsigned_abs() || !forward {
            let middle = Point {
                x: p.x.midpoint(q.x),
                y: p.y.midpoint(q.y),
            };
            return Some((usize::MAX, bounds(&[middle])));
        }
        let ink = strip(*p, *q, width, (i > 0, i.saturating_add(1) < legs));
        // A line lying along a rule reads as the rule.
        let near = AIR.saturating_add(width >> 1).unsigned_abs();
        if p.y == q.y && shape.rules.iter().any(|&rule| p.y.abs_diff(rule) < near) {
            return Some((usize::MAX, ink));
        }
        for (n, item) in sheet.items.iter().enumerate().skip(1) {
            let own = (i == 0 && n == a.index) || (i.saturating_add(1) == legs && n == b.index);
            let air = match item.role {
                Role::Box | Role::Label => AIR,
                Role::Segment | Role::Mark => continue,
            };
            if !own && meets(ink, item.rect, air) {
                return Some((n, common(ink, item.rect, air)));
            }
        }
        for way in ways {
            let theirs = way.points.len().saturating_sub(1);
            for (j, other) in way.points.windows(2).enumerate() {
                let [r, s] = other else { continue };
                let other = strip(*r, *s, width, (j > 0, j.saturating_add(1) < theirs));
                if !meets(ink, other, AIR) {
                    continue;
                }
                let level = p.y == q.y;
                if level == (r.y == s.y) {
                    // Two arrows out of one place, or into one, are one line there.
                    let out = way.from == from && i == 0 && j == 0 && p == r;
                    let into = way.to == to
                        && i.saturating_add(1) == legs
                        && j.saturating_add(1) == theirs
                        && q == s;
                    if !out && !into {
                        return Some((usize::MAX, common(ink, other, AIR)));
                    }
                } else {
                    // A crossing goes well past on both sides, or it reads as a joint.
                    let (h, v) = if level {
                        ((*p, *q), (*r, *s))
                    } else {
                        ((*r, *s), (*p, *q))
                    };
                    // A way that was searched for may cross nearer to a corner, clear of its
                    // round.
                    let well = if forward_only { IN } else { CROSSED };
                    let past = |low: i32, high: i32, at: i32| {
                        at >= low.min(high).saturating_add(well)
                            && at <= low.max(high).saturating_sub(well)
                    };
                    let crosses = past(h.0.x, h.1.x, v.0.x) && past(v.0.y, v.1.y, h.0.y);
                    let joined = (way.from == from && i == 0)
                        || (way.to == to && i.saturating_add(1) == legs);
                    if !crosses && !joined {
                        return Some((usize::MAX, bounds(&[Point { x: v.0.x, y: h.0.y }])));
                    }
                }
            }
        }
    }
    if let Some(spot) = crowded_head(path, shape) {
        return Some((usize::MAX, spot));
    }
    // Last, so that what is named here is a line with no other fault.
    hook(path, shape.corner).map(|spot| (usize::MAX, spot))
}

/// A trunk for each set of arrows that leave by one place or arrive by one.
fn shared(ways: &[Way]) -> Vec<Option<u32>> {
    let mut group: Vec<usize> = (0..ways.len()).collect();
    for (n, way) in ways.iter().enumerate() {
        for (m, other) in ways.iter().enumerate().take(n) {
            let out = way.from == other.from && way.points.first() == other.points.first();
            let into = way.to == other.to && way.points.last() == other.points.last();
            if out || into {
                let (old, new) = (group.get(n).copied(), group.get(m).copied());
                for slot in &mut group {
                    if Some(*slot) == old {
                        *slot = new.unwrap_or(*slot);
                    }
                }
            }
        }
    }
    group
        .iter()
        .map(|&g| {
            let many = group.iter().filter(|&&other| other == g).count() > 1;
            u32::try_from(g).ok().filter(|_| many)
        })
        .collect()
}

/// G018: an arrow that none of the places leaves clear.
fn no_way(
    figure: &Figure,
    timeline: &Timeline,
    (from, to): (usize, usize),
    by: Option<&ItemRef>,
) -> Diagnostic {
    let id = |n: usize| timeline.items.get(n).map_or("", |i| i.id.as_str());
    let what = match by {
        Some(ItemRef::Chart(_, ChartPart::Item(n))) => format!("'{}'", id(*n)),
        Some(ItemRef::Chart(_, ChartPart::ItemLabel(n))) => format!("the words of '{}'", id(*n)),
        Some(ItemRef::Chart(_, ChartPart::Lane(_))) => "the name of a lane".to_owned(),
        _ => "too little room between them".to_owned(),
    };
    let message = format!(
        "No way is found for the arrow from '{}' to '{}': the most direct one runs into {what}, \
         and each other place it may leave by is taken too. Put the lanes or the items in \
         another order, give the axis more room with `x`, or take '{}' out of `after`.",
        id(from),
        id(to),
        id(from)
    );
    let mut diagnostic = Diagnostic::new(Code::G018, message);
    if let Some(item) = timeline.items.get(to) {
        diagnostic
            .subjects
            .push(figure.subject(None, &item.label.path, item.label.span));
    }
    diagnostic
}
