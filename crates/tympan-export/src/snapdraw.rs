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

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use tympan_kernel::geom::intersects;
use tympan_kernel::snap::{Ratio, ratio, snap, snap_rect, snap_span, snap_width};
use tympan_kernel::{Item, Role, Scene};
use tympan_model::border::{Broken, join};
use tympan_model::drawing::{
    Bend, CROSSING_GAP, Dash, Drawing, Op, OpKind, Stem, apply_crossings, bends, has_crossings,
};
use tympan_model::geom::{PathCommand, Point, Rect};
use tympan_model::head::{HeadKind, HeadSize};
use tympan_model::kit::{Paint, Rgb8, Shape, Stroke};
use tympan_model::text::{FontInstance, Heights, Line as Shaped, Part, Run};

/// The units of a snapped drawing in one device pixel.
pub(crate) const PIXEL: i32 = 1024;

/// Half a device pixel: the most a fitted height is over its unfitted one.
const HALF: i32 = PIXEL >> 1;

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

    /// A dash and its gap: whole pixels each, at least one, with ends on pixel edges.
    fn dash(&self, dash: Dash) -> Dash {
        Dash {
            on: self.stroke(dash.on),
            off: self.stroke(dash.off),
            grid: PIXEL,
        }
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

/// An arrowhead on the pixel grid: the filled triangle's corners, or another head's measures.
struct Head {
    points: Vec<Point>,
    other: Option<(Point, HeadSize)>,
}

/// An arrowhead as layout draws it, at one end of a route.
#[derive(Clone, Copy)]
struct Drawn {
    /// Its entry.
    entry: usize,
    tip: Point,
    /// Where its line stops.
    stop: Point,
    /// The way it points: one of the two is zero.
    towards: (i32, i32),
    form: Form,
}

#[derive(Clone, Copy)]
enum Form {
    /// The corners of a filled triangle beside its tip.
    Triangle(Point, Point),
    Other(HeadKind, HeadSize),
}

/// Every route and arrowhead of a drawing, by the index of its entry.
struct Plan {
    lines: BTreeMap<usize, Line>,
    heads: BTreeMap<usize, Head>,
    /// The heights of the level rules, in the figure.
    rules: BTreeSet<i32>,
}

/// An entry as the head of the line that stops at `end`.
fn head_at(entry: usize, op: &Op, end: Point) -> Option<Drawn> {
    let drawn = match &op.kind {
        OpKind::Polygon { points, .. } => {
            let [tip, one, two] = points.as_slice() else {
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
            ((base.x == tip.x) != (base.y == tip.y)).then_some(())?;
            Drawn {
                entry,
                tip: *tip,
                stop: base,
                towards: (
                    tip.x.saturating_sub(base.x).signum(),
                    tip.y.saturating_sub(base.y).signum(),
                ),
                form: Form::Triangle(*one, *two),
            }
        }
        OpKind::Head {
            kind,
            tip,
            direction: (dx, dy),
            size,
            ..
        } => {
            let inset = kind.inset(*size);
            Drawn {
                entry,
                tip: *tip,
                stop: Point {
                    x: tip.x.saturating_sub(dx.saturating_mul(inset)),
                    y: tip.y.saturating_sub(dy.saturating_mul(inset)),
                },
                towards: (*dx, *dy),
                form: Form::Other(*kind, *size),
            }
        }
        OpKind::Rect { .. }
        | OpKind::Outline { .. }
        | OpKind::Route { .. }
        | OpKind::Curve { .. }
        | OpKind::Glyphs { .. }
        | OpKind::Rule { .. }
        | OpKind::Line { .. }
        | OpKind::Dot { .. }
        | OpKind::Area { .. }
        | OpKind::Symbol { .. } => return None,
    };
    (drawn.stop == end).then_some(drawn)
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
        let (Some(&first), Some(&last)) = (points.first(), points.last()) else {
            continue;
        };
        // The heads this line stops at: layout writes them after their line, its own first.
        let head = |end: Point| {
            drawing
                .ops
                .iter()
                .enumerate()
                .skip(n.saturating_add(1))
                .take(2)
                .find_map(|(m, other)| head_at(m, other, end))
        };
        let ends = [head(last), head(first)];
        let (line, painted) = line(points, *radius, *width, ends, scale)?;
        for (drawn, painted) in ends.iter().zip(painted) {
            if let (Some(drawn), Some(painted)) = (drawn, painted) {
                heads.insert(drawn.entry, painted);
            }
        }
        lines.insert(n, line);
    }
    let rule = |op: &Op| match &op.kind {
        OpKind::Rule { from, to, .. } if from.y == to.y => Some(from.y),
        OpKind::Rule { .. }
        | OpKind::Line { .. }
        | OpKind::Area { .. }
        | OpKind::Dot { .. }
        | OpKind::Rect { .. }
        | OpKind::Route { .. }
        | OpKind::Curve { .. }
        | OpKind::Head { .. }
        | OpKind::Polygon { .. }
        | OpKind::Glyphs { .. }
        | OpKind::Outline { .. }
        | OpKind::Symbol { .. } => None,
    };
    let rules = drawing.ops.iter().filter_map(rule).collect();
    Ok(Plan {
        lines,
        heads,
        rules,
    })
}

/// A head on the grid at one end of a line whose last leg there is `leg`: where its line stops,
/// its tip along the leg, and what is painted. `ahead` is whether the head points towards
/// larger coordinates.
fn snapped_head(drawn: Drawn, leg: Leg, scale: &Scale) -> Result<(i32, i32, Head), ExportError> {
    let tip_along = scale.edge(leg.along(drawn.tip));
    let (dx, dy) = drawn.towards;
    let ahead = if leg.horizontal { dx } else { dy } > 0;
    let back = |by: i32| {
        if ahead {
            tip_along.saturating_sub(by)
        } else {
            tip_along.saturating_add(by)
        }
    };
    let across = |p: Point| if leg.horizontal { p.y } else { p.x };
    let half = leg.high.saturating_sub(leg.low) >> 1;
    // How far the head reaches to a side: half the line's width and then whole pixels.
    let out = |reach: i32| {
        let beyond = reach
            .saturating_sub(half)
            .saturating_add(PIXEL >> 1)
            .checked_div_euclid(PIXEL)
            .unwrap_or(0)
            .max(1)
            .saturating_mul(PIXEL);
        half.saturating_add(beyond)
    };
    let whole = |length: i32| {
        let length = scale.stroke(length);
        // A head one pixel long is a tick: it no longer says which way the edge goes.
        if length < PIXEL.saturating_mul(2) {
            Err(ExportError::TooSmall)
        } else {
            Ok(length)
        }
    };
    let tip = leg.at(tip_along, leg.centre());
    match drawn.form {
        Form::Triangle(one, two) => {
            let base = drawn.stop;
            let length = whole(
                leg.along(drawn.tip)
                    .saturating_sub(leg.along(base))
                    .saturating_abs(),
            )?;
            let stop = back(length);
            let out = out(scale.near(across(one).saturating_sub(across(base)).saturating_abs()));
            let wing = |p: Point| {
                let side = if across(p) < across(base) {
                    leg.centre().saturating_sub(out)
                } else {
                    leg.centre().saturating_add(out)
                };
                leg.at(stop, side)
            };
            let painted = Head {
                points: vec![tip, wing(one), wing(two)],
                other: None,
            };
            Ok((stop, tip_along, painted))
        }
        Form::Other(kind, size) => {
            let size = HeadSize {
                length: whole(size.length)?,
                width: out(scale.near(size.width >> 1)).saturating_mul(2),
                stroke: scale.stroke(size.stroke),
            };
            // The line stops on a pixel edge.
            let inset = kind
                .inset(size)
                .saturating_add(PIXEL >> 1)
                .checked_div(PIXEL)
                .unwrap_or(0)
                .saturating_mul(PIXEL);
            let reach = size.width >> 1;
            let painted = Head {
                points: vec![
                    leg.at(tip_along, leg.centre().saturating_sub(reach)),
                    leg.at(back(size.length), leg.centre().saturating_add(reach)),
                ],
                other: Some((tip, size)),
            };
            Ok((back(inset), tip_along, painted))
        }
    }
}

/// Where a point of a route lies on the route snapped: on the centre line of its leg, and on a
/// pixel edge along it, kept clear of the leg's snapped bends.
fn on_line(points: &[Point], line: &Line, at: Point, scale: &Scale) -> Point {
    let holds = |(from, to): (&Point, &Point)| {
        from.x.min(to.x) <= at.x
            && at.x <= from.x.max(to.x)
            && from.y.min(to.y) <= at.y
            && at.y <= from.y.max(to.y)
    };
    let found = points
        .iter()
        .zip(points.iter().skip(1))
        .position(holds)
        .and_then(|n| Some((n, line.legs.get(n)?)));
    let Some((n, leg)) = found else {
        return scale.corner(at);
    };
    let raw = scale.edge(leg.along(at));
    let turns = bends(&line.points, line.radius, line.width);
    let (Some(&a), Some(&b)) = (line.points.get(n), line.points.get(n.saturating_add(1))) else {
        return leg.at(raw, leg.centre());
    };
    let (start, end) = (leg.along(a), leg.along(b));
    let mut low = start.min(end);
    let mut high = start.max(end);
    // Keep the colour cut on the straight stretch between any snapped bends of this leg.
    if let Some(prev) = n
        .checked_sub(1)
        .and_then(|i| turns.get(i))
        .copied()
        .flatten()
    {
        let leave = leg.along(prev.leave);
        if leg.forward {
            low = low.max(leave);
        } else {
            high = high.min(leave);
        }
    }
    if let Some(next) = turns.get(n).copied().flatten() {
        let enter = leg.along(next.enter);
        if leg.forward {
            high = high.min(enter);
        } else {
            low = low.max(enter);
        }
    }
    let clamped = if low <= high {
        raw.clamp(low, high)
    } else {
        raw
    };
    leg.at(clamped, leg.centre())
}

/// A route on the grid, with the heads at its end and its start as they are painted.
fn line(
    points: &[Point],
    radius: i32,
    width: i32,
    [end_head, start_head]: [Option<Drawn>; 2],
    scale: &Scale,
) -> Result<(Line, [Option<Head>; 2]), ExportError> {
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
        return Ok((line, [None, None]));
    };

    // Each end: where the drawn line stops, how far its strip goes, and the head there.
    let at_end = |drawn: Option<Drawn>, leg: Leg, at: Point| {
        Ok::<_, ExportError>(match drawn {
            Some(drawn) => {
                let (stop, tip, head) = snapped_head(drawn, leg, scale)?;
                (stop, tip, Some(head))
            }
            None => {
                let along = scale.edge(leg.along(at));
                (along, along, None)
            }
        })
    };
    let (start_stop, start_tip, start_painted) = at_end(start_head, first, start)?;
    let (end_stop, end_tip, end_painted) = at_end(end_head, last, end)?;

    let mut snapped = vec![first.at(start_stop, first.centre())];
    for (before, after) in legs.iter().zip(legs.iter().skip(1)) {
        // The corner is where the two centre lines meet.
        snapped.push(before.at(after.centre(), before.centre()));
    }
    snapped.push(last.at(end_stop, last.centre()));

    let mut ends = Vec::new();
    for (n, leg) in legs.iter().enumerate() {
        let near = match n.checked_sub(1).and_then(|m| legs.get(m)) {
            // At a turn the strip reaches the far side of the other leg.
            Some(other) if leg.forward => other.low,
            Some(other) => other.high,
            None => start_tip,
        };
        let far = match legs.get(n.saturating_add(1)) {
            Some(other) if leg.forward => other.high,
            Some(other) => other.low,
            None => end_tip,
        };
        ends.push((near, far));
    }

    // The line, without its heads, must still run the right way from end to end.
    let runs = |leg: Leg, from: i32, to: i32| if leg.forward { to > from } else { to < from };
    let before = snapped.iter().rev().nth(1).map_or(0, |&p| last.along(p));
    let after = snapped.get(1).map_or(0, |&p| first.along(p));
    if (end_painted.is_some() && !runs(last, before, end_stop))
        || (start_painted.is_some() && !runs(first, start_stop, after))
    {
        return Err(ExportError::TooSmall);
    }
    let line = Line {
        legs,
        points: snapped,
        ends,
        width: scale.stroke(width),
        radius: scale.radius(radius),
    };
    Ok((line, [end_painted, start_painted]))
}

