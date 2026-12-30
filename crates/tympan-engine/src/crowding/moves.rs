//! The moves that would open a crowded place: a port, an offset or a label.

use super::*;

/// A move of whole units along one axis: across or down, and how far, signed.
#[derive(Clone, Copy)]
pub(super) struct Move {
    pub(super) across: bool,
    pub(super) by: i64,
}

impl Move {
    pub(super) fn way(self) -> &'static str {
        match (self.across, self.by < 0) {
            (true, false) => "right",
            (true, true) => "left",
            (false, false) => "down",
            (false, true) => "up",
        }
    }

    pub(super) fn units(self) -> String {
        match self.by.unsigned_abs().checked_div(1024).unwrap_or_default() {
            1 => "1 unit".to_owned(),
            n => format!("{n} units"),
        }
    }

    pub(super) fn point(self, was: (i32, i32)) -> String {
        let by = i32::try_from(self.by).unwrap_or_default();
        let (x, y) = if self.across {
            (was.0.saturating_add(by), was.1)
        } else {
            (was.0, was.1.saturating_add(by))
        };
        format!("[{}, {}]", number(x), number(y))
    }
}

/// Up to a whole unit.
pub(super) fn whole(units: i64) -> i64 {
    units
        .saturating_add(UNIT.saturating_sub(1))
        .checked_div(UNIT)
        .unwrap_or_default()
        .saturating_mul(UNIT)
}

/// The move that ends the crowding: of a line away from a heading or from the label of an end,
/// which has no offset of its own, or of an edge's label away from the other line, half of what
/// the two distances differ by.
pub(super) fn needed(crowd: &Crowd, clearance: i64) -> Move {
    let (x, y) = crowd.way;
    let across = x.unsigned_abs() >= y.unsigned_abs();
    let (along, other) = if across { (x, y) } else { (y, x) };
    let by = match crowd.own {
        Some(own) => {
            let short = own.saturating_sub(distance(crowd.way));
            let short = if moves_label(crowd) {
                short >> 1
            } else {
                short
            };
            whole(short.saturating_add(1))
        }
        None => {
            let short = squared((clearance, 0)).saturating_sub(squared((other, 0)));
            let mut least = i64::try_from(short.isqrt()).unwrap_or(i64::MAX);
            if squared((least, other)) < squared((clearance, 0)) {
                least = least.saturating_add(1);
            }
            whole(least.saturating_sub(along.saturating_abs()))
        }
    };
    // The line goes on the way it lies; a label goes the other way.
    let back = moves_label(crowd) != (along < 0);
    let by = if back { by.saturating_neg() } else { by };
    Move { across, by }
}

/// Whether the words are what moves: only an edge's own label has an offset.
pub(super) fn moves_label(crowd: &Crowd) -> bool {
    matches!(crowd.words, ItemRef::EdgeLabel(_))
}

/// The side of its box that an edge leaves or reaches, and how far from the side's middle it
/// does, for the end `from` or `to`.
pub(super) fn end(placed: &Placed, edge: usize, name: &Name, at_to: bool) -> Option<(Side, i64)> {
    let (_, points) = routes(placed).into_iter().find(|(n, _)| *n == edge)?;
    let (at, next) = if at_to {
        (points.last()?, points.iter().rev().nth(1)?)
    } else {
        (points.first()?, points.get(1)?)
    };
    let [[x, y], [to_x, to_y]] = [*at, *next].map(|p| p.map(|u| i64::from(u.0)));
    let side = match (to_x.cmp(&x), to_y.cmp(&y)) {
        (std::cmp::Ordering::Greater, _) => Side::E,
        (std::cmp::Ordering::Less, _) => Side::W,
        (_, std::cmp::Ordering::Greater) => Side::S,
        (_, std::cmp::Ordering::Less) => Side::N,
        _ => return None,
    };
    let [x0, y0, x1, y1] = frame(placed, name)?;
    let off = match side {
        Side::N | Side::S => x.saturating_sub(x0.saturating_add(x1) >> 1),
        Side::E | Side::W => y.saturating_sub(y0.saturating_add(y1) >> 1),
    };
    Some((side, off))
}

