//! The way for an arrow that no fixed form leaves clear: the one with the fewest corners, then
//! the fewest crossings, then the least length, through the paper between bars, words and other
//! arrows. The search is the one diagrams route with ([`tympan_model::path`]), over lines laid
//! along what it must keep clear of. It takes up a set number of states and no more.

use tympan_kernel::Role;
use tympan_model::geom::{Point, Rect};
use tympan_model::path::{Costs, Ends, Ground, between, corners};

use super::arrows::{CROSSED, End, IN, Shape, Way, head, meets, strip};
use crate::place::geometry::{U, up};
use crate::place::sheet::Sheet;

/// The states one figure's searches may take up between them, in all its placements. An arrow past it has no way, and the
/// figure is refused by name rather than searched for longer.
pub(super) const STEPS: usize = 8_000_000;
/// A corner costs as much as this length of line, and a crossing as much as that: a corner is
/// saved by going a little further, never by going round the chart.
const COSTS: Costs = Costs {
    turn: 120 * 1024,
    crossing: 48 * 1024,
};
/// How often one search is asked again with a faulty spot closed.
const TRIES: usize = 8;
/// How far above and below a bar an arrow runs where there is room.
const ALOOF: i32 = 8 * U;
/// How many places are taken from each end of a bar's side.
const PLACES: i32 = 3;
/// Lines closer together than this make corners too tight to read.
const APART: u32 = 4 * 1024;
/// How far before and after its two items an arrow is first looked for.
const AROUND: i32 = 96 * U;
/// Right, down, left, up.
const EAST: usize = 0;
const SOUTH: usize = 1;
const NORTH: usize = 3;

/// A port on an item, the heading there, and where the search meets it.
struct Port {
    on: Point,
    off: (i64, i64),
    heading: usize,
}

fn wide(p: Point) -> (i64, i64) {
    (i64::from(p.x), i64::from(p.y))
}

fn narrow((x, y): (i64, i64)) -> Option<Point> {
    Some(Point {
        x: i32::try_from(x).ok()?,
        y: i32::try_from(y).ok()?,
    })
}

/// The places on `end` an arrow may leave by (`away`) or arrive by, each as far off it as its
/// `level` or `upright` reach. It
/// leaves by the end, the lower side or the upper one, and arrives by the beginning or a side.
fn ports(end: End, (level, upright): (i32, i32), away: bool) -> Vec<Port> {
    let r = end.rect;
    let (cx, cy) = (r.x0.midpoint(r.x1), r.y0.midpoint(r.y1));
    let turned = |reach: i32| if away { reach } else { reach.saturating_neg() };
    let mut all = Vec::new();
    let mut add = |x: i32, y: i32, heading: usize, (dx, dy): (i32, i32)| {
        let by = turned(if dy == 0 { level } else { upright });
        let off = Point {
            x: x.saturating_add(by.saturating_mul(dx)),
            y: y.saturating_add(by.saturating_mul(dy)),
        };
        all.push(Port {
            on: Point { x, y },
            off: wide(off),
            heading,
        });
    };
    add(if away { r.x1 } else { r.x0 }, cy, EAST, (1, 0));
    let along = if end.point {
        vec![cx]
    } else {
        // The middle, and places near both ends and between, a head apart.
        let mut places = vec![cx];
        for by in 1..=PLACES {
            let from = IN.saturating_mul(by);
            places.extend([r.x1.saturating_sub(from), r.x0.saturating_add(from)]);
        }
        places.retain(|x| {
            let inside = *x >= r.x0.saturating_add(IN >> 1) && *x <= r.x1.saturating_sub(IN >> 1);
            inside && (*x == cx || x.abs_diff(cx) >= APART)
        });
        places
    };
    for x in along {
        // Down out of the lower side and into the upper one, up the other way about.
        add(x, if away { r.y1 } else { r.y0 }, SOUTH, (0, 1));
        add(x, if away { r.y0 } else { r.y1 }, NORTH, (0, -1));
    }
    all
}

/// The lines of one direction: every port's, and of the others those not too close to one kept.
fn lines(mut kept: Vec<i64>, mut others: Vec<i64>) -> Vec<i64> {
    kept.sort_unstable();
    kept.dedup();
    others.sort_unstable();
    let mut more: Vec<i64> = Vec::new();
    for at in others {
        let near = |k: &i64| k.abs_diff(at) < u64::from(APART);
        let next = kept.partition_point(|&k| k < at);
        let beside = [next.checked_sub(1), Some(next)];
        let mut taken = beside.iter().flatten().filter_map(|&i| kept.get(i));
        if more.last().is_some_and(near) || taken.any(near) {
            continue;
        }
        more.push(at);
    }
    kept.extend(more);
    kept.sort_unstable();
    kept
}

