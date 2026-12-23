//! Snapping a figure for one export size ([export RFC, "Snapping"]): the drawing, and the scene
//! that must be checked again beside it.
//!
//! The result is in device pixels, 1024 to a pixel. Edges of boxes, the sides of every stroke,
//! the tips and bases of arrowheads and the baselines of text land on whole pixels, through
//! [`tympan_kernel::snap`]; what is left between them (glyph outlines, symbol shapes, the slopes
//! of an arrowhead) is scaled exactly and not moved.
//!
//! Both functions work from one plan of the routes, so the scene describes what the drawing
//! paints, in the kernel's segment convention:
//!
//! - a leg of a route covers [`snap_span`] of its centre line across, so every leg of one edge
//!   is the same whole number of pixels wide and its centre is on a pixel edge or, for an odd
//!   width, on the middle of a pixel;
//! - at a turn it reaches to the far side of the other leg's span, so the two share the corner
//!   square; at the two ends it stops on the snapped side of the box;
//! - a bend's mark is what [`bends`] gives for the snapped line, or the corner square when the
//!   radius has vanished, so no scene item is lost;
//! - an arrowhead has its tip on the box's snapped side and its base on a pixel edge, both
//!   corners of the base on pixel edges at equal distances from the middle of its line.
//!
//! [export RFC, "Snapping"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md#snapping

use std::collections::BTreeMap;
use std::fmt;

use tympan_kernel::geom::intersects;
use tympan_kernel::snap::{Ratio, ratio, snap, snap_rect, snap_span, snap_width};
use tympan_kernel::{Item, Role, Scene};
use tympan_model::drawing::{Bend, Drawing, Op, OpKind, bends};
use tympan_model::geom::{PathCommand, Point, Rect};
use tympan_model::kit::{Paint, Rgb8, Shape, Stroke};
use tympan_model::text::{FontInstance, Run};

/// The units of a snapped drawing in one device pixel.
pub(crate) const PIXEL: i32 = 1024;

/// The most device pixels on a side of an export.
pub const SIDE_LIMIT: u32 = 16_384;

/// The most device pixels of an export in all.
pub const AREA_LIMIT: u64 = 64_000_000;

/// Why a drawing cannot be exported at a size.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ExportError {
    /// The raster would pass [`SIDE_LIMIT`] or [`AREA_LIMIT`].
    TooLarge {
        /// The width it would have.
        width: u64,
        /// The height it would have.
        height: u64,
    },
    /// The size is too small to draw the figure at: a side would have no pixels, or an
    /// arrowhead would be longer than the leg that carries it.
    TooSmall,
    /// The outlines given have no such glyph.
    MissingOutline {
        /// The cut asked for.
        instance: FontInstance,
        /// The glyph asked for.
        glyph: u16,
    },
    /// The PNG or GIF encoder refused the image.
    Encode(String),
    /// An animation whose frames would pass [`crate::GIF_PIXEL_LIMIT`] in all.
    TooLong {
        /// The frames it would have.
        frames: u64,
    },
}

impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ExportError::TooLarge { width, height } => write!(
                f,
                "the image would be {width} x {height} pixels; the limit is {SIDE_LIMIT} a side \
                 and {AREA_LIMIT} in all"
            ),
            ExportError::TooSmall => f.write_str("the size is too small to draw the figure at"),
            ExportError::MissingOutline { instance, glyph } => write!(
                f,
                "no outline for glyph {glyph} of font {} at weight {}",
                instance.font.0, instance.weight
            ),
            ExportError::Encode(why) => write!(f, "the image could not be encoded: {why}"),
            ExportError::TooLong { frames } => {
                write!(
                    f,
                    "the animation would be {frames} frames, too many at this size"
                )
            }
        }
    }
}

impl std::error::Error for ExportError {}

