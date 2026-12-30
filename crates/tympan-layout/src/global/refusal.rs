//! Naming the boxes of a system of hard constraints that cannot be met.

use std::collections::BTreeMap;

use tympan_model::diag::{Code, Diagnostic, Subject};
use tympan_model::id::{ItemRef, Name};
use tympan_model::span::Span;

use crate::place::Measured;
use crate::solve::SolveError;

/// Metadata attached to a hard constraint so [`SolveError::Infeasible`] names the conflicting
/// boxes and points at every `align_with` in the cycle.
#[derive(Clone)]
pub(super) struct HardNote<'a> {
    pub(super) box_a: &'a Name,
    pub(super) box_b: Option<&'a Name>,
    pub(super) align_with: Option<(&'a Name, String, Span)>,
}

pub(super) fn note_box<'a>(name: &'a Name) -> HardNote<'a> {
    HardNote {
        box_a: name,
        box_b: None,
        align_with: None,
    }
}

/// The boxes of a contradiction cycle, quoted, and every `align_with` in it.
fn blamed(
    measured: &Measured<'_>,
    cycle: &[usize],
    notes: &BTreeMap<usize, HardNote<'_>>,
) -> (Vec<String>, Vec<Subject>) {
    let mut chain: Vec<String> = Vec::new();
    let mut subjects = Vec::new();
    for c_idx in cycle {
        let Some(note) = notes.get(c_idx) else {
            continue;
        };
        for name in std::iter::once(note.box_a).chain(note.box_b) {
            let s = format!("'{}'", name.as_str());
            if !chain.contains(&s) {
                chain.push(s);
            }
        }
        if let Some((owner, path, span)) = &note.align_with {
            let item = ItemRef::Box((*owner).clone());
            subjects.push(measured.figure.subject(Some(&item), path, *span));
        }
    }
    if subjects.is_empty() {
        subjects.extend(first_box(measured, cycle, notes));
    }
    (chain, subjects)
}

/// Where the first box of the cycle is named, for a cycle with no `align_with`.
fn first_box(
    measured: &Measured<'_>,
    cycle: &[usize],
    notes: &BTreeMap<usize, HardNote<'_>>,
) -> Option<Subject> {
    cycle.iter().find_map(|c_idx| {
        let note = notes.get(c_idx)?;
        let decl = measured.figure.box_named(note.box_a)?;
        let item = ItemRef::Box(decl.name.value.clone());
        Some(
            measured
                .figure
                .subject(Some(&item), &decl.name.path, decl.name.span),
        )
    })
}

/// Translates [`SolveError`] into a clear diagnostic naming the conflicting chain of boxes.
pub(super) fn solve_error_diagnostic(
    measured: &Measured<'_>,
    err: SolveError,
    notes: &BTreeMap<usize, HardNote<'_>>,
    across: bool,
) -> Vec<Diagnostic> {
    let axis_word = if across { "x" } else { "y" };
    match err {
        SolveError::Infeasible(cycle) => {
            let (chain, subjects) = blamed(measured, &cycle, notes);
            let boxes_text = if chain.is_empty() {
                "the boxes".to_owned()
            } else {
                chain.join(", ")
            };
            let mut diagnostic = Diagnostic::new(
                Code::G010,
                format!(
                    "Cannot satisfy alignment on the {axis_word} axis for {boxes_text}: the \
                     `align_with` relations contradict the grid order or fixed track sizes."
                ),
            );
            diagnostic.subjects = subjects;
            vec![diagnostic]
        }
        SolveError::InvalidVar(_)
        | SolveError::UnalignedConstraint { .. }
        | SolveError::InvalidQuantum(_) => vec![crate::of_file(
            measured.figure,
            Code::I001,
            format!("Global placement solver failed on the {axis_word} axis: {err:?}."),
        )],
    }
}
