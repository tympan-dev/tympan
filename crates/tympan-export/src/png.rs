//! The PNG writer ([export RFC, "PNG"]): a drawing already in device pixels
//! ([`crate::snapped`]), rasterised and encoded as 8-bit sRGB.
//!
//! Every shape is one path filled once, with exact-area coverage (`zeno`, the algorithm of
//! FreeType's smooth rasteriser), and composited onto an opaque canvas:
//!
//! - rules are paths with sides on pixel edges, so they come out as one solid colour;
//! - a border is its whole shape with the inside painted over it, as in the SVG, and a route is
//!   one outline, both sides of each bend being arcs about one centre;
//! - text is greyscale, unhinted, at its measured horizontal positions on a whole-pixel
//!   baseline. Coverage is blended on the sRGB values, which gives dark text on light its
//!   weight. Light text on dark would look thin that way, so its coverage is raised in
//!   proportion to how much lighter it is than what is under it.
//!
//! Floating point starts here, at the rasteriser. The bytes are promised on Linux x86_64 only.
//!
//! [export RFC, "PNG"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md#png

use tympan_model::drawing::{Bend, Drawing, OpKind, bends, dashes};
use tympan_model::geom::{PathCommand, Point, Rect};
use tympan_model::kit::{Paint, Rgb8, Shape, Stop};
use tympan_model::text::{Outlines, Run, Zones};
use zeno::{Cap, Command, Fill, Join, Mask, Stroke, Style, Vector};

use crate::snapdraw::{ExportError, PIXEL, size};

/// The furthest a path may reach from the image, in pixels: past every image, and small enough
/// for the rasteriser's fixed point.
const FAR: f32 = 100_000.0;

/// The control points of a quarter circle, as a share of its radius.
const KAPPA: f32 = 0.552_284_8;

/// How much the coverage of light text on dark is raised, in 256ths.
const LIGHT_TEXT: u32 = 144;

/// The PNG of a drawing in device pixels, 1024 units to a pixel.
///
/// # Errors
///
/// [`ExportError::TooLarge`] or [`ExportError::TooSmall`] for a size outside the limits,
/// [`ExportError::MissingOutline`] when `outlines` lacks a glyph of the drawing and
/// [`ExportError::Encode`] when the encoder fails.
pub fn png(drawing_px: &Drawing, outlines: &dyn Outlines) -> Result<Vec<u8>, ExportError> {
    let across = drawing_px.width.checked_div(PIXEL).unwrap_or(0);
    let down = drawing_px.height.checked_div(PIXEL).unwrap_or(0);
    // The height is already a whole number of pixels, so the size checks itself.
    let (width, height) = size(across, down, u64::try_from(across).unwrap_or(0))?;
    let mut canvas = Canvas::new(width, height, drawing_px.background)?;
    for op in &drawing_px.ops {
        canvas.op(&op.kind, outlines)?;
    }
    canvas.encode()
}

/// An `i32` as `f32` without a cast, exact below `2^24`.
pub(crate) fn float(v: i32) -> f32 {
    let high = i16::try_from(v.checked_div_euclid(65_536).unwrap_or(0)).unwrap_or(0);
    let low = u16::try_from(v.checked_rem_euclid(65_536).unwrap_or(0)).unwrap_or(0);
    f32::from(high) * 65_536.0 + f32::from(low)
}

/// A length of the drawing in pixels.
pub(crate) fn pixels(v: i32) -> f32 {
    float(v) / 1024.0
}

fn vector(x: f32, y: f32) -> Vector {
    // The rasteriser turns these into fixed point unchecked.
    let bounded = |v: f32| if v.is_nan() { 0.0 } else { v.clamp(-FAR, FAR) };
    Vector::new(bounded(x), bounded(y))
}

fn at(p: Point) -> Vector {
    vector(pixels(p.x), pixels(p.y))
}

/// The image being painted, three bytes a pixel.
#[derive(Clone)]
pub(crate) struct Canvas {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) data: Vec<u8>,
    /// When given, nothing outside these rectangles of whole pixels is painted.
    pub(crate) clip: Option<Vec<Rect>>,
    /// Prototype: the em of the text being painted, in pixels.
    pub(crate) em: f32,
}

