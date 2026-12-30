//! The symbol and captions of one box.

use tympan_kernel::geom::contains;
use tympan_kernel::{Item, Rect, Role};
use tympan_model::diag::{Code, Diagnostic, Units};
use tympan_model::id::ItemRef;
use tympan_model::kit::{ColorRole, Rgb8, Symbol};
use tympan_model::outline::BoxShape;

use super::panel::Drawn;
use super::{Out, Side, Spot, within_border};
use crate::block::{Caption, Flush, add, half, rect, sub, to_i32};
use crate::draw;
use crate::place::{Frame, Measured, MeasuredBox, Sides, needed};

/// What the contents of a box are painted with.
#[derive(Clone, Copy)]
pub(super) struct Ink {
    pub(super) color: ColorRole,
    pub(super) muted_text: bool,
    pub(super) note_color: Rgb8,
}

/// Where the symbol and caption of a box stand.
#[derive(Clone, Copy)]
struct Standing {
    /// The top, bottom, left and right of their room.
    top: i64,
    bottom: i64,
    left: i64,
    right: i64,
    centre_y: i64,
    group_left: i64,
    symbol_room: i64,
    room_top: i64,
    caption_top: i64,
}

pub(super) fn contents(
    measured: &Measured<'_>,
    (b, frame, index): Drawn<'_, '_>,
    ink: Ink,
    out: &mut Out,
) {
    let Some(room) = room(b, frame) else {
        return;
    };
    let standing = standing(b, room);
    if let Some(symbol) = b.symbol {
        draw_symbol(
            measured,
            (b, frame, index),
            symbol,
            standing,
            ink.color,
            out,
        );
    }
    words(measured, (b, frame, index), standing, ink, out);
}

/// The room for symbol and caption: a container's heading band, or a box's inside. Its middle
/// is kept apart, so that content too large for it overflows evenly. A container without a
/// heading has none.
fn room(b: &MeasuredBox<'_>, frame: &Frame) -> Option<(i64, i64, i64, i64)> {
    let outer = frame.rect;

    let (x0, y0) = (i64::from(outer.x0), i64::from(outer.y0));
    let (x1, y1) = (i64::from(outer.x1), i64::from(outer.y1));
    let (x0, y0, x1, y1) = match (&b.decl.inside.container, frame.band) {
        (Some(_), Some(band)) => (
            i64::from(band.x0),
            i64::from(band.y0),
            i64::from(band.x1),
            i64::from(band.y1),
        ),
        (Some(_), None) => return None,
        (None, _) => {
            let inset = Sides::new(b.style.padding, b.style.stroke);
            (
                add(x0, inset.left),
                add(y0, inset.top),
                sub(x1, inset.right),
                sub(y1, inset.bottom),
            )
        }
    };
    Some((x0, y0, x1, y1))
}

/// Lays out the group of symbol and caption in its room.
fn standing(b: &MeasuredBox<'_>, (x0, y0, x1, y1): (i64, i64, i64, i64)) -> Standing {
    let (centre_x, centre_y) = (half(add(x0, x1)), half(add(y0, y1)));
    let area = rect(x0, y0, x1, y1);
    let (left, top) = (i64::from(area.x0), i64::from(area.y0));
    let (right, bottom) = (i64::from(area.x1), i64::from(area.y1));
    let caption: &Caption = &b.caption;
    let words = b.style.shape == BoxShape::Text;
    let symbol_room = add(b.symbol_width, b.symbol_gap);
    let group = add(symbol_room, caption.width);
    // A box's content is centred on its own middle, which a fixed size may put outside the
    // clamped area.
    let group_left = match caption.flush {
        Flush::Left | Flush::Right if b.decl.inside.container.is_some() || words => {
            caption.flush.start(left, right, group)
        }
        Flush::Left | Flush::Right | Flush::Center => sub(centre_x, half(group)),
    };
    // A heading keeps to the outer side of its band, unless its symbol is the taller.
    let centred = b.decl.inside.container.is_none() || b.symbol_height > caption.height;
    // The room the caption reserves is centred as a whole; its text, by its capitals.
    let room_top = if centred {
        sub(centre_y, half(caption.height))
    } else if b.heading_below() {
        sub(bottom, caption.height)
    } else {
        top
    };
    let caption_top = if centred {
        caption.centred(centre_y)
    } else {
        caption.on_whole(room_top)
    };
    Standing {
        top,
        bottom,
        left,
        right,
        centre_y,
        group_left,
        symbol_room,
        room_top,
        caption_top,
    }
}

