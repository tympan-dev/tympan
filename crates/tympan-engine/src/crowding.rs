//! W018: a line that crowds words which are not its own. Words that belong to no line, the
//! figure's title and a container's heading, keep the kit's clearance from every line. An edge's
//! labels keep any other line farther than their own, since a reader gives words to the nearest
//! line. Words inside a box stand behind its border, and the words of a chart or of a sequence's
//! steps are not looked at.

use tympan_kernel::{Rect, Role};
use tympan_layout::near::{distance, near, squared};
use tympan_model::diag::{Code, Diagnostic, Edit, Fix, Units};
use tympan_model::figure::{EdgeDecl, Figure, PortAt, Side};
use tympan_model::id::{ItemRef, Name};
use tympan_model::placed::Placed;
use tympan_model::span::Span;

use crate::findings::number;
use crate::fixes::{assign, edge_end};
use crate::pipeline::{canvas_of, routes};
use crate::taste::{Tries, no_worse};

/// The most W018 diagnostics of one run.
const SHOWN: usize = 10;

const UNIT: i64 = 1024;

/// A rectangle wide enough for the arithmetic: left, top, right, bottom.
type Area = [i64; 4];

fn area(r: Rect) -> Area {
    [r.x0, r.y0, r.x1, r.y1].map(i64::from)
}

/// One place of a distance, rounded down, so that a line just inside is not read as outside.
fn read(units: i64) -> String {
    let tenths = units
        .saturating_mul(10)
        .checked_div(UNIT)
        .unwrap_or_default();
    match tenths.checked_rem(10).unwrap_or_default() {
        0 => tenths.checked_div(10).unwrap_or_default().to_string(),
        rest => format!("{}.{rest}", tenths.checked_div(10).unwrap_or_default()),
    }
}

/// Words that a line crowds.
struct Crowd {
    /// The words: the title, a container's heading, or a label of an edge.
    words: ItemRef,
    /// The edge of the line.
    edge: usize,
    /// Whether the nearest of it is an arrowhead or another mark.
    head: bool,
    way: (i64, i64),
    /// How far the words stand from their own line, for a label of an edge.
    own: Option<i64>,
}

/// The words an item is part of, if it is words this check looks at.
fn words(figure: &Figure, item: &ItemRef) -> Option<ItemRef> {
    let heading = |name: &Name| {
        figure
            .box_named(name)
            .is_some_and(|b| b.container.is_some())
            .then(|| ItemRef::BoxLabel(name.clone()))
    };
    match item {
        ItemRef::Figure | ItemRef::EdgeLabel(_) | ItemRef::EndLabel(..) => Some(item.clone()),
        ItemRef::Box(name) | ItemRef::BoxLabel(name) | ItemRef::BoxNote(name) => heading(name),
        ItemRef::Row(..)
        | ItemRef::Edge(_)
        | ItemRef::EdgeMark(_)
        | ItemRef::Chart(..)
        | ItemRef::Step(_)
        | ItemRef::Sequence
        | ItemRef::Key(..) => None,
    }
}

/// Every text that a line crowds, with the line that crowds it most.
fn crowded(figure: &Figure, placed: &Placed) -> Vec<Crowd> {
    let scene = placed.scene();
    let clearance = i64::from(scene.clearance);
    let mut found: Vec<Crowd> = Vec::new();
    let labels = scene.items.iter().zip(placed.items().iter());
    for (item, what) in labels.filter(|(item, _)| item.role == Role::Label) {
        let Some(text) = words(figure, what) else {
            continue;
        };
        let near = near(item.rect, item.edge, &scene.items);
        let Some(stranger) = near.stranger else {
            continue;
        };
        let crowds = match near.own {
            Some(_) => near.taken(),
            None => squared(stranger.way) < squared((clearance, 0)),
        };
        if !crowds {
            continue;
        }
        let (edge, head) = match placed.items().get(stranger.item) {
            Some(ItemRef::Edge(n)) => (*n, false),
            Some(ItemRef::EdgeMark(n)) => (*n, true),
            Some(
                ItemRef::Figure
                | ItemRef::Box(_)
                | ItemRef::BoxLabel(_)
                | ItemRef::BoxNote(_)
                | ItemRef::Row(..)
                | ItemRef::EdgeLabel(_)
                | ItemRef::EndLabel(..)
                | ItemRef::Chart(..)
                | ItemRef::Step(_)
                | ItemRef::Sequence
                | ItemRef::Key(..),
            )
            | None => continue,
        };
        let new = Crowd {
            words: text,
            edge,
            head,
            way: stranger.way,
            own: near.own,
        };
        // A heading may be several items: the nearest of them speaks for it.
        match found.iter_mut().find(|c| c.words == new.words) {
            Some(known) if squared(new.way) < squared(known.way) => *known = new,
            Some(_) => {}
            None => found.push(new),
        }
    }
    found
}

