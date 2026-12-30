//! The outlines the rasteriser fills: shapes, routes and glyphs in its own commands.

use tympan_model::drawing::Bend;
use tympan_model::geom::{PathCommand, Point, Rect};
use tympan_model::text::{Line, Outlines, Part, Run};
use zeno::{Command, Vector};

use super::blend::step;
use crate::snapdraw::ExportError;
use tympan_kernel::fit;

/// The furthest a path may reach from the image, in pixels: past every image, and small enough
/// for the rasteriser's fixed point.
const FAR: f32 = 100_000.0;

/// The control points of a quarter circle, as a share of its radius.
const KAPPA: f32 = 0.552_284_8;

/// An `i32` as `f32` without a cast, exact below `2^24`.
pub(super) fn float(v: i32) -> f32 {
    let high = i16::try_from(v.checked_div_euclid(65_536).unwrap_or(0)).unwrap_or(0);
    let low = u16::try_from(v.checked_rem_euclid(65_536).unwrap_or(0)).unwrap_or(0);
    f32::from(high) * 65_536.0 + f32::from(low)
}

/// A length of the drawing in pixels.
pub(super) fn pixels(v: i32) -> f32 {
    float(v) / 1024.0
}

pub(super) fn vector(x: f32, y: f32) -> Vector {
    // The rasteriser turns these into fixed point unchecked.
    let bounded = |v: f32| if v.is_nan() { 0.0 } else { v.clamp(-FAR, FAR) };
    Vector::new(bounded(x), bounded(y))
}

pub(super) fn at(p: Point) -> Vector {
    vector(pixels(p.x), pixels(p.y))
}

/// The path with every curve as chords: one for each pixel of its control polygon, at least 4
/// and at most 32. The rasteriser's own flattening may leave a curve half a pixel out, which
/// shows on a corner of a few pixels and makes a bend's two sides differ.
pub(super) fn flattened(path: &[Command]) -> Vec<Command> {
    let mut out = Vec::with_capacity(path.len());
    let mut at = Vector::new(0.0, 0.0);
    let mut start = at;
    let length = |a: Vector, b: Vector| (b.x - a.x).abs() + (b.y - a.y).abs();
    let between =
        |a: Vector, b: Vector, t: f32| Vector::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
    for command in path {
        // A quadratic curve is the cubic with its two controls two thirds of the way to its one.
        let (first, second, to) = match *command {
            Command::MoveTo(p) => {
                (at, start) = (p, p);
                out.push(*command);
                continue;
            }
            Command::LineTo(p) => {
                at = p;
                out.push(*command);
                continue;
            }
            Command::Close => {
                at = start;
                out.push(*command);
                continue;
            }
            Command::QuadTo(c, p) => (between(at, c, 2.0 / 3.0), between(p, c, 2.0 / 3.0), p),
            Command::CurveTo(a, b, p) => (a, b, p),
        };
        let polygon = length(at, first) + length(first, second) + length(second, to);
        let chords = step(polygon).clamp(4, 32);
        for n in 1..=chords {
            let t = f32::from(n) / f32::from(chords);
            let (a, b, c) = (
                between(at, first, t),
                between(first, second, t),
                between(second, to, t),
            );
            out.push(Command::LineTo(between(
                between(a, b, t),
                between(b, c, t),
                t,
            )));
        }
        at = to;
    }
    out
}

/// The path with every subpath of no length written as a move and a close. With round ends an
/// SVG viewer draws such a subpath as a dot however it is written; the rasteriser does only so.
pub(super) fn dotted(path: &[PathCommand]) -> Vec<PathCommand> {
    // A length no file of this size shows: a sixteenth of a unit.
    const SHORT: i32 = 64;
    let near = |a: Point, b: Point| a.x.abs_diff(b.x).max(a.y.abs_diff(b.y)) < SHORT.unsigned_abs();
    let mut out = Vec::with_capacity(path.len());
    for subpath in path.chunk_by(|_, next| !matches!(next, PathCommand::MoveTo(_))) {
        let dot = match subpath.split_first() {
            Some((&PathCommand::MoveTo(from), drawn)) if !drawn.is_empty() => drawn
                .iter()
                .all(|command| match *command {
                    PathCommand::MoveTo(p) | PathCommand::LineTo(p) => near(from, p),
                    PathCommand::QuadTo(c, p) => near(from, c) && near(from, p),
                    PathCommand::CubicTo(a, b, p) => {
                        near(from, a) && near(from, b) && near(from, p)
                    }
                    PathCommand::Close => true,
                })
                .then_some(from),
            _ => None,
        };
        match dot {
            Some(at) => out.extend([PathCommand::MoveTo(at), PathCommand::Close]),
            None => out.extend_from_slice(subpath),
        }
    }
    out
}