/// The first way from `a` to `b` that `judge` passes: looked for near the two and then across
/// the chart, with the arrows out of the same item or into the same one left free to run along
/// and then with them in the way like any other. Where the judge finds a fault, the spot is
/// closed and the search asked again, a few times.
pub(super) fn way(
    sheet: &Sheet<'_>,
    drawn: &[Way],
    (from, to): (usize, usize),
    (a, b): (End, End),
    shape: Shape<'_>,
    steps: &mut usize,
    judge: &dyn Fn(&[Point]) -> Option<Rect>,
) -> Option<Vec<Point>> {
    let near = (
        a.rect.x0.min(b.rect.x0).saturating_sub(AROUND),
        a.rect.x1.max(b.rect.x1).saturating_add(AROUND),
    );
    // First keeping half a grown row's gap above and below what it passes, so that the ports of
    // bars it runs by stay open, then as close as the air allows.
    let passes = [(near, ALOOF), (near, 0), ((i32::MIN, i32::MAX), 0)];
    // A path whose only fault is a hook before its head: taken where there is no other.
    let mut hooked = None;
    for (window, aloof) in passes {
        for shared in [true, false] {
            let kept_off = |way: &&Way| !(shared && (way.from == from || way.to == to));
            let others: Vec<&Way> = drawn.iter().filter(kept_off).collect();
            let look = |closed: &[Rect], steps: &mut usize| {
                one(
                    sheet,
                    &others,
                    (a, b),
                    shape,
                    (window, aloof),
                    closed,
                    steps,
                )
            };
            match tries(&look, judge, shape.corner, &mut hooked, steps) {
                Tried::Found(path) => return Some(path),
                // No path at all, and fewer ways are open with those arrows in the way too.
                Tried::Nothing => break,
                Tried::Refused => {}
            }
        }
    }
    hooked
}

/// One search for a path, with these spots closed to it.
type Look<'a> = dyn Fn(&[Rect], &mut usize) -> Option<Vec<Point>> + 'a;

/// Looks again and again, closing each spot `judge` refuses, until a path passes or none is left.
/// The first path whose only fault is a hook is kept in `hooked`.
fn tries(
    look: &Look<'_>,
    judge: &dyn Fn(&[Point]) -> Option<Rect>,
    corner: i32,
    hooked: &mut Option<Vec<Point>>,
    steps: &mut usize,
) -> Tried {
    let mut closed = Vec::new();
    for _ in 0..TRIES {
        let Some(found) = look(&closed, steps) else {
            break;
        };
        let Some(spot) = judge(&found) else {
            return Tried::Found(found);
        };
        if hooked.is_none() && super::arrows::hook(&found, corner) == Some(spot) {
            *hooked = Some(found);
        }
        closed.push(spot);
    }
    if closed.is_empty() {
        Tried::Nothing
    } else {
        Tried::Refused
    }
}

/// How looking for one path ended.
enum Tried {
    Found(Vec<Point>),
    /// No path at all was found.
    Nothing,
    /// Every path found was refused.
    Refused,
}