/// The height on the grid of a level edge that lies on a rule, one of those at `rules`: the
/// middle of the rule as it is drawn there. The foot of a layer in a stack lies on none.
fn level_foot(edge: &[Point], rules: &BTreeSet<i32>, scale: &Scale) -> Option<i32> {
    let first = edge.first()?;
    let level = rules.contains(&first.y) && edge.iter().all(|p| p.y == first.y);
    level.then(|| {
        let (low, high) = snap_span(first.y, PIXEL, &scale.ratio);
        low.saturating_add(high).saturating_mul(PIXEL) >> 1
    })
}

/// An edge of an area: its ends on whole pixels across, every other point where it is.
fn scaled_edge(edge: &[Point], level: Option<i32>, scale: &Scale) -> Vec<Point> {
    let last = edge.len().saturating_sub(1);
    let point = |(n, p): (usize, &Point)| Point {
        x: if n == 0 || n == last {
            scale.edge(p.x)
        } else {
            scale.near(p.x)
        },
        y: level.unwrap_or_else(|| scale.near(p.y)),
    };
    edge.iter().enumerate().map(point).collect()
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
    let baselines = baselines(drawing, &scale);
    let mut ops: Vec<Op> = drawing
        .ops
        .iter()
        .enumerate()
        .map(|(n, op)| Op {
            item: op.item,
            parts: op.parts,
            kind: snapped_op(n, op, &plan, (&shifts, &baselines), &scale),
        })
        .collect();
    // Lines end where they do on the grid.
    join(&mut ops);
    if has_crossings(&drawing.ops) {
        apply_crossings(&mut ops, scale.near(CROSSING_GAP));
    }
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
        let Some(placed) = glyph_ink(op) else {
            continue;
        };
        ink.entry(op.item)
            .and_modify(|all| *all = union(*all, placed))
            .or_insert(placed);
    }
    ink
}

