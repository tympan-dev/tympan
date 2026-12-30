//! A box's frame and what is painted on it: heading chrome, accent, contents and footer.

use tympan_kernel::Rect;
use tympan_model::figure::{Figure, Surface};
use tympan_model::id::{ItemRef, Name};
use tympan_model::kit::{ColorRole, Rgb8};
use tympan_model::outline::BoxShape;

use super::contents::{Ink, contents};
use super::{Out, Side, Spot, within_border};
use crate::block::{Block, Caption, add, half, rect, sub, up_whole};
use crate::draw;
use crate::place::{Frame, Measured, MeasuredBox, Sides};

/// One box as it is drawn: what it measured, where it is and its item.
pub(super) type Drawn<'m, 'a> = (&'m MeasuredBox<'a>, &'m Frame, usize);

/// Nesting depth of a box: `0` at the top level, `1` inside one container, etc.
fn container_depth(figure: &Figure, name: &Name) -> usize {
    let mut depth = 0_usize;
    let mut at = figure.parent_of(name);
    while let Some(parent) = at {
        depth = depth.saturating_add(1);
        at = figure.parent_of(parent);
    }
    depth
}

/// Draws a box on `ground`, and says what colour it then offers what it holds.
pub(super) fn draw(
    measured: &Measured<'_>,
    drawn: Drawn<'_, '_>,
    ground: Rgb8,
    out: &mut Out,
) -> Rgb8 {
    let (b, frame, index) = drawn;
    let name = &b.decl.name.value;
    let depth = (b.decl.inside.container.is_some()
        && b.decl.look.color.is_none()
        && b.decl.look.style.is_none())
    .then(|| container_depth(measured.figure, name));
    let is_panel = depth.is_some()
        || b.decl
            .look
            .color
            .as_ref()
            .is_some_and(|c| c.value.as_str() == "panel");
    let paint = draw::box_paint(measured.kit, b.decl, b.color, depth, ground, is_panel);
    let painted_color = paint.color;
    let muted_text = paint.muted_text;
    let filled = !b
        .decl
        .look
        .surface
        .as_ref()
        .is_some_and(|s| s.value == Surface::None);
    let effective_fill = if filled { painted_color.fill } else { ground };
    if let Some(slots) = &b.slots {
        slots.draw(measured.kit, b, frame.rect, index, painted_color, out);
        return effective_fill;
    }
    // Words alone and borderless layout subgrids (`surface = "none"`) paint no frame.
    let paint_box = b.style.shape != BoxShape::Text && !b.decl.is_borderless_group();
    if paint_box {
        chrome(measured, drawn, painted_color, filled, out);
    }
    let ink = Ink {
        color: painted_color,
        muted_text,
        note_color: paint.note_color,
    };
    contents(measured, drawn, ink, out);
    if let Some(foot) = &b.footer
        && let Some(block) = &foot.label
    {
        footer((b, frame, index), (foot, block), paint.note_color, out);
    }
    effective_fill
}

/// The frame, the heading chrome and the accent bar.
fn chrome(
    measured: &Measured<'_>,
    drawn: Drawn<'_, '_>,
    painted_color: ColorRole,
    filled: bool,
    out: &mut Out,
) {
    let (b, frame, index) = drawn;
    let accent_rect = frames(measured, drawn, painted_color, filled, out);
    // Container heading chrome (`Banner` full-width header strip or `Badge` pill).
    if b.decl.inside.container.is_some()
        && let Some(band) = frame.band
        && let Some(mode) = b.decl.inside.heading_mode.as_ref().map(|m| m.value)
    {
        crate::chrome::container_heading_chrome(
            index,
            accent_rect,
            b.style.radius,
            b.style.stroke,
            band,
            frame.heading,
            mode,
            measured.kit.palette.paper,
            painted_color,
            &mut out.ops,
        );
    }
    if b.decl.look.custom_shape.is_none()
        && b.style.shape == BoxShape::Rectangle
        && let Some(side) = b.decl.look.accent.as_ref().map(|a| a.value)
    {
        out.ops.push(draw::accent_bar(
            index,
            accent_rect,
            b.style.stroke,
            b.style.radius,
            side,
            painted_color.line,
        ));
    }
}

/// Paints the outline, or the outlines of a stack, and says which rectangle is the front one.
fn frames(
    measured: &Measured<'_>,
    (b, frame, index): Drawn<'_, '_>,
    painted_color: ColorRole,
    filled: bool,
    out: &mut Out,
) -> Rect {
    if let Some(sh_name) = &b.decl.look.custom_shape
        && let Some(tmpl) = measured.figure.imports.shapes.get(&sh_name.value)
        && let Some(op) =
            draw::custom_shape(index, frame.rect, tmpl, &b.style, painted_color, filled)
    {
        out.ops.push(op);
    } else if let Some(copies) = b.decl.look.copies.as_ref().map(|c| c.value)
        && copies >= 2
    {
        return stack((b, frame, index), copies, painted_color, out);
    } else {
        out.ops
            .push(draw::frame(index, frame.rect, &b.style, painted_color));
    }
    frame.rect
}

/// A multi-copy stepped stack: the echoes, back to front, and the primary frame over them.
fn stack(
    (b, frame, index): Drawn<'_, '_>,
    copies: u8,
    painted_color: ColorRole,
    out: &mut Out,
) -> Rect {
    let u = 1024_i32;
    let step = 4 * u;
    let layers = i32::from(copies.saturating_sub(1));
    let main_w = frame
        .rect
        .x1
        .saturating_sub(frame.rect.x0)
        .saturating_sub(layers.saturating_mul(step))
        .max(8 * u);
    let main_h = frame
        .rect
        .y1
        .saturating_sub(frame.rect.y0)
        .saturating_sub(layers.saturating_mul(step))
        .max(8 * u);
    let echo_color = painted_color;
    for layer in (1..=layers).rev() {
        let off = layer.saturating_mul(step);
        let r = Rect {
            x0: frame.rect.x0.saturating_add(off),
            y0: frame.rect.y0.saturating_add(off),
            x1: frame
                .rect
                .x0
                .saturating_add(off)
                .saturating_add(main_w)
                .min(frame.rect.x1),
            y1: frame
                .rect
                .y0
                .saturating_add(off)
                .saturating_add(main_h)
                .min(frame.rect.y1),
        };
        out.ops.push(draw::frame(index, r, &b.style, echo_color));
    }
    let primary = Rect {
        x0: frame.rect.x0,
        y0: frame.rect.y0,
        x1: frame.rect.x0.saturating_add(main_w).min(frame.rect.x1),
        y1: frame.rect.y0.saturating_add(main_h).min(frame.rect.y1),
    };
    out.ops
        .push(draw::frame(index, primary, &b.style, painted_color));
    primary
}

/// Quiet footer inside bottom of container or leaf box (#426).
fn footer(
    (b, frame, index): Drawn<'_, '_>,
    (foot, block): (&Caption, &Block),
    note_color: Rgb8,
    out: &mut Out,
) {
    let name = &b.decl.name.value;
    let inner = within_border(frame.rect, b.style.stroke);
    let inset = Sides::new(b.style.padding, b.style.stroke);
    let fx0 = add(i64::from(frame.rect.x0), inset.left).max(i64::from(inner.x0));
    let fx1 = sub(i64::from(frame.rect.x1), inset.right).min(i64::from(inner.x1));
    let fy1 = sub(i64::from(frame.rect.y1), inset.bottom.min(10 * 1024)).min(i64::from(inner.y1));
    let fy0 = sub(fy1, up_whole(foot.height)).max(i64::from(inner.y0));
    let fslot = rect(fx0, fy0, fx1, fy1);
    let anchor = if b.decl.inside.container.is_some() {
        add(fx0, foot.left)
    } else {
        add(half(add(fx0, fx1)), sub(foot.left, half(foot.width)))
    };
    let edge = if b.decl.inside.container.is_some() {
        Some(Side::Left(fx0))
    } else {
        None
    };
    let spot = Spot {
        anchor,
        top: add(foot.on_whole(fy0), foot.label_top),
        room: add(fy0, foot.label_top),
        edge,
    };
    out.text(
        block,
        spot,
        fslot,
        Some(index),
        ItemRef::BoxNote(name.clone()),
        note_color,
    );
}
