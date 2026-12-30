//! Whether a line's own label and those of its ends all find a place.

use tympan_kernel::{Item, Rect, Role};

use super::Wanted;
use super::choose::spot;
use crate::scene::Out;

/// Whether a self-loop's middle label and end labels all fit cleanly along its outer arc
/// (`outer_sides`), placing the middle label on the crown first. Nothing is added to `out`.
pub(crate) fn fits_outer_arc(
    out: &mut Out,
    containers: &dyn Fn(usize) -> bool,
    canvas: Rect,
    label: &Wanted<'_>,
    ends: &[Wanted<'_>],
    outer_sides: [bool; 4],
) -> bool {
    let before = out.items.len();
    for apart in [true, false] {
        let mut order: Vec<Wanted<'_>> = Vec::with_capacity(ends.len().saturating_add(1));
        order.push(Wanted {
            outer_sides: Some(outer_sides),
            ..*label
        });
        for end in ends {
            order.push(Wanted {
                outer_sides: Some(outer_sides),
                ..*end
            });
        }
        let all = order
            .iter()
            .all(|wanted| reserve(out, containers, canvas, wanted, apart));
        out.items.truncate(before);
        if all {
            return true;
        }
    }
    false
}

/// How a line's own label and those of its ends all find a place: the one side of the line
/// they all fit on, else any, and whether the ends must go in first. Nothing is added.
pub(crate) fn together(
    out: &mut Out,
    containers: &dyn Fn(usize) -> bool,
    canvas: Rect,
    label: &Wanted<'_>,
    ends: &[Wanted<'_>],
) -> (Option<bool>, bool) {
    let before = out.items.len();
    let ways = [
        (Some(true), false),
        (Some(false), false),
        (Some(true), true),
        (Some(false), true),
        (None, false),
        (None, true),
    ];
    // First a way that leaves no label of an end reading as another line's.
    for apart in [true, false] {
        for (side, ends_first) in ways {
            let mut order: Vec<&Wanted<'_>> = ends.iter().collect();
            order.insert(if ends_first { order.len() } else { 0 }, label);
            let all = order.into_iter().all(|wanted| {
                let wanted = Wanted { side, ..*wanted };
                reserve(out, containers, canvas, &wanted, apart)
            });
            out.items.truncate(before);
            if all {
                return (side, ends_first);
            }
        }
    }
    (None, false)
}

/// Keeps the room of a label in `out` for the next to keep clear of, if it has a clear place.
fn reserve(
    out: &mut Out,
    containers: &dyn Fn(usize) -> bool,
    canvas: Rect,
    wanted: &Wanted<'_>,
    apart: bool,
) -> bool {
    let Some(spot) = spot(out, containers, canvas, wanted, apart).filter(|s| s.clear) else {
        return false;
    };
    let slot = wanted.room(spot);
    out.items.push(Item {
        role: Role::Label,
        rect: slot,
        slot,
        parent: None,
        edge: wanted.edge,
    });
    true
}