/// The size in device pixels of a canvas exported `pixels` wide, when it is within the limits.
///
/// # Errors
///
/// [`ExportError::TooSmall`] when a side would have no pixels, [`ExportError::TooLarge`] past a
/// limit.
pub fn size(width: i32, height: i32, pixels: u64) -> Result<(u32, u32), ExportError> {
    let (w, h) = (
        u64::try_from(width).unwrap_or(0),
        u64::try_from(height).unwrap_or(0),
    );
    if w == 0 || pixels == 0 {
        return Err(ExportError::TooSmall);
    }
    // round(h * P / W), ties upward, as the kernel rounds.
    let high = h
        .saturating_mul(pixels)
        .saturating_mul(2)
        .saturating_add(w)
        .checked_div(w.saturating_mul(2))
        .unwrap_or(0);
    let too_large = ExportError::TooLarge {
        width: pixels,
        height: high,
    };
    if pixels > u64::from(SIDE_LIMIT)
        || high > u64::from(SIDE_LIMIT)
        || pixels.saturating_mul(high) > AREA_LIMIT
    {
        return Err(too_large);
    }
    if high == 0 {
        return Err(ExportError::TooSmall);
    }
    match (u32::try_from(pixels), u32::try_from(high)) {
        (Ok(pixels), Ok(high)) => Ok((pixels, high)),
        _ => Err(too_large),
    }
}

/// How one export size maps the drawing's lengths.
#[derive(Clone, Copy)]
struct Scale {
    ratio: Ratio,
    pixels: i32,
    canvas: i32,
}

impl Scale {
    fn new(canvas: i32, height: i32, pixels: i32) -> Result<Scale, ExportError> {
        size(canvas, height, u64::try_from(pixels).unwrap_or(0))?;
        let ratio = ratio(pixels, canvas).ok_or(ExportError::TooSmall)?;
        Ok(Scale {
            ratio,
            pixels,
            canvas,
        })
    }

    /// The pixel edge a coordinate lands on, in units of the snapped drawing.
    fn edge(&self, c: i32) -> i32 {
        snap(c, &self.ratio).saturating_mul(PIXEL)
    }

    fn corner(&self, p: Point) -> Point {
        Point {
            x: self.edge(p.x),
            y: self.edge(p.y),
        }
    }

    fn rect(&self, r: Rect) -> Rect {
        let pixels = snap_rect(&r, &self.ratio);
        Rect {
            x0: pixels.x0.saturating_mul(PIXEL),
            y0: pixels.y0.saturating_mul(PIXEL),
            x1: pixels.x1.saturating_mul(PIXEL),
            y1: pixels.y1.saturating_mul(PIXEL),
        }
    }

    /// A stroke's width: whole pixels, at least one.
    fn stroke(&self, width: i32) -> i32 {
        snap_width(width, &self.ratio).saturating_mul(PIXEL)
    }

    /// A radius: whole pixels, at least one if there was one.
    fn radius(&self, radius: i32) -> i32 {
        self.stroke(radius)
    }

    /// `v * num / den` rounded down, saturating, for a positive `den`.
    fn scaled(v: i32, num: i128, den: i128) -> i32 {
        let product = i128::from(v).saturating_mul(num);
        let quotient = product.checked_div_euclid(den).unwrap_or(0);
        i32::try_from(quotient).unwrap_or(if quotient < 0 { i32::MIN } else { i32::MAX })
    }

    /// The units of a snapped drawing in `canvas` sub-units: `pixels * 1024`.
    fn units(&self) -> i128 {
        i128::from(self.pixels).saturating_mul(i128::from(PIXEL))
    }

    /// A length scaled exactly, to the nearest unit, ties upward.
    fn near(&self, v: i32) -> i32 {
        let twice = self.units().saturating_mul(2);
        let canvas = i128::from(self.canvas);
        let product = i128::from(v).saturating_mul(twice).saturating_add(canvas);
        let quotient = product
            .checked_div_euclid(canvas.saturating_mul(2))
            .unwrap_or(0);
        i32::try_from(quotient).unwrap_or(if quotient < 0 { i32::MIN } else { i32::MAX })
    }

    fn near_point(&self, p: Point) -> Point {
        Point {
            x: self.near(p.x),
            y: self.near(p.y),
        }
    }
}

