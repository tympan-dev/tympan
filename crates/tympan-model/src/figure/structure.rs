//! Whether what a figure declares holds together: every box reached once from the figure's
//! grid, every edge on boxes that exist, and track lists that match their grid.

use std::collections::{BTreeMap, BTreeSet};

use crate::id::Name;

use super::{BoxDecl, EdgeDecl, FigureParts, Grid};

/// A structural fault of a figure ([source and kit RFC, "Rules of the format"]). Grids are
/// named by their container, `None` for the figure's.
///
/// [source and kit RFC, "Rules of the format"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#rules-of-the-format
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum FigureError {
    /// Two boxes have this id.
    DuplicateBox(Name),
    /// Two edges have the id of `edges[n]`, or a box has it.
    DuplicateEdgeId(usize),
    /// An area names a box that is not declared.
    UndeclaredArea {
        /// The grid.
        grid: Option<Name>,
        /// The name in it.
        name: Name,
    },
    /// The box is in no grid that the figure's grid leads to.
    NotPlaced(Name),
    /// The box is named in two grids.
    PlacedTwice(Name),
    /// `edges[n]` ends on a box that is not declared.
    UnknownEndpoint(usize),
    /// An end of `edges[n]` names a row that its box does not have.
    UnknownRow(usize),
    /// A list of tracks or gaps does not have one entry per track or gap.
    TrackCount(Option<Name>),
    /// `align_with` on a box names a box that is not declared.
    UnknownAlignWith(Name),
}

/// What the check learns of a figure's boxes on the way.
pub(super) struct Checked {
    /// Box id to its index in `boxes`.
    pub index: BTreeMap<Name, usize>,
    /// Box id to the container it is in.
    pub parents: BTreeMap<Name, Name>,
}

/// The boxes of a figure, looked up by their ids.
struct Boxes<'a> {
    all: &'a [BoxDecl],
    index: BTreeMap<Name, usize>,
}

impl Boxes<'_> {
    fn has(&self, name: &Name) -> bool {
        self.index.contains_key(name)
    }

    fn named(&self, name: &Name) -> Option<&BoxDecl> {
        self.index.get(name).and_then(|&i| self.all.get(i))
    }
}

/// Every [`FigureError`] of `parts`, or what the check learnt of them.
pub(super) fn check(parts: &FigureParts) -> Result<Checked, Vec<FigureError>> {
    let mut errors = Vec::new();
    let mut index = BTreeMap::new();
    for (i, decl) in parts.boxes.iter().enumerate() {
        if index.insert(decl.name.value.clone(), i).is_some() {
            errors.push(FigureError::DuplicateBox(decl.name.value.clone()));
        }
    }
    let boxes = Boxes {
        all: &parts.boxes,
        index,
    };
    let placement = place(&parts.grid, &boxes, &mut errors);
    check_boxes(&boxes, &placement.reached, &mut errors);
    check_edges(&parts.edges, &boxes, &mut errors);
    if errors.is_empty() {
        Ok(Checked {
            index: boxes.index,
            parents: placement.parents,
        })
    } else {
        Err(errors)
    }
}

/// Where the grids put the boxes.
struct Placement {
    reached: BTreeSet<Name>,
    parents: BTreeMap<Name, Name>,
}

/// Walks the grids from the figure's: a box is reached once, or something is wrong.
fn place(figure: &Grid, boxes: &Boxes<'_>, errors: &mut Vec<FigureError>) -> Placement {
    let mut placement = Placement {
        reached: BTreeSet::new(),
        parents: BTreeMap::new(),
    };
    let mut grids: Vec<(Option<&Name>, &Grid)> = vec![(None, figure)];
    while let Some((container, grid)) = grids.pop() {
        if !grid.counts_match() {
            errors.push(FigureError::TrackCount(container.cloned()));
        }
        for area in grid.areas.value.areas() {
            let name = &area.name;
            let Some(decl) = boxes.named(name) else {
                errors.push(FigureError::UndeclaredArea {
                    grid: container.cloned(),
                    name: name.clone(),
                });
                continue;
            };
            if !placement.reached.insert(name.clone()) {
                errors.push(FigureError::PlacedTwice(name.clone()));
                continue;
            }
            if let Some(container) = container {
                placement.parents.insert(name.clone(), container.clone());
            }
            if let Some(inner) = &decl.inside.container {
                grids.push((Some(&decl.name.value), &inner.grid));
            }
        }
    }
    placement
}

/// Every declared box is placed, and aligns only with boxes that are declared.
fn check_boxes(boxes: &Boxes<'_>, reached: &BTreeSet<Name>, errors: &mut Vec<FigureError>) {
    for decl in boxes.all {
        if !reached.contains(&decl.name.value) {
            errors.push(FigureError::NotPlaced(decl.name.value.clone()));
        }
        let Some(aw) = &decl.geometry.align_with else {
            continue;
        };
        for target in [&aw.x, &aw.y].into_iter().flatten() {
            if !boxes.has(&target.value) {
                errors.push(FigureError::UnknownAlignWith(decl.name.value.clone()));
            }
        }
    }
}

/// Every edge has an id of its own, ends on boxes that exist and names rows they have.
fn check_edges(edges: &[EdgeDecl], boxes: &Boxes<'_>, errors: &mut Vec<FigureError>) {
    let mut ids = BTreeSet::new();
    for (n, edge) in edges.iter().enumerate() {
        if let Some(id) = &edge.id
            && (boxes.has(&id.value) || !ids.insert(&id.value))
        {
            errors.push(FigureError::DuplicateEdgeId(n));
        }
        if !boxes.has(&edge.from.value) || !boxes.has(&edge.to.value) {
            errors.push(FigureError::UnknownEndpoint(n));
        }
        if names_a_missing_row(edge, boxes) {
            errors.push(FigureError::UnknownRow(n));
        }
    }
}

/// Whether an end of `edge` names a row that its box has in neither its table nor its slots.
fn names_a_missing_row(edge: &EdgeDecl, boxes: &Boxes<'_>) -> bool {
    [
        (&edge.from, &edge.from_end.row),
        (&edge.to, &edge.to_end.row),
    ]
    .into_iter()
    .filter_map(|(end, row)| Some((end, row.as_ref()?)))
    .any(|(end, row)| {
        boxes.named(&end.value).is_some_and(|decl| {
            let in_table = decl
                .inside
                .table
                .as_ref()
                .and_then(|t| t.row(&row.value))
                .is_some();
            let in_slots = decl
                .inside
                .slots
                .as_ref()
                .is_some_and(|s| s.has_slot(&row.value));
            !in_table && !in_slots
        })
    })
}
