//! The drawing entries, with kit roles resolved to colours.

use tympan_kernel::Rect;
use tympan_model::border::Broken;
use tympan_model::contrast::solid_ink;
use tympan_model::drawing::{Op, OpKind};
use tympan_model::figure::{BoxDecl, BoxRole, Side, Surface};
use tympan_model::geom::Point;
use tympan_model::kit::{BoxStyle, ColorRole, Kit, Rgb8, Stroke, Symbol};
use tympan_model::pack::ShapeTemplate;
use tympan_model::shape_pack;
use tympan_model::text::Line;

use crate::block::to_i32;

/// Linear integer channel blend: `percent` of `to`, rest `from`.
pub(crate) fn mix_rgb(from: Rgb8, to: Rgb8, percent: u8) -> Rgb8 {
    let p = u32::from(percent.min(100));
    let keep = 100_u32.saturating_sub(p);
    let ch = |a: u8, b: u8| {
        let sum = u32::from(a)
            .saturating_mul(keep)
            .saturating_add(u32::from(b).saturating_mul(p));
        u8::try_from(sum.saturating_add(50).div_euclid(100)).unwrap_or(u8::MAX)
    };
    Rgb8 {
        r: ch(from.r, to.r),
        g: ch(from.g, to.g),
        b: ch(from.b, to.b),
    }
}

/// Resolves the painted [`ColorRole`] and whether the label should use `kit.muted` for a box,
/// applying container depth stepping (`panel_depths[depth.min(2)]`), orthogonal `surface`
/// (`#426`), and optional `role`.
pub(crate) fn box_paint(
    kit: &Kit,
    decl: &BoxDecl,
    base: ColorRole,
    depth: Option<usize>,
) -> (ColorRole, bool) {
    let mut color = match depth {
        Some(0) => kit.panel_depths[0],
        Some(1) => kit.panel_depths[1],
        Some(_) => kit.panel_depths[2],
        None => base,
    };
    let mut muted_text = false;
    if let Some(surface) = decl.surface.as_ref().map(|s| s.value) {
        match surface {
            Surface::Card => {}
            Surface::Tint => {
                color.fill = mix_rgb(color.fill, color.line, 14);
            }
            Surface::Solid => {
                color.fill = color.solid;
                color.border = color.line;
                color.text = solid_ink(kit.paper, kit.ink, color.solid);
            }
            Surface::Wash => {
                color.fill = mix_rgb(kit.paper, color.fill, 50);
                color.border = mix_rgb(kit.paper, color.border, 68);
            }
            Surface::None => {
                color.fill = kit.paper;
            }
        }
    }
    let Some(role) = decl.role.as_ref().map(|r| r.value) else {
        return (color, muted_text);
    };
    let rs = match role {
        BoxRole::Primary => kit.role_styles.primary,
        BoxRole::Quiet => kit.role_styles.quiet,
    };
    if rs.solid
        || decl
            .surface
            .as_ref()
            .is_some_and(|s| s.value == Surface::Solid)
    {
        color.fill = color.solid;
        color.border = color.line;
        color.text = solid_ink(kit.paper, kit.ink, color.solid);
    } else {
        if rs.fill_shift > 0 {
            color.fill = mix_rgb(color.fill, color.line, rs.fill_shift.unsigned_abs());
        } else if rs.fill_shift < 0 {
            color.fill = mix_rgb(color.fill, kit.paper, rs.fill_shift.unsigned_abs());
        }
        color.border = if rs.border_strength >= 100 {
            color.line
        } else {
            mix_rgb(kit.paper, color.line, rs.border_strength)
        };
    }
    muted_text |= rs.muted_text;
    (color, muted_text)
}

/// Applies an orthogonal [`Surface`] directly to a [`ColorRole`] (used for zones & legend swatches).
pub(crate) fn apply_surface(
    kit: &Kit,
    mut color: ColorRole,
    surface: Surface,
) -> (ColorRole, bool) {
    match surface {
        Surface::Card => (color, true),
        Surface::Tint => {
            color.fill = mix_rgb(color.fill, color.line, 14);
            (color, true)
        }
        Surface::Solid => {
            color.fill = color.solid;
            color.border = color.line;
            color.text = solid_ink(kit.paper, kit.ink, color.solid);
            (color, true)
        }
        Surface::Wash => {
            color.fill = mix_rgb(kit.paper, color.fill, 50);
            color.border = mix_rgb(kit.paper, color.border, 68);
            (color, true)
        }
        Surface::None => (color, false),
    }
}

