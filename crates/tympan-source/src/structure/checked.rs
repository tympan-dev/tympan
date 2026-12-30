//! `Figure::new` with its errors in words, and the checks that need the checked figure.

use std::collections::{BTreeMap, BTreeSet};

use tympan_model::diag::{Code, Diagnostic};
use tympan_model::figure::{Figure, FigureError, FigureParts, Lane};
use tympan_model::id::{Name, edge_ids};
use tympan_model::span::{Located, Span};

use super::{Places, grid_name, or_boxes};
use crate::MAX_DEPTH;
use crate::inside::Repair;
use crate::sink::{Sink, meant, quote};

/// What the source says that the parts no longer do.
pub(super) struct Written<'a> {
    /// The source number of each edge.
    pub(super) numbers: &'a [usize],
    pub(super) places: &'a Places,
    /// Whether a grid could not be read, so that a box may be placed unseen.
    pub(super) hidden: bool,
    pub(super) no_boxes: bool,
}

/// What an edge's refusal says of it: its id, its name in the report and the row that states it,
/// then its ends.
type Ends = (
    (Option<Located<Name>>, String, Option<Located<String>>),
    Located<Name>,
    Located<Name>,
);

/// Runs `Figure::new` and puts each of its errors in words.
pub(super) fn check(
    mut sink: Sink,
    parts: FigureParts,
    written: &Written<'_>,
    revealed: &mut Vec<Repair>,
) -> Result<Figure, Vec<Diagnostic>> {
    let declared: BTreeSet<Name> = parts.boxes.iter().map(|d| d.name.value.clone()).collect();
    // What is needed of the parts once `Figure::new` has refused and taken them.
    let headers: BTreeMap<Name, (Span, String)> = parts
        .boxes
        .iter()
        .map(|d| (d.name.value.clone(), (d.name.span, d.name.path.clone())))
        .collect();
    let ends: Vec<_> = parts
        .edges
        .iter()
        .zip(edge_ids(&parts.edges))
        .map(|(e, id)| {
            let row = e.from_end.row.clone().filter(|_| e.by_row);
            let item = id.text;
            ((e.id.clone(), item, row), e.from.clone(), e.to.clone())
        })
        .collect();
    let figure = match Figure::new(parts) {
        Ok(figure) => figure,
        Err(errors) => {
            let mut refusals = Refusals {
                declared,
                headers,
                ends,
                written,
                twice: BTreeSet::new(),
                unknown_ends: BTreeSet::new(),
            };
            for error in errors {
                refusals.say(&mut sink, error);
            }
            if sink.is_empty() && !written.hidden {
                sink.whole_file(
                    Code::I001,
                    "The figure's structure was refused for no stated reason; this is a bug."
                        .to_owned(),
                );
            }
            return Err(sink.finish());
        }
    };
    depth(&mut sink, &figure);
    lanes(&mut sink, &figure, written.numbers);
    // Frames are read from a figure whose structure holds.
    if sink.is_empty() {
        crate::reveal::check(&mut sink, &figure, revealed);
    }
    if sink.is_empty() {
        Ok(figure)
    } else {
        Err(sink.finish())
    }
}

/// The findings of one refused figure, and which were already said.
struct Refusals<'a> {
    declared: BTreeSet<Name>,
    headers: BTreeMap<Name, (Span, String)>,
    ends: Vec<Ends>,
    written: &'a Written<'a>,
    twice: BTreeSet<Name>,
    unknown_ends: BTreeSet<Span>,
}

impl Refusals<'_> {
    fn say(&mut self, sink: &mut Sink, error: FigureError) {
        match error {
            // TOML refuses a second table of one name before this; track lists are
            // set only when they match; undeclared names and align_with targets are
            // reported above.
            FigureError::DuplicateBox(_)
            | FigureError::TrackCount(_)
            | FigureError::UndeclaredArea { .. }
            | FigureError::UnknownAlignWith(_) => {}
            FigureError::DuplicateEdgeId(i) => self.duplicate_id(sink, i),
            FigureError::UnknownEndpoint(_) if self.written.no_boxes => {}
            FigureError::UnknownEndpoint(i) => self.unknown_end(sink, i),
            // Reported by `refs::check`.
            FigureError::UnknownRow(_) => {}
            FigureError::NotPlaced(name) => {
                if !self.written.hidden {
                    not_placed(sink, &name, &self.headers, self.written.places);
                }
            }
            FigureError::PlacedTwice(name) => self.placed_twice(sink, name),
        }
    }

    /// The source number of the `i`th edge.
    fn number(&self, i: usize) -> usize {
        self.written.numbers.get(i).copied().unwrap_or(i)
    }

    fn duplicate_id(&self, sink: &mut Sink, i: usize) {
        let Some(((Some(id), ..), ..)) = self.ends.get(i) else {
            return;
        };
        let taken = if self.declared.contains(&id.value) {
            "a box"
        } else {
            "an earlier edge"
        };
        let name = id.value.as_str();
        sink.error(Code::S006, Some(name), Some(&id.path), id.span, || {
            format!(
                "The id {} of edge[{}] is already the id of {taken}; ids are \
                 shared between boxes and edges.",
                quote(name),
                self.number(i)
            )
        });
    }

    fn unknown_end(&mut self, sink: &mut Sink, i: usize) {
        let Some(((_, item, row), from, to)) = self.ends.get(i) else {
            return;
        };
        let declared = &self.declared;
        for end in [from, to] {
            if declared.contains(&end.value) || !self.unknown_ends.insert(end.span) {
                continue;
            }
            let name = &end.value;
            sink.error(Code::S012, Some(item), Some(&end.path), end.span, || {
                let from = row.as_ref().map_or_else(
                    || format!("{} is", end.path),
                    |row| format!("The row {} refers to", quote(&row.value)),
                );
                format!(
                    "{from} {}, which is not a box{}",
                    quote(name.as_str()),
                    or_boxes(name, declared)
                )
            });
        }
    }

    fn placed_twice(&mut self, sink: &mut Sink, name: Name) {
        if !self.twice.insert(name.clone()) {
            return;
        }
        let places = self.written.places;
        let at = places.of.get(&name).map(Vec::as_slice).unwrap_or_default();
        for (owner, span) in at.iter().skip(1) {
            let path = grid_name(owner.as_ref());
            let first = grid_name(at.first().and_then(|(o, _)| o.as_ref()));
            sink.error(Code::S011, Some(name.as_str()), Some(&path), *span, || {
                format!(
                    "{} is placed twice, in {first} and in {path}; name it \
                     in one `areas` only.",
                    quote(name.as_str())
                )
            });
        }
    }
}

