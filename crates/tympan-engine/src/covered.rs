//! That everything painted is inside what the kernel checked for it.
//!
//! The kernel judges the items and strokes of a scene, and a drawing is a list of paint that
//! names them. A theorem about the scene says something of the picture only when each entry stays
//! inside its own, so this is asked of every drawing before it is written, of the figure and on
//! the pixel grid alike. It says that none of the paint was left out of the check, not that the
//! paint is where it is meant to be.
//!
//! Two kinds of entry are not inside an item of their own, and [`Held`] names them: the backdrop
//! of a zone, until zones are items (`#503`), and paper, which paints nothing over nothing.

use tympan_export::glyph_ink;
use tympan_kernel::{Role, Scene, Stroke, control_hull_ink};
use tympan_model::drawing::{Drawing, Op, OpKind, bends};
use tympan_model::geom::{PathCommand, Point, Rect, union};
use tympan_model::kit::{Rgb8, Shape};

/// What has to hold an entry's paint.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Held {
    /// Its item, or one stroke of the scene: a bar of a sequence names the participant it is of,
    /// and is checked as a stroke.
    Checked,
    /// Its item or the area of the figure, which is item 0 where anything is parted: paper that
    /// parts a line from what is drawn next is no ink, and reaches past the ink it makes room for.
    Paper,
    /// The canvas alone: the backdrop of a zone is not an item of the scene (`#503`).
    Backdrop,
}

/// The number of the first entry of `drawing` that paints outside what `scene` checked for it.
/// The first `backdrops` entries are those of zones.
pub(crate) fn uncovered(drawing: &Drawing, scene: &Scene, backdrops: usize) -> Option<usize> {
    let mut ops = drawing.ops.iter().enumerate();
    let (number, _) = ops.find(|&(number, op)| {
        let held = if number < backdrops {
            Held::Backdrop
        } else if op.parts {
            Held::Paper
        } else {
            Held::Checked
        };
        !covered(op, scene, held)
    })?;
    Some(number)
}

/// What a report says of such an entry, on the pixel grid of an image or in the figure itself.
pub(crate) fn message(entry: usize, grid: Option<(u32, u32)>) -> String {
    let place = grid.map_or_else(String::new, |(wide, high)| {
        format!(" at {wide} x {high} pixels")
    });
    format!(
        "Entry {entry} of the drawing paints outside what was checked for it{place}, so the \
         figure cannot be said to pass. This is a fault of Tympan, not of the figure."
    )
}

fn covered(op: &Op, scene: &Scene, held: Held) -> bool {
    let item = |n: usize| scene.items.get(n).map(|item| item.rect);
    hulls(op, scene).iter().all(|&(own, ink)| match held {
        Held::Backdrop => holds(scene.canvas, ink),
        Held::Paper => [item(own), item(0)]
            .into_iter()
            .flatten()
            .any(|r| holds(r, ink)),
        Held::Checked => {
            item(own).is_some_and(|r| holds(r, ink))
                || scene.strokes.iter().any(|s| holds(swept(*s), ink))
        }
    })
}

fn holds(outer: Rect, inner: Rect) -> bool {
    outer.x0 <= inner.x0 && outer.y0 <= inner.y0 && inner.x1 <= outer.x1 && inner.y1 <= outer.y1
}

/// The rectangle round a stroke, which for one along an axis is all of its ink.
fn swept(stroke: Stroke) -> Rect {
    let r = union(square(stroke.a, stroke.half), square(stroke.b, stroke.half));
    if stroke.a.x == stroke.b.x || stroke.a.y == stroke.b.y {
        return r;
    }
    // One that slants does not fill the rectangle round it, so it holds nothing.
    square(stroke.a, 0)
}

