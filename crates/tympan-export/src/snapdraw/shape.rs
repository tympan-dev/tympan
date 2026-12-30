//! Lines of text and shapes at the export's size.

use tympan_model::geom::{PathCommand, Point, Rect};
use tympan_model::kit::{Paint, Rgb8, Shape, Stroke};
use tympan_model::text::{Heights, Line as Shaped, Part, Run};

use super::PIXEL;
use super::ink::union;
use super::scale::Scale;

/// A line at the export's size, moved and scaled as one block: its parts keep their places
/// relative to each other, and a rule is never thinner than a pixel.
pub(super) fn scaled_line(line: &Shaped, scale: &Scale) -> Shaped {
    let size = line.runs().map(|run| run.size).max().unwrap_or(1);
    let (num, den) = (i128::from(scale.near(size).max(1)), i128::from(size.max(1)));
    let down = |v: i32| Scale::scaled(v, num, den);
    let up = |v: i32| Scale::scaled(v.saturating_neg(), num, den).saturating_neg();
    let outward = |r: Rect| Rect {
        x0: down(r.x0),
        y0: down(r.y0),
        x1: up(r.x1),
        y1: up(r.y1),
    };
    let unfitted = outward(line.unfitted);
    // Each part is rounded to its place by itself, and words are fitted for this size: what is
    // painted is the parts' ink, not the line's scaled.
    let mut ink: Option<Rect> = None;
    let parts: Vec<Part> = line
        .parts
        .iter()
        .map(|part| match part {
            Part::Run { at, run } => {
                let (at, run) = (scale.near_point(*at), scaled_run(run, scale));
                let r = run.ink;
                if r.x0 < r.x1 && r.y0 < r.y1 {
                    let placed = Rect {
                        x0: at.x.saturating_add(r.x0),
                        y0: at.y.saturating_add(r.y0),
                        x1: at.x.saturating_add(r.x1),
                        y1: at.y.saturating_add(r.y1),
                    };
                    ink = Some(ink.map_or(placed, |all| union(all, placed)));
                }
                Part::Run { at, run }
            }
            Part::Rule { rect } => {
                let mut rect = outward(*rect);
                rect.y1 = rect.y1.max(rect.y0.saturating_add(PIXEL));
                ink = Some(ink.map_or(rect, |all| union(all, rect)));
                Part::Rule { rect }
            }
        })
        .collect();
    Shaped {
        parts,
        advance: up(line.advance),
        em: scale.near(line.em).max(1),
        ascent: up(line.ascent),
        descent: up(line.descent),
        ink: ink.unwrap_or(unfitted),
        unfitted,
        over: up(line.over),
        under: up(line.under),
    }
}

/// A run at the export's size. Its glyphs stay in font units, so their places relative
/// to each other do not change; their heights are fitted to the pixels of the export, and the
/// ink is that of the fitted letters, rounded outward.
pub(super) fn scaled_run(run: &Run, scale: &Scale) -> Run {
    let size = scale.near(run.size).max(1);
    let (num, den) = (i128::from(size), i128::from(run.size.max(1)));
    let down = |v: i32| Scale::scaled(v, num, den);
    let up = |v: i32| Scale::scaled(v.saturating_neg(), num, den).saturating_neg();
    let unfitted = Rect {
        x0: down(run.unfitted.x0),
        y0: down(run.unfitted.y0),
        x1: up(run.unfitted.x1),
        y1: up(run.unfitted.y1),
    };
    let mut scaled = Run {
        text: run.text.clone(),
        instance: run.instance,
        upem: run.upem,
        size,
        glyphs: run.glyphs.clone(),
        advance: up(run.advance),
        ascent: up(run.ascent),
        descent: up(run.descent),
        ink: unfitted,
        unfitted,
        // A pixel is a pixel: what an overshoot covers of one is levelled.
        heights: run.heights.map(|heights| Heights {
            level: true,
            ..heights
        }),
    };
    scaled.ink = scaled.painted();
    scaled
}

