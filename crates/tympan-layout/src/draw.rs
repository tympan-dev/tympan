//! The drawing entries, with kit roles resolved to colours.

use tympan_kernel::Rect;
use tympan_model::border::Broken;
use tympan_model::contrast::apca_lc;
use tympan_model::drawing::{Op, OpKind};
use tympan_model::figure::{BoxDecl, BoxRole};
use tympan_model::geom::Point;
use tympan_model::kit::{BoxStyle, ColorRole, Kit, Rgb8, Stroke, Symbol};
use tympan_model::text::Line;

use crate::block::to_i32;

/// Linear integer channel blend: `percent` of `to`, rest `from`.
fn mix_rgb(from: Rgb8, to: Rgb8, percent: u8) -> Rgb8 {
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
/// applying container depth stepping (`panel_depths[depth.min(2)]`) and optional `role`.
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
    let Some(role) = decl.role.as_ref().map(|r| r.value) else {
        return (color, false);
    };
    let rs = match role {
        BoxRole::Primary => kit.role_styles.primary,
        BoxRole::Quiet => kit.role_styles.quiet,
    };
    if rs.solid {
        color.fill = color.solid;
        color.border = color.line;
        let on_paper = apca_lc(kit.paper, color.solid).unsigned_abs();
        let on_ink = apca_lc(kit.ink, color.solid).unsigned_abs();
        color.text = if on_ink > on_paper {
            kit.ink
        } else {
            kit.paper
        };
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
    (color, rs.muted_text)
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