pub(super) fn command(c: PathCommand, place: impl Fn(Point) -> Vector) -> Command {
    match c {
        PathCommand::MoveTo(p) => Command::MoveTo(place(p)),
        PathCommand::LineTo(p) => Command::LineTo(place(p)),
        PathCommand::QuadTo(c, p) => Command::QuadTo(place(c), place(p)),
        PathCommand::CubicTo(a, b, p) => Command::CurveTo(place(a), place(b), place(p)),
        PathCommand::Close => Command::Close,
    }
}

/// The glyphs and rules of a line as one path, so that outlines which touch are covered once.
pub(super) fn text(
    line: &Line,
    origin: Point,
    outlines: &dyn Outlines,
    fit_text: bool,
) -> Result<Vec<Command>, ExportError> {
    let mut path = Vec::new();
    let from_origin = |x: i32, y: i32| Point {
        x: origin.x.saturating_add(x),
        y: origin.y.saturating_add(y),
    };
    for part in &line.parts {
        match part {
            Part::Run { at, run } => {
                glyphs(run, from_origin(at.x, at.y), outlines, fit_text, &mut path)?;
            }
            // Wound as a font's outer contours are, so that a rule which meets a glyph does
            // not cut a hole in it.
            Part::Rule { rect } => path.extend(polygon(&[
                from_origin(rect.x0, rect.y0),
                from_origin(rect.x1, rect.y0),
                from_origin(rect.x1, rect.y1),
                from_origin(rect.x0, rect.y1),
            ])),
        }
    }
    Ok(path)
}

fn glyphs(
    run: &Run,
    origin: Point,
    outlines: &dyn Outlines,
    fit_text: bool,
    path: &mut Vec<Command>,
) -> Result<(), ExportError> {
    // Pixels in one font unit.
    let scale = pixels(run.size) / f32::from(run.upem.max(1));
    let (left, baseline) = (pixels(origin.x), pixels(origin.y));
    let fitted = if fit_text { run.fit() } else { None };
    for glyph in &run.glyphs {
        let outline =
            outlines
                .outline(run.instance, glyph.id)
                .ok_or(ExportError::MissingOutline {
                    instance: run.instance,
                    glyph: glyph.id,
                })?;
        // Font units have y upwards. A fitted height is a whole number of sub-units, the very
        // one the ink that was checked is made from, and exact as a float.
        let place = |p: Point| {
            let height = glyph.y.saturating_add(p.y);
            let above = match &fitted {
                Some(on) => pixels(fit(height, on, glyph.takes)),
                None => float(height) * scale,
            };
            vector(
                left + float(glyph.x.saturating_add(p.x)) * scale,
                baseline - above,
            )
        };
        path.extend(outline.commands.iter().map(|c| command(*c, place)));
    }
    Ok(())
}

pub(super) fn polygon(points: &[Point]) -> Vec<Command> {
    let mut path = Vec::new();
    for (n, &p) in points.iter().enumerate() {
        path.push(if n == 0 {
            Command::MoveTo(at(p))
        } else {
            Command::LineTo(at(p))
        });
    }
    path.push(Command::Close);
    path
}

/// A rectangle with quarter circles for corners, clockwise; `radius` is already clamped.
pub(super) fn rounded(rect: Rect, radius: i32) -> Vec<Command> {
    let (x0, y0) = (pixels(rect.x0), pixels(rect.y0));
    let (x1, y1) = (pixels(rect.x1), pixels(rect.y1));
    let r = pixels(radius);
    let k = r * (1.0 - KAPPA);
    let line = |x, y| Command::LineTo(vector(x, y));
    let curve = |a: (f32, f32), b: (f32, f32), p: (f32, f32)| {
        Command::CurveTo(vector(a.0, a.1), vector(b.0, b.1), vector(p.0, p.1))
    };
    if radius <= 0 {
        return vec![
            Command::MoveTo(vector(x0, y0)),
            line(x1, y0),
            line(x1, y1),
            line(x0, y1),
            Command::Close,
        ];
    }
    vec![
        Command::MoveTo(vector(x0 + r, y0)),
        line(x1 - r, y0),
        curve((x1 - k, y0), (x1, y0 + k), (x1, y0 + r)),
        line(x1, y1 - r),
        curve((x1, y1 - k), (x1 - k, y1), (x1 - r, y1)),
        line(x0 + r, y1),
        curve((x0 + k, y1), (x0, y1 - k), (x0, y1 - r)),
        line(x0, y0 + r),
        curve((x0, y0 + k), (x0 + k, y0), (x0 + r, y0)),
        Command::Close,
    ]
}