pub(super) fn fitted_custom_shape(
    shape: &Shape<Rgb8>,
    origin: Point,
    outer: Rect,
    orig: (i64, i64),
    target: (i64, i64),
    scale: &Scale,
) -> Shape<Rgb8> {
    let old_half = i64::from(shape.stroke.map_or(0, |s| s.width.saturating_add(1) >> 1));
    let new_stroke = shape.stroke.map(|s| Stroke {
        color: s.color,
        width: scale.stroke(s.width),
    });
    let new_half = i64::from(new_stroke.map_or(0, |s| s.width.saturating_add(1) >> 1));
    let map_axis =
        |v: i32, orig_base: i32, outer_base: i32, orig_len: i64, target_len: i64| -> i32 {
            let abs = i64::from(orig_base).saturating_add(i64::from(v));
            let inner_orig = orig_len.saturating_sub(old_half.saturating_mul(2));
            let inner_target = target_len.saturating_sub(new_half.saturating_mul(2)).max(0);
            if inner_orig <= 0 || inner_target <= 0 {
                return i32::try_from(target_len >> 1).unwrap_or(0);
            }
            let rel = abs
                .saturating_sub(i64::from(outer_base))
                .saturating_sub(old_half)
                .clamp(0, inner_orig);
            let mapped = new_half.saturating_add(
                rel.saturating_mul(inner_target)
                    .saturating_add(inner_orig >> 1)
                    / inner_orig,
            );
            let clamped = mapped.clamp(new_half, target_len.saturating_sub(new_half).max(new_half));
            i32::try_from(clamped).unwrap_or(0)
        };
    let at = |p: Point| Point {
        x: map_axis(p.x, origin.x, outer.x0, orig.0, target.0),
        y: map_axis(p.y, origin.y, outer.y0, orig.1, target.1),
    };
    let path = shape
        .path
        .iter()
        .map(|command| match *command {
            PathCommand::MoveTo(p) => PathCommand::MoveTo(at(p)),
            PathCommand::LineTo(p) => PathCommand::LineTo(at(p)),
            PathCommand::QuadTo(c, p) => PathCommand::QuadTo(at(c), at(p)),
            PathCommand::CubicTo(a, b, p) => PathCommand::CubicTo(at(a), at(b), at(p)),
            PathCommand::Close => PathCommand::Close,
        })
        .collect();
    let fill = shape.fill.as_ref().map(|paint| match paint {
        Paint::Solid(color) => Paint::Solid(*color),
        Paint::Linear { from, to, stops } => Paint::Linear {
            from: at(*from),
            to: at(*to),
            stops: stops.clone(),
        },
    });
    Shape {
        path,
        fill,
        stroke: new_stroke,
        round_caps: shape.round_caps,
        round_joins: shape.round_joins,
    }
}

pub(super) fn scaled_shape(shape: &Shape<Rgb8>, scale: &Scale) -> Shape<Rgb8> {
    let at = |p: Point| scale.near_point(p);
    let path = shape
        .path
        .iter()
        .map(|command| match *command {
            PathCommand::MoveTo(p) => PathCommand::MoveTo(at(p)),
            PathCommand::LineTo(p) => PathCommand::LineTo(at(p)),
            PathCommand::QuadTo(c, p) => PathCommand::QuadTo(at(c), at(p)),
            PathCommand::CubicTo(a, b, p) => PathCommand::CubicTo(at(a), at(b), at(p)),
            PathCommand::Close => PathCommand::Close,
        })
        .collect();
    let fill = shape.fill.as_ref().map(|paint| match paint {
        Paint::Solid(color) => Paint::Solid(*color),
        Paint::Linear { from, to, stops } => Paint::Linear {
            from: at(*from),
            to: at(*to),
            stops: stops.clone(),
        },
    });
    Shape {
        path,
        fill,
        stroke: shape.stroke.map(|s| Stroke {
            color: s.color,
            width: scale.stroke(s.width),
        }),
        round_caps: shape.round_caps,
        round_joins: shape.round_joins,
    }
}
