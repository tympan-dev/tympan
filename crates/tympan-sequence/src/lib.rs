//! A sequence diagram to a placed figure: the distances between lifelines, the rows of the
//! steps and what is painted ([sequence RFC]).
//!
//! Nothing is searched. Every distance follows from the measure of the words, so the scene
//! holds what the author stated and the checker judges it as any other: the participants' boxes
//! and every word are items, and every lifeline and arrow is a stroke.
//!
//! This version draws participants, messages, replies and messages to oneself. [`undrawn`]
//! names the first step it cannot draw, and a sequence with one is not placed.
//!
//! [sequence RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-sequence.md#what-it-looks-like

mod measure;
mod paint;
mod space;
mod stroke;

use tympan_model::diag::{Code, Diagnostic, Subject};
use tympan_model::figure::Figure;
use tympan_model::kit::Kit;
use tympan_model::placed::Placed;
use tympan_model::sequence::{Sequence, StepKind};
use tympan_model::text::Measure;

pub use stroke::{stroke_finding, strokes};

/// The first step this version does not draw: one that is not a message, or one that an
/// activation bar starts at.
#[must_use]
pub fn undrawn(sequence: &Sequence) -> Option<usize> {
    let group = sequence.steps.iter().position(|step| match step.kind {
        StepKind::Message(_) => false,
        StepKind::Open { .. }
        | StepKind::Else { .. }
        | StepKind::End
        | StepKind::Note { .. }
        | StepKind::Gap { .. } => true,
    });
    let bar = sequence.bars.iter().map(|bar| bar.from).min();
    group.into_iter().chain(bar).min()
}

/// Places a sequence of which [`undrawn`] finds nothing.
///
/// # Errors
///
/// What keeps it from being placed: a name the kit lacks, words that cannot be set, or a canvas
/// past the largest.
pub fn place(
    figure: &Figure,
    sequence: &Sequence,
    kit: &Kit,
    measure: &dyn Measure,
) -> Result<Placed, Vec<Diagnostic>> {
    let measured = measure::measure(figure, sequence, kit, measure)?;
    let spaced = space::space(&measured, sequence, kit);
    paint::paint(figure, sequence, kit, measured, &spaced)
}

/// A fault of this stage, not of the figure.
fn internal(figure: &Figure, message: String) -> Vec<Diagnostic> {
    let mut diagnostic = Diagnostic::new(Code::I001, message);
    diagnostic.subjects.push(Subject {
        id: None,
        path: None,
        file: figure.file.clone(),
        location: None,
    });
    vec![diagnostic]
}

fn add(a: i32, b: i32) -> i32 {
    a.saturating_add(b)
}

fn sub(a: i32, b: i32) -> i32 {
    a.saturating_sub(b)
}

fn half(a: i32) -> i32 {
    a >> 1
}

/// A sub-unit length up to whole units, an even number of them: half of it is whole too.
fn even_up(a: i32) -> i32 {
    add(a, 2047).div_euclid(2048).saturating_mul(2048)
}

/// To the nearest whole unit.
fn near(a: i32) -> i32 {
    add(a, 512).div_euclid(1024).saturating_mul(1024)
}
