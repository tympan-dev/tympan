//! The keys that put a thing where it is, as a subject writes them.

use super::*;

pub(super) fn point(at: Point) -> String {
    format!("[{}, {}]", number(at.x), number(at.y))
}

pub(super) fn port(port: Port) -> String {
    let side = match port.side {
        Side::N => "n",
        Side::E => "e",
        Side::S => "s",
        Side::W => "w",
    };
    match port.at {
        PortAt::Auto => side.to_owned(),
        PortAt::Fraction(f) => format!("{side}:{}/{}", f.numerator(), f.denominator()),
        PortAt::Offset(by) => {
            let sign = if by < 0 { "" } else { "+" };
            format!("{side}:{sign}{}", number(by))
        }
    }
}

pub(super) fn lane(lane: Lane) -> String {
    match lane {
        Lane::Above => "above".to_owned(),
        Lane::Below => "below".to_owned(),
        Lane::Left => "left".to_owned(),
        Lane::Right => "right".to_owned(),
        Lane::Row(n) => format!("row:{n}"),
        Lane::Column(n) => format!("column:{n}"),
    }
}

/// The override of a box that bears on `cause`, applied to `party`.
pub(super) fn box_override(party: &mut Party, decl: &BoxDecl, cause: Cause) {
    let id = &decl.name.value;
    if let Some(offset) = &decl.geometry.offset {
        party.at(
            offset,
            format!("offset = {} on '{id}'", point(offset.value)),
        );
        return;
    }
    let Cause::Placement { x, y } = cause else {
        return;
    };
    let sizes = [
        (x, "width", &decl.geometry.width),
        (x, "min_width", &decl.geometry.min_width),
        (y, "height", &decl.geometry.height),
        (y, "min_height", &decl.geometry.min_height),
    ];
    for (faulted, key, size) in sizes {
        if faulted && let Some(size) = size {
            party.at(size, format!("{key} = {} on '{id}'", number(size.value)));
            return;
        }
    }
}

/// The overrides that steer an edge's line, applied to `party`: waypoints, else its lane and
/// its ports.
pub(super) fn route_override(party: &mut Party, edge: &EdgeDecl, id: &str) {
    if let Some(via) = &edge.routing.via {
        let points: Vec<String> = via.value.iter().map(|&p| point(p)).collect();
        party.at(via, format!("via = [{}] on {id}", points.join(", ")));
        return;
    }
    let mut set = Vec::new();
    // The last one applied is where the subject points.
    for (key, value) in [
        ("to_port", &edge.to_end.port),
        ("from_port", &edge.from_end.port),
    ] {
        if let Some(value) = value {
            let shown = format!("{key} = '{}' on {id}", port(value.value));
            party.at(value, shown.clone());
            set.insert(0, shown);
        }
    }
    if let Some(value) = &edge.routing.lane {
        let shown = format!("lane = '{}' on {id}", lane(value.value));
        party.at(value, shown.clone());
        set.insert(0, shown);
    }
    if !set.is_empty() {
        party.set_here = Some(listed(&set));
    }
}
