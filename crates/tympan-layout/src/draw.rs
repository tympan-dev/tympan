//! The drawing entries, with kit roles resolved to colours.

use tympan_kernel::Rect;
use tympan_model::drawing::{Op, OpKind};
use tympan_model::geom::Point;
use tympan_model::kit::{BoxStyle, ColorRole, Kit, Paint, Rgb8, Shape, Stop, Stroke, Symbol, Tone};
use tympan_model::text::Line;

use crate::block::to_i32;

pub(crate) fn frame(item: usize, rect: Rect, style: &BoxStyle, color: ColorRole) -> Op {
    Op {
        item,
        kind: OpKind::Rect {
            rect,
            radius: style.radius.max(0),
            fill: Some(color.fill),
            stroke: (style.stroke > 0).then_some(Stroke {
                color: color.line,
                width: style.stroke,
            }),
        },
    }
}

pub(crate) fn glyphs(item: usize, line: &Line, x: i64, baseline: i64, color: Rgb8) -> Op {
    Op {
        item,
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
    let tone = |tone: &Tone| match *tone {
        Tone::Fill => color.fill,
        Tone::Line => color.line,
        Tone::Text => color.text,
        Tone::Paper => kit.paper,
        Tone::Ink => kit.ink,
        Tone::Fixed(fixed) => fixed,
    };
    let paint = |paint: &Paint<Tone>| match paint {
        Paint::Solid(t) => Paint::Solid(tone(t)),
        Paint::Linear { from, to, stops } => Paint::Linear {
            from: *from,
            to: *to,
            stops: stops
                .iter()
                .map(|stop| Stop {
                    at: stop.at,
                    color: tone(&stop.color),
                })
                .collect(),
        },
    };
    let shapes = symbol
        .shapes
        .iter()
        .map(|shape| Shape {
            path: shape.path.clone(),
            fill: shape.fill.as_ref().map(paint),
            stroke: shape.stroke.map(|s| Stroke {
                color: tone(&s.color),
                width: s.width,
            }),
        })
        .collect();
    Op {
        item,
        kind: OpKind::Symbol {
            origin: Point {
                x: origin.0,
                y: origin.1,
            },
            shapes,
        },
    }
}
