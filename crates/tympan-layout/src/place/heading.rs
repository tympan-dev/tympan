//! The strip of a container that its heading has to itself, and what the heading takes of it.

use tympan_kernel::Rect;

use super::{MeasuredBox, SizedGrid};
use crate::block::{add, floor_whole, rect, sub, up_whole};

/// The full width of the heading's band inside the padding, at the top or bottom of `frame`.
pub(crate) fn heading_strip(b: &MeasuredBox<'_>, grid: &SizedGrid, frame: Rect) -> Rect {
    let below = b.heading_below();
    let left = add(i64::from(frame.x0), grid.inset.left);
    let right = sub(i64::from(frame.x1), grid.inset.right);
    let top = add(i64::from(frame.y0), grid.inset.top);
    let bottom = sub(i64::from(frame.y1), grid.inset.bottom);
    let head = up_whole(b.head().1);
    let from = if below { sub(bottom, head) } else { top };
    rect(left, from, right, add(from, head))
}

/// The part of its band a heading occupies.
pub(crate) fn occupied(b: &MeasuredBox<'_>, band: Rect) -> Rect {
    let (left, right) = (i64::from(band.x0), i64::from(band.x1));
    let width = b.head().0;
    let from = b.caption.flush.start(left, right, width);
    rect(
        floor_whole(from).max(left),
        i64::from(band.y0),
        up_whole(add(from, width)).min(right),
        i64::from(band.y1),
    )
}