/// The colour of each pixel a shape covers.
enum Source<'a> {
    Solid(Rgb8),
    /// As `Solid`, with light text on dark given its weight.
    Text(Rgb8),
    Gradient {
        from: Vector,
        to: Vector,
        stops: &'a [Stop<Rgb8>],
    },
}

/// The first whole number not above `v`, within `[0, 255]`.
fn step(v: f32) -> u8 {
    (1..=u8::MAX)
        .take_while(|&n| f32::from(n) <= v)
        .last()
        .unwrap_or(0)
}

/// `value / 255`, to the nearest.
fn over_255(value: u32) -> u32 {
    value.saturating_add(127).checked_div(255).unwrap_or(0)
}

fn mix(under: u8, over: u8, coverage: u8) -> u8 {
    let kept = u32::from(under).saturating_mul(u32::from(255_u8.saturating_sub(coverage)));
    let added = u32::from(over).saturating_mul(u32::from(coverage));
    u8::try_from(over_255(kept.saturating_add(added))).unwrap_or(u8::MAX)
}

/// The mix of two sRGB values as light (prototype).
fn mix_light(under: u8, over: u8, coverage: u8, strength: f32) -> u8 {
    let light = |v: u8| {
        let v = f32::from(v) / 255.0;
        if v <= 0.040_45 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let share = f32::from(coverage) / 255.0;
    let mixed = light(under) * (1.0 - share) + light(over) * share;
    let coded = if mixed <= 0.003_130_8 {
        mixed * 12.92
    } else {
        1.055 * mixed.powf(1.0 / 2.4) - 0.055
    };
    let plain = f32::from(mix(under, over, coverage)) / 255.0;
    let strength = strength.clamp(0.0, 1.0);
    step((plain * (1.0 - strength) + coded * strength) * 255.0 + 0.5)
}

/// Rec. 709 luma of the sRGB values, from 0 to 255.
fn luma(c: Rgb8) -> u32 {
    u32::from(c.r)
        .saturating_mul(54)
        .saturating_add(u32::from(c.g).saturating_mul(183))
        .saturating_add(u32::from(c.b).saturating_mul(19))
        >> 8
}

/// The coverage of text of colour `over` on `under`.
fn weighted(coverage: u8, over: Rgb8, under: Rgb8) -> u8 {
    let lighter = luma(over).saturating_sub(luma(under));
    let a = u32::from(coverage);
    // a + a (255 - a) / 255 * lighter / 255 * LIGHT_TEXT / 256
    let room = over_255(a.saturating_mul(255_u32.saturating_sub(a)));
    let raise = over_255(room.saturating_mul(lighter)).saturating_mul(LIGHT_TEXT) >> 8;
    u8::try_from(a.saturating_add(raise)).unwrap_or(u8::MAX)
}

/// The colour of a gradient at `t`.
fn stop_colour(stops: &[Stop<Rgb8>], t: f32) -> Rgb8 {
    let at = |s: &Stop<Rgb8>| f32::from(s.at) / 1024.0;
    let Some(first) = stops.first() else {
        return Rgb8 { r: 0, g: 0, b: 0 };
    };
    let mut before = first;
    for stop in stops {
        if at(stop) >= t {
            let span = at(stop) - at(before);
            let share = if span > 0.0 {
                ((t - at(before)) / span).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let share = step(share * 255.0 + 0.5);
            return Rgb8 {
                r: mix(before.color.r, stop.color.r, share),
                g: mix(before.color.g, stop.color.g, share),
                b: mix(before.color.b, stop.color.b, share),
            };
        }
        before = stop;
    }
    before.color
}

impl Canvas {
    pub(crate) fn new(width: u32, height: u32, background: Rgb8) -> Result<Canvas, ExportError> {
        let count = u64::from(width).saturating_mul(u64::from(height));
        let count = usize::try_from(count).ok().ok_or(ExportError::TooSmall)?;
        Ok(Canvas {
            width,
            height,
            data: [background.r, background.g, background.b].repeat(count),
            clip: None,
            em: 0.0,
        })
    }

    /// Paints one entry of a drawing in device pixels.
    pub(crate) fn op(&mut self, kind: &OpKind, outlines: &dyn Outlines) -> Result<(), ExportError> {
        match kind {
            OpKind::Rect {
                rect,
                radius,
                fill,
                stroke,
            } => self.rect(*rect, *radius, *fill, stroke.map(|s| (s.width, s.color))),
            OpKind::Route {
                points,
                radius,
                width,
                color,
                dash,
            } => match dash {
                None => {
                    let turns = bends(points, *radius, *width);
                    self.fill(&route(points, &turns, *width), Fill::NonZero, *color);
                }
                Some(dash) => {
                    let pieces = dashes(points, *radius, *width, *dash);
                    let path: Vec<Command> = pieces
                        .iter()
                        .flat_map(|s| route(&s.points, &s.bends, *width))
                        .collect();
                    self.fill(&path, Fill::NonZero, *color);
                }
            },
            OpKind::Head {
                kind,
                tip,
                direction,
                size,
                color,
            } => {
                let path: Vec<Command> = kind
                    .path(*tip, *direction, *size)
                    .into_iter()
                    .map(|c| command(c, at))
                    .collect();
                self.fill(&path, Fill::NonZero, *color);
            }
            OpKind::Polygon { points, fill } => {
                self.fill(&polygon(points), Fill::NonZero, *fill);
            }
            OpKind::Glyphs { run, origin, color } => {
                self.em = pixels(run.size);
                self.text(&text(run, *origin, outlines)?, *color);
            }
            OpKind::Rule {
                from,
                to,
                width,
                color,
                dash,
                ..
            } => {
                let ends = |a: Point, b: Point| [Command::MoveTo(at(a)), Command::LineTo(at(b))];
                let path: Vec<Command> = match dash {
                    None => ends(*from, *to).to_vec(),
                    Some(dash) => dashes(&[*from, *to], 0, *width, *dash)
                        .iter()
                        .flat_map(|s| match s.points.as_slice() {
                            [a, .., b] => ends(*a, *b).to_vec(),
                            _ => Vec::new(),
                        })
                        .collect(),
                };
                self.paint(&path, Stroke::new(pixels(*width)), &Source::Solid(*color));
            }
            OpKind::Line {
                points,
                width,
                color,
                ..
            } => {
                let mut path = polygon(points);
                // The line is open: without the closing command.
                path.pop();
                let mut style = Stroke::new(pixels(*width));
                style.join(Join::Round).cap(Cap::Round);
                self.paint(&path, style, &Source::Solid(*color));
            }
            OpKind::Dot {
                centre,
                radius,
                color,
                ..
            } => {
                let square = Rect {
                    x0: centre.x.saturating_sub(*radius),
                    y0: centre.y.saturating_sub(*radius),
                    x1: centre.x.saturating_add(*radius),
                    y1: centre.y.saturating_add(*radius),
                };
                self.fill(&rounded(square, *radius), Fill::NonZero, *color);
            }
            OpKind::Symbol { origin, shapes } => self.symbol(*origin, shapes),
            OpKind::Outline {
                rect,
                shape,
                unit,
                fill,
                stroke,
            } => {
                let shapes = shape.paint(*rect, *unit, *fill, *stroke);
                self.symbol(Point { x: 0, y: 0 }, &shapes);
            }
        }
        Ok(())
    }

    fn paint<'s>(&mut self, path: &[Command], style: impl Into<Style<'s>>, source: &Source<'_>) {
        if path.is_empty() {
            return;
        }
        let path = flattened(path);
        let (mask, placement) = Mask::new(path.as_slice()).style(style).render();
        let Ok(across) = usize::try_from(placement.width) else {
            return;
        };
        let wide = usize::try_from(self.width).unwrap_or(0);
        let clip = self.clip.as_deref();
        for (row, covered) in (placement.top..).zip(mask.chunks_exact(across.max(1))) {
            let Some(line) = usize::try_from(row).ok().and_then(|y| {
                self.data
                    .chunks_exact_mut(wide.saturating_mul(3).max(1))
                    .nth(y)
            }) else {
                continue;
            };
            let (pixels, _) = line.as_chunks_mut::<3>();
            for (column, &coverage) in (placement.left..).zip(covered) {
                if coverage == 0 || clipped(clip, column, row) {
                    continue;
                }
                let Some([r, g, b]) = usize::try_from(column).ok().and_then(|x| pixels.get_mut(x))
                else {
                    continue;
                };
                let under = Rgb8 {
                    r: *r,
                    g: *g,
                    b: *b,
                };
                let (colour, coverage) = match source {
                    Source::Solid(c) => (*c, coverage),
                    Source::Text(c) => {
                        // Prototype: light text on dark is mixed as light, so it covers what
                        // its outline covers.
                        // TYMPAN_TEXT_LIGHT=0 mixes on the sRGB values with no raise, 1 as
                        // light, and a value between them that share of the way.
                        // "size" is full from 14 pixels of em up, half at 9 and under.
                        let strength = std::env::var("TYMPAN_TEXT_LIGHT").ok().and_then(|v| {
                            if v == "size" {
                                Some((0.5 + 0.5 * (self.em - 9.0) / 5.0).clamp(0.5, 1.0))
                            } else {
                                v.parse::<f32>().ok()
                            }
                        });
                        if let Some(strength) = strength.filter(|_| luma(*c) > luma(under)) {
                            *r = mix_light(under.r, c.r, coverage, strength);
                            *g = mix_light(under.g, c.g, coverage, strength);
                            *b = mix_light(under.b, c.b, coverage, strength);
                            continue;
                        }
                        (*c, weighted(coverage, *c, under))
                    }
                    Source::Gradient { from, to, stops } => {
                        let (dx, dy) = (to.x - from.x, to.y - from.y);
                        let length = dx * dx + dy * dy;
                        let (x, y) = (float(column) + 0.5, float(row) + 0.5);
                        let t = if length > 0.0 {
                            ((x - from.x) * dx + (y - from.y) * dy) / length
                        } else {
                            1.0
                        };
                        (stop_colour(stops, t.clamp(0.0, 1.0)), coverage)
                    }
                };
                *r = mix(under.r, colour.r, coverage);
                *g = mix(under.g, colour.g, coverage);
                *b = mix(under.b, colour.b, coverage);
            }
        }
    }

    fn fill(&mut self, path: &[Command], rule: Fill, color: Rgb8) {
        self.paint(path, rule, &Source::Solid(color));
    }

    fn text(&mut self, path: &[Command], color: Rgb8) {
        self.paint(path, Fill::NonZero, &Source::Text(color));
    }

    fn rect(&mut self, rect: Rect, radius: i32, fill: Option<Rgb8>, stroke: Option<(i32, Rgb8)>) {
        let across = rect.x1.saturating_sub(rect.x0);
        let down = rect.y1.saturating_sub(rect.y0);
        let radius = radius.min(across >> 1).min(down >> 1).max(0);
        let outer = rounded(rect, radius);
        let Some((border, line)) = stroke.filter(|&(w, _)| w > 0) else {
            if let Some(fill) = fill {
                self.fill(&outer, Fill::NonZero, fill);
            }
            return;
        };
        let inside = Rect {
            x0: rect.x0.saturating_add(border),
            y0: rect.y0.saturating_add(border),
            x1: rect.x1.saturating_sub(border),
            y1: rect.y1.saturating_sub(border),
        };
        if inside.x0 >= inside.x1 || inside.y0 >= inside.y1 {
            self.fill(&outer, Fill::NonZero, line);
            return;
        }
        let inner = rounded(inside, radius.saturating_sub(border).max(0));
        if let Some(fill) = fill {
            self.fill(&outer, Fill::NonZero, line);
            self.fill(&inner, Fill::NonZero, fill);
        } else {
            let ring: Vec<Command> = outer.into_iter().chain(inner).collect();
            self.fill(&ring, Fill::EvenOdd, line);
        }
    }

    /// The shapes of a symbol, painted in order about its origin.
    fn symbol(&mut self, origin: Point, shapes: &[Shape<Rgb8>]) {
        let place = |p: Point| {
            at(Point {
                x: origin.x.saturating_add(p.x),
                y: origin.y.saturating_add(p.y),
            })
        };
        for shape in shapes {
            let path: Vec<Command> = shape.path.iter().map(|c| command(*c, place)).collect();
            match &shape.fill {
                None => {}
                Some(Paint::Solid(color)) => self.fill(&path, Fill::NonZero, *color),
                Some(Paint::Linear { from, to, stops }) => self.paint(
                    &path,
                    Fill::NonZero,
                    &Source::Gradient {
                        from: place(*from),
                        to: place(*to),
                        stops,
                    },
                ),
            }
            if let Some(stroke) = shape.stroke.filter(|s| s.width > 0) {
                let width = pixels(stroke.width);
                // Mitre joins and butt ends, as an SVG viewer draws by default.
                self.paint(&path, Stroke::new(width), &Source::Solid(stroke.color));
            }
        }
    }

    fn encode(self) -> Result<Vec<u8>, ExportError> {
        let failed = |error: png::EncodingError| ExportError::Encode(error.to_string());
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, self.width, self.height);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
        encoder.set_compression(png::Compression::Balanced);
        let mut writer = encoder.write_header().map_err(failed)?;
        writer.write_image_data(&self.data).map_err(failed)?;
        writer.finish().map_err(failed)?;
        Ok(out)
    }
}