/// Rectangles that together hold all an entry paints, each with the item it belongs to. A curve
/// lies in the hull of its control points.
fn hulls(op: &Op, scene: &Scene) -> Vec<(usize, Rect)> {
    let own = |ink: Option<Rect>| ink.map(|ink| (op.item, ink)).into_iter().collect();
    match &op.kind {
        OpKind::Rect { rect, .. } | OpKind::Outline { rect, .. } => own(Some(*rect)),
        OpKind::Route {
            points,
            radius,
            width,
            ..
        } => {
            let turns = bends(points, *radius, *width);
            let turns = turns.iter().flatten().map(|bend| bend.ink);
            let parts = legs(points, *width).into_iter().chain(turns);
            // An edge has an item for each leg and bend; an arrow of a sequence is in one box.
            let item = scene.items.get(op.item);
            if item.is_some_and(|item| item.role == Role::Segment) {
                (op.item..).zip(parts).collect()
            } else {
                parts.map(|ink| (op.item, ink)).collect()
            }
        }
        OpKind::Curve { pieces, .. } => {
            own(pieces.iter().map(|&p| control_hull_ink(p)).reduce(union))
        }
        OpKind::Head {
            kind,
            tip,
            direction,
            size,
            ..
        } => {
            let path = kind.path(*tip, *direction, *size);
            own(around(path.iter().flat_map(corners), 0))
        }
        OpKind::Polygon { points, .. } => own(around(points.iter().copied(), 0)),
        OpKind::Area { upper, lower, .. } => own(around(upper.iter().chain(lower).copied(), 0)),
        OpKind::Glyphs { .. } => own(glyph_ink(op)),
        OpKind::Rule {
            from, to, width, ..
        } => own(Some(leg((*from, *to), half(*width), (false, false)))),
        OpKind::Line { points, width, .. } => own(around(points.iter().copied(), half(*width))),
        OpKind::Dot { centre, radius, .. } => own(around([*centre], *radius)),
        OpKind::Symbol { origin, shapes } => {
            let ink = shapes
                .iter()
                .filter_map(|shape| symbol_part(*origin, shape));
            own(ink.reduce(union))
        }
    }
}

/// The points of one step of a path, its control points too.
fn corners(step: &PathCommand) -> Vec<Point> {
    match *step {
        PathCommand::MoveTo(p) | PathCommand::LineTo(p) => vec![p],
        PathCommand::QuadTo(c, p) => vec![c, p],
        PathCommand::CubicTo(c, d, p) => vec![c, d, p],
        PathCommand::Close => Vec::new(),
    }
}

/// The rectangle round one shape of a symbol and half its stroke. Its room is what the kit
/// declares, which the ink may touch and the control points of a round corner may pass, so its
/// curves are halved until their control points are as near to them as a sub-unit. The tip of a
/// mitred corner reaches further than half a stroke; that it stays in the declared bounds is
/// asked of the symbol when the kit is read.
fn symbol_part(origin: Point, shape: &Shape<Rgb8>) -> Option<Rect> {
    let mut from: Option<Point> = None;
    let mut all: Option<Rect> = None;
    for step in &shape.path {
        let ends = corners(step);
        let run: Vec<Point> = match step {
            PathCommand::MoveTo(_) => ends,
            _ => from.into_iter().chain(ends).collect(),
        };
        let Some(&last) = run.last() else {
            continue;
        };
        from = Some(last);
        let (x0, x1) = span(run.iter().map(|p| p.x));
        let (y0, y1) = span(run.iter().map(|p| p.y));
        let part = Rect { x0, y0, x1, y1 };
        all = Some(all.map_or(part, |all| union(all, part)));
    }
    let reach = shape.stroke.map_or(0, |stroke| half(stroke.width));
    all.map(|r| Rect {
        x0: origin.x.saturating_add(r.x0).saturating_sub(reach),
        y0: origin.y.saturating_add(r.y0).saturating_sub(reach),
        x1: origin.x.saturating_add(r.x1).saturating_add(reach),
        y1: origin.y.saturating_add(r.y1).saturating_add(reach),
    })
}

/// How often a curve is halved, and the bits that keep every halving of a cubic exact.
const HALVINGS: u32 = 6;
const EXACT: u32 = 3 * HALVINGS;

/// From where to where a Bézier curve reaches on one axis, rounded outward.
fn span(controls: impl Iterator<Item = i32>) -> (i32, i32) {
    let controls: Vec<i64> = controls.map(|c| i64::from(c) << EXACT).collect();
    let (low, high) = narrowed(&controls, HALVINGS);
    let up = high.saturating_add((1_i64 << EXACT).saturating_sub(1)) >> EXACT;
    (
        i32::try_from(low >> EXACT).unwrap_or(i32::MIN),
        i32::try_from(up).unwrap_or(i32::MAX),
    )
}

