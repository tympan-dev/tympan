//! Routing refusal diagnostics: no route, no place on a box side, misfits and limits.
//!
//! - **Inputs:** [`Measured`] figure context, failing [`Plan`]s, blocked sides and gap shortfall
//!   measurements.
//! - **Outputs:** user-facing [`Diagnostic`] values (`G010`, `G012`, `G017`, `S016`, `I001`).
//! - **Preconditions:** called when plan construction, gap sizing, port capacity or search cannot
//!   place an edge.

use tympan_model::diag::{Code, Diagnostic, Units};
use tympan_model::figure::{Area, EdgeDecl, Side};
use tympan_model::id::{ItemRef, Name};

use crate::block::{sub, to_i32};
use crate::of_file;
use crate::outline;
use crate::overrides;
use crate::place::{Measured, needed, written};
use crate::ports::side_key;

use super::types::{Plan, ROUTING_LIMIT, end_name, fixed_gap};
use super::ways::facing;

pub(super) fn diagnostic(
    measured: &Measured<'_>,
    number: usize,
    decl: &EdgeDecl,
    code: Code,
    message: String,
) -> Diagnostic {
    let mut diagnostic = Diagnostic::new(code, message);
    diagnostic.subjects.push(measured.figure.subject(
        Some(&ItemRef::Edge(number)),
        &measured.figure.edge_path(number),
        decl.span,
    ));
    diagnostic
}

/// The lanes that would take an edge between these areas.
fn names(outer: (&Area, &Area)) -> &'static str {
    match facing(outer.0, outer.1) {
        (Some(_), None) => "lane = \"above\" or \"below\"",
        (None, Some(_)) => "lane = \"left\" or \"right\"",
        _ => "a lane (\"above\", \"below\", \"left\" or \"right\")",
    }
}
/// No way for a line that a row states: it has no key that could name another.
pub(super) fn no_way_by_row(measured: &Measured<'_>, plan: &Plan<'_>) -> Diagnostic {
    let message = format!(
        "No route from '{}' to '{}': every way out of the sides of the two rows meets a box, a \
         heading or another edge. Arrange the areas so that the two boxes are neighbours, or \
         take the `->` off the row and write an [[edge]], which can have a lane.",
        end_name(plan.decl, false),
        end_name(plan.decl, true),
    );
    diagnostic(measured, plan.number, plan.decl, Code::G012, message)
}

pub(super) fn no_route(measured: &Measured<'_>, plan: &Plan<'_>, blocked: bool) -> Diagnostic {
    if plan.decl.by_row {
        return no_way_by_row(measured, plan);
    }
    let (from, to) = (end_name(plan.decl, false), end_name(plan.decl, true));
    let ports = plan.decl.from_end.port.is_some() || plan.decl.to_end.port.is_some();
    if let Some(lane) = &plan.decl.routing.lane {
        let why = if ports {
            "Remove from_port and to_port, or name another lane"
        } else {
            "Name another lane, or arrange the areas so that the way to this one is clear"
        };
        return diagnostic(
            measured,
            plan.number,
            plan.decl,
            Code::G012,
            format!(
                "No route from '{from}' to '{to}' by {}: every way into it meets a box, a heading \
                 or another edge. {why}{}.",
                lane.path,
                overrides::set_on(measured.figure, plan.decl)
            ),
        );
    }
    if from == to && ports {
        let message = format!(
            "No self-loop on '{from}' with these ports: it leaves from n or s and returns to e \
             or w{}.",
            overrides::set_on(measured.figure, plan.decl)
        );
        return diagnostic(measured, plan.number, plan.decl, Code::G012, message);
    }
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
            "No route from '{from}' to '{to}' without a lane: {why}. {instead} {}{}.",
            names(plan.outer),
            overrides::set_on(measured.figure, plan.decl)
        ),
    )
}

