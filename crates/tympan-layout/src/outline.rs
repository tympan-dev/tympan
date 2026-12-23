//! What a box's shape asks of its lines ([vocabulary RFC, "Shapes"]): the model says where each
//! side of an outline can take a line, and here the routes keep to it.
//!
//! [vocabulary RFC, "Shapes"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-vocabulary.md#shapes

use tympan_kernel::Rect;
use tympan_model::figure::Side;
use tympan_model::id::Name;
use tympan_model::outline::{BoxShape, Edge, Span};

use crate::block::rect;
use crate::place::Measured;
use crate::ports::extent;

/// The shape of a box; a container is a rectangle.
pub(crate) fn shape_of(measured: &Measured<'_>, name: &Name) -> BoxShape {
    measured
        .boxes
        .get(name)
        .map_or(BoxShape::Rectangle, |b| b.style.shape)
}

fn span(shape: BoxShape, side: Side, frame: Rect) -> Span {
    let edge = match side {
        Side::N => Edge::Top,
        Side::E => Edge::Right,
        Side::S => Edge::Bottom,
        Side::W => Edge::Left,
    };
    shape.span(frame, edge)
}

/// What a side takes, which is the same whatever the box's size.
fn kind(measured: &Measured<'_>, name: &Name, side: Side) -> Span {
    let any = rect(0, 0, 1 << 20, 1 << 20);
    span(shape_of(measured, name), side, any)
}

/// Whether any line may end on that side.
pub(crate) fn open(measured: &Measured<'_>, name: &Name, side: Side) -> bool {
    !matches!(kind(measured, name, side), Span::Nothing)
}

/// Whether that side takes one line, at its middle.
pub(crate) fn single(measured: &Measured<'_>, name: &Name, side: Side) -> bool {
    matches!(kind(measured, name, side), Span::Point(_))
}

/// Whether the ends of a loop, which stand near a corner, may be on that side.
pub(crate) fn spread(measured: &Measured<'_>, name: &Name, side: Side) -> bool {
    matches!(kind(measured, name, side), Span::All(..))
}

/// The stretch of a side of a box at `frame` that lines may end on: the whole side of a
/// rectangle, and one place for a side that takes one line.
pub(crate) fn within(measured: &Measured<'_>, name: &Name, side: Side, frame: Rect) -> (i64, i64) {
    match span(shape_of(measured, name), side, frame) {
        Span::All(low, high) => (i64::from(low), i64::from(high)),
        Span::Point(point) => (i64::from(point), i64::from(point)),
        Span::Nothing => extent(frame, side),
    }
}
