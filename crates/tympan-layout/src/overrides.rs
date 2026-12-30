//! What the author places by hand: where a box sits in its cell and how far it is nudged
//! from there, where an edge meets its boxes, and the waypoints it runs through ([source and
//! kit RFC, "Overrides"]). An override changes only what it names, and nothing here is taken
//! on trust: the result is checked like any other placement.
//!
//! [source and kit RFC, "Overrides"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#overrides

use tympan_kernel::Rect;
use tympan_model::diag::{Code, Diagnostic, Units};
use tympan_model::figure::{Align, BoxDecl, EdgeDecl, Figure, Port, PortAt, Side};
use tympan_model::id::{ItemRef, Name};

use crate::block::{add, floor_whole, half, quotient, sub, to_i32};
use crate::place::{needed, written};
use crate::ports::{extent, sideways};

/// Whether an axis of a box sits at a place in its cell that the author chose, at its own
/// size.
pub(crate) fn placed(align: Option<Align>) -> bool {
    matches!(align, Some(Align::Start | Align::Center | Align::End))
}

/// The alignment across and down, where the author gave one.
pub(crate) fn alignment(decl: &BoxDecl) -> (Option<Align>, Option<Align>) {
    decl.geometry
        .align
        .as_ref()
        .map_or((None, None), |a| (Some(a.value.x), Some(a.value.y)))
}

/// The displacement of a box from its aligned place.
pub(crate) fn offset(decl: &BoxDecl) -> (i64, i64) {
    decl.geometry
        .offset
        .as_ref()
        .map_or((0, 0), |o| (i64::from(o.value.x), i64::from(o.value.y)))
}

/// Where along a side a port that says so stands.
pub(crate) fn port_at(side: (i64, i64), at: PortAt) -> Option<i64> {
    let (start, end) = side;
    let length = sub(end, start);
    let at = match at {
        PortAt::Fraction(f) => floor_whole(add(
            start,
            quotient(
                length.saturating_mul(i64::from(f.numerator())),
                i64::from(f.denominator()),
            ),
        )),
        PortAt::Offset(by) => add(floor_whole(add(start, half(length))), i64::from(by)),
        PortAt::Auto => return None,
    };
    Some(at)
}

fn side_name(side: Side) -> &'static str {
    match side {
        Side::N => "n",
        Side::E => "e",
        Side::S => "s",
        Side::W => "w",
    }
}

/// A port as the source writes it.
pub(crate) fn port_text(port: Port) -> String {
    let side = side_name(port.side);
    match port.at {
        PortAt::Auto => side.to_owned(),
        PortAt::Fraction(f) => format!("{side}:{}/{}", f.numerator(), f.denominator()),
        PortAt::Offset(by) => {
            let sign = if by < 0 { "" } else { "+" };
            format!("{side}:{sign}{}", written(i64::from(by)))
        }
    }
}

/// The overrides on an edge and on its two boxes, for a message about an edge that has no
/// route; empty when there are none.
pub(crate) fn set_on(figure: &Figure, edge: &EdgeDecl) -> String {
    let mut set = Vec::new();
    for (key, port) in [
        ("from_port", &edge.from_end.port),
        ("to_port", &edge.to_end.port),
    ] {
        if let Some(port) = port {
            set.push(format!("{key} = \"{}\"", port_text(port.value)));
        }
    }
    let same = edge.from.value == edge.to.value;
    let ends = [&edge.from.value, &edge.to.value];
    for name in ends.into_iter().take(if same { 1 } else { 2 }) {
        let Some(decl) = figure.box_named(name) else {
            continue;
        };
        if let Some(o) = &decl.geometry.offset {
            set.push(format!(
                "offset = [{}, {}] on '{name}'",
                written(i64::from(o.value.x)),
                written(i64::from(o.value.y))
            ));
        }
        for (key, size) in [
            ("width", &decl.geometry.width),
            ("height", &decl.geometry.height),
        ] {
            if let Some(size) = size {
                set.push(format!(
                    "{key} = {} on '{name}'",
                    written(i64::from(size.value))
                ));
            }
        }
        if decl.geometry.align.is_some() {
            set.push(format!("align on '{name}'"));
        }
    }
    if set.is_empty() {
        String::new()
    } else {
        format!(" (set here: {})", set.join(", "))
    }
}

/// A sentence with the overrides behind it named before its full stop.
pub(crate) fn set_here(message: &str, set: &str) -> String {
    format!("{}{set}.", message.trim_end_matches('.'))
}

/// A diagnostic about one key of an edge.
pub(crate) fn on_edge(
    figure: &Figure,
    number: usize,
    code: Code,
    (path, span): (&str, tympan_model::span::Span),
    message: String,
) -> Diagnostic {
    let mut diagnostic = Diagnostic::new(code, message);
    let item = ItemRef::Edge(number);
    diagnostic
        .subjects
        .push(figure.subject(Some(&item), path, span));
    diagnostic
}