fn draw_symbol(
    measured: &Measured<'_>,
    (b, frame, index): Drawn<'_, '_>,
    symbol: &Symbol,
    standing: Standing,
    painted_color: ColorRole,
    out: &mut Out,
) {
    let outer = frame.rect;
    let Standing {
        centre_y,
        group_left,
        ..
    } = standing;
    let y = sub(centre_y, half(b.symbol_height));
    let painted = rect(
        group_left,
        y,
        add(group_left, b.symbol_width),
        add(y, b.symbol_height),
    );
    if !contains(outer, painted) {
        out.found.push(symbol_outside(measured, b, outer, painted));
    }
    let origin = (
        sub(group_left, i64::from(symbol.bounds.x0)),
        sub(y, i64::from(symbol.bounds.y0)),
    );
    let item = if b.decl.inside.container.is_some() {
        let room = symbol_ink(b, symbol, (outer, painted), standing);
        let item = Item {
            role: Role::Label,
            rect: room,
            slot: room,
            parent: Some(index),
            edge: None,
        };
        out.push(item, ItemRef::Box(b.decl.name.value.clone()))
    } else {
        index
    };
    out.ops.push(draw::symbol(
        item,
        symbol,
        (to_i32(origin.0), to_i32(origin.1)),
        painted_color,
        measured.kit,
    ));
}

/// The room of a container's symbol. The kit promises that the bounds hold the ink. A stroke
/// that ends on them may still be taken to reach half its width past, so the room is that much
/// larger, as far as the caption beside it, the border of the container and the top and bottom
/// of the heading band allow.
fn symbol_ink(
    b: &MeasuredBox<'_>,
    symbol: &Symbol,
    (outer, painted): (Rect, Rect),
    standing: Standing,
) -> Rect {
    let Standing {
        top,
        bottom,
        group_left,
        symbol_room,
        ..
    } = standing;
    let caption = &b.caption;
    let inside = within_border(outer, b.style.stroke);
    let stroke = symbol.shapes.iter().filter_map(|shape| shape.stroke);
    let widest = stroke.map(|s| i64::from(s.width)).max().unwrap_or(0);
    let by = half(add(widest, 1));
    let grown = |from: i32, to: i32, low: i64, high: i64| {
        (
            sub(i64::from(from), by).max(low.min(i64::from(from))),
            add(i64::from(to), by).min(high.max(i64::from(to))),
        )
    };
    let beside = if caption.is_empty() {
        i64::from(inside.x1)
    } else {
        add(group_left, symbol_room).min(i64::from(inside.x1))
    };
    let (x0, x1) = grown(painted.x0, painted.x1, i64::from(inside.x0), beside);
    let (y0, y1) = grown(painted.y0, painted.y1, top, bottom);
    rect(x0, y0, x1, y1)
}