fn one(
    sheet: &Sheet<'_>,
    others: &[&Way],
    (a, b): (End, End),
    shape: Shape<'_>,
    (window, aloof): ((i32, i32), i32),
    closed: &[Rect],
    steps: &mut usize,
) -> Option<Vec<Point>> {
    // From the middle of the line to what it keeps clear of.
    let margin = up(shape
        .air
        .saturating_add(shape.width.saturating_sub(shape.width >> 1)));
    // A port whose first or last stretch already stands in something is no way in or out.
    let open = |port: &Port, own: usize, away: bool| {
        let (Some(on), Some(off)) = (Some(port.on), narrow(port.off)) else {
            return false;
        };
        let stretch = strip(on, off, shape.width, (false, false));
        let items = sheet.items.iter().enumerate().skip(1);
        let in_an_item = items.filter(|(n, _)| *n != own).any(|(_, item)| {
            matches!(item.role, Role::Box | Role::Label) && meets(stretch, item.rect, shape.air)
        });
        let tip = if away {
            None
        } else {
            head(&[off, on], shape.length, shape.across)
        };
        !in_an_item
            && !others.iter().any(|way| {
                let theirs = head(&way.points, shape.length, shape.across);
                way.points.windows(2).any(|leg| match leg {
                    [p, q] => {
                        let leg = strip(*p, *q, shape.width, (false, false));
                        meets(stretch, leg, shape.air) || tip.is_some_and(|t| meets(t, leg, U))
                    }
                    _ => false,
                }) || theirs.is_some_and(|t| meets(stretch, t, U))
            })
    };
    let above = margin.max(aloof);
    let mut starts = ports(a, (margin, above), true);
    starts.retain(|port| open(port, a.index, true));
    let last = shape.last.max(margin);
    let mut goals = ports(b, (last, last.max(aloof)), false);
    goals.retain(|port| open(port, b.index, false));

    let mut ground = Ground {
        near: i64::from(shape.width.saturating_add(shape.air)),
        costs: COSTS,
        ..Ground::default()
    };
    let (mut xs, mut ys) = (Vec::new(), Vec::new());
    let mut block = |r: Rect, (by, tall): (i32, i32)| {
        if r.x1 < window.0 || r.x0 > window.1 {
            return;
        }
        let grown = (
            i64::from(r.x0.saturating_sub(by)),
            i64::from(r.y0.saturating_sub(tall)),
            i64::from(r.x1.saturating_add(by)),
            i64::from(r.y1.saturating_add(tall)),
        );
        xs.extend([grown.0, grown.2]);
        ys.extend([grown.1, grown.3]);
        ground.obstacles.push(grown);
    };
    for item in sheet.items.iter().skip(1) {
        if matches!(item.role, Role::Box | Role::Label) {
            block(item.rect, (margin, above));
        }
    }
    for &spot in closed {
        block(spot, (margin, margin));
    }
    for way in others {
        // A crossing or a corner close to another arrow's corner reads as a joint.
        for &p in &way.points {
            let dot = Rect {
                x0: p.x,
                y0: p.y,
                x1: p.x,
                y1: p.y,
            };
            block(dot, (CROSSED, CROSSED));
        }
        if let Some(head) = head(&way.points, shape.length, shape.across) {
            block(head, (margin, margin));
        }
    }
    // Nothing runs outside the plot, or outside the stretch of it that is looked in: what
    // stands there is not looked at.
    let mut plot = shape.plot;
    plot.x0 = plot.x0.max(window.0);
    plot.x1 = plot.x1.min(window.1);
    let far: i32 = 1 << 24;
    for outside in [
        (i32::MIN, i32::MIN, plot.x0, i32::MAX),
        (plot.x1, i32::MIN, i32::MAX, i32::MAX),
        (i32::MIN, i32::MIN, i32::MAX, plot.y0),
        (i32::MIN, plot.y1, i32::MAX, i32::MAX),
    ] {
        let wide = |v: i32| i64::from(v.clamp(far.saturating_neg(), far));
        ground.obstacles.push((
            wide(outside.0),
            wide(outside.1),
            wide(outside.2),
            wide(outside.3),
        ));
    }
    // Beside a rule the line keeps what it keeps from a bar, from the middle of the rule.
    let beside = i64::from(shape.air.saturating_add(shape.width >> 1));
    ground.walls_near = Some(beside);
    for &rule in shape.rules {
        let at = i64::from(rule);
        let (from, to) = (i64::from(plot.x0), i64::from(plot.x1));
        ground.walls.push(((from, at), (to, at)));
        ys.extend([at.saturating_sub(beside), at.saturating_add(beside)]);
    }
    for way in others {
        for leg in way.points.windows(2) {
            let [p, q] = leg else { continue };
            let (p, q) = (wide(*p), wide(*q));
            ground.routes.push((p, q));
            let by = ground.near;
            if p.0 == q.0 {
                xs.extend([p.0.saturating_sub(by), p.0.saturating_add(by)]);
            } else {
                ys.extend([p.1.saturating_sub(by), p.1.saturating_add(by)]);
            }
        }
    }
    let ports_on = |level: bool| -> Vec<i64> {
        let pick = |p: &Port| if level { p.off.1 } else { p.off.0 };
        starts.iter().chain(&goals).map(pick).collect()
    };
    let xs = lines(ports_on(false), xs);
    let ys = lines(ports_on(true), ys);

    let from: Vec<((i64, i64), usize)> = starts.iter().map(|p| (p.off, p.heading)).collect();
    let into: Vec<((i64, i64), usize)> = goals.iter().map(|p| (p.off, p.heading)).collect();
    let ends = Ends {
        starts: &from,
        goals: &into,
        via: None,
    };
    let (found, _) = between(&ground, (&xs, &ys), (&xs, &ys), &ends, steps)?;
    let (first, last) = (found.first()?, found.last()?);
    let start = starts.iter().find(|p| p.off == *first)?;
    let goal = goals.iter().find(|p| p.off == *last)?;
    let mut all = vec![wide(start.on)];
    all.extend(found);
    all.push(wide(goal.on));
    corners(&all).into_iter().map(narrow).collect()
}