/// Where the glyphs of one line paint, if they paint.
#[must_use]
pub fn glyph_ink(op: &Op) -> Option<Rect> {
    let OpKind::Glyphs { line, origin, .. } = &op.kind else {
        return None;
    };
    let r = line.ink;
    (r.x0 < r.x1 && r.y0 < r.y1).then(|| Rect {
        x0: origin.x.saturating_add(r.x0),
        y0: origin.y.saturating_add(r.y0),
        x1: origin.x.saturating_add(r.x1),
        y1: origin.y.saturating_add(r.y1),
    })
}

/// A rectangle containing the ink of a symbol: its points, control points included, and half of
/// each stroke beyond them.
#[must_use]
pub fn symbol_ink(op: &Op) -> Option<Rect> {
    let OpKind::Symbol { origin, shapes } = &op.kind else {
        return None;
    };
    shapes
        .iter()
        .filter_map(|shape| shape_ink(*origin, shape))
        .reduce(|a, b| Rect {
            x0: a.x0.min(b.x0),
            y0: a.y0.min(b.y0),
            x1: a.x1.max(b.x1),
            y1: a.y1.max(b.y1),
        })
}

fn shape_ink(origin: Point, shape: &Shape<Rgb8>) -> Option<Rect> {
    let reach = shape.stroke.map_or(0, |s| s.width.saturating_add(1) >> 1);
    shape
        .path
        .iter()
        .flat_map(|command| match *command {
            PathCommand::MoveTo(p) | PathCommand::LineTo(p) => [Some(p), None, None],
            PathCommand::QuadTo(c, p) => [Some(c), Some(p), None],
            PathCommand::CubicTo(a, b, p) => [Some(a), Some(b), Some(p)],
            PathCommand::Close => [None, None, None],
        })
        .flatten()
        .map(|p| {
            let (x, y) = (origin.x.saturating_add(p.x), origin.y.saturating_add(p.y));
            Rect {
                x0: x.saturating_sub(reach),
                y0: y.saturating_sub(reach),
                x1: x.saturating_add(reach),
                y1: y.saturating_add(reach),
            }
        })
        .reduce(|a, b| Rect {
            x0: a.x0.min(b.x0),
            y0: a.y0.min(b.y0),
            x1: a.x1.max(b.x1),
            y1: a.y1.max(b.y1),
        })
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

/// The baseline of each line of text, by its entry: its own on a pixel edge. A line that the
/// rounding would bring onto the line of its block above, though their inks were apart, goes
/// down by the whole pixels that part them again.
fn baselines(drawing: &Drawing, scale: &Scale) -> BTreeMap<usize, i32> {
    let mut baselines = BTreeMap::new();
    // By item, where the last line's ink ended: in the figure and on the grid.
    let mut above: BTreeMap<usize, (i32, i32)> = BTreeMap::new();
    for (n, op) in drawing.ops.iter().enumerate() {
        let OpKind::Glyphs { line, origin, .. } = &op.kind else {
            continue;
        };
        if line.ink.x0 >= line.ink.x1 || line.ink.y0 >= line.ink.y1 {
            continue;
        }
        let ink = scaled_line(line, scale).ink;
        let mut y = scale.edge(origin.y);
        if let Some(&(end, snapped_end)) = above.get(&op.item)
            && end < origin.y.saturating_add(line.ink.y0)
        {
            let over = snapped_end.saturating_sub(y.saturating_add(ink.y0));
            if over >= 0 {
                let pixels = over.checked_div(PIXEL).unwrap_or(0).saturating_add(1);
                y = y.saturating_add(pixels.saturating_mul(PIXEL));
            }
        }
        baselines.insert(n, y);
        let ends = (
            origin.y.saturating_add(line.ink.y1),
            y.saturating_add(ink.y1),
        );
        above.insert(op.item, ends);
    }
    baselines
}

fn snapped_op(
    n: usize,
    op: &Op,
    plan: &Plan,
    (shifts, baselines): (&BTreeMap<usize, i32>, &BTreeMap<usize, i32>),
    scale: &Scale,
) -> OpKind {
    match &op.kind {
        OpKind::Rect {
            rect,
            radius,
            fill,
            stroke,
            dash,
            ..
        } => OpKind::Rect {
            rect: scale.rect(*rect),
            radius: scale.radius(*radius),
            fill: *fill,
            stroke: stroke.map(|s| Stroke {
                color: s.color,
                width: scale.stroke(s.width),
            }),
            dash: dash.as_ref().map(|b| Broken {
                solid_to: b.solid_to.map(|y| scale.edge(y)),
                ..Broken::new(scale.dash(b.dash))
            }),
            gaps: Vec::new(),
        },
        OpKind::Outline {
            rect,
            shape,
            unit,
            radius,
            fill,
            stroke,
            dash,
        } => OpKind::Outline {
            rect: scale.rect(*rect),
            shape: *shape,
            unit: scale.near(*unit),
            radius: scale.radius(*radius),
            fill: *fill,
            stroke: stroke.map(|s| Stroke {
                color: s.color,
                width: scale.stroke(s.width),
            }),
            dash: dash.as_ref().map(|b| Broken::new(scale.dash(b.dash))),
        },
        OpKind::Route {
            points,
            radius,
            width,
            color,
            dash,
            stem,
            ..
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
                // Dashes and gaps are whole pixels, and at least one.
                dash: dash.map(|d| scale.dash(d)),
                // On a pixel edge along the line, and on the line across it.
                stem: stem.map(|stem| Stem {
                    until: line.map_or_else(
                        || scale.corner(stem.until),
                        |l| on_line(points, l, stem.until, scale),
                    ),
                    ..stem
                }),
                gaps: Vec::new(),
            }
        }
        OpKind::Curve {
            pieces,
            width,
            color,
            dash,
        } => {
            let scaled_w = scale.stroke(*width);
            let scaled_half = scaled_w.saturating_add(1) >> 1;
            let scaled_pieces = pieces
                .iter()
                .map(|p| tympan_kernel::CurvePiece {
                    p0: scale.near_point(p.p0),
                    p3: scale.near_point(p.p3),
                    kind: match p.kind {
                        tympan_kernel::CurveKind::Line => tympan_kernel::CurveKind::Line,
                        tympan_kernel::CurveKind::Quad { ctrl } => tympan_kernel::CurveKind::Quad {
                            ctrl: scale.near_point(ctrl),
                        },
                        tympan_kernel::CurveKind::Cubic { c1, c2 } => {
                            tympan_kernel::CurveKind::Cubic {
                                c1: scale.near_point(c1),
                                c2: scale.near_point(c2),
                            }
                        }
                    },
                    half: scaled_half,
                })
                .collect();
            OpKind::Curve {
                pieces: scaled_pieces,
                width: scaled_w,
                color: *color,
                dash: dash.map(|d| scale.dash(d)),
            }
        }
        OpKind::Head {
            kind,
            tip,
            direction,
            size,
            color,
        } => {
            let other = plan.heads.get(&n).and_then(|h| h.other);
            let (tip, size) = other.unwrap_or_else(|| {
                let size = HeadSize {
                    length: scale.stroke(size.length),
                    width: scale.stroke(size.width),
                    stroke: scale.stroke(size.stroke),
                };
                (scale.corner(*tip), size)
            });
            OpKind::Head {
                kind: *kind,
                tip,
                direction: *direction,
                size,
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
        OpKind::Glyphs {
            line,
            origin,
            color,
        } => OpKind::Glyphs {
            line: scaled_line(line, scale),
            origin: Point {
                x: scale
                    .near(origin.x)
                    .saturating_add(shifts.get(&op.item).copied().unwrap_or(0)),
                // Every baseline on a pixel edge.
                y: baselines
                    .get(&n)
                    .copied()
                    .unwrap_or_else(|| scale.edge(origin.y)),
            },
            color: *color,
        },
        OpKind::Rule {
            from,
            to,
            width,
            color,
            group,
            dash,
        } => {
            // Across the rule its sides go to pixel edges; along it, its ends do.
            let level = from.y == to.y;
            let across = if level { from.y } else { from.x };
            let (low, high) = snap_span(across, *width, &scale.ratio);
            let (low, high) = (low.saturating_mul(PIXEL), high.saturating_mul(PIXEL));
            let centre = low.saturating_add(high) >> 1;
            let end = |p: Point| {
                if level {
                    Point {
                        x: scale.edge(p.x),
                        y: centre,
                    }
                } else {
                    Point {
                        x: centre,
                        y: scale.edge(p.y),
                    }
                }
            };
            OpKind::Rule {
                from: end(*from),
                to: end(*to),
                width: high.saturating_sub(low),
                color: *color,
                group: *group,
                // Dash ends on whole pixels, as a route's are.
                dash: dash.map(|d| Dash {
                    on: scale.near(d.on),
                    off: scale.near(d.off),
                    grid: PIXEL,
                }),
            }
        }
        // Data is scaled and not moved: a point put on a pixel would show another value.
        OpKind::Line {
            points,
            width,
            color,
            group,
        } => OpKind::Line {
            points: points.iter().map(|&p| scale.near_point(p)).collect(),
            width: scale.near(*width),
            color: *color,
            group: *group,
        },
        // An area is data too. Only its upright sides, and a level foot, which stands on a rule,
        // go where the grid puts them.
        OpKind::Area {
            upper,
            lower,
            fill,
            group,
        } => OpKind::Area {
            upper: scaled_edge(upper, None, scale),
            lower: scaled_edge(lower, level_foot(lower, &plan.rules, scale), scale),
            fill: *fill,
            group: *group,
        },
        OpKind::Dot {
            centre,
            radius,
            color,
            group,
        } => OpKind::Dot {
            centre: scale.near_point(*centre),
            radius: scale.near(*radius),
            color: *color,
            group: *group,
        },
        // A symbol moves as a block: its origin onto the grid, its shapes scaled.
        // Custom parametric box/zone shapes (`round_joins == true`) snap their outer bounding box
        // with `scale.rect` and inset their path coordinates by the snapped half-stroke so their
        // stroke ink stays strictly inside the snapped box at every export width.
        OpKind::Symbol { origin, shapes } => {
            if shapes.iter().any(|s| s.round_joins)
                && let Some(outer) = symbol_ink(op)
            {
                let snapped_outer = scale.rect(outer);
                let new_origin = Point {
                    x: snapped_outer.x0,
                    y: snapped_outer.y0,
                };
                let target_w =
                    i64::from(snapped_outer.x1).saturating_sub(i64::from(snapped_outer.x0));
                let target_h =
                    i64::from(snapped_outer.y1).saturating_sub(i64::from(snapped_outer.y0));
                let orig_w = i64::from(outer.x1).saturating_sub(i64::from(outer.x0));
                let orig_h = i64::from(outer.y1).saturating_sub(i64::from(outer.y0));
                OpKind::Symbol {
                    origin: new_origin,
                    shapes: shapes
                        .iter()
                        .map(|s| {
                            fitted_custom_shape(
                                s,
                                *origin,
                                outer,
                                (orig_w, orig_h),
                                (target_w, target_h),
                                scale,
                            )
                        })
                        .collect(),
                }
            } else {
                OpKind::Symbol {
                    origin: scale.corner(*origin),
                    shapes: shapes.iter().map(|s| scaled_shape(s, scale)).collect(),
                }
            }
        }
    }
}

/// A line at the export's size, moved and scaled as one block: its parts keep their places
/// relative to each other, and a rule is never thinner than a pixel.
fn scaled_line(line: &Shaped, scale: &Scale) -> Shaped {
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
fn scaled_run(run: &Run, scale: &Scale) -> Run {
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

fn fitted_custom_shape(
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
        round_caps: shape.round_caps,
        round_joins: shape.round_joins,
    }
}

/// What the text and the box of each item paint, on the grid.
struct Painted {
    /// The ink of each symbol, by its item.
    symbols: BTreeMap<usize, Rect>,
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

fn painted(scene: &Scene, drawing_px: &Drawing) -> Painted {
    let mut inside = BTreeMap::new();
    let mut symbols = BTreeMap::new();
    for op in &drawing_px.ops {
        if let OpKind::Rect { rect, stroke, .. } | OpKind::Outline { rect, stroke, .. } = &op.kind {
            let border = stroke.map_or(0, |s| s.width);
            // The first is the box's frame.
            inside
                .entry(op.item)
                .or_insert_with(|| grown(*rect, border.saturating_neg()));
        } else if let Some(ink) = symbol_ink(op) {
            // Only interior icons (container icons on a `Role::Label` item, or leaf icons painted
            // after their box's frame) count as symbols inside a box; custom shape outlines and
            // z-layer -1 zone backdrops enclose their contents and are audited via `K011`.
            let is_label_icon = scene
                .items
                .get(op.item)
                .is_some_and(|it| it.role == Role::Label);
            if is_label_icon || inside.contains_key(&op.item) {
                symbols.insert(op.item, ink);
            }
        }
    }
    Painted {
        ink: text_ink(&drawing_px.ops),
        symbols,
        inside,
    }
}

/// The scene of the snapped drawing, to be checked again. `scene` and `drawing` are the figure's
/// own; `drawing_px` is [`snapped`] of that drawing for the same size.
///
/// - A box is its snapped rectangle, and every segment, bend and arrowhead what the snapped
///   drawing paints; a container's symbol is its rectangle and whatever it paints past it.
/// - A label's `rect` is the ink of its moved and scaled text, rounded outward. Its room is its
///   snapped slot, widened by what can part ink and slot: up to one pixel of the two
///   roundings, and above and below up to a half more, by which the letters are fitted to the
///   grid (`fit_near` of the kernel). It is never past the inside of its box's border, so text
///   pushed onto a border is G004.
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
    let painted = painted(scene, drawing_px);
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
            // A symbol's strokes are snapped to whole pixels and its origin moved to one, so
            // it may paint past its rectangle scaled.
            let ink = match (painted.ink.get(&n), painted.symbols.get(&n)) {
                (Some(&text), _) => text,
                (None, Some(&symbol)) => union(rect, symbol),
                (None, None) => rect,
            };
            let slot = scale.rect(item.slot);
            let mut near = grown(slot, PIXEL);
            near.y0 = near.y0.saturating_sub(HALF);
            near.y1 = near.y1.saturating_add(HALF);
            let mut room = union(slot, clipped(ink, near));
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
        // Charts and sequences fill strokes from their snapped drawing; group kinds carry over.
        strokes: Vec::new(),
        groups: scene.groups.clone(),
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

/// Gives a line's or a head's item its snapped rectangle. Lines a stage states as strokes, not
/// items, name the box that holds them, which keeps its own.
fn put(items: &mut [Item], n: usize, rect: Rect) {
    if let Some(item) = items
        .get_mut(n)
        .filter(|item| matches!(item.role, Role::Segment | Role::Mark))
    {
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
