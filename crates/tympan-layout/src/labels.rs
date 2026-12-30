//! Edge labels: the text of each, and the clear place beside its own line.
//!
//! A label sits `label_gap` off its line: above a level leg, or below when above is not clear;
//! right of an upright one, or left. It is never on a line, and every other edge's line is
//! farther from it than its own. The leg is the one the router made room on; the others follow,
//! longest first. A label with no clear place is put where it belongs all the same, and the
//! checker says what it runs into: it is never left out.
//!
//! A label of an end (`from_label`, `to_label`) is placed the same way but next to that end: as
//! near it as is clear, on the leg that ends there or, failing that, the one after. Of those
//! places, one whose words stand farther from every other line than from their own is taken
//! before one that reads as another's.

use tympan_kernel::{Item, Rect, Role};
use tympan_model::drawing::OpKind;
use tympan_model::id::ItemRef;
use tympan_model::kit::Rgb8;

use crate::block::{add, rect, to_i32, up_whole};
use crate::draw;
use crate::place::Sides;
use crate::scene::Out;

mod choose;
mod drawn;
mod spot;
mod text;
mod together;

use choose::spot;
use drawn::{Drawn, drawn};
use spot::within;
pub(crate) use text::Text;
pub(crate) use together::{fits_outer_arc, together};

/// What the pen of an edge asks of its labels.
#[derive(Clone, Copy)]
pub(crate) struct LabelPen {
    pub stroke: i64,
    pub gap: i64,
    pub margin: i64,
    pub head: i64,
    /// The length of the head at the start of the first leg.
    pub tail: i64,
}

/// What one label needs to be placed.
#[derive(Clone, Copy)]
pub(crate) struct Wanted<'a> {
    pub text: &'a Text,
    pub color: Rgb8,
    /// The kernel edge (None for certified curved/direct edges), and the figure's edge number.
    pub edge: Option<usize>,
    pub number: usize,
    /// The corners of the route, ends on the borders.
    pub points: &'a [(i64, i64)],
    /// The leg the router made room on, counted from 0.
    pub leg: usize,
    /// The stretch of that leg, along it, that the label is to be centred on.
    pub home: Option<(i64, i64)>,
    /// The leg the figure names, counted from 0.
    pub forced: Option<usize>,
    /// The end the label belongs next to: true for `to`; `None` for the edge's own label.
    pub end: Option<bool>,
    /// The line the label is of, and what it keeps from it.
    pub pen: LabelPen,
    /// The margin and padding round the figure, which a label keeps out of.
    pub border: Sides,
    /// The only side of the line to stand on, and then not in the padding: true for above a
    /// level leg and right of an upright one.
    pub side: Option<bool>,
    /// Per-leg outer side preference for a self-loop's outer arc (indexed by leg 0..4).
    pub outer_sides: Option<[bool; 4]>,
}

/// Appends the label and its glyphs. `containers` says which box items hold other boxes.
pub(crate) fn place(
    out: &mut Out,
    containers: &dyn Fn(usize) -> bool,
    canvas: &mut Rect,
    wanted: &Wanted<'_>,
) {
    let free = Wanted {
        side: None,
        outer_sides: None,
        ..*wanted
    };
    let constrained = wanted.side.is_some() || wanted.outer_sides.is_some();
    let pick = |apart| {
        spot(out, containers, *canvas, wanted, apart)
            .filter(|s| !constrained || s.clear)
            .or_else(|| spot(out, containers, *canvas, &free, apart))
    };
    let Some(spot) = pick(true).or_else(|| pick(false)) else {
        return;
    };
    let Drawn {
        slot,
        ink,
        lines: placed,
        whole,
    } = drawn(wanted, spot);
    // The baseline is rounded to a whole unit, so the slot reaches as high as the ink does.
    let slot = if spot.length == whole {
        rect(
            i64::from(slot.x0),
            i64::from(slot.y0.min(ink.y0.max(slot.y0.saturating_sub(1024)))),
            i64::from(slot.x1),
            i64::from(slot.y1),
        )
    } else {
        slot
    };
    if wanted.border == Sides::default() {
        widen(canvas, slot, wanted.pen.margin);
    } else {
        keep_border(canvas, slot, wanted.border);
    }
    let parent = holder(out, containers, slot, ink);
    let index = out.push(
        Item {
            role: Role::Label,
            rect: ink,
            slot,
            parent,
            edge: wanted.edge,
        },
        wanted.end.map_or(ItemRef::EdgeLabel(wanted.number), |to| {
            ItemRef::EndLabel(wanted.number, to)
        }),
    );
    for (line, x, y) in placed {
        if !line.is_blank() {
            out.ops.push(draw::glyphs(index, line, x, y, wanted.color));
        }
    }
}