/// The label and note, each in its part of the room.
fn words(
    measured: &Measured<'_>,
    (b, _, index): Drawn<'_, '_>,
    standing: Standing,
    ink: Ink,
    out: &mut Out,
) {
    let Standing {
        top,
        bottom,
        left,
        right,
        group_left,
        symbol_room,
        room_top,
        caption_top,
        ..
    } = standing;
    let caption: &Caption = &b.caption;
    let words = b.style.shape == BoxShape::Text;
    let text_left = add(group_left, symbol_room);
    let anchor = add(text_left, caption.left);
    // A heading set flush left, with no symbol before it, starts with its ink on the edge;
    // so do words without a box, and set flush right they end with it there.
    let flush_left = (b.decl.inside.container.is_some() || words) && caption.flush == Flush::Left;
    let edge = if flush_left && b.symbol.is_none() {
        Some(Side::Left(text_left))
    } else if words && caption.flush == Flush::Right {
        Some(Side::Right(right))
    } else {
        None
    };
    let spot = |down: i64| Spot {
        anchor,
        top: add(caption_top, down),
        room: add(room_top, down),
        edge,
    };
    // A box's text has the whole of its inside. A heading takes no more than it needs, so
    // that routes may pass beside it.
    let (slot_left, slot_right) = if b.decl.inside.container.is_some() {
        (
            text_left.clamp(left, right),
            add(text_left, caption.width).clamp(left, right),
        )
    } else if b.symbol.is_some() {
        (text_left.clamp(left, right), right)
    } else {
        (left, right)
    };
    let split = add(room_top, caption.split).clamp(top, bottom);
    let name = &b.decl.name.value;
    let (color, quiet) = colors(measured, b, ink);
    if let Some(block) = &caption.label {
        let end = if caption.note.is_some() {
            split
        } else {
            bottom
        };
        out.text(
            block,
            spot(caption.label_top),
            rect(slot_left, top, slot_right, end),
            Some(index),
            ItemRef::BoxLabel(name.clone()),
            color,
        );
    }
    if let Some(block) = &caption.note {
        let start = if caption.label.is_some() { split } else { top };
        out.text(
            block,
            spot(caption.note_top),
            rect(slot_left, start, slot_right, bottom),
            Some(index),
            ItemRef::BoxNote(name.clone()),
            quiet,
        );
    }
}

/// The colour of a box's label, and of its note.
fn colors(measured: &Measured<'_>, b: &MeasuredBox<'_>, ink: Ink) -> (Rgb8, Rgb8) {
    let words = b.style.shape == BoxShape::Text;
    let Ink {
        color: painted_color,
        muted_text,
        note_color,
    } = ink;
    let color = if muted_text || (b.decl.inside.container.is_some() && !b.coloured) {
        measured.kit.palette.muted
    } else if words && !b.coloured {
        // The quieter role is as quiet as a note.
        let role = b.decl.look.text.as_ref().map(|text| text.value.as_str());
        if role == Some("note") {
            measured.kit.palette.muted
        } else {
            measured.kit.palette.ink
        }
    } else {
        painted_color.text
    };
    let quiet = if words && b.coloured {
        b.color.text
    } else {
        note_color
    };
    (color, quiet)
}

/// A symbol too large for a box that was fixed too small for it: layout says so, naming the
/// symbol, since a leaf's has no item of its own for the checker to see.
fn symbol_outside(
    measured: &Measured<'_>,
    b: &MeasuredBox<'_>,
    outer: Rect,
    painted: Rect,
) -> Diagnostic {
    let over = |from: i32, to: i32, low: i32, high: i32| {
        sub(i64::from(from), i64::from(low))
            .max(sub(i64::from(high), i64::from(to)))
            .max(0)
    };
    let dx = over(outer.x0, outer.x1, painted.x0, painted.x1);
    let dy = over(outer.y0, outer.y1, painted.y0, painted.y1);
    let name = &b.decl.name.value;
    let mut diagnostic = Diagnostic::new(
        Code::G002,
        format!(
            "The symbol of '{name}' sticks out of its box by {} by {} units.",
            needed(dx),
            needed(dy)
        ),
    );
    if let Some(symbol) = &b.decl.look.symbol {
        let item = ItemRef::Box(name.clone());
        diagnostic.subjects.push(
            measured
                .figure
                .subject(Some(&item), &symbol.path, symbol.span),
        );
    }
    diagnostic.measurements.set("overflow_x", Units(to_i32(dx)));
    diagnostic.measurements.set("overflow_y", Units(to_i32(dy)));
    diagnostic
}