fn clipped(clip: Option<&[Rect]>, x: i32, y: i32) -> bool {
    clip.is_some_and(|clip| {
        !clip
            .iter()
            .any(|r| r.x0 <= x && x < r.x1 && r.y0 <= y && y < r.y1)
    })
}

/// The path with every curve as chords: one for each pixel of its control polygon, at least 4
/// and at most 32. The rasteriser's own flattening may leave a curve half a pixel out, which
/// shows on a corner of a few pixels and makes a bend's two sides differ.
fn flattened(path: &[Command]) -> Vec<Command> {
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

fn command(c: PathCommand, place: impl Fn(Point) -> Vector) -> Command {
    match c {
        PathCommand::MoveTo(p) => Command::MoveTo(place(p)),
        PathCommand::LineTo(p) => Command::LineTo(place(p)),
        PathCommand::QuadTo(c, p) => Command::QuadTo(place(c), place(p)),
        PathCommand::CubicTo(a, b, p) => Command::CurveTo(place(a), place(b), place(p)),
        PathCommand::Close => Command::Close,
    }
}

/// Where a height of a letter lands, in pixels above the baseline, when the heights the
/// letters share are put on pixel edges (prototype): the baseline stays, the top of the
/// lowercase and of the capitals go to the nearest pixel edge, and what lies between follows
/// in proportion. An overshoot of less than half a pixel is levelled.
#[derive(Clone, Copy)]
pub(crate) struct Fit {
    scale: f32,
    x: f32,
    cap: f32,
    over: f32,
    x_px: f32,
    cap_px: f32,
}

impl Fit {
    pub(crate) fn new(zones: Zones, scale: f32) -> Option<Fit> {
        Fit::levelled(zones, scale, true)
    }

    /// As [`Fit::new`]; without `level` an overshoot keeps its shape.
    pub(crate) fn levelled(zones: Zones, scale: f32, level: bool) -> Option<Fit> {
        let (x, cap) = (float(zones.x_height), float(zones.cap_height));
        if x <= 0.0 || cap <= x || std::env::var_os("TYMPAN_NO_FIT").is_some() {
            return None;
        }
        let over = float(zones.overshoot);
        let over = if level && over * scale < 0.5 {
            over.min((cap - x) / 2.0)
        } else {
            0.0
        };
        let mut x_px = (x * scale).round().max(1.0);
        let cap_px = (cap * scale).round().max(2.0);
        // With TYMPAN_FIT_SHARE=0.7 the ascenders keep at least seven tenths of their share
        // over the lowercase, which then rounds down instead.
        let share = std::env::var("TYMPAN_FIT_SHARE")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(0.0);
        if x_px > 1.0 && cap_px - x_px < share * (cap - x) * scale {
            x_px -= 1.0;
        }
        Some(Fit {
            scale,
            x,
            cap,
            over,
            x_px,
            cap_px: cap_px.max(x_px + 1.0),
        })
    }

    /// Whether an outline has two points in the band of the lowercase line.
    pub(crate) fn touches_x(&self, commands: &[PathCommand]) -> bool {
        let slack = 3.0;
        let mut count = 0;
        let mut see = |p: Point| {
            let y = float(p.y);
            if y >= self.x - slack && y <= self.x + self.over.max(16.0) + slack {
                count += 1;
            }
        };
        for command in commands {
            match *command {
                PathCommand::MoveTo(p) | PathCommand::LineTo(p) => see(p),
                PathCommand::QuadTo(c, p) => {
                    see(c);
                    see(p);
                }
                PathCommand::CubicTo(a, b, p) => {
                    see(a);
                    see(b);
                    see(p);
                }
                PathCommand::Close => {}
            }
        }
        count >= 2
    }

    /// The fit that keeps only the baseline and the line of the capitals.
    pub(crate) fn without_x(self) -> Fit {
        Fit {
            x: self.cap,
            x_px: self.cap_px,
            ..self
        }
    }

    pub(crate) fn at(&self, y: f32) -> f32 {
        if y <= 0.0 {
            if y >= -self.over {
                0.0
            } else {
                (y + self.over) * self.scale
            }
        } else if y <= self.x {
            y * self.x_px / self.x
        } else if y <= self.x + self.over {
            self.x_px
        } else if y <= self.cap && self.cap > self.x + self.over {
            let from = self.x + self.over;
            self.x_px + (y - from) * (self.cap_px - self.x_px) / (self.cap - from)
        } else if y <= self.cap + self.over {
            self.cap_px
        } else {
            self.cap_px + (y - self.cap - self.over) * self.scale
        }
    }
}

/// The glyphs of a line as one path, so that outlines which touch are covered once.
fn text(run: &Run, origin: Point, outlines: &dyn Outlines) -> Result<Vec<Command>, ExportError> {
    // Pixels in one font unit.
    let scale = pixels(run.size) / f32::from(run.upem.max(1));
    let (left, baseline) = (pixels(origin.x), pixels(origin.y));
    let fit = outlines
        .zones(run.instance)
        .and_then(|zones| Fit::new(zones, scale));
    let mut path = Vec::new();
    for glyph in &run.glyphs {
        let outline =
            outlines
                .outline(run.instance, glyph.id)
                .ok_or(ExportError::MissingOutline {
                    instance: run.instance,
                    glyph: glyph.id,
                })?;
        // A letter takes the line of the lowercase only when it has a flat or a round top
        // there: two points of its outline in that band. Capitals and figures have none.
        let fit = fit.map(|fit| {
            if fit.touches_x(&outline.commands) || std::env::var_os("TYMPAN_FIT_ALL").is_some() {
                fit
            } else {
                fit.without_x()
            }
        });
        // Font units have y upwards.
        let place = |p: Point| {
            let up = float(glyph.y.saturating_add(p.y));
            vector(
                left + float(glyph.x.saturating_add(p.x)) * scale,
                baseline - fit.map_or(up * scale, |fit| fit.at(up)),
            )
        };
        path.extend(outline.commands.iter().map(|c| command(*c, place)));
    }
    Ok(path)
}

fn polygon(points: &[Point]) -> Vec<Command> {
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
fn rounded(rect: Rect, radius: i32) -> Vec<Command> {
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
fn route(points: &[Point], turns: &[Option<Bend>], width: i32) -> Vec<Command> {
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
