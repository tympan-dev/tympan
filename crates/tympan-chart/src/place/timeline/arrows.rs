//! The arrows of `after`. A few forms are tried first, in a set order: straight along a row,
//! else one bend into the later item's side, else straight into its top or bottom. An arrow
//! that none of them leaves clear is searched for ([`super::search`]) once every other has its
//! form, so that a plain plan looks plain and the same plan gives the same arrows.

use self::find::{find, looks, wanted};
use self::paint::paint;
use self::shape::HEAD;
use crate::place::geometry::up;
use crate::place::sheet::Sheet;
use crate::place::timeline::model::Looks;
use tympan_kernel::Edge;
use tympan_model::figure::Figure;
use tympan_model::geom::Rect;
use tympan_model::kit::Kit;
use tympan_model::timeline::Timeline;

mod find;
mod flaws;
mod forms;
mod ink;
mod obstacle;
mod paint;
mod shape;

pub(super) use self::flaws::hook;
pub(super) use self::ink::{head, meets, strip};
pub(super) use self::shape::{AIR, CROSSED, End, IN, Lost, Shape, Way};

/// Draws every arrow and returns the kernel's edges.
///
/// # Errors
///
/// G018 for each arrow that none of the places leaves clear.
pub(super) fn draw(
    sheet: &mut Sheet<'_>,
    figure: &Figure,
    timeline: &Timeline,
    kit: &Kit,
    (ends, plot, rules): (&[Option<End>], Rect, &[i32]),
    steps: &mut usize,
) -> Result<(Vec<Edge>, Looks), Vec<Lost>> {
    let width = kit.timeline.arrow;
    // Four fifths of a diagram's head, its width an even number of units so that the tip is
    // on the line's middle.
    let (length, across) = kit.edges.default.head.map_or(HEAD, |h| (h.length, h.width));
    let length = four_fifths(length);
    let across = four_fifths(across >> 1).saturating_mul(2);
    let shape = Shape {
        width,
        length,
        across,
        air: AIR,
        last: length.saturating_add(CROSSED),
        corner: kit.edges.default.corner,
        plot,
        rules,
    };
    let all = wanted(timeline, ends);
    let ways = find(sheet, &all, (figure, timeline), shape, steps)?;
    let looks = looks(sheet, &all, &ways, timeline, shape);
    let edges = paint(sheet, kit, &ways, ends, (width, length, across));
    Ok((edges, looks))
}

/// Four fifths of a length, to the next whole unit.
fn four_fifths(length: i32) -> i32 {
    up(length.saturating_mul(4).div_euclid(5))
}
