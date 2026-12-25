//! The drawing entries, with kit roles resolved to colours.

use tympan_kernel::Rect;
use tympan_model::border::Broken;
use tympan_model::drawing::{Op, OpKind};
use tympan_model::geom::Point;
use tympan_model::kit::{BoxStyle, ColorRole, Kit, Rgb8, Stroke, Symbol};
use tympan_model::text::Line;

use crate::block::to_i32;

pub(crate) fn frame(item: usize, rect: Rect, style: &BoxStyle, color: ColorRole) -> Op {
    Op {
        item,
        parts: false,
        kind: OpKind::Rect {
            rect,
            radius: style.radius.max(0),
            fill: Some(color.fill),
            stroke: (style.stroke > 0).then_some(Stroke {
                color: color.line,
                width: style.stroke,
            }),
            dash: Broken::of(style.dash),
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
