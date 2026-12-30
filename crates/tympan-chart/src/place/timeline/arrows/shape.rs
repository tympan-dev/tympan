//! What an arrow is made of: its measures, the items it ties and the way it found.

use crate::place::geometry::U;
use tympan_model::contrast::APCA_NON_TEXT;
use tympan_model::diag::Diagnostic;
use tympan_model::geom::{Point, Rect};

/// The paper an arrow keeps from a bar or words it passes.
pub(in crate::place) const AIR: i32 = 3 * U;
/// How far in from an end of a bar an arrow leaves it, or comes into it.
pub(in crate::place) const IN: i32 = 8 * U;
/// How far from a corner a way that was searched for crosses another arrow.
pub(in crate::place) const CROSSED: i32 = 4 * U;
/// How far off a bar an arrow runs along, where it cannot go straight down.
pub(in crate::place) const OFF: i32 = 5 * U;
/// The radius a bar's corner takes off each end of its side.
pub(in crate::place) const CORNER: i32 = 4 * U;
/// The line left before the head of an arrow that has turned.
pub(in crate::place) const LAST: i32 = 6 * U;
/// How many orders the arrows are placed in before a plan is refused.
pub(in crate::place) const ROUNDS: u32 = 4;
/// The paper between an arrow's corners or head and what they pass: a unit, as the check asks,
/// and one more for what snapping to pixels moves.
pub(in crate::place) const CLOSE: i32 = 2 * U;
/// What a head keeps from the rest of its own line, and one sub-unit more. A picture at its own
/// size or larger moves a side of a head by at most a pixel (its place and its width are each
/// rounded by half), and a side of a leg or of a bend by at most another, a pixel being at most
/// a unit there: more than two units apart stays apart. Along the last leg the head and the
/// last corner are rounded together and need less.
pub(in crate::place) const OWN: i32 = 2 * U + 1;
/// What a line needs against the paper, in tenths of APCA `|L^c|`.
pub(in crate::place) const LINE_CONTRAST: u32 = APCA_NON_TEXT;
/// The most corners an arrow turns and is still followed at a glance.
pub(in crate::place) const MANY: usize = 4;
/// The head of an edge that states none.
pub(in crate::place) const HEAD: (i32, i32) = (6 * U, 6 * U);

/// An item as an arrow sees it.
#[derive(Clone, Copy)]
pub(in crate::place) struct End {
    /// Its bar or diamond among the scene's items.
    pub index: usize,
    pub rect: Rect,
    /// A diamond, which a line meets at its tips only.
    pub point: bool,
}

/// An arrow that has found its way.
pub(in crate::place) struct Way {
    /// Which of the plan's arrows it is.
    pub(super) n: usize,
    pub from: usize,
    pub to: usize,
    pub points: Vec<Point>,
}

/// The measures of an arrow's line and head.
#[derive(Clone, Copy)]
pub(in crate::place) struct Shape<'a> {
    pub width: i32,
    pub length: i32,
    pub across: i32,
    /// The paper it keeps from what it passes.
    pub air: i32,
    /// The least last leg of one that has turned.
    pub last: i32,
    /// The usual radius of a corner.
    pub corner: i32,
    /// Where an arrow may run: from the axis's beginning to the chart's edge, between the
    /// first lane and the axis.
    pub plot: Rect,
    /// Where the rules across the plot are: a line may cross one and not run along it.
    pub rules: &'a [i32],
}

/// An arrow with no way, and why.
pub(in crate::place) struct Lost {
    pub from: usize,
    pub to: usize,
    pub why: Diagnostic,
}