/// Where along its side a port may stand: clear of the rounded corners by `inset`. The error
/// is how far `at` is beyond that, in sub-units.
pub(crate) fn on_side(rect: Rect, side: Side, inset: i64, at: i64) -> Result<(), i64> {
    let (start, end) = extent(rect, side);
    let (low, high) = (add(start, inset), sub(end, inset));
    let beyond = sub(low, at).max(sub(at, high));
    if beyond > 0 { Err(beyond) } else { Ok(()) }
}

/// An end of a route through waypoints: the side of the box it uses and the place along it.
#[derive(Clone, Copy)]
pub(crate) struct Met {
    pub side: Side,
    pub at: i64,
}

/// The side of `rect` that a straight leg from the waypoint `point` reaches: the port's, if
/// the figure names one, and else the one the waypoint is level with, above or below. The
/// error says in words what is wrong.
pub(crate) fn met(
    name: &Name,
    rect: Rect,
    point: (i64, i64),
    port: Option<Port>,
) -> Result<Met, (String, i64)> {
    let at_point = format!("[{}, {}]", written(point.0), written(point.1));
    if let Some(port) = port {
        let along = if sideways(port.side) {
            point.1
        } else {
            point.0
        };
        let at = port_at(extent(rect, port.side), port.at).unwrap_or(along);
        let off = sub(along, at).saturating_abs();
        if off > 0 {
            let way = if sideways(port.side) {
                "up or down"
            } else {
                "across"
            };
            return Err((
                format!(
                    "the waypoint {at_point} is {} units {way} from the port \"{}\" of '{name}', \
                     so the leg between them would slant",
                    needed(off),
                    port_text(port)
                ),
                off,
            ));
        }
        return Ok(Met {
            side: port.side,
            at,
        });
    }
    let (x0, x1) = (i64::from(rect.x0), i64::from(rect.x1));
    let (y0, y1) = (i64::from(rect.y0), i64::from(rect.y1));
    let dx = sub(x0, point.0).max(sub(point.0, x1)).max(0);
    let dy = sub(y0, point.1).max(sub(point.1, y1)).max(0);
    match (dx > 0, dy > 0) {
        (true, false) => Ok(Met {
            side: if point.0 < x0 { Side::W } else { Side::E },
            at: point.1,
        }),
        (false, true) => Ok(Met {
            side: if point.1 < y0 { Side::N } else { Side::S },
            at: point.0,
        }),
        (false, false) => Err((format!("the waypoint {at_point} is inside '{name}'"), 0)),
        (true, true) => Err((
            format!(
                "the waypoint {at_point} is neither level with '{name}' nor above or below it: \
                 it is off by {} units across or {} units up or down",
                needed(dx),
                needed(dy)
            ),
            dx.min(dy),
        )),
    }
}

/// Where a waypoint meets the row `name` of a box, whose middle is at `row`: on the side it is
/// beside, and level with the row.
pub(crate) fn met_row(
    name: &str,
    r: Rect,
    point: (i64, i64),
    row: i64,
    port: Option<Port>,
) -> Result<Met, (String, i64)> {
    let at_point = format!("[{}, {}]", written(point.0), written(point.1));
    let side = if point.0 < i64::from(r.x0) {
        Side::W
    } else if point.0 > i64::from(r.x1) {
        Side::E
    } else {
        return Err((
            format!("the waypoint {at_point} is not beside '{name}', which a line meets there"),
            0,
        ));
    };
    if let Some(port) = port.filter(|port| port.side != side) {
        return Err((
            format!(
                "the waypoint {at_point} is on the other side of '{name}' than its port \"{}\"",
                side_name(port.side)
            ),
            0,
        ));
    }
    let off = sub(point.1, row).saturating_abs();
    if off > 0 {
        return Err((
            format!(
                "the waypoint {at_point} is {} units above or below the middle of '{name}', \
                 which is at {}",
                needed(off),
                written(row)
            ),
            off,
        ));
    }
    Ok(Met { side, at: row })
}

/// The corners of a route through `points`, without repeats and without the points a straight
/// run merely passes. A run that doubles back is kept, for the checker to refuse.
pub(crate) fn corners(points: &[(i64, i64)]) -> Vec<(i64, i64)> {
    let onward = |a: i64, b: i64, c: i64| (a <= b && b <= c) || (a >= b && b >= c);
    let mut found: Vec<(i64, i64)> = Vec::new();
    for &p in points {
        if found.last() == Some(&p) {
            continue;
        }
        if let [.., a, b] = found.as_slice()
            && ((a.0 == b.0 && b.0 == p.0 && onward(a.1, b.1, p.1))
                || (a.1 == b.1 && b.1 == p.1 && onward(a.0, b.0, p.0)))
        {
            found.pop();
        }
        found.push(p);
    }
    found
}

/// Records how far a length is off, for tools that read the report.
pub(crate) fn measure(diagnostic: &mut Diagnostic, name: &'static str, subunits: i64) {
    diagnostic.measurements.set(name, Units(to_i32(subunits)));
}