/// One leg of a snapped route.
#[derive(Clone, Copy)]
struct Leg {
    horizontal: bool,
    /// Whether it runs towards larger coordinates.
    forward: bool,
    /// The sides of the stroke across the line.
    low: i32,
    high: i32,
}

impl Leg {
    fn centre(self) -> i32 {
        // Both are whole pixels, so the sum is even.
        self.low.saturating_add(self.high) >> 1
    }

    fn along(self, p: Point) -> i32 {
        if self.horizontal { p.x } else { p.y }
    }

    fn at(self, along: i32, across: i32) -> Point {
        if self.horizontal {
            Point {
                x: along,
                y: across,
            }
        } else {
            Point {
                x: across,
                y: along,
            }
        }
    }
}

/// A route on the pixel grid.
struct Line {
    legs: Vec<Leg>,
    /// The drawn corners, ends included.
    points: Vec<Point>,
    /// Where each leg's strip ends along itself: under an arrowhead, at its tip.
    ends: Vec<(i32, i32)>,
    width: i32,
    radius: i32,
}

/// An arrowhead on the pixel grid.
struct Head {
    points: Vec<Point>,
}

/// Every route and arrowhead of a drawing, by the index of its entry.
struct Plan {
    lines: BTreeMap<usize, Line>,
    heads: BTreeMap<usize, Head>,
}

/// An arrowhead as layout draws it: the tip and the two corners of its base.
fn head_of(points: &[Point]) -> Option<(Point, Point, Point, Point)> {
    let [tip, one, two] = points else {
        return None;
    };
    let middle = |a: i32, b: i32| {
        let sum = i64::from(a).saturating_add(i64::from(b));
        (sum & 1 == 0)
            .then(|| i32::try_from(sum >> 1).ok())
            .flatten()
    };
    let base = Point {
        x: middle(one.x, two.x)?,
        y: middle(one.y, two.y)?,
    };
    ((base.x == tip.x) != (base.y == tip.y)).then_some((*tip, *one, *two, base))
}

fn plan(drawing: &Drawing, scale: &Scale) -> Result<Plan, ExportError> {
    let mut heads = BTreeMap::new();
    let mut lines = BTreeMap::new();
    for (n, op) in drawing.ops.iter().enumerate() {
        let OpKind::Route {
            points,
            radius,
            width,
            ..
        } = &op.kind
        else {
            continue;
        };
        let Some(last) = points.last() else {
            continue;
        };
        // The head this line stops at.
        let head = drawing.ops.iter().enumerate().find_map(|(m, other)| {
            let OpKind::Polygon { points, .. } = &other.kind else {
                return None;
            };
            head_of(points)
                .filter(|(.., base)| base == last)
                .map(|head| (m, head))
        });
        let line = line(points, *radius, *width, head.map(|(_, h)| h), scale)?;
        if let Some((m, painted)) = head.zip(line.1).map(|((m, _), h)| (m, h)) {
            heads.insert(m, painted);
        }
        lines.insert(n, line.0);
    }
    Ok(Plan { lines, heads })
}