/// The direction of a leg, as a unit step.
fn direction(from: Point, to: Point) -> (i32, i32) {
    (
        to.x.saturating_sub(from.x).signum(),
        to.y.saturating_sub(from.y).signum(),
    )
}

/// The outline of a route's stroke: one side from start to end, then the other back.
pub(super) fn route(points: &[Point], turns: &[Option<Bend>], width: i32) -> Vec<Command> {
    let half = width >> 1;
    if points.len() < 2 || half <= 0 {
        return Vec::new();
    }
    let mut path = Vec::new();
    // Each side as a chain of commands from its first point to its last.
    for backwards in [false, true] {
        let mut ordered: Vec<Point> = points.to_vec();
        let mut corners = turns.to_vec();
        if backwards {
            ordered.reverse();
            corners.reverse();
        }
        // The same hand both ways, which going back is the other side of the line.
        let h = pixels(half);
        let offset =
            |p: Point, d: (i32, i32)| (pixels(p.x) - h * float(d.1), pixels(p.y) + h * float(d.0));
        let mut corners = corners.into_iter();
        for (n, ((from, to), next)) in ordered
            .iter()
            .zip(ordered.iter().skip(1))
            .zip(ordered.iter().skip(2).map(Some).chain([None]))
            .enumerate()
        {
            let d = direction(*from, *to);
            if n == 0 {
                let p = offset(*from, d);
                path.push(if backwards {
                    Command::LineTo(vector(p.0, p.1))
                } else {
                    Command::MoveTo(vector(p.0, p.1))
                });
            }
            let Some(next) = next else {
                let p = offset(*to, d);
                path.push(Command::LineTo(vector(p.0, p.1)));
                continue;
            };
            let e = direction(*to, *next);
            let bend = corners.next().flatten();
            // The sharp corner: both offsets at once.
            let sharp = (
                pixels(to.x) - h * float(d.1.saturating_add(e.1)),
                pixels(to.y) + h * float(d.0.saturating_add(e.0)),
            );
            let Some(bend) = bend else {
                path.push(Command::LineTo(vector(sharp.0, sharp.1)));
                continue;
            };
            let (enter, leave) = if backwards {
                (bend.leave, bend.enter)
            } else {
                (bend.enter, bend.leave)
            };
            // Whether this hand is the inside of the turn.
            let clockwise =
                d.0.saturating_mul(e.1)
                    .saturating_sub(d.1.saturating_mul(e.0))
                    > 0;
            let inwards = if clockwise { h } else { -h };
            let arc = pixels(bend.radius) - inwards;
            if arc <= 0.0 {
                path.push(Command::LineTo(vector(sharp.0, sharp.1)));
                continue;
            }
            let (start, end) = (offset(enter, d), offset(leave, e));
            let k = arc * KAPPA;
            path.push(Command::LineTo(vector(start.0, start.1)));
            path.push(Command::CurveTo(
                vector(start.0 + k * float(d.0), start.1 + k * float(d.1)),
                vector(end.0 - k * float(e.0), end.1 - k * float(e.1)),
                vector(end.0, end.1),
            ));
        }
    }
    path.push(Command::Close);
    path
}

#[cfg(test)]
mod tests {
    /// Every way of writing a subpath of no length becomes the one the rasteriser draws as a
    /// dot, and no other subpath changes.
    #[test]
    fn a_subpath_of_no_length_is_a_move_and_a_close() {
        use super::{PathCommand, Point, dotted};
        let at = |x: i32| Point { x, y: 0 };
        let (to, line) = (
            |x| PathCommand::MoveTo(at(x)),
            |x| PathCommand::LineTo(at(x)),
        );
        let close = PathCommand::Close;
        let short = [to(0), line(10), to(5000), line(9000), to(7000), close];
        let after = [to(0), close, to(5000), line(9000), to(7000), close];
        assert_eq!(dotted(&short), after);
        let curve = [to(8), PathCommand::CubicTo(at(8), at(8), at(8))];
        assert_eq!(dotted(&curve), [to(8), close]);
        // A move alone draws nothing, written either way.
        assert_eq!(dotted(&[to(3)]), [to(3)]);
    }
}
