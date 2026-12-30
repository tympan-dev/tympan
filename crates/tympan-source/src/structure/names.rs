//! The names one part of the file uses for a box that another declares.

use std::collections::{BTreeMap, BTreeSet};

use tympan_model::diag::Code;
use tympan_model::figure::{BoxDecl, FigureParts};
use tympan_model::id::Name;

use super::{Places, grid_name, or_boxes};
use crate::sink::{Sink, quote};

/// The boxes of the figure, for what names one.
#[derive(Clone, Copy)]
pub(super) struct Declared<'a> {
    pub(super) ids: &'a BTreeSet<Name>,
    /// Whether the boxes could not be read at all, so that no name is reported unknown.
    pub(super) no_boxes: bool,
}

impl Declared<'_> {
    /// Whether naming `name` is to be reported.
    pub(super) fn missing(&self, name: &Name) -> bool {
        !self.no_boxes && !self.ids.contains(name)
    }
}

/// Every grid is checked here, also one that the figure's never leads to.
pub(super) fn placed(sink: &mut Sink, places: &Places, declared: Declared<'_>) {
    for (name, at) in &places.of {
        if !declared.missing(name) {
            continue;
        }
        for (owner, span) in at {
            let path = grid_name(owner.as_ref());
            sink.error(Code::S009, Some(name.as_str()), Some(&path), *span, || {
                format!(
                    "{path} names {}, but there is no [box.{name}]{}",
                    quote(name.as_str()),
                    or_boxes(name, declared.ids)
                )
            });
        }
    }
}

/// What the boxes' `holds` and `align_with` name.
pub(super) fn referred(
    sink: &mut Sink,
    parts: &FigureParts,
    declared: &BTreeSet<Name>,
    allow_unarranged: bool,
) {
    let mut held_by: BTreeMap<Name, Name> = BTreeMap::new();
    for decl in &parts.boxes {
        if !decl.arranging.holds.is_empty() {
            if !allow_unarranged && decl.inside.container.is_none() {
                unarranged(sink, decl);
            }
            holds(sink, decl, declared, &mut held_by);
        }
        aligned(sink, decl, declared);
    }
}

fn unarranged(sink: &mut Sink, decl: &BoxDecl) {
    let span = decl.arranging.holds_span.unwrap_or(decl.name.span);
    let path = format!("{}.holds", decl.name.path);
    sink.error(
        Code::S035,
        Some(decl.name.value.as_str()),
        Some(&path),
        span,
        || {
            format!(
                "{} declares `holds` without `areas`; run `tympan arrange` to \
                 compute `areas`, or write `areas` directly.",
                decl.name.path
            )
        },
    );
}

/// Each child is another declared box that no earlier container holds.
fn holds(
    sink: &mut Sink,
    decl: &BoxDecl,
    declared: &BTreeSet<Name>,
    held_by: &mut BTreeMap<Name, Name>,
) {
    for child in &decl.arranging.holds {
        if child.value == decl.name.value {
            sink.error(
                Code::S013,
                Some(decl.name.value.as_str()),
                Some(&child.path),
                child.span,
                || {
                    format!(
                        "{} cannot hold itself ({}).",
                        decl.name.path,
                        quote(child.value.as_str())
                    )
                },
            );
        } else if !declared.contains(&child.value) {
            sink.error(
                Code::S012,
                Some(decl.name.value.as_str()),
                Some(&child.path),
                child.span,
                || {
                    format!(
                        "{} holds {}, which is not a box{}",
                        decl.name.path,
                        quote(child.value.as_str()),
                        or_boxes(&child.value, declared)
                    )
                },
            );
        } else if let Some(prev) = held_by.get(&child.value) {
            sink.error(
                Code::S011,
                Some(child.value.as_str()),
                Some(&child.path),
                child.span,
                || {
                    format!(
                        "{} is held by both {} and {}; a box may belong to one \
                         container only.",
                        quote(child.value.as_str()),
                        quote(prev.as_str()),
                        quote(decl.name.value.as_str())
                    )
                },
            );
        } else {
            held_by.insert(child.value.clone(), decl.name.value.clone());
        }
    }
}

fn aligned(sink: &mut Sink, decl: &BoxDecl, declared: &BTreeSet<Name>) {
    let Some(aw) = &decl.geometry.align_with else {
        return;
    };
    for target in [&aw.x, &aw.y].into_iter().flatten() {
        if !declared.contains(&target.value) {
            let name = &target.value;
            sink.error(
                Code::S012,
                Some(decl.name.value.as_str()),
                Some(&target.path),
                target.span,
                || {
                    format!(
                        "{} is {}, which is not a box{}",
                        target.path,
                        quote(name.as_str()),
                        or_boxes(name, declared)
                    )
                },
            );
        }
    }
}