fn line(
    points: &[Point],
    radius: i32,
    width: i32,
    head: Option<(Point, Point, Point, Point)>,
    scale: &Scale,
) -> Result<(Line, Option<Head>), ExportError> {
    let mut legs = Vec::new();
    for (from, to) in points.iter().zip(points.iter().skip(1)) {
        let horizontal = from.y == to.y && from.x != to.x;
        let (centre, forward) = if horizontal {
            (from.y, to.x > from.x)
        } else {
            (from.x, to.y > from.y)
        };
        let (low, high) = snap_span(centre, width, &scale.ratio);
        legs.push(Leg {
            horizontal,
            forward,
            low: low.saturating_mul(PIXEL),
            high: high.saturating_mul(PIXEL),
        });
    }
    let (Some(first), Some(last), Some(start), Some(end)) = (
        legs.first().copied(),
        legs.last().copied(),
        points.first().copied(),
        points.last().copied(),
    ) else {
        let line = Line {
            legs,
            points: points.iter().map(|&p| scale.corner(p)).collect(),
            ends: Vec::new(),
            width: scale.stroke(width),
            radius: scale.radius(radius),
        };
        return Ok((line, None));
    };

    let mut snapped = vec![first.at(scale.edge(first.along(start)), first.centre())];
    for (before, after) in legs.iter().zip(legs.iter().skip(1)) {
        // The corner is where the two centre lines meet.
        snapped.push(before.at(after.centre(), before.centre()));
    }
    let mut tip_along = scale.edge(last.along(end));
    let mut end_along = tip_along;
    let mut painted = None;
    if let Some((tip, one, two, base)) = head {
        tip_along = scale.edge(last.along(tip));
        let length = scale.stroke(
            last.along(tip)
                .saturating_sub(last.along(base))
                .saturating_abs(),
        );
        // A head one pixel long is a tick: it no longer says which way the edge goes.
        if length < PIXEL.saturating_mul(2) {
            return Err(ExportError::TooSmall);
        }
        let ahead = last.along(tip) > last.along(base);
        end_along = if ahead {
            tip_along.saturating_sub(length)
        } else {
            tip_along.saturating_add(length)
        };
        // The base's corners stand on pixel edges: half the line's width and then whole pixels.
        let across = |p: Point| if last.horizontal { p.y } else { p.x };
        let half = last.high.saturating_sub(last.low) >> 1;
        let reach = scale.near(across(one).saturating_sub(across(base)).saturating_abs());
        let beyond = reach
            .saturating_sub(half)
            .saturating_add(PIXEL >> 1)
            .checked_div_euclid(PIXEL)
            .unwrap_or(0)
            .max(1)
            .saturating_mul(PIXEL);
        let out = half.saturating_add(beyond);
        let wing = |p: Point| {
            let side = if across(p) < across(base) {
                last.centre().saturating_sub(out)
            } else {
                last.centre().saturating_add(out)
            };
            last.at(end_along, side)
        };
        painted = Some(Head {
            points: vec![last.at(tip_along, last.centre()), wing(one), wing(two)],
        });
    }
    snapped.push(last.at(end_along, last.centre()));

    let mut ends = Vec::new();
    for (n, leg) in legs.iter().enumerate() {
        let near = match n.checked_sub(1).and_then(|m| legs.get(m)) {
            // At a turn the strip reaches the far side of the other leg.
            Some(other) if leg.forward => other.low,
            Some(other) => other.high,
            None => snapped.first().map_or(0, |&p| leg.along(p)),
        };
        let far = match legs.get(n.saturating_add(1)) {
            Some(other) if leg.forward => other.high,
            Some(other) => other.low,
            None => tip_along,
        };
        ends.push((near, far));
    }

    // The line, without its head, must still run the right way to its end.
    let before = snapped.iter().rev().nth(1).map_or(0, |&p| last.along(p));
    let runs = if last.forward {
        end_along > before
    } else {
        end_along < before
    };
    if painted.is_some() && !runs {
        return Err(ExportError::TooSmall);
    }
    let line = Line {
        legs,
        points: snapped,
        ends,
        width: scale.stroke(width),
        radius: scale.radius(radius),
    };
    Ok((line, painted))
}

/// The drawing on the grid of an export `pixels` device pixels wide of a canvas `canvas_width`
/// sub-units wide. The result's unit is a device pixel, 1024 to a pixel.
///
/// # Errors
///
/// [`ExportError::TooLarge`] past a limit, [`ExportError::TooSmall`] when the figure cannot be
/// drawn so small.
pub fn snapped(drawing: &Drawing, canvas_width: i32, pixels: i32) -> Result<Drawing, ExportError> {
    let scale = Scale::new(canvas_width, drawing.height, pixels)?;
    let plan = plan(drawing, &scale)?;
    let shifts = shifts(drawing, &scale);
    let ops = drawing
        .ops
        .iter()
        .enumerate()
        .map(|(n, op)| Op {
            item: op.item,
            kind: snapped_op(n, op, &plan, &shifts, &scale),
        })
        .collect();
    Ok(Drawing {
        width: scale.edge(drawing.width),
        height: scale.edge(drawing.height),
        background: drawing.background,
        ops,
    })
}