/// Directional 4-unit accent bar painted inside one side of a box (`#426`).
pub(crate) fn accent_bar(item: usize, outer: Rect, border: i32, side: Side, color: Rgb8) -> Op {
    let b = border.max(0);
    let thick = 4 * 1024;
    let bar = match side {
        Side::W => Rect {
            x0: outer.x0.saturating_add(b),
            y0: outer.y0.saturating_add(b),
            x1: outer
                .x0
                .saturating_add(b)
                .saturating_add(thick)
                .min(outer.x1.saturating_sub(b)),
            y1: outer.y1.saturating_sub(b),
        },
        Side::E => Rect {
            x0: outer
                .x1
                .saturating_sub(b)
                .saturating_sub(thick)
                .max(outer.x0.saturating_add(b)),
            y0: outer.y0.saturating_add(b),
            x1: outer.x1.saturating_sub(b),
            y1: outer.y1.saturating_sub(b),
        },
        Side::N => Rect {
            x0: outer.x0.saturating_add(b),
            y0: outer.y0.saturating_add(b),
            x1: outer.x1.saturating_sub(b),
            y1: outer
                .y0
                .saturating_add(b)
                .saturating_add(thick)
                .min(outer.y1.saturating_sub(b)),
        },
        Side::S => Rect {
            x0: outer.x0.saturating_add(b),
            y0: outer
                .y1
                .saturating_sub(b)
                .saturating_sub(thick)
                .max(outer.y0.saturating_add(b)),
            x1: outer.x1.saturating_sub(b),
            y1: outer.y1.saturating_sub(b),
        },
    };
    Op {
        item,
        parts: false,
        kind: OpKind::Rect {
            rect: bar,
            radius: 0,
            fill: Some(color),
            stroke: None,
            dash: None,
            gaps: Vec::new(),
        },
    }
}

/// Paints a compiled declarative [`ShapeTemplate`] from an imported pack (`#427`, `#233`).
/// Uses local coordinates `[0..w] x [0..h]` anchored at `origin = (rect.x0, rect.y0)` so
/// translation (`scene::moved`) and pixel snapping (`snapdraw`) keep the outline locked to `rect`.
pub(crate) fn custom_shape(
    item: usize,
    rect: Rect,
    template: &ShapeTemplate,
    style: &BoxStyle,
    color: ColorRole,
    filled: bool,
) -> Option<Op> {
    let w = rect.x1.saturating_sub(rect.x0);
    let h = rect.y1.saturating_sub(rect.y0);
    // Inset path coordinates by half the stroke width (rounded up) so round-joined strokes stay
    // strictly inside `rect`, upholding Hard Rule 2 (outward rounding).
    let half_stroke = if style.stroke > 0 {
        style.stroke.saturating_add(1) / 2
    } else {
        0
    };
    let ix = half_stroke.min(w / 2);
    let iy = half_stroke.min(h / 2);
    let local = Rect {
        x0: ix,
        y0: iy,
        x1: w.saturating_sub(ix).max(ix),
        y1: h.saturating_sub(iy).max(iy),
    };
    let compiled = shape_pack::compile(template, local)?;
    let fill = filled.then_some(color.fill);
    let stroke = (style.stroke > 0).then_some(Stroke {
        color: color.border,
        width: style.stroke,
    });
    Some(Op {
        item,
        parts: false,
        kind: OpKind::Symbol {
            origin: Point {
                x: rect.x0,
                y: rect.y0,
            },
            shapes: compiled.to_shapes(fill, stroke),
        },
    })
}

pub(crate) fn frame(item: usize, rect: Rect, style: &BoxStyle, color: ColorRole) -> Op {
    Op {
        item,
        parts: false,
        kind: OpKind::Rect {
            rect,
            radius: style.radius.max(0),
            fill: Some(color.fill),
            stroke: (style.stroke > 0).then_some(Stroke {
                color: color.border,
                width: style.stroke,
            }),
            dash: Broken::of(style.dash),
            gaps: Vec::new(),
        },
    }
}

pub(crate) fn glyphs(item: usize, line: &Line, x: i64, baseline: i64, color: Rgb8) -> Op {
    Op {
        item,
        parts: false,
        kind: OpKind::Glyphs {
            line: line.clone(),
            origin: Point {
                x: to_i32(x),
                y: to_i32(baseline),
            },
            color,
        },
    }
}

/// A symbol in the colours of the box it is on.
pub(crate) fn symbol(
    item: usize,
    symbol: &Symbol,
    origin: (i32, i32),
    color: ColorRole,
    kit: &Kit,
) -> Op {
    let shapes = symbol.painted(color, kit.paper, kit.ink);
    Op {
        item,
        parts: false,
        kind: OpKind::Symbol {
            origin: Point {
                x: origin.0,
                y: origin.1,
            },
            shapes,
        },
    }
}
