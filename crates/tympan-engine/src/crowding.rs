//! W018: a line that crowds words which are not its own. Words that belong to no line, the
//! figure's title and a container's heading, keep the kit's clearance from every line. An edge's
//! labels keep any other line farther than their own, since a reader gives words to the nearest
//! line. Words inside a box stand behind its border, and the words of a chart or of a sequence's
//! steps are not looked at.

mod moves;

use moves::{candidates, moves_label, needed};

use tympan_kernel::{Rect, Role};
use tympan_layout::near::{distance, near, squared};
use tympan_model::diag::{Code, Diagnostic, Edit, Fix, Units};
use tympan_model::figure::{EdgeDecl, Figure, PortAt, Side};
use tympan_model::id::{FigurePart, ItemRef, Name};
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
            .is_some_and(|b| b.inside.container.is_some())
            .then(|| ItemRef::BoxLabel(name.clone()))
    };
    match item {
        ItemRef::Figure(_) | ItemRef::EdgeLabel(_) | ItemRef::EndLabel(..) => Some(item.clone()),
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
                ItemRef::Figure(_)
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
                figure.decor.key.get(*n).map(|k| k.label.span),
            ),
            ItemRef::Figure(FigurePart::Subtitle) => (
                "The subtitle".to_owned(),
                "figure.subtitle".to_owned(),
                figure.header.subtitle.as_ref().map(|t| t.span),
            ),
            ItemRef::Figure(FigurePart::KeyCard | FigurePart::KeyTitle) => (
                "The title of the key".to_owned(),
                "key.title".to_owned(),
                figure.decor.key_card.title.as_ref().map(|t| t.span),
            ),
            ItemRef::Figure(FigurePart::Title)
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
                figure.header.title.as_ref().map(|t| t.span),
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
