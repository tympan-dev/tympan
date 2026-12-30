//! Sliding an elbow's ports so that its legs are long enough and clear of other boxes.

use std::collections::BTreeSet;

use tympan_kernel::Rect;
use tympan_model::figure::Side;
use tympan_model::id::Name;

use crate::block::{add, floor_whole, half, sub, up_whole};
use crate::place::{Arrangement, Measured};
use crate::ports::border;

use super::types::{Plan, Shape, Sides, UNIT, frame};

/// What one end of an elbow decides: where the other leg turns, and how long it is.
struct Turned {
    /// The side of the box the other leg meets, that box's border there, and how far from it
    /// the turn must be.
    side: Side,
    border: i64,
    need: i64,
    /// Whether the leg that moves with this end is level, and from where to where it runs.
    leg_horizontal: bool,
    span: (i64, i64),
}

/// The boxes an elbow's legs must stay clear of, and by how much.
struct Clearway {
    obstacles: Vec<Rect>,
    clear: i64,
}

impl Clearway {
    /// Every box that neither is nor holds one of the two ends.
    fn new(
        measured: &Measured<'_>,
        arrangement: &Arrangement,
        plan: &Plan<'_>,
        ends: [&Name; 2],
    ) -> Self {
        let mut ignore: BTreeSet<&Name> = BTreeSet::new();
        for start in ends {
            for anc in std::iter::successors(Some(start), |n| measured.figure.parent_of(n)) {
                ignore.insert(anc);
            }
        }
        let clear = up_whole(add(half(plan.pen.width), 6 * UNIT));
        let obstacles: Vec<Rect> = arrangement
            .boxes
            .iter()
            .filter(|(name, _)| !ignore.contains(name))
            .map(|(_, f)| f.rect)
            .collect();
        Clearway { obstacles, clear }
    }

    /// The stretches across a leg that runs over `span` which the boxes there block.
    fn blocked(&self, leg_horizontal: bool, span: (i64, i64)) -> Vec<(i64, i64)> {
        let clear = self.clear;
        let (s0, s1) = (span.0.min(span.1), span.0.max(span.1));
        let mut blocked: Vec<(i64, i64)> = Vec::new();
        for &r in &self.obstacles {
            let (along0, along1, across0, across1) = if leg_horizontal {
                (
                    i64::from(r.x0),
                    i64::from(r.x1),
                    i64::from(r.y0),
                    i64::from(r.y1),
                )
            } else {
                (
                    i64::from(r.y0),
                    i64::from(r.y1),
                    i64::from(r.x0),
                    i64::from(r.x1),
                )
            };
            if along1 > sub(s0, clear) && along0 < add(s1, clear) {
                blocked.push((sub(across0, clear), add(across1, clear)));
            }
        }
        blocked
    }

    /// The nearest place in `room` to `current` that satisfies the length of the leg and clears
    /// every obstacle; `None` where `current` does, or nowhere does.
    fn pick(&self, current: i64, room: (i64, i64), turned: &Turned) -> Option<i64> {
        let (mut lo, mut hi) = (up_whole(room.0), floor_whole(room.1));
        let limit = match turned.side {
            Side::N | Side::W => sub(turned.border, turned.need),
            Side::E | Side::S => add(turned.border, turned.need),
        };
        match turned.side {
            Side::N | Side::W => hi = hi.min(floor_whole(limit)),
            Side::E | Side::S => lo = lo.max(up_whole(limit)),
        }
        if lo > hi {
            return None;
        }
        let blocked = self.blocked(turned.leg_horizontal, turned.span);
        let ok = |c: i64| lo <= c && c <= hi && !blocked.iter().any(|&(a, b)| a < c && c < b);
        if ok(current) {
            return None;
        }
        let mut candidates = vec![lo, hi];
        for &(a, b) in &blocked {
            candidates.push(floor_whole(a));
            candidates.push(up_whole(b));
        }
        candidates
            .into_iter()
            .filter(|&c| ok(c))
            .min_by_key(|&c| sub(c, current).saturating_abs())
    }
}

/// Moves one end of a plan, where its port is not held, to what clears its elbow. Returns the
/// new place.
fn slide(
    sides: &mut Sides,
    (p, target): (usize, bool),
    current: i64,
    clearway: &Clearway,
    turned: &Turned,
) -> Option<i64> {
    let (side_idx, i) = (*sides.ends.get(p)?.get(usize::from(target))?)?;
    let ports = sides.ports.get_mut(side_idx)?;
    if ports.ports.get(i).is_none_or(|port| port.fixed) {
        return None;
    }
    let room = ports.room(i)?;
    let found = clearway.pick(current, room, turned)?;
    let port = ports.ports.get_mut(i)?;
    port.at = found;
    Some(found)
}

/// Slides an unfixed elbow port within its clear room when its leg would otherwise fall short
/// of `head_leg(2)` / `tail_leg()` or clip a non-ancestor box along the leg.
pub(super) fn nudge_elbow(
    sides: &mut Sides,
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    plan: &Plan<'_>,
    p: usize,
) {
    let Some(way) = plan.way().filter(|w| w.shape == Shape::Elbow) else {
        return;
    };
    if plan.met.is_some() || plan.reciprocal.is_some() {
        return;
    }
    let (Some(mut from_at), Some(to_at)) = (sides.at(p, false), sides.at(p, true)) else {
        return;
    };
    let from_name = &plan.decl.from.value;
    let to_name = &plan.decl.to.value;
    let from_border = border(frame(arrangement, from_name), way.leave);
    let to_border = border(frame(arrangement, to_name), way.enter);
    let head_need = up_whole(plan.pen.head_leg(2));
    let tail_need = up_whole(plan.pen.tail_leg());
    // Collect non-ancestor boxes that an elbow leg must stay clear of.
    let clearway = Clearway::new(measured, arrangement, plan, [from_name, to_name]);

    let leave_horiz = matches!(way.leave, Side::E | Side::W);
    // Check `from` port (controls leaving leg's across coord and arriving leg's length).
    let arriving = Turned {
        side: way.enter,
        border: to_border,
        need: head_need,
        leg_horizontal: leave_horiz,
        span: (from_border, to_at),
    };
    if let Some(moved) = slide(sides, (p, false), from_at, &clearway, &arriving) {
        from_at = moved;
    }
    // Check `to` port (controls arriving leg's across coord and leaving leg's length).
    let leaving = Turned {
        side: way.leave,
        border: from_border,
        need: tail_need,
        leg_horizontal: !leave_horiz,
        span: (from_at, to_border),
    };
    slide(sides, (p, true), to_at, &clearway, &leaving);
}