/// The ink of each text block, by its item, on whatever grid its drawing is.
fn text_ink(ops: &[Op]) -> BTreeMap<usize, Rect> {
    let mut ink: BTreeMap<usize, Rect> = BTreeMap::new();
    for op in ops {
        let OpKind::Glyphs { run, origin, .. } = &op.kind else {
            continue;
        };
        let r = run.ink;
        if r.x0 >= r.x1 || r.y0 >= r.y1 {
            continue;
        }
        let placed = Rect {
            x0: origin.x.saturating_add(r.x0),
            y0: origin.y.saturating_add(r.y0),
            x1: origin.x.saturating_add(r.x1),
            y1: origin.y.saturating_add(r.y1),
        };
        ink.entry(op.item)
            .and_modify(|all| *all = union(*all, placed))
            .or_insert(placed);
    }
    ink
}

/// How far each text block moves to put its left side on a pixel edge, by its item.
fn shifts(drawing: &Drawing, scale: &Scale) -> BTreeMap<usize, i32> {
    let mut left: BTreeMap<usize, i32> = BTreeMap::new();
    for op in &drawing.ops {
        if let OpKind::Glyphs { origin, .. } = &op.kind {
            let x = left.entry(op.item).or_insert(origin.x);
            *x = (*x).min(origin.x);
        }
    }
    left.into_iter()
        .map(|(item, x)| (item, scale.edge(x).saturating_sub(scale.near(x))))
        .collect()
}

fn snapped_op(
    n: usize,
    op: &Op,
    plan: &Plan,
    shifts: &BTreeMap<usize, i32>,
    scale: &Scale,
) -> OpKind {
    match &op.kind {
        OpKind::Rect {
            rect,
            radius,
            fill,
            stroke,
        } => OpKind::Rect {
            rect: scale.rect(*rect),
            radius: scale.radius(*radius),
            fill: *fill,
            stroke: stroke.map(|s| Stroke {
                color: s.color,
                width: scale.stroke(s.width),
            }),
        },
        OpKind::Route {
            points,
            radius,
            width,
            color,
        } => {
            let line = plan.lines.get(&n);
            OpKind::Route {
                points: line.map_or_else(
                    || points.iter().map(|&p| scale.corner(p)).collect(),
                    |l| l.points.clone(),
                ),
                radius: line.map_or_else(|| scale.radius(*radius), |l| l.radius),
                width: line.map_or_else(|| scale.stroke(*width), |l| l.width),
                color: *color,
            }
        }
        OpKind::Polygon { points, fill } => OpKind::Polygon {
            points: plan.heads.get(&n).map_or_else(
                || points.iter().map(|&p| scale.corner(p)).collect(),
                |h| h.points.clone(),
            ),
            fill: *fill,
        },
        OpKind::Glyphs { run, origin, color } => OpKind::Glyphs {
            run: scaled_run(run, scale),
            origin: Point {
                x: scale
                    .near(origin.x)
                    .saturating_add(shifts.get(&op.item).copied().unwrap_or(0)),
                // Every baseline on a pixel edge.
                y: scale.edge(origin.y),
            },
            color: *color,
        },
        // A symbol moves as a block: its origin onto the grid, its shapes scaled.
        OpKind::Symbol { origin, shapes } => OpKind::Symbol {
            origin: scale.corner(*origin),
            shapes: shapes.iter().map(|s| scaled_shape(s, scale)).collect(),
        },
    }
}