pub(super) fn misfit(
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
            "{axis} gap {} of {of} is fixed {} units short of what runs through it, \
             which needs {}.",
            gap.saturating_add(1),
            needed(short),
            needed(least),
        ),
    );
    if let Some(spec) = fixed_gap(measured, grid, columns, gap) {
        let set = format!(" (set here: {} = {})", spec.path, written(size));
        diagnostic.message = overrides::set_here(&diagnostic.message, &set);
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

/// The answer when finding the routes takes too long: what had no route by then, and that the
/// rest was not tried.
pub(super) fn over_limit(measured: &Measured<'_>, mut lost: Vec<Diagnostic>) -> Vec<Diagnostic> {
    lost.push(of_file(
        measured.figure,
        Code::S016,
        format!(
            "Finding the routes of this figure takes more than the routing limit of {} million \
             steps, so routing stopped; edges not named here may have no route either. Split \
             the figure, or give long edges a lane or waypoints.",
            ROUTING_LIMIT.saturating_div(1_000_000)
        ),
    ));
    lost
}
/// Why the outline of a box leaves a line nowhere to end.
pub(super) enum Full<'a> {
    /// The side takes one line, and the edge of that number has it.
    Held {
        name: &'a Name,
        side: Side,
        holder: usize,
    },
    /// The sides the line could use, which take no line.
    Shut { name: &'a Name, sides: Vec<Side> },
}

/// The box and the sides that shut out every way of a line between `from` and `to`: the end
/// whose box refuses more of the sides tried.
pub(super) fn shut_sides<'a>(
    measured: &Measured<'_>,
    from: &'a Name,
    to: &'a Name,
    tried: &[(Side, Side)],
) -> Full<'a> {
    let refused = |name: &Name, sides: &mut dyn Iterator<Item = Side>| {
        let mut shut: Vec<Side> = Vec::new();
        for side in sides {
            let takes = if from == to {
                outline::spread(measured, name, side)
            } else {
                outline::open(measured, name, side)
            };
            if !takes && !shut.contains(&side) {
                shut.push(side);
            }
        }
        shut.sort_by_key(|&side| side_key(side));
        shut
    };
    let leaving = refused(from, &mut tried.iter().map(|way| way.0));
    let entering = refused(to, &mut tried.iter().map(|way| way.1));
    let (name, sides) = if entering.len() >= leaving.len() {
        (to, entering)
    } else {
        (from, leaving)
    };
    Full::Shut { name, sides }
}

fn worded(side: Side) -> &'static str {
    match side {
        Side::N => "top (`n`)",
        Side::E => "right (`e`)",
        Side::S => "bottom (`s`)",
        Side::W => "left (`w`)",
    }
}

/// The outlines of an edge's boxes leave its line nowhere to end.
pub(super) fn no_place(measured: &Measured<'_>, plan: &Plan<'_>, why: &Full<'_>) -> Diagnostic {
    let name = match why {
        Full::Held { name, .. } | Full::Shut { name, .. } => *name,
    };
    let end = if *name == plan.decl.from.value {
        &plan.decl.from
    } else {
        &plan.decl.to
    };
    let target = *name != plan.decl.from.value;
    let row = plan.decl.row(target);
    let shape = if row.is_some() {
        "row"
    } else {
        outline::shape_of(measured, name).name()
    };
    let id = |n: usize| measured.figure.report_id(&ItemRef::Edge(n));
    let (reason, trunk) = match why {
        Full::Held { side, holder, .. } => (
            format!(
                "its {} side takes one line, {} has it, and no other side is left",
                worded(*side),
                id(*holder)
            ),
            format!(" share a trunk with {},", id(*holder)),
        ),
        Full::Shut { sides, .. } => {
            let named: Vec<&str> = sides.iter().map(|&side| worded(side)).collect();
            let what = match named.as_slice() {
                [one] => format!("its {one} side takes"),
                many => format!("its {} sides take", many.join(" and ")),
            };
            (format!("{what} no such line"), String::new())
        }
    };
    let advice = if plan.decl.by_row {
        "Arrange the areas so that another side faces the other box, or take the `->` off the \
         row and write an [[edge]], which can have a trunk."
            .to_owned()
    } else if plan.decl.from.value == plan.decl.to.value {
        "A loop needs one of rectangle, pill, oval, circle, cylinder, queue, hexagon, diamond, \
         person or document: give the box one of those shapes, or leave the loop out."
            .to_owned()
    } else {
        format!(
            "Give another side by from_port or to_port,{trunk} or arrange the areas so that \
             another side faces the other box."
        )
    };
    let message = format!(
        "No place for {} on the {shape} '{}': {reason}. {advice}",
        id(plan.number),
        end_name(plan.decl, target)
    );
    let mut diagnostic = Diagnostic::new(Code::G017, message);
    let item = ItemRef::Edge(plan.number);
    diagnostic
        .subjects
        .push(measured.figure.subject(Some(&item), &end.path, end.span));
    diagnostic
}
/// A turn of the placing loop that would leave everything as it was: it would be taken again
/// and again, so it ends the run instead.
pub(super) fn no_progress(measured: &Measured<'_>) -> Vec<Diagnostic> {
    vec![of_file(
        measured.figure,
        Code::I001,
        "Routing picked a line it had already given up.".to_owned(),
    )]
}