/// Places an edge label directly at top-left `(x, y)` (used for certified curved/direct edges
/// where the label stands clear of the actual curve midpoint rather than an orthogonal leg).
pub(crate) fn place_at(out: &mut Out, text: &Text, x: i64, y: i64, number: usize, color: Rgb8) {
    let slot = rect(x, y, add(x, text.width), add(y, text.height()));
    let base_y = i64::from(tympan_model::text::whole(crate::block::to_i32(add(
        y, text.above,
    ))));
    let mut ink: Option<(i64, i64, i64, i64)> = None;
    let mut placed = Vec::with_capacity(text.lines.len());
    for (line, down, _) in &text.lines {
        let lx = add(x, text.overhang.0);
        let ly = add(base_y, *down);
        let run = line.unfitted;
        if run.x0 < run.x1 && run.y0 < run.y1 {
            let (x0, y0) = (add(lx, i64::from(run.x0)), add(ly, i64::from(run.y0)));
            let (x1, y1) = (add(lx, i64::from(run.x1)), add(ly, i64::from(run.y1)));
            ink = Some(ink.map_or((x0, y0, x1, y1), |(a, b, c, d)| {
                (a.min(x0), b.min(y0), c.max(x1), d.max(y1))
            }));
        }
        placed.push((line, lx, ly));
    }
    let ink_rect = ink.map_or(slot, |(x0, y0, x1, y1)| rect(x0, y0, x1, y1));
    let slot = rect(
        i64::from(slot.x0.min(ink_rect.x0)),
        i64::from(slot.y0.min(ink_rect.y0)),
        i64::from(slot.x1.max(ink_rect.x1)),
        i64::from(slot.y1.max(ink_rect.y1)),
    );
    let index = out.push(
        Item {
            role: Role::Label,
            rect: ink_rect,
            slot,
            parent: None,
            edge: None,
        },
        ItemRef::EdgeLabel(number),
    );
    for (line, lx, ly) in placed {
        if !line.is_blank() {
            out.ops.push(draw::glyphs(index, line, lx, ly, color));
        }
    }
}

/// Grows the canvas for a label past the padding on its right or lower side, so that the
/// padding stays whole.
fn keep_border(canvas: &mut Rect, slot: Rect, border: Sides) {
    let inner = within(*canvas, border);
    if slot.x1 > inner.x1 {
        canvas.x1 = rect(0, 0, up_whole(add(i64::from(slot.x1), border.right)), 0).x1;
    }
    if slot.y1 > inner.y1 {
        canvas.y1 = rect(0, 0, 0, up_whole(add(i64::from(slot.y1), border.bottom))).y1;
    }
}

/// Grows the canvas for a label the author moved, or one placed with no border to keep, its right or lower edge: room there as
/// much as the label keeps from the ends of a leg twice.
fn widen(canvas: &mut Rect, slot: Rect, margin: i64) {
    let edge = add(margin, margin);
    if slot.x1 > canvas.x1 {
        canvas.x1 = rect(0, 0, up_whole(add(i64::from(slot.x1), edge)), 0).x1;
    }
    if slot.y1 > canvas.y1 {
        canvas.y1 = rect(0, 0, 0, up_whole(add(i64::from(slot.y1), edge))).y1;
    }
}

/// The innermost container that holds the whole of a label.
fn holder(out: &Out, containers: &dyn Fn(usize) -> bool, slot: Rect, ink: Rect) -> Option<usize> {
    out.items
        .iter()
        .enumerate()
        .rev()
        .find(|(i, item)| {
            item.role == Role::Box
                && containers(*i)
                // Inside its border: a label on the border is not inside it.
                && tympan_kernel::geom::contains(item.slot, slot)
                && tympan_kernel::geom::contains(item.slot, ink)
        })
        .map(|(i, _)| i)
}

/// Moves a placed label by the author's offset. Every label is placed first, so that a nudge
/// moves no other.
pub(crate) fn nudge(
    out: &mut Out,
    containers: &dyn Fn(usize) -> bool,
    canvas: &mut Rect,
    (index, margin): (usize, i64),
    (dx, dy): (i64, i64),
) {
    let shift = |r: Rect| {
        rect(
            add(i64::from(r.x0), dx),
            add(i64::from(r.y0), dy),
            add(i64::from(r.x1), dx),
            add(i64::from(r.y1), dy),
        )
    };
    let Some(&old) = out.items.get(index) else {
        return;
    };
    let (slot, ink) = (shift(old.slot), shift(old.rect));
    let parent = holder(out, containers, slot, ink);
    widen(canvas, slot, margin);
    if let Some(item) = out.items.get_mut(index) {
        (item.slot, item.rect, item.parent) = (slot, ink, parent);
    }
    for op in out.ops.iter_mut().filter(|op| op.item == index) {
        if let OpKind::Glyphs { origin, .. } = &mut op.kind {
            origin.x = to_i32(add(i64::from(origin.x), dx));
            origin.y = to_i32(add(i64::from(origin.y), dy));
        }
    }
}