/// A line of text at the export's size. Its glyphs stay in font units, so their places relative
/// to each other do not change; the ink is that of the size drawn, rounded outward.
fn scaled_run(run: &Run, scale: &Scale) -> Run {
    let size = scale.near(run.size).max(1);
    let (num, den) = (i128::from(size), i128::from(run.size.max(1)));
    let down = |v: i32| Scale::scaled(v, num, den);
    let up = |v: i32| Scale::scaled(v.saturating_neg(), num, den).saturating_neg();
    Run {
        text: run.text.clone(),
        instance: run.instance,
        upem: run.upem,
        size,
        glyphs: run.glyphs.clone(),
        advance: up(run.advance),
        ascent: up(run.ascent),
        descent: up(run.descent),
        ink: Rect {
            x0: down(run.ink.x0),
            y0: down(run.ink.y0),
            x1: up(run.ink.x1),
            y1: up(run.ink.y1),
        },
    }
}

fn scaled_shape(shape: &Shape<Rgb8>, scale: &Scale) -> Shape<Rgb8> {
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
    }
}

/// What the text and the box of each item paint, on the grid.
struct Painted {
    /// The ink of each label, by item.
    ink: BTreeMap<usize, Rect>,
    /// The inside of the border of each box, by item.
    inside: BTreeMap<usize, Rect>,
}

fn union(a: Rect, b: Rect) -> Rect {
    Rect {
        x0: a.x0.min(b.x0),
        y0: a.y0.min(b.y0),
        x1: a.x1.max(b.x1),
        y1: a.y1.max(b.y1),
    }
}

/// The common part, or a rectangle without area inside `a` when there is none.
fn clipped(a: Rect, b: Rect) -> Rect {
    let x0 = a.x0.max(b.x0);
    let y0 = a.y0.max(b.y0);
    Rect {
        x0,
        y0,
        x1: a.x1.min(b.x1).max(x0),
        y1: a.y1.min(b.y1).max(y0),
    }
}

fn grown(r: Rect, by: i32) -> Rect {
    Rect {
        x0: r.x0.saturating_sub(by),
        y0: r.y0.saturating_sub(by),
        x1: r.x1.saturating_add(by),
        y1: r.y1.saturating_add(by),
    }
}

fn painted(drawing_px: &Drawing) -> Painted {
    let mut inside = BTreeMap::new();
    for op in &drawing_px.ops {
        if let OpKind::Rect { rect, stroke, .. } = &op.kind {
            let border = stroke.map_or(0, |s| s.width);
            // The first is the box's frame.
            inside
                .entry(op.item)
                .or_insert_with(|| grown(*rect, border.saturating_neg()));
        }
    }
    Painted {
        ink: text_ink(&drawing_px.ops),
        inside,
    }
}

/// The scene of the snapped drawing, to be checked again. `scene` and `drawing` are the figure's
/// own; `drawing_px` is [`snapped`] of that drawing for the same size.
///
/// - A box is its snapped rectangle, and every segment, bend and arrowhead what the snapped
///   drawing paints.
/// - A label's `rect` is the ink of its moved and scaled text, rounded outward. Its room is its
///   snapped slot, widened by the up to one pixel the two roundings can part ink and slot by,
///   and never past the inside of its box's border, so text pushed onto a border is G004.
/// - The clearance is rounded down to whole pixels: two boxes that kept it keep that much.
///
/// # Errors
///
/// As [`snapped`].
pub fn snapped_scene(
    scene: &Scene,
    drawing: &Drawing,
    drawing_px: &Drawing,
    pixels: i32,
) -> Result<Scene, ExportError> {
    let scale = Scale::new(drawing.width, drawing.height, pixels)?;
    let plan = plan(drawing, &scale)?;
    let painted = painted(drawing_px);
    let mut items: Vec<Item> = scene
        .items
        .iter()
        .enumerate()
        .map(|(n, item)| {
            let rect = scale.rect(item.rect);
            if item.role != Role::Label {
                // A box keeps the inside of the border it is painted with.
                let slot = match painted.inside.get(&n) {
                    Some(&inner) if item.role == Role::Box => clipped(rect, inner),
                    _ => rect,
                };
                return Item {
                    rect,
                    slot,
                    ..*item
                };
            }
            let ink = painted.ink.get(&n).copied().unwrap_or(rect);
            let slot = scale.rect(item.slot);
            let mut room = union(slot, clipped(ink, grown(slot, PIXEL)));
            if let Some(inner) = item.parent.and_then(|p| painted.inside.get(&p)) {
                room = clipped(room, *inner);
            }
            Item {
                rect: ink,
                slot: room,
                ..*item
            }
        })
        .collect();
    part_rooms(scene, &mut items);
    for (n, op) in drawing.ops.iter().enumerate() {
        if let (OpKind::Route { .. }, Some(line)) = (&op.kind, plan.lines.get(&n)) {
            for (i, rect) in strips(line, op) {
                put(&mut items, i, rect);
            }
        }
        if let Some(head) = plan.heads.get(&n) {
            let bounds = head.points.iter().map(|p| Rect {
                x0: p.x,
                y0: p.y,
                x1: p.x,
                y1: p.y,
            });
            if let Some(rect) = bounds.reduce(union) {
                put(&mut items, op.item, rect);
            }
        }
    }
    let clearance = Scale::scaled(
        scene.clearance,
        i128::from(pixels),
        i128::from(drawing.width),
    );
    Ok(Scene {
        canvas: scale.rect(scene.canvas),
        clearance: clearance.saturating_mul(PIXEL),
        items,
        edges: scene.edges.clone(),
        allows: scene.allows.clone(),
    })
}