/// A port moved as the line is to move, if the move is along the side the port is on.
pub(super) fn port(
    figure: &Figure,
    placed: &Placed,
    source: &str,
    n: usize,
    at_to: bool,
    by: Move,
) -> Option<(String, Edit)> {
    let edge = figure.edges.get(n)?;
    // An end at a row never moves.
    if edge.row(at_to).is_some() {
        return None;
    }
    let (name, stated, key) = if at_to {
        (&edge.to.value, edge.to_end.port.as_ref(), "to_port")
    } else {
        (&edge.from.value, edge.from_end.port.as_ref(), "from_port")
    };
    // A share of a side is as the author meant it.
    if stated.is_some_and(|p| matches!(p.value.at, PortAt::Fraction(_))) {
        return None;
    }
    let (side, off) = end(placed, n, name, at_to)?;
    let letter = match (side, by.across) {
        (Side::N, true) => "n",
        (Side::S, true) => "s",
        (Side::E, false) => "e",
        (Side::W, false) => "w",
        _ => return None,
    };
    let shift = i32::try_from(off.saturating_add(by.by)).ok()?;
    let sign = if shift < 0 { "" } else { "+" };
    let value = format!("\"{letter}:{sign}{}\"", number(shift));
    let table = edge
        .table_path()
        .map_or_else(|| format!("edge[{n}]"), str::to_owned);
    let edit = assign(
        source,
        &format!("{table}.{key}"),
        stated.map(|p| p.span),
        edge_end(source, edge),
        value.clone(),
    )?;
    Some((
        format!(
            "Set {key} = {value} on '{}'",
            figure.report_id(&ItemRef::Edge(n))
        ),
        edit,
    ))
}

pub(super) fn offset(
    figure: &Figure,
    source: &str,
    name: &Name,
    by: Move,
) -> Option<(String, Edit)> {
    let decl = figure.box_named(name)?;
    let stated = decl.geometry.offset.as_ref();
    let was = stated.map_or((0, 0), |o| (o.value.x, o.value.y));
    let value = by.point(was);
    let edit = assign(
        source,
        &format!("box.{}.offset", name.as_str()),
        stated.map(|o| o.span),
        decl.label.span.end(),
        value.clone(),
    )?;
    Some((
        format!("Set offset = {value} on box '{}'", name.as_str()),
        edit,
    ))
}

/// The changes worth a try: for a label, another leg or a nudge; for a line by a heading, its
/// ports or the boxes at its ends, one end and then both.
pub(super) fn candidates(
    figure: &Figure,
    placed: &Placed,
    source: &str,
    crowd: &Crowd,
    by: Move,
) -> Vec<Vec<(String, Edit)>> {
    if let ItemRef::EdgeLabel(n) = crowd.words {
        let Some(edge) = figure.edges.get(n) else {
            return Vec::new();
        };
        let table = edge
            .table_path()
            .map_or_else(|| format!("edge[{n}]"), str::to_owned);
        let after = edge_end(source, edge);
        let set = |key: &str, stated: Option<Span>, value: String| {
            let path = format!("{table}.{key}");
            let edit = assign(source, &path, stated, after, value.clone())?;
            Some(vec![(
                format!(
                    "Set {key} = {value} on '{}'",
                    figure.report_id(&ItemRef::Edge(n))
                ),
                edit,
            )])
        };
        let nudge = |edge: &EdgeDecl| {
            let stated = edge.labels.offset.as_ref();
            let was = stated.map_or((0, 0), |o| (o.value.x, o.value.y));
            set("label_offset", stated.map(|o| o.span), by.point(was))
        };
        let legs = (1..=3_u8)
            .filter(|_| edge.labels.at.is_none())
            .filter_map(|leg| set("label_at", None, leg.to_string()));
        return nudge(edge).into_iter().chain(legs).collect();
    }
    let n = crowd.edge;
    let Some(edge) = figure.edges.get(n) else {
        return Vec::new();
    };
    let ports: Vec<_> = [true, false]
        .into_iter()
        .filter_map(|at_to| port(figure, placed, source, n, at_to, by))
        .collect();
    let offsets: Vec<_> = [&edge.to.value, &edge.from.value]
        .into_iter()
        .filter_map(|name| offset(figure, source, name, by))
        .collect();
    let mut all = Vec::new();
    all.extend(ports.iter().map(|one| vec![one.clone()]));
    if ports.len() == 2 {
        all.push(ports);
    }
    // By a label of an end, a box that moved would take the label's own line with it.
    if crowd.own.is_some() {
        return all;
    }
    // Boxes that stand level are moved together or not at all: one alone would end that.
    let level = middle(placed, &edge.from.value, by) == middle(placed, &edge.to.value, by);
    if !level {
        all.extend(offsets.iter().map(|one| vec![one.clone()]));
    }
    if offsets.len() == 2 {
        all.push(offsets);
    }
    all
}

/// Where the middle of a box is along the axis of a move.
pub(super) fn middle(placed: &Placed, name: &Name, by: Move) -> Option<i64> {
    let [x0, y0, x1, y1] = frame(placed, name)?;
    Some(if by.across {
        x0.saturating_add(x1) >> 1
    } else {
        y0.saturating_add(y1) >> 1
    })
}

pub(super) fn frame(placed: &Placed, name: &Name) -> Option<Area> {
    (placed.scene().items.iter().zip(placed.items().iter())).find_map(|(item, what)| {
        (item.role == Role::Box && *what == ItemRef::Box(name.clone())).then_some(area(item.rect))
    })
}
