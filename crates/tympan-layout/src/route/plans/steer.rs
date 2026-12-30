//! Routes through waypoints: where they meet their boxes in one arrangement, and what of them
//! cannot be drawn.

use tympan_model::diag::{Code, Diagnostic};
use tympan_model::figure::Port;
use tympan_model::geom::Point;
use tympan_model::id::Name;
use tympan_model::span::Located;

use crate::block::{sub, up_whole};
use crate::overrides;
use crate::place::{Arrangement, Measured, needed, there};
use crate::ports::{border, extent, sideways};
use crate::route::types::{Plan, Shape, UNIT, end_name, frame};

/// What waypoints are steered in, and what is refused of them.
struct Steering<'a, 'm> {
    measured: &'a Measured<'m>,
    arrangement: &'a Arrangement,
    found: Vec<Diagnostic>,
}

/// Finds where each route through waypoints meets its boxes in this arrangement, and when
/// `strict`, refuses what cannot be drawn: a waypoint that no straight leg reaches, a port
/// off its side, or a leg too short for what it carries.
pub(in crate::route) fn steer(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    plans: &mut [Plan<'_>],
    strict: bool,
) -> Result<(), Vec<Diagnostic>> {
    let mut steering = Steering {
        measured,
        arrangement,
        found: Vec::new(),
    };
    for plan in plans {
        let decl = plan.decl;
        // A port the figure places must be on its side, clear of the corners.
        if strict {
            for (end, port) in [
                (&decl.from, &decl.from_end.port),
                (&decl.to, &decl.to_end.port),
            ] {
                if let Some(port) = port {
                    steering.placed_port(plan, &end.value, port);
                }
            }
        }
        let Some(via) = &decl.routing.via else {
            continue;
        };
        let (Some(first), Some(last)) = (via.value.first(), via.value.last()) else {
            continue;
        };
        let (from, to) = (
            steering.meet(plan, via, false, first),
            steering.meet(plan, via, true, last),
        );
        // Placeholders keep the plan routed while the gaps settle without offsets. A plan
        // that has been given up stays so: only the offsets coming in bring it back.
        let (Some(from), Some(to)) = (from, to) else {
            plan.met = None;
            if let Some(way) = plan.ways.first_mut() {
                way.shape = Shape::Via;
            }
            continue;
        };
        plan.met = Some((from, to));
        if let Some(way) = plan.ways.first_mut() {
            (way.leave, way.enter) = (from.side, to.side);
        }
        if strict {
            steering.legs(plan, via, (from, to));
        }
    }
    // Before the offsets are applied nothing is refused: a waypoint may meet only the nudged
    // box.
    if strict && !steering.found.is_empty() {
        Err(steering.found)
    } else {
        Ok(())
    }
}

impl Steering<'_, '_> {
    /// How far a line keeps from the corners of a box.
    fn inset(&self, name: &Name) -> i64 {
        let style = self.measured.boxes.get(name).map(|b| &b.style);
        up_whole(style.map_or(0, |s| i64::from(s.radius.max(s.stroke)))).max(2 * UNIT)
    }

    /// Refuses a port the figure places off the part of its side that a line may meet.
    fn placed_port(&mut self, plan: &Plan<'_>, name: &Name, port: &Located<Port>) {
        let r = frame(self.arrangement, name);
        let Some(at) = overrides::port_at(extent(r, port.value.side), port.value.at) else {
            return;
        };
        if let Err(beyond) = overrides::on_side(r, port.value.side, self.inset(name), at) {
            let message = format!(
                "{} = \"{}\" puts the port {} units past the part of that side of '{}' \
                 a line may meet; the corners are kept clear.",
                port.path,
                overrides::port_text(port.value),
                needed(beyond),
                name
            );
            let at = (port.path.as_str(), port.span);
            let mut d =
                overrides::on_edge(self.measured.figure, plan.number, Code::G009, at, message);
            overrides::measure(&mut d, "beyond", beyond);
            self.found.push(d);
        }
    }

    /// Where the leg from the waypoint next to one end meets that end's box.
    fn meet(
        &mut self,
        plan: &Plan<'_>,
        via: &Located<Vec<Point>>,
        target: bool,
        point: &Point,
    ) -> Option<overrides::Met> {
        let decl = plan.decl;
        let figure = self.measured.figure;
        let at = (via.path.as_str(), via.span);
        let (end, port) = if target {
            (&decl.to, &decl.to_end.port)
        } else {
            (&decl.from, &decl.from_end.port)
        };
        let r = frame(self.arrangement, &end.value);
        let point = (i64::from(point.x), i64::from(point.y));
        let port = port.as_ref().map(|p| p.value);
        let met = match plan.row_on(target, r) {
            Some(row) => overrides::met_row(&end_name(decl, target), r, point, row, port),
            None => overrides::met(&end.value, r, point, port),
        };
        match met {
            Ok(met) => match overrides::on_side(r, met.side, self.inset(&end.value), met.at) {
                Ok(()) => Some(met),
                Err(beyond) => {
                    let message = format!(
                        "{} meets '{}' {} units too near a corner; the corners are kept \
                         clear.",
                        via.path,
                        end.value,
                        needed(beyond)
                    );
                    let mut d = overrides::on_edge(figure, plan.number, Code::G009, at, message);
                    overrides::measure(&mut d, "beyond", beyond);
                    self.found.push(d);
                    None
                }
            },
            Err((why, off)) => {
                let message = format!("{} cannot be drawn: {why}.", via.path);
                let mut d = overrides::on_edge(figure, plan.number, Code::S017, at, message);
                overrides::measure(&mut d, "off", off);
                self.found.push(d);
                None
            }
        }
    }

    /// Refuses a first or last leg too short for what it carries.
    fn legs(
        &mut self,
        plan: &Plan<'_>,
        via: &Located<Vec<Point>>,
        (from, to): (overrides::Met, overrides::Met),
    ) {
        let decl = plan.decl;
        let pen = plan.pen;
        let arrangement = self.arrangement;
        let at = (via.path.as_str(), via.span);
        let on = |name: &Name, met: overrides::Met| {
            let line = border(frame(arrangement, name), met.side);
            if sideways(met.side) {
                (line, met.at)
            } else {
                (met.at, line)
            }
        };
        let through = via.value.iter().map(|p| (i64::from(p.x), i64::from(p.y)));
        let all: Vec<_> = std::iter::once(on(&decl.from.value, from))
            .chain(through)
            .chain(std::iter::once(on(&decl.to.value, to)))
            .collect();
        let corners = overrides::corners(&all);
        let legs = corners.len().saturating_sub(1);
        let length = |pair: Option<&[(i64, i64)]>| match pair {
            Some([a, b]) => sub(a.0, b.0)
                .saturating_abs()
                .saturating_add(sub(a.1, b.1).saturating_abs()),
            _ => 0,
        };
        let head = (length(corners.windows(2).last()), pen.head_leg(legs));
        let tail = (length(corners.windows(2).next()), pen.tail_leg());
        let tail = (legs > 1).then_some(("first leg, where it turns,", tail));
        for (which, (has, needs)) in
            std::iter::once(("last leg, for the arrowhead,", head)).chain(tail)
        {
            if has < needs {
                let short = sub(needs, has);
                let message = format!(
                    "The {which} of {} is {} units, {} short of the {} it needs.",
                    via.path,
                    there(has),
                    needed(short),
                    needed(needs)
                );
                let mut d =
                    overrides::on_edge(self.measured.figure, plan.number, Code::G010, at, message);
                overrides::measure(&mut d, "shortfall", short);
                self.found.push(d);
            }
        }
    }
}