fn not_placed(
    sink: &mut Sink,
    name: &Name,
    headers: &BTreeMap<Name, (Span, String)>,
    places: &Places,
) {
    let (span, path) = headers
        .get(name)
        .map_or_else(|| (Span::default(), format!("box.{name}")), Clone::clone);
    sink.error(Code::S010, Some(name.as_str()), Some(&path), span, || {
        let quoted = quote(name.as_str());
        match places.of.get(name).and_then(|at| at.first()) {
            Some((Some(owner), _)) if places.in_cycle(name) => format!(
                "{quoted} is never placed: it is in box.{owner}.areas, and the containers above \
                 it contain each other in a cycle. Name one of them in figure.areas instead."
            ),
            Some((owner, _)) => format!(
                "{quoted} is never placed: it is in {}, which the figure never reaches. Place \
                 that container.",
                grid_name(owner.as_ref())
            ),
            None => {
                let unused = places
                    .of
                    .keys()
                    .filter(|n| !headers.contains_key(n))
                    .map(Name::as_str);
                let near = meant(name.as_str(), unused);
                format!(
                    "{quoted} is declared but never placed; name it in figure.areas or in a \
                     container's `areas`{}",
                    if near.is_empty() {
                        ".".to_owned()
                    } else {
                        near
                    }
                )
            }
        }
    });
}

/// Containers nest at most [`MAX_DEPTH`] deep, so that a later stage may walk them by recursion.
fn depth(sink: &mut Sink, figure: &Figure) {
    for decl in &figure.boxes {
        let mut at = &decl.name.value;
        let mut above = 0usize;
        while let Some(parent) = figure.parent_of(at) {
            above = above.saturating_add(1);
            at = parent;
            if above > MAX_DEPTH {
                break;
            }
        }
        // Only the first box too deep on each branch: its children follow from it.
        if above == MAX_DEPTH {
            let name = decl.name.value.as_str();
            if decl.inside.container.is_none() {
                continue;
            }
            sink.error(
                Code::S016,
                Some(name),
                Some(&decl.name.path),
                decl.name.span,
                || {
                    format!(
                        "Containers nest deeper than {MAX_DEPTH} levels at {}.",
                        quote(name)
                    )
                },
            );
        }
    }
}

/// `row:n` and `column:n` name a gap of the grid that holds both ends, so `n` is less than its
/// rows or columns.
fn lanes(sink: &mut Sink, figure: &Figure, numbers: &[usize]) {
    let chain = |name: &Name| {
        let mut chain: Vec<Option<Name>> = Vec::new();
        let mut at = name;
        while let Some(parent) = figure.parent_of(at) {
            chain.push(Some(parent.clone()));
            at = parent;
        }
        chain.push(None);
        chain
    };
    let mut reported_lanes = BTreeSet::new();
    for (i, edge) in figure.edges.iter().enumerate() {
        let Some(lane) = &edge.routing.lane else {
            continue;
        };
        let (n, word) = match lane.value {
            Lane::Row(n) => (n.get(), "row"),
            Lane::Column(n) => (n.get(), "column"),
            Lane::Above | Lane::Below | Lane::Left | Lane::Right => continue,
        };
        let (from, to) = (chain(&edge.from.value), chain(&edge.to.value));
        // Between a box and its own container the grid is not one of the two chains' first.
        let inside = |chain: &[Option<Name>], name: &Name| chain.contains(&Some(name.clone()));
        if inside(&from, &edge.to.value) || inside(&to, &edge.from.value) {
            continue;
        }
        let outside: BTreeSet<&Option<Name>> = to.iter().collect();
        let Some(owner) = from.iter().find(|grid| outside.contains(grid)) else {
            continue;
        };
        let grid = match owner {
            None => Some(&figure.grid),
            Some(name) => figure
                .box_named(name)
                .and_then(|d| d.inside.container.as_ref())
                .map(|c| &c.grid),
        };
        let Some(grid) = grid else { continue };
        let tracks = if word == "row" {
            grid.areas.value.rows()
        } else {
            grid.areas.value.columns()
        };
        if n < tracks || !reported_lanes.insert((lane.span, owner.clone())) {
            continue;
        }
        let number = numbers.get(i).copied().unwrap_or(i);
        let item = edge
            .id
            .as_ref()
            .map_or_else(|| format!("edge[{number}]"), |id| id.value.to_string());
        sink.error(Code::S014, Some(&item), Some(&lane.path), lane.span, || {
            let gaps = match tracks.saturating_sub(1) {
                0 => format!("it has one {word}, so no gap; use above, below, left or right"),
                1 => format!("its only such gap is {word}:1"),
                last => format!("its gaps are {word}:1 to {word}:{last}"),
            };
            format!(
                "{} = `{word}:{n}` is not a gap of the grid that holds both ends ({}): {gaps}.",
                lane.path,
                grid_name(owner.as_ref())
            )
        });
    }
}