/// Two labels' rooms that were one above the other and apart, a label's and a note's, can come
/// to overlap by a fraction of a pixel though their inks stay apart: the boundary between them
/// is then drawn between the two inks. Inks that meet are left to meet, which is G005.
fn part_rooms(scene: &Scene, items: &mut [Item]) {
    let labels: Vec<usize> = (0..items.len())
        .filter(|&n| scene.items.get(n).is_some_and(|i| i.role == Role::Label))
        .collect();
    for &i in &labels {
        for &j in &labels {
            let (Some(a), Some(b)) = (scene.items.get(i), scene.items.get(j)) else {
                continue;
            };
            let (upper, lower) = (union(a.rect, a.slot), union(b.rect, b.slot));
            if i == j || upper.y1 > lower.y0 {
                continue;
            }
            let (Some(&above), Some(&below)) = (items.get(i), items.get(j)) else {
                continue;
            };
            let room = |item: Item| union(item.rect, item.slot);
            if above.rect.y1 > below.rect.y0 || !intersects(room(above), room(below)) {
                continue;
            }
            let boundary = below.slot.y0.max(above.rect.y1).min(below.rect.y0);
            if let Some(item) = items.get_mut(i) {
                item.slot.y1 = boundary.max(item.slot.y0);
            }
            if let Some(item) = items.get_mut(j) {
                item.slot.y0 = boundary.min(item.slot.y1);
            }
        }
    }
}

fn put(items: &mut [Item], n: usize, rect: Rect) {
    if let Some(item) = items.get_mut(n) {
        item.rect = rect;
        item.slot = rect;
    }
}

/// The rectangles of a route's legs and bends, with the items they are.
fn strips(line: &Line, op: &Op) -> Vec<(usize, Rect)> {
    let mut all = Vec::new();
    for (leg, &(a, b)) in line.legs.iter().zip(&line.ends) {
        let (from, to) = (leg.at(a.min(b), leg.low), leg.at(a.max(b), leg.high));
        all.push(Rect {
            x0: from.x,
            y0: from.y,
            x1: to.x,
            y1: to.y,
        });
    }
    let OpKind::Route {
        points,
        radius,
        width,
        ..
    } = &op.kind
    else {
        return Vec::new();
    };
    let now = bends(&line.points, line.radius, line.width);
    let corners = line.legs.iter().zip(line.legs.iter().skip(1));
    for ((was, bend), (before, after)) in
        bends(points, *radius, *width).iter().zip(now).zip(corners)
    {
        if was.is_none() {
            continue;
        }
        let (across, down) = if before.horizontal {
            (before, after)
        } else {
            (after, before)
        };
        let square = Rect {
            x0: down.low,
            y0: across.low,
            x1: down.high,
            y1: across.high,
        };
        all.push(bend.map_or(square, |b: Bend| b.ink));
    }
    (op.item..).zip(all).collect()
}
