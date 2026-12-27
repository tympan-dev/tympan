//! Top-level routing search: way selection, conflict resolution, stem fallback and settling.
//!
//! - **Inputs:** a [`Measured`] figure and a mutable routing work counter.
//! - **Outputs:** a kernel-checked [`Placed`] figure (scene + drawing) or routing [`Diagnostic`]s.
//! - **Preconditions:** orchestrates [`super::plans`], [`super::coords`], [`super::paint`] and
//!   [`super::refused`] up to [`ROUTING_LIMIT`].

use std::collections::BTreeSet;

use tympan_kernel::{Edge, INK_GAP, Item, Rect, Role, Rule, admit, check};
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::drawing::OpKind;
use tympan_model::figure::Side;
use tympan_model::geom::Point;
use tympan_model::id::ItemRef;
use tympan_model::outline::BoxShape;
use tympan_model::placed::Placed;

use crate::block::{add, sub};
use crate::fork::{self, Fork};
use crate::grid::Demand;
use crate::of_file;
use crate::outline;
use crate::place::{Arrangement, Measured};
use crate::ports::{side_key, sideways};
use crate::scene::{self, Out};
use crate::settle;

use super::coords::geometry;
use super::paint::{draw, label, short_of_room};
use super::plans::{advance, crowded, edge_color, plans, steer};
use super::refused::{Full, misfit, no_place, no_progress, over_limit};
use super::types::{Plan, ROUTING_LIMIT, Shape, Way, frame};

/// How often the figure is arranged again before the demand is taken as settled.
const ROUNDS: usize = 8;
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

/// Places the figure with its edges. Return lines go round the nearest way and bends are
/// dear; where that leaves a figure the checker refuses and going without does not, the
/// figure is placed without. Then boxes with room in their rows are moved level with what
/// they are joined to, when that costs no crossing and no bend.
pub(crate) fn place(measured: &Measured<'_>, work: &mut u64) -> Result<Placed, Vec<Diagnostic>> {
    let placed = with_stems(measured, &BTreeSet::new(), work);
    // The checker excuses a stem only as far as its lines run together from their port: where
    // they part and meet again it refuses the figure. Drawing them apart is better than a
    // refusal, and so is it where one runs into another's head, so both are looked for, and the
    // drawing apart is taken if it draws clean.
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

/// The edges of stems whose lines, having left each other, meet again, or meet a head that is
/// not theirs too.
fn meeting_again(placed: &Placed) -> BTreeSet<usize> {
    let mut lines: Vec<Line<'_>> = Vec::new();
    for (at, edge) in placed.scene().edges.iter().enumerate() {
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
            lines.push(Line {
                trunk,
                number,
                points,
                at,
            });
        }
    }
    let mut found = BTreeSet::new();
    for (i, one) in lines.iter().enumerate() {
        for other in lines.iter().skip(i.saturating_add(1)) {
            if one.trunk == other.trunk
                && (cross_after_parting(one.points, other.points)
                    || meets_head(placed, one, other)
                    || meets_head(placed, other, one))
            {
                found.extend([one.number, other.number]);
            }
        }
    }
    found
}

/// A line of a stem, as drawn.
struct Line<'a> {
    trunk: u32,
    /// The edge's number in the figure, and its place in the scene.
    number: usize,
    at: usize,
    points: &'a [Point],
}

/// Whether what `other` paints comes within a unit of a head of `one`, other than the head both
/// have, or one at the end where both arrive by one port.
fn meets_head(placed: &Placed, one: &Line<'_>, other: &Line<'_>) -> bool {
    let scene = placed.scene();
    // Every rectangle an edge paints, and whether it is a head's: a bend is a mark too.
    let painted = |at: usize| {
        let of_edge = move |(_, item): &(usize, &Item)| item.edge == Some(at);
        scene
            .items
            .iter()
            .enumerate()
            .filter(of_edge)
            .map(|(i, item)| {
                let head = matches!(placed.items().get(i), Some(ItemRef::EdgeMark(_)));
                (item.rect, head)
            })
    };
    let heads = |at: usize| painted(at).filter(|&(_, head)| head).map(|(rect, _)| rect);
    let near = |a: Rect, b: Rect| {
        let apart = |a0: i32, a1: i32, b0: i32, b1: i32| {
            a1.saturating_add(INK_GAP) <= b0 || b1.saturating_add(INK_GAP) <= a0
        };
        !apart(a.x0, a.x1, b.x0, b.x1) && !apart(a.y0, a.y1, b.y0, b.y1)
    };
    let holds = |r: Rect, p: &Point| r.x0 <= p.x && p.x <= r.x1 && r.y0 <= p.y && p.y <= r.y1;
    let ends_at = |line: &Line<'_>, head: Rect| line.points.last().is_some_and(|p| holds(head, p));
    let one_port = one.points.last() == other.points.last();
    heads(one.at).any(|head| {
        let shared = heads(other.at).any(|h| h == head) || one_port && ends_at(one, head);
        !shared && painted(other.at).any(|(ink, _)| near(head, ink))
    })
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
        let placed = choose(measured, &forks, apart, &mut spent);
        if let (Some(i), Some(out)) = (given_up, out) {
            forks.insert(i, out);
        }
        if placed.as_ref().is_ok_and(passes) {
            *work = spent;
            return placed;
        }
    }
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

/// The crossings of different lines, and the legs of all of them.
fn shape_of(placed: &Placed) -> (usize, usize) {
    let legs: Vec<_> = placed
        .scene()
        .items
        .iter()
        .filter(|i| i.role == Role::Segment)
        .map(|i| (i.edge, i.rect))
        .collect();
    let level = |r: Rect| sub(i64::from(r.x1), r.x0.into()) >= sub(i64::from(r.y1), r.y0.into());
    let crossings = legs
        .iter()
        .enumerate()
        .flat_map(|(n, a)| legs.iter().skip(n.saturating_add(1)).map(move |b| (a, b)))
        .filter(|((edge, a), (other, b))| {
            edge != other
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