fn narrowed(controls: &[i64], halvings: u32) -> (i64, i64) {
    let bounds = |of: &mut dyn Iterator<Item = i64>| {
        of.fold((i64::MAX, i64::MIN), |(low, high), c| {
            (low.min(c), high.max(c))
        })
    };
    let whole = bounds(&mut controls.iter().copied());
    let ends = controls.first().into_iter().chain(controls.last());
    if halvings == 0 || whole == bounds(&mut ends.copied()) {
        return whole;
    }
    let (mut before, mut after) = (Vec::new(), Vec::new());
    let mut row = controls.to_vec();
    while let (Some(&first), Some(&last)) = (row.first(), row.last()) {
        before.push(first);
        after.push(last);
        let pairs = row.iter().zip(row.iter().skip(1));
        row = pairs.map(|(a, b)| a.midpoint(*b)).collect();
    }
    let left = halvings.saturating_sub(1);
    let (a, b) = (narrowed(&before, left), narrowed(&after, left));
    (a.0.min(b.0), a.1.max(b.1))
}

/// The strip of each leg of a route, which has butt ends: half its width past every corner, and
/// nothing past its two ends.
fn legs(points: &[Point], width: i32) -> Vec<Rect> {
    let last = points.len().saturating_sub(2);
    let pairs = points.iter().zip(points.iter().skip(1)).enumerate();
    pairs
        .map(|(n, (a, b))| leg((*a, *b), half(width), (n > 0, n < last)))
        .collect()
}

/// The strip from one point to another, half a width to either side, and as far past an end that
/// goes on.
fn leg((a, b): (Point, Point), half: i32, (before, after): (bool, bool)) -> Rect {
    let whole = union(square(a, half), square(b, half));
    let end = |goes_on: bool, p: i32, by: i32| {
        if goes_on { p.saturating_add(by) } else { p }
    };
    let neg = 0_i32.saturating_sub(half);
    let along = |a: i32, b: i32| {
        if a <= b {
            (end(before, a, neg), end(after, b, half))
        } else {
            (end(after, b, neg), end(before, a, half))
        }
    };
    if a.y == b.y {
        let (x0, x1) = along(a.x, b.x);
        Rect { x0, x1, ..whole }
    } else if a.x == b.x {
        let (y0, y1) = along(a.y, b.y);
        Rect { y0, y1, ..whole }
    } else {
        whole
    }
}

fn half(width: i32) -> i32 {
    width.saturating_add(1) >> 1
}

fn square(p: Point, half: i32) -> Rect {
    Rect {
        x0: p.x.saturating_sub(half),
        y0: p.y.saturating_sub(half),
        x1: p.x.saturating_add(half),
        y1: p.y.saturating_add(half),
    }
}