/// A move of whole units along one axis: across or down, and how far, signed.
#[derive(Clone, Copy)]
struct Move {
    across: bool,
    by: i64,
}

impl Move {
    fn way(self) -> &'static str {
        match (self.across, self.by < 0) {
            (true, false) => "right",
            (true, true) => "left",
            (false, false) => "down",
            (false, true) => "up",
        }
    }

    fn units(self) -> String {
        match self.by.unsigned_abs().checked_div(1024).unwrap_or_default() {
            1 => "1 unit".to_owned(),
            n => format!("{n} units"),
        }
    }

    fn point(self, was: (i32, i32)) -> String {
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
fn whole(units: i64) -> i64 {
    units
        .saturating_add(UNIT.saturating_sub(1))
        .checked_div(UNIT)
        .unwrap_or_default()
        .saturating_mul(UNIT)
}

/// The move that ends the crowding: of a line away from a heading or from the label of an end,
/// which has no offset of its own, or of an edge's label away from the other line, half of what
/// the two distances differ by.
fn needed(crowd: &Crowd, clearance: i64) -> Move {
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
fn moves_label(crowd: &Crowd) -> bool {
    matches!(crowd.words, ItemRef::EdgeLabel(_))
}

/// The side of its box that an edge leaves or reaches, and how far from the side's middle it
/// does, for the end `from` or `to`.
fn end(placed: &Placed, edge: usize, name: &Name, at_to: bool) -> Option<(Side, i64)> {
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
fn port(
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
        (&edge.to.value, edge.to_port.as_ref(), "to_port")
    } else {
        (&edge.from.value, edge.from_port.as_ref(), "from_port")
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

fn offset(figure: &Figure, source: &str, name: &Name, by: Move) -> Option<(String, Edit)> {
    let decl = figure.box_named(name)?;
    let stated = decl.offset.as_ref();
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
fn candidates(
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
            let stated = edge.label_offset.as_ref();
            let was = stated.map_or((0, 0), |o| (o.value.x, o.value.y));
            set("label_offset", stated.map(|o| o.span), by.point(was))
        };
        let legs = (1..=3_u8)
            .filter(|_| edge.label_at.is_none())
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
fn middle(placed: &Placed, name: &Name, by: Move) -> Option<i64> {
    let [x0, y0, x1, y1] = frame(placed, name)?;
    Some(if by.across {
        x0.saturating_add(x1) >> 1
    } else {
        y0.saturating_add(y1) >> 1
    })
}

fn frame(placed: &Placed, name: &Name) -> Option<Area> {
    (placed.scene().items.iter().zip(placed.items().iter())).find_map(|(item, what)| {
        (item.role == Role::Box && *what == ItemRef::Box(name.clone())).then_some(area(item.rect))
    })
}

/// W018: each text that a line crowds, with a change that was tried and ends it.
pub(crate) fn findings(figure: &Figure, placed: &Placed, tries: &mut Tries<'_>) -> Vec<Diagnostic> {
    let clearance = i64::from(placed.scene().clearance);
    let all = crowded(figure, placed);
    let mut found = Vec::new();
    let mut open = 0_usize;
    for crowd in &all {
        let by = needed(crowd, clearance);
        let line = figure.report_id(&ItemRef::Edge(crowd.edge));
        let part = if crowd.head { "the head" } else { "the line" };
        let at = read(distance(crowd.way));
        let (what, path, span) = match &crowd.words {
            ItemRef::BoxLabel(name) => (
                format!("The heading of '{}'", name.as_str()),
                format!("box.{}.label", name.as_str()),
                figure.box_named(name).map(|b| b.label.span),
            ),
            ItemRef::EdgeLabel(n) => {
                let edge = figure.edges.get(*n);
                let table = edge
                    .and_then(EdgeDecl::table_path)
                    .map_or_else(|| format!("edge[{n}]"), str::to_owned);
                (
                    format!("The label of '{}'", figure.report_id(&ItemRef::Edge(*n))),
                    format!("{table}.label"),
                    edge.map(|e| e.span),
                )
            }
            ItemRef::EndLabel(n, at_to) => {
                let key = if *at_to { "to_label" } else { "from_label" };
                let edge = figure.edges.get(*n);
                let table = edge
                    .and_then(EdgeDecl::table_path)
                    .map_or_else(|| format!("edge[{n}]"), str::to_owned);
                (
                    format!("The {key} of '{}'", figure.report_id(&ItemRef::Edge(*n))),
                    format!("{table}.{key}"),
                    edge.map(|e| e.span),
                )
            }
            ItemRef::Key(n, _) => (
                format!("key[{n}].label"),
                format!("key[{n}].label"),
                figure.key.get(*n).map(|k| k.label.span),
            ),
            ItemRef::Figure
            | ItemRef::Box(_)
            | ItemRef::BoxNote(_)
            | ItemRef::Row(..)
            | ItemRef::Edge(_)
            | ItemRef::EdgeMark(_)
            | ItemRef::Chart(..)
            | ItemRef::Step(_)
            | ItemRef::Sequence => (
                "The title".to_owned(),
                "figure.title".to_owned(),
                figure.title.as_ref().map(|t| t.span),
            ),
        };
        let (units, way) = (by.units(), by.way());
        let message = match crowd.own {
            Some(own) => {
                let change = if moves_label(crowd) {
                    format!("move the label {units} {way}")
                } else {
                    format!("move that line {units} {way}, as a label of an end has no offset")
                };
                format!(
                    "{what} is {at} units from {part} of '{line}' and {} from its own, so it \
                     reads as that line's: {change}.",
                    read(own)
                )
            }
            None => format!(
                "{what} is {at} units from {part} of '{line}', under the clearance of {}: move \
                 that line {units} {way}.",
                read(clearance)
            ),
        };
        let mut diagnostic = Diagnostic::new(Code::W018, message);
        diagnostic.subjects.push(figure.subject(
            Some(&crowd.words),
            &path,
            span.unwrap_or(Span::new(0, 0)),
        ));
        if let Some(edge) = figure.edges.get(crowd.edge) {
            let item = ItemRef::Edge(crowd.edge);
            let path = figure.edge_path(crowd.edge);
            diagnostic
                .subjects
                .push(figure.subject(Some(&item), &path, edge.span));
        }
        let measurements = &mut diagnostic.measurements;
        let exact = |v: i64| Units(i32::try_from(v).unwrap_or(i32::MAX));
        measurements.set("distance", exact(distance(crowd.way)));
        match crowd.own {
            Some(own) => measurements.set("own_distance", exact(own)),
            None => measurements.set("clearance", exact(clearance)),
        }
        // An excused warning is listed without a fix, and is not one of those shown.
        if figure.accepting(&diagnostic).is_some() {
            found.push(diagnostic);
            continue;
        }
        if open >= SHOWN {
            continue;
        }
        open = open.saturating_add(1);
        let fix = candidates(figure, placed, tries.source, crowd, by)
            .into_iter()
            .find_map(|moves| {
                let (titles, edits): (Vec<String>, Vec<Edit>) = moves.into_iter().unzip();
                let after = tries.run(&edits)?;
                let still = crowded(figure, &after);
                let better = still.iter().all(|c| c.words != crowd.words)
                    && still.len() < all.len()
                    && no_worse(placed, &after);
                better.then(|| Fix::tried(titles.join(", "), edits, 0, Some(canvas_of(&after))))
            });
        diagnostic.fixes.extend(fix);
        found.push(diagnostic);
    }
    found
}