/// The rectangle round the points and `half` a width beyond them.
fn around(points: impl IntoIterator<Item = Point>, half: i32) -> Option<Rect> {
    points.into_iter().map(|p| square(p, half)).reduce(union)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tympan_kernel::{CurveKind, CurvePiece, Item};
    use tympan_model::kit::Rgb8;

    const INK: Rgb8 = Rgb8 { r: 0, g: 0, b: 0 };

    fn rect(x0: i32, y0: i32, x1: i32, y1: i32) -> Rect {
        Rect { x0, y0, x1, y1 }
    }

    fn at(x: i32, y: i32) -> Point {
        Point { x, y }
    }

    fn scene(items: &[(Role, Rect)]) -> Scene {
        let items = items.iter().map(|&(role, rect)| Item {
            role,
            rect,
            slot: rect,
            parent: None,
            edge: None,
        });
        Scene {
            canvas: rect(0, 0, 1000, 1000),
            clearance: 0,
            items: items.collect(),
            edges: Vec::new(),
            allows: Vec::new(),
            strokes: Vec::new(),
            groups: Vec::new(),
            curved: tympan_kernel::Curved::default(),
        }
    }

    fn drawing(ops: Vec<Op>) -> Drawing {
        Drawing {
            width: 1000,
            height: 1000,
            background: INK,
            ops,
        }
    }

    fn op(item: usize, parts: bool, kind: OpKind) -> Op {
        Op { item, parts, kind }
    }

    fn fill(rect: Rect) -> OpKind {
        OpKind::Rect {
            rect,
            radius: 0,
            fill: Some(INK),
            stroke: None,
            dash: None,
            gaps: Vec::new(),
        }
    }

    #[test]
    fn each_leg_and_bend_of_an_edge_is_in_its_own_item() {
        let route = |radius| OpKind::Route {
            points: vec![at(100, 100), at(200, 100), at(200, 200)],
            radius,
            width: 10,
            color: INK,
            dash: None,
            stem: None,
            gaps: Vec::new(),
        };
        let sharp = drawing(vec![op(0, false, route(0))]);
        let legs = [
            (Role::Segment, rect(100, 95, 205, 105)),
            (Role::Segment, rect(195, 95, 205, 200)),
        ];
        assert_eq!(uncovered(&sharp, &scene(&legs), 0), None);
        // A leg one sub-unit short, and the two the wrong way about.
        let short = [legs[0], (Role::Segment, rect(195, 95, 205, 199))];
        assert_eq!(uncovered(&sharp, &scene(&short), 0), Some(0));
        assert_eq!(uncovered(&sharp, &scene(&[legs[1], legs[0]]), 0), Some(0));
        // A bend is an item too, and without it the drawing does not pass.
        let round = drawing(vec![op(0, false, route(20))]);
        assert_eq!(uncovered(&round, &scene(&legs), 0), Some(0));
    }

    #[test]
    fn a_curve_and_its_ink_are_in_the_item_that_was_checked() {
        let piece = CurvePiece {
            p0: at(100, 100),
            p3: at(200, 100),
            kind: CurveKind::Quad { ctrl: at(150, 200) },
            half: 5,
        };
        let kind = OpKind::Curve {
            pieces: vec![piece],
            width: 10,
            color: INK,
            dash: None,
        };
        let curve = drawing(vec![op(0, false, kind)]);
        let item = control_hull_ink(piece);
        assert_eq!(uncovered(&curve, &scene(&[(Role::Curve, item)]), 0), None);
        let less = Rect {
            y1: item.y1 - 1,
            ..item
        };
        assert_eq!(
            uncovered(&curve, &scene(&[(Role::Curve, less)]), 0),
            Some(0)
        );
    }

    #[test]
    fn a_curve_of_a_symbol_is_followed_and_not_its_control_points() {
        // A corner whose control point is 40 above it: the curve rises 20.
        let path = vec![
            PathCommand::MoveTo(at(0, 0)),
            PathCommand::QuadTo(at(50, -40), at(100, 0)),
            PathCommand::Close,
        ];
        let shape = Shape {
            path,
            fill: Some(tympan_model::kit::Paint::Solid(INK)),
            stroke: None,
            round_caps: false,
            round_joins: false,
        };
        let part = symbol_part(at(100, 100), &shape);
        assert_eq!(part, Some(rect(100, 80, 200, 100)));
        assert_eq!(span([0, 90, 0, 90].into_iter()), (0, 90));
        // The two humps of an S, which are at 1/2 -+ sqrt(3)/6 of the way.
        let (low, high) = span([0, 3000, -3000, 0].into_iter());
        assert!((-867..=-866).contains(&low) && (866..=867).contains(&high));
    }

    #[test]
    fn a_bar_is_in_a_stroke_and_one_that_slants_holds_nothing() {
        let bar = drawing(vec![op(0, false, fill(rect(300, 300, 320, 500)))]);
        let mut whole = scene(&[(Role::Box, rect(280, 100, 340, 140))]);
        assert_eq!(uncovered(&bar, &whole, 0), Some(0));
        whole.strokes.push(Stroke {
            a: at(310, 310),
            b: at(310, 490),
            half: 10,
            parent: None,
            group: 0,
        });
        assert_eq!(uncovered(&bar, &whole, 0), None);
        whole.strokes[0].b = at(311, 490);
        assert_eq!(uncovered(&bar, &whole, 0), Some(0));
    }

    #[test]
    fn only_paper_and_the_backdrops_of_zones_are_held_otherwise() {
        let items = [
            (Role::Box, rect(0, 0, 600, 600)),
            (Role::Box, rect(280, 100, 340, 140)),
        ];
        let past = rect(270, 100, 350, 140);
        let ink = drawing(vec![op(1, false, fill(past))]);
        assert_eq!(uncovered(&ink, &scene(&items), 0), Some(0));
        let paper = drawing(vec![op(1, true, fill(past))]);
        assert_eq!(uncovered(&paper, &scene(&items), 0), None);
        let far = drawing(vec![op(1, true, fill(rect(590, 0, 610, 10)))]);
        assert_eq!(uncovered(&far, &scene(&items), 0), Some(0));
        // A backdrop stays on the canvas, and only the entries of zones are backdrops.
        let zone = |x1| op(0, false, fill(rect(700, 700, x1, 800)));
        let two = drawing(vec![zone(900), zone(900)]);
        assert_eq!(uncovered(&two, &scene(&items), 2), None);
        assert_eq!(uncovered(&two, &scene(&items), 1), Some(1));
        assert_eq!(
            uncovered(&drawing(vec![zone(1001)]), &scene(&items), 1),
            Some(0)
        );
    }
}
