//! The PNG writer ([export RFC, "PNG"]): a drawing already in device pixels
//! ([`crate::snapped`]), rasterised and encoded as 8-bit sRGB.
//!
//! Every shape is one path filled once, with exact-area coverage (`zeno`, the algorithm of
//! FreeType's smooth rasteriser), and composited onto an opaque canvas:
//!
//! - rules are paths with sides on pixel edges, so they come out as one solid colour;
//! - a border is its whole shape with the inside painted over it, as in the SVG, and a route is
//!   one outline, both sides of each bend being arcs about one centre;
//! - text is greyscale, at its measured horizontal positions on a whole-pixel baseline. The
//!   heights its letters share are fitted to pixel edges ([type RFC, "Fitted heights"]), by the
//!   kernel's integers, and nothing else of it is hinted. Coverage is blended on the sRGB values,
//!   which gives dark text on light its weight. Light text on dark would look thin that way, so
//!   it is mixed as light, where it covers what its outline covers, from [`FULL`] pixels of type
//!   up. At [`SMALL`] pixels and under, where that would close the gaps between letters, its
//!   coverage is raised a little instead, and between the two sizes it is in proportion ([type
//!   RFC, "Light text"]).
//!
//! Floating point starts here, at the rasteriser. The bytes are promised on Linux x86_64 only.
//!
//! [export RFC, "PNG"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md#png
//! [type RFC, "Fitted heights"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-type-on-the-grid.md#fitted-heights
//! [type RFC, "Light text"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-type-on-the-grid.md#light-text

use tympan_kernel::fit;
use tympan_model::border::border_ring;
use tympan_model::drawing::{
    Bend, Drawing, OpKind, Stretch, area_outline, bends, cut_stretches, dashes, parted,
};
use tympan_model::geom::{PathCommand, Point, Rect};
use tympan_model::kit::{Paint, Rgb8, Shape, Stop};
use tympan_model::text::{Line, Outlines, Part, Run};
use zeno::{Cap, Command, Fill, Join, Mask, Stroke, Style, Vector};

use crate::snapdraw::{ExportError, PIXEL, size};

/// The furthest a path may reach from the image, in pixels: past every image, and small enough
/// for the rasteriser's fixed point.
const FAR: f32 = 100_000.0;

/// The control points of a quarter circle, as a share of its radius.
const KAPPA: f32 = 0.552_284_8;

/// The em, in pixels, from which light text on dark is mixed wholly as light.
const FULL: i32 = 14;

/// The em, in pixels, at and under which its coverage is raised instead.
const SMALL: i32 = 9;

/// How much the coverage of small light text on dark is raised, in 256ths.
const RAISE: u32 = 144;

/// The light of each sRGB value, from 0 to 65535: the transfer curve of IEC 61966-2-1, to the
/// nearest whole number. A table, so that no byte of a PNG depends on a platform's `powf`.
const LIGHT: [u16; 256] = [
    0, 20, 40, 60, 80, 99, 119, 139, 159, 179, 199, 219, 241, 264, 288, 313, 340, 367, 396, 427,
    458, 491, 526, 562, 599, 637, 677, 718, 761, 805, 851, 898, 947, 997, 1048, 1101, 1156, 1212,
    1270, 1330, 1391, 1453, 1517, 1583, 1651, 1720, 1790, 1863, 1937, 2013, 2090, 2170, 2250, 2333,
    2418, 2504, 2592, 2681, 2773, 2866, 2961, 3058, 3157, 3258, 3360, 3464, 3570, 3678, 3788, 3900,
    4014, 4129, 4247, 4366, 4488, 4611, 4736, 4864, 4993, 5124, 5257, 5392, 5530, 5669, 5810, 5953,
    6099, 6246, 6395, 6547, 6700, 6856, 7014, 7174, 7335, 7500, 7666, 7834, 8004, 8177, 8352, 8528,
    8708, 8889, 9072, 9258, 9445, 9635, 9828, 10022, 10219, 10417, 10619, 10822, 11028, 11235,
    11446, 11658, 11873, 12090, 12309, 12530, 12754, 12980, 13209, 13440, 13673, 13909, 14146,
    14387, 14629, 14874, 15122, 15371, 15623, 15878, 16135, 16394, 16656, 16920, 17187, 17456,
    17727, 18001, 18277, 18556, 18837, 19121, 19407, 19696, 19987, 20281, 20577, 20876, 21177,
    21481, 21787, 22096, 22407, 22721, 23038, 23357, 23678, 24002, 24329, 24658, 24990, 25325,
    25662, 26001, 26344, 26688, 27036, 27386, 27739, 28094, 28452, 28813, 29176, 29542, 29911,
    30282, 30656, 31033, 31412, 31794, 32179, 32567, 32957, 33350, 33745, 34143, 34544, 34948,
    35355, 35764, 36176, 36591, 37008, 37429, 37852, 38278, 38706, 39138, 39572, 40009, 40449,
    40891, 41337, 41785, 42236, 42690, 43147, 43606, 44069, 44534, 45002, 45473, 45947, 46423,
    46903, 47385, 47871, 48359, 48850, 49344, 49841, 50341, 50844, 51349, 51858, 52369, 52884,
    53401, 53921, 54445, 54971, 55500, 56032, 56567, 57105, 57646, 58190, 58737, 59287, 59840,
    60396, 60955, 61517, 62082, 62650, 63221, 63795, 64372, 64952, 65535,
];

/// Options for [`png_with_options`], exposing the linear-light vector compositing and
/// raster-only vertical text-fitting controls alongside the existing [`png`], [`png_at`] and
/// [`png_bare`] defaults.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PngRenderOptions {
    /// Physical pixel density for the PNG `pHYs` chunk (`None` or `Some(0)` omits it).
    pub per_metre: Option<u32>,
    /// Whether the paper background is omitted (RGBA transparent output).
    pub bare: bool,
    /// Whether vector geometry (borders, routes, bends, heads, shapes, charts) is composited
    /// in linear sRGB light via [`blend_linear`] rather than raw sRGB bytes.
    pub linear_vectors: bool,
    /// Whether glyph heights are vertically fitted to device pixel edges (`fit.rs`). Raster
    /// exports default to `true`; `false` keeps unfitted optical glyph outlines.
    pub fit_text: bool,
}

impl Default for PngRenderOptions {
    fn default() -> Self {
        Self {
            per_metre: None,
            bare: false,
            linear_vectors: false,
            fit_text: true,
        }
    }
}

/// The PNG of a drawing in device pixels, 1024 units to a pixel.
///
/// # Errors
///
/// [`ExportError::TooLarge`] or [`ExportError::TooSmall`] for a size outside the limits,
/// [`ExportError::MissingOutline`] when `outlines` lacks a glyph of the drawing and
/// [`ExportError::Encode`] when the encoder fails.
pub fn png(drawing_px: &Drawing, outlines: &dyn Outlines) -> Result<Vec<u8>, ExportError> {
    png_at(drawing_px, outlines, None)
}

/// As [`png()`], and the file states its density in a `pHYs` chunk: `per_metre` pixels to a
/// metre, both ways. A program that places an image by its density then shows it at the size
/// the figure was made for, whatever its scale. `None`, or nought, writes no such chunk.
///
/// # Errors
///
/// As [`png()`].
pub fn png_at(
    drawing_px: &Drawing,
    outlines: &dyn Outlines,
    per_metre: Option<u32>,
) -> Result<Vec<u8>, ExportError> {
    png_with_options(
        drawing_px,
        outlines,
        PngRenderOptions {
            per_metre,
            ..PngRenderOptions::default()
        },
    )
}

/// As [`png_at()`], without the paper ([export RFC, "Without the paper"]): RGBA, where a pixel
/// nothing paints is clear and the soft edge of what stands on the paper has its coverage as
/// alpha.
///
/// # Errors
///
/// As [`png()`].
///
/// [export RFC, "Without the paper"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md#without-the-paper
pub fn png_bare(
    drawing_px: &Drawing,
    outlines: &dyn Outlines,
    per_metre: Option<u32>,
) -> Result<Vec<u8>, ExportError> {
    png_with_options(
        drawing_px,
        outlines,
        PngRenderOptions {
            per_metre,
            bare: true,
            ..PngRenderOptions::default()
        },
    )
}

/// As [`png()`], configured by [`PngRenderOptions`].
///
/// # Errors
///
/// As [`png()`].
pub fn png_with_options(
    drawing_px: &Drawing,
    outlines: &dyn Outlines,
    options: PngRenderOptions,
) -> Result<Vec<u8>, ExportError> {
    let across = drawing_px.width.checked_div(PIXEL).unwrap_or(0);
    let down = drawing_px.height.checked_div(PIXEL).unwrap_or(0);
    // The height is already a whole number of pixels, so the size checks itself.
    let (width, height) = size(across, down, u64::try_from(across).unwrap_or(0))?;
    let mut canvas = if options.bare {
        Canvas::bare(width, height, drawing_px.background)?
    } else {
        Canvas::new(width, height, drawing_px.background)?
    };
    canvas.linear_vectors = options.linear_vectors;
    canvas.fit_text = options.fit_text;
    for op in &drawing_px.ops {
        canvas.cutting = op.parts && canvas.alpha.is_some();
        canvas.op(&op.kind, outlines)?;
    }
    canvas.encode(options.per_metre.filter(|&density| density > 0))
}

/// An `i32` as `f32` without a cast, exact below `2^24`.
fn float(v: i32) -> f32 {
    let high = i16::try_from(v.checked_div_euclid(65_536).unwrap_or(0)).unwrap_or(0);
    let low = u16::try_from(v.checked_rem_euclid(65_536).unwrap_or(0)).unwrap_or(0);
    f32::from(high) * 65_536.0 + f32::from(low)
}

/// A length of the drawing in pixels.
fn pixels(v: i32) -> f32 {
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
///
/// Without the paper ([`Canvas::bare`]) a pixel also has an alpha: nought until something is
/// painted, and then its coverage. Its colour is not mixed with the paper, which the viewer's own
/// ground takes the place of; what is painted on something opaque is mixed as on any canvas.
#[derive(Clone)]
pub(crate) struct Canvas {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) data: Vec<u8>,
    /// How far each pixel is painted, for an image without the paper.
    alpha: Option<Vec<u8>>,
    /// Whether what is painted now takes away what is under it instead.
    cutting: bool,
    /// The paper, painted or left out.
    paper: Rgb8,
    /// When given, nothing outside these rectangles of whole pixels is painted.
    pub(crate) clip: Option<Vec<Rect>>,
    /// Whether vector geometry is composited in linear sRGB light via [`blend_linear`].
    pub(crate) linear_vectors: bool,
    /// Whether glyph heights are vertically fitted to device pixels (`fit.rs`).
    pub(crate) fit_text: bool,
}

/// The colour of each pixel a shape covers.
enum Source<'a> {
    Solid(Rgb8),
    /// As `Solid`, with light text on dark given its weight: the colour, and how far it is
    /// mixed as light, in 256ths.
    Text(Rgb8, u32),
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

/// The alpha of a pixel of `alpha` once a shape covers `coverage` of it, and the share, in
/// 255ths, the shape's colour has in the pixel's.
fn laid_over(alpha: u8, coverage: u8) -> (u8, u8) {
    let (a, c) = (u32::from(alpha), u32::from(coverage));
    let kept = over_255(a.saturating_mul(255_u32.saturating_sub(c)));
    let whole = kept.saturating_add(c).min(255);
    let share = c
        .saturating_mul(255)
        .saturating_add(whole >> 1)
        .checked_div(whole)
        .unwrap_or(0);
    let byte = |v: u32| u8::try_from(v).unwrap_or(u8::MAX);
    (byte(whole), byte(share))
}

fn mix(under: u8, over: u8, coverage: u8) -> u8 {
    let kept = u32::from(under).saturating_mul(u32::from(255_u8.saturating_sub(coverage)));
    let added = u32::from(over).saturating_mul(u32::from(coverage));
    u8::try_from(over_255(kept.saturating_add(added))).unwrap_or(u8::MAX)
}

/// Rec. 709 luma of the sRGB values, from 0 to 255.
fn luma(c: Rgb8) -> u32 {
    u32::from(c.r)
        .saturating_mul(54)
        .saturating_add(u32::from(c.g).saturating_mul(183))
        .saturating_add(u32::from(c.b).saturating_mul(19))
        >> 8
}

/// The light of an sRGB value.
fn light(value: u8) -> u32 {
    LIGHT.get(usize::from(value)).copied().map_or(0, u32::from)
}

/// The sRGB value whose light is nearest to `light`.
fn coded(light: u32) -> u8 {
    let above = LIGHT.partition_point(|&l| u32::from(l) < light).min(255);
    let below = above.saturating_sub(1);
    let off = |n: usize| {
        LIGHT
            .get(n)
            .map_or(u32::MAX, |&l| u32::from(l).abs_diff(light))
    };
    u8::try_from(if off(below) <= off(above) {
        below
    } else {
        above
    })
    .unwrap_or(u8::MAX)
}

/// The coverage of small text of colour `over` on `under`: raised in the middle of its range,
/// where an edge is, in proportion to how much lighter the text is than its ground. A faint
/// pixel between two letters is hardly raised.
fn raised(coverage: u8, over: Rgb8, under: Rgb8) -> u8 {
    let lighter = luma(over).saturating_sub(luma(under));
    let a = u32::from(coverage);
    // a + a (255 - a) / 255 * lighter / 255 * RAISE / 256
    let room = over_255(a.saturating_mul(255_u32.saturating_sub(a)));
    let raise = over_255(room.saturating_mul(lighter)).saturating_mul(RAISE) >> 8;
    u8::try_from(a.saturating_add(raise)).unwrap_or(u8::MAX)
}

/// How far text of an em of `size`, in 1024ths of a pixel, is mixed as light when it is
/// lighter than its ground, in 256ths: all the way from [`FULL`] pixels up, not at all at
/// [`SMALL`] and under, and in proportion between.
fn as_light(size: i32) -> u32 {
    let span = FULL.saturating_sub(SMALL).saturating_mul(PIXEL);
    let past = size
        .saturating_sub(SMALL.saturating_mul(PIXEL))
        .clamp(0, span);
    let share = past.saturating_mul(256).checked_div(span).unwrap_or(256);
    u32::try_from(share).unwrap_or(256)
}

/// One channel mixed as light: the text covers what its outline covers.
fn mix_light(under: u8, over: u8, coverage: u8) -> u8 {
    let cover = u32::from(coverage);
    let kept = light(under).saturating_mul(255_u32.saturating_sub(cover));
    let added = light(over).saturating_mul(cover);
    coded(over_255(kept.saturating_add(added)))
}

/// Composites `over` onto `under` with `coverage` (`0..=255`) in linear sRGB light via [`LIGHT`].
///
/// Blending anti-aliased vector edges in linear light preserves physical energy across diagonal
/// lines and curved bends, avoiding the sRGB gamma darkening that thins light strokes on dark
/// grounds.
#[must_use]
pub fn blend_linear(under: Rgb8, over: Rgb8, coverage: u8) -> Rgb8 {
    Rgb8 {
        r: mix_light(under.r, over.r, coverage),
        g: mix_light(under.g, over.g, coverage),
        b: mix_light(under.b, over.b, coverage),
    }
}

/// A pixel of text lighter than its ground: between the mix of small type, on the sRGB values
/// with a raised coverage, and the mix as light, `share` 256ths of the way to the second.
fn light_text(under: Rgb8, over: Rgb8, coverage: u8, share: u32) -> Rgb8 {
    let share = share.min(256);
    let small = raised(coverage, over, under);
    let channel = |under: u8, over: u8| {
        let both = u32::from(mix(under, over, small))
            .saturating_mul(256_u32.saturating_sub(share))
            .saturating_add(u32::from(mix_light(under, over, coverage)).saturating_mul(share));
        u8::try_from(both.saturating_add(128) >> 8).unwrap_or(u8::MAX)
    };
    Rgb8 {
        r: channel(under.r, over.r),
        g: channel(under.g, over.g),
        b: channel(under.b, over.b),
    }
}

/// The alpha that light text of `coverage` has where its paper is left out: the one with which a
/// viewer, who mixes the sRGB values, gets on that paper what [`light_text`] paints there.
fn weighed(paper: Rgb8, over: Rgb8, coverage: u8, share: u32) -> u8 {
    let mixed = light_text(paper, over, coverage, share);
    let channels = [
        (paper.r, mixed.r, over.r),
        (paper.g, mixed.g, over.g),
        (paper.b, mixed.b, over.b),
    ];
    // Of the channel that differs most, which tells it most finely.
    let (from, at, to) = channels
        .into_iter()
        .max_by_key(|(from, _, to)| from.abs_diff(*to))
        .unwrap_or((0, coverage, u8::MAX));
    let whole = u32::from(from.abs_diff(to)).max(1);
    let part = u32::from(from.abs_diff(at)).saturating_mul(255);
    let nearest = part.saturating_add(whole >> 1).checked_div(whole);
    u8::try_from(nearest.unwrap_or(255)).unwrap_or(u8::MAX)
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
            alpha: None,
            cutting: false,
            paper: background,
            clip: None,
            linear_vectors: false,
            fit_text: true,
        })
    }

    /// A canvas without its paper. The colour under a clear pixel, which some programs let
    /// through when they scale an image, is still the paper's.
    fn bare(width: u32, height: u32, background: Rgb8) -> Result<Canvas, ExportError> {
        let whole = Canvas::new(width, height, background)?;
        let count = whole.data.len().checked_div(3).unwrap_or(0);
        Ok(Canvas {
            alpha: Some(vec![0; count]),
            ..whole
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
                dash,
                gaps,
            } => match border_ring(*rect, *radius, *stroke, dash.as_ref(), gaps) {
                None => self.rect(*rect, *radius, *fill, stroke.map(|s| (s.width, s.color))),
                Some(border) => {
                    self.rect(*rect, *radius, *fill, None);
                    if !border.path.is_empty() {
                        self.symbol(Point { x: 0, y: 0 }, &[border], Join::Miter);
                    }
                }
            },
            OpKind::Route {
                points,
                radius,
                width,
                color,
                dash,
                stem,
                gaps,
            } => {
                if dash.is_none() && stem.is_none() && gaps.is_empty() {
                    let turns = bends(points, *radius, *width);
                    self.fill(&route(points, &turns, *width), Fill::NonZero, *color);
                } else {
                    let whole = match dash {
                        Some(dash) => dashes(points, *radius, *width, *dash),
                        None => vec![Stretch {
                            points: points.clone(),
                            bends: bends(points, *radius, *width),
                        }],
                    };
                    let whole = if gaps.is_empty() {
                        whole
                    } else {
                        cut_stretches(points, *radius, *width, &whole, gaps)
                    };
                    match stem {
                        Some(stem) => {
                            let (own, shared) = parted(points, &whole, *stem, *width);
                            for (part, color) in [(own, *color), (shared, stem.color)] {
                                let path: Vec<Command> = part
                                    .iter()
                                    .flat_map(|s| route(&s.points, &s.bends, *width))
                                    .collect();
                                self.fill(&path, Fill::NonZero, color);
                            }
                        }
                        None => {
                            let path: Vec<Command> = whole
                                .iter()
                                .flat_map(|s| route(&s.points, &s.bends, *width))
                                .collect();
                            self.fill(&path, Fill::NonZero, *color);
                        }
                    }
                }
            }
            OpKind::Curve {
                pieces,
                width,
                color,
                dash,
            } => {
                let mut path = Vec::new();
                for (i, piece) in pieces.iter().enumerate() {
                    if i == 0 {
                        path.push(Command::MoveTo(at(piece.p0)));
                    }
                    match piece.kind {
                        tympan_kernel::CurveKind::Line => {
                            path.push(Command::LineTo(at(piece.p3)));
                        }
                        tympan_kernel::CurveKind::Quad { ctrl } => {
                            path.push(Command::QuadTo(at(ctrl), at(piece.p3)));
                        }
                        tympan_kernel::CurveKind::Cubic { c1, c2 } => {
                            path.push(Command::CurveTo(at(c1), at(c2), at(piece.p3)));
                        }
                    }
                }
                let w = pixels(*width);
                let mut base_stroke = zeno::Stroke::new(w);
                base_stroke.cap(Cap::Round).join(Join::Round);
                let dash_arr;
                if let Some(d) = dash {
                    dash_arr = [pixels(d.on), pixels(d.off)];
                    base_stroke.dash(&dash_arr, 0.0);
                }
                self.paint(&path, base_stroke, &Source::Solid(*color));
            }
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
            OpKind::Area {
                upper, lower, fill, ..
            } => {
                let outline = area_outline(upper, lower);
                self.fill(&polygon(&outline), Fill::NonZero, *fill);
            }
            OpKind::Glyphs {
                line,
                origin,
                color,
            } => {
                // A line is one path, so that a rule which meets a glyph is one shape with it:
                // its strength is that of its words, the largest type in it.
                let size = line.runs().map(|run| run.size).max().unwrap_or(0);
                self.text(&text(line, *origin, outlines, self.fit_text)?, *color, size);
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
            OpKind::Symbol { origin, shapes } => self.symbol(*origin, shapes, Join::Miter),
            OpKind::Outline {
                rect,
                shape,
                unit,
                radius,
                fill,
                stroke,
                dash,
            } => {
                let shapes = shape.painted(*rect, *unit, *radius, *fill, *stroke, dash.as_ref());
                self.symbol(Point { x: 0, y: 0 }, &shapes, Join::Round);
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
            let mut clear = usize::try_from(row).ok().and_then(|y| {
                let rows = self.alpha.as_mut()?.chunks_exact_mut(wide.max(1));
                rows.into_iter().nth(y)
            });
            for (column, &coverage) in (placement.left..).zip(covered) {
                if coverage == 0 || clipped(clip, column, row) {
                    continue;
                }
                let Some([r, g, b]) = usize::try_from(column).ok().and_then(|x| pixels.get_mut(x))
                else {
                    continue;
                };
                let alpha = usize::try_from(column)
                    .ok()
                    .and_then(|x| clear.as_deref_mut()?.get_mut(x));
                if self.cutting {
                    if let Some(alpha) = alpha {
                        *alpha = mix(*alpha, 0, coverage);
                    }
                    continue;
                }
                let under = Rgb8 {
                    r: *r,
                    g: *g,
                    b: *b,
                };
                // Where the paper is left out and nothing hides it, the coverage is the pixel's
                // alpha, and its colour takes of the new one the share it has in the whole.
                let alpha = alpha.filter(|alpha| **alpha < u8::MAX);
                let on_paper = alpha.is_some();
                let coverage = alpha.map_or(coverage, |alpha| {
                    let coverage = match source {
                        Source::Text(c, share) if luma(*c) > luma(self.paper) => {
                            weighed(self.paper, *c, coverage, *share)
                        }
                        Source::Solid(_) | Source::Text(..) | Source::Gradient { .. } => coverage,
                    };
                    let share;
                    (*alpha, share) = laid_over(*alpha, coverage);
                    share
                });
                let colour = match source {
                    Source::Solid(c) => *c,
                    Source::Text(c, share) if !on_paper && luma(*c) > luma(under) => {
                        let mixed = light_text(under, *c, coverage, *share);
                        (*r, *g, *b) = (mixed.r, mixed.g, mixed.b);
                        continue;
                    }
                    Source::Text(c, _) => *c,
                    Source::Gradient { from, to, stops } => {
                        let (dx, dy) = (to.x - from.x, to.y - from.y);
                        let length = dx * dx + dy * dy;
                        let (x, y) = (float(column) + 0.5, float(row) + 0.5);
                        let t = if length > 0.0 {
                            ((x - from.x) * dx + (y - from.y) * dy) / length
                        } else {
                            1.0
                        };
                        stop_colour(stops, t.clamp(0.0, 1.0))
                    }
                };
                if self.linear_vectors && !on_paper && !matches!(source, Source::Text(..)) {
                    let mixed = blend_linear(under, colour, coverage);
                    (*r, *g, *b) = (mixed.r, mixed.g, mixed.b);
                } else {
                    *r = mix(under.r, colour.r, coverage);
                    *g = mix(under.g, colour.g, coverage);
                    *b = mix(under.b, colour.b, coverage);
                }
            }
        }
    }

    fn fill(&mut self, path: &[Command], rule: Fill, color: Rgb8) {
        self.paint(path, rule, &Source::Solid(color));
    }

    /// The glyphs and rules of one line, whose largest em is `size` 1024ths of a pixel.
    fn text(&mut self, path: &[Command], color: Rgb8, size: i32) {
        self.paint(path, Fill::NonZero, &Source::Text(color, as_light(size)));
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
    fn symbol(&mut self, origin: Point, shapes: &[Shape<Rgb8>], join: Join) {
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
                // Butt ends, and for a symbol mitre joins, as an SVG viewer draws by default,
                // unless the symbol says round.
                let mut style = Stroke::new(width);
                style.join(if shape.round_joins { Join::Round } else { join });
                if shape.round_caps {
                    style.cap(Cap::Round);
                    let outline: Vec<Command> = dotted(&shape.path)
                        .iter()
                        .map(|c| command(*c, place))
                        .collect();
                    self.paint(&outline, style, &Source::Solid(stroke.color));
                } else {
                    self.paint(&path, style, &Source::Solid(stroke.color));
                }
            }
        }
    }

    fn encode(self, per_metre: Option<u32>) -> Result<Vec<u8>, ExportError> {
        let failed = |error: png::EncodingError| ExportError::Encode(error.to_string());
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, self.width, self.height);
        encoder.set_color(match self.alpha {
            None => png::ColorType::Rgb,
            Some(_) => png::ColorType::Rgba,
        });
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
        encoder.set_compression(png::Compression::Balanced);
        if let Some(density) = per_metre {
            encoder.set_pixel_dims(Some(png::PixelDimensions {
                xppu: density,
                yppu: density,
                unit: png::Unit::Meter,
            }));
        }
        let mut writer = encoder.write_header().map_err(failed)?;
        let written = match &self.alpha {
            None => writer.write_image_data(&self.data),
            Some(alpha) => {
                let (pixels, _) = self.data.as_chunks::<3>();
                let whole: Vec<u8> = pixels
                    .iter()
                    .zip(alpha)
                    .flat_map(|(&[r, g, b], &a)| [r, g, b, a])
                    .collect();
                writer.write_image_data(&whole)
            }
        };
        written.map_err(failed)?;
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

/// The path with every subpath of no length written as a move and a close. With round ends an
/// SVG viewer draws such a subpath as a dot however it is written; the rasteriser does only so.
fn dotted(path: &[PathCommand]) -> Vec<PathCommand> {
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

fn command(c: PathCommand, place: impl Fn(Point) -> Vector) -> Command {
    match c {
        PathCommand::MoveTo(p) => Command::MoveTo(place(p)),
        PathCommand::LineTo(p) => Command::LineTo(place(p)),
        PathCommand::QuadTo(c, p) => Command::QuadTo(place(c), place(p)),
        PathCommand::CubicTo(a, b, p) => Command::CurveTo(place(a), place(b), place(p)),
        PathCommand::Close => Command::Close,
    }
}

/// The glyphs and rules of a line as one path, so that outlines which touch are covered once.
fn text(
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

    use super::*;

    #[test]
    fn the_table_of_light_is_the_srgb_curve() {
        for (value, &listed) in (0_u8..=255).zip(&LIGHT) {
            let c = f64::from(value) / 255.0;
            if c <= 0.040_45 {
                let off = (c / 12.92 * 65_535.0 - f64::from(listed)).abs();
                assert!(off <= 0.5 + 1e-6, "{value}: {listed}");
            } else {
                // The light is ((c + 0.055) / 1.055) to the power 2.4, so its fifth power is
                // the twelfth of that base: whole powers, the same on every machine. The
                // listed number is the nearest when the base lies between those of the two
                // halves beside it.
                let base = ((c + 0.055) / 1.055).powi(12);
                let below = ((f64::from(listed) - 0.5) / 65_535.0).powi(5);
                let above = ((f64::from(listed) + 0.5) / 65_535.0).powi(5);
                assert!(
                    below * (1.0 - 1e-9) <= base && base <= above * (1.0 + 1e-9),
                    "{value}: {listed}"
                );
            }
            // Every value has its own light, so the way back is exact.
            assert_eq!(coded(light(value)), value);
        }
        assert_eq!((coded(0), coded(u32::MAX)), (0, 255));
        // Half the light of white is 188, not 128.
        assert_eq!(coded(65_535 / 2), 188);
    }

    #[test]
    fn the_share_mixed_as_light_goes_by_the_size_of_the_type() {
        let at = |pixels: i32| as_light(pixels * PIXEL);
        assert_eq!([0, 6, 9].map(at), [0, 0, 0]);
        assert_eq!([14, 17, 400].map(at), [256, 256, 256]);
        // 8.9 pixels, a 14 unit label of a figure shown at 0.64, and 11.5 between the two.
        assert_eq!(as_light(9114), 0);
        assert_eq!(as_light(11 * PIXEL + PIXEL / 2), 128);
        assert!((9..14).all(|pixels| at(pixels) < at(pixels + 1)));
        assert_eq!(as_light(i32::MIN), 0);
    }

    const WHITE: Rgb8 = Rgb8 {
        r: 255,
        g: 255,
        b: 255,
    };
    const BLACK: Rgb8 = Rgb8 { r: 0, g: 0, b: 0 };

    #[test]
    fn light_text_is_mixed_between_the_two_rules() {
        // White on black, half covered: 128 on the sRGB values, 188 as light.
        assert_eq!(mix(0, 255, 128), 128);
        assert_eq!(mix_light(0, 255, 128), 188);
        // Small type: the coverage raised by 144/256 of a quarter, and nothing else.
        assert_eq!(raised(128, WHITE, BLACK), 164);
        assert_eq!(light_text(BLACK, WHITE, 128, 0).g, mix(0, 255, 164));
        assert_eq!(light_text(BLACK, WHITE, 128, 256).g, 188);
        assert_eq!(light_text(BLACK, WHITE, 128, 128).g, 176);
        // A faint pixel between two letters: 26 as it is, 38 raised, 90 as light.
        assert_eq!(light_text(BLACK, WHITE, 26, 0).g, 38);
        assert_eq!(light_text(BLACK, WHITE, 26, 256).g, 90);
        let pale = Rgb8 {
            r: 230,
            g: 200,
            b: 90,
        };
        let deep = Rgb8 {
            r: 20,
            g: 30,
            b: 60,
        };
        for share in [0, 100, 256, 1000] {
            // Nothing covered is the ground and all covered is the text.
            assert_eq!(light_text(deep, pale, 0, share), deep);
            assert_eq!(light_text(deep, pale, 255, share), pale);
            // More coverage is never further from the text, and never under the sRGB mix.
            let off = |coverage| light_text(deep, pale, coverage, share).g.abs_diff(pale.g);
            assert!((0..255).all(|coverage| off(coverage + 1) <= off(coverage)));
            assert!(
                (0..=255).all(|coverage| light_text(deep, pale, coverage, share).g
                    >= mix(deep.g, pale.g, coverage))
            );
        }
    }

    /// Light type without its paper: over that paper a viewer gets what the opaque picture has.
    #[test]
    fn light_type_keeps_its_weight_without_its_paper() {
        let paper = Rgb8 {
            r: 14,
            g: 19,
            b: 34,
        };
        for share in [0, 100, 256] {
            for coverage in 0..=255 {
                let alpha = weighed(paper, WHITE, coverage, share);
                let opaque = light_text(paper, WHITE, coverage, share);
                assert!(alpha >= coverage);
                assert!(mix(paper.r, 255, alpha).abs_diff(opaque.r) <= 1);
                assert!(mix(paper.b, 255, alpha).abs_diff(opaque.b) <= 12);
            }
            let ends = [0, 255].map(|coverage| weighed(paper, WHITE, coverage, share));
            assert_eq!(ends, [0, 255]);
        }
        // Clear, then half covered, then half of what is left.
        assert_eq!(laid_over(0, 128), (128, 255));
        assert_eq!(laid_over(128, 128), (192, 170));
        assert_eq!(laid_over(0, 0), (0, 0));
    }

    #[test]
    fn blend_linear_preserves_light_energy_and_avoids_srgb_gamma_darkening() {
        let dark_paper = Rgb8 {
            r: 0x0E,
            g: 0x13,
            b: 0x22,
        };
        let strokes = [
            WHITE,
            Rgb8 {
                r: 0x7C,
                g: 0xAE,
                b: 0xFF,
            }, // dark blue
            Rgb8 {
                r: 0xED,
                g: 0x6F,
                b: 0x14,
            }, // orange
        ];
        for stroke in strokes {
            assert_eq!(blend_linear(dark_paper, stroke, 0), dark_paper);
            assert_eq!(blend_linear(dark_paper, stroke, 255), stroke);
            assert_eq!(blend_linear(stroke, stroke, 128), stroke);

            // At 50% coverage on dark paper, linear blending retains ~50% linear light energy,
            // whereas sRGB blending suffers severe gamma darkening.
            let lin = blend_linear(dark_paper, stroke, 128);
            let srgb = Rgb8 {
                r: mix(dark_paper.r, stroke.r, 128),
                g: mix(dark_paper.g, stroke.g, 128),
                b: mix(dark_paper.b, stroke.b, 128),
            };
            let energy = |c: Rgb8| light(c.r) + light(c.g) + light(c.b);
            let target = (energy(dark_paper) + energy(stroke)) / 2;
            assert!(
                energy(lin).abs_diff(target) <= 800,
                "linear blend energy {} should track physical midpoint {target}",
                energy(lin)
            );
            assert!(
                energy(lin) > energy(srgb) + 10_000,
                "linear blend ({}) should beat gamma-darkened sRGB ({})",
                energy(lin),
                energy(srgb)
            );

            // Every channel moves monotonically toward `stroke` as coverage increases.
            for c in 0_u8..255 {
                let a = blend_linear(dark_paper, stroke, c);
                let b = blend_linear(dark_paper, stroke, c + 1);
                assert!(
                    b.r.abs_diff(stroke.r) <= a.r.abs_diff(stroke.r)
                        && b.g.abs_diff(stroke.g) <= a.g.abs_diff(stroke.g)
                        && b.b.abs_diff(stroke.b) <= a.b.abs_diff(stroke.b),
                    "non-monotonic channel at coverage {c}: {a:?} -> {b:?} toward {stroke:?}"
                );
            }
        }
    }

    struct NoOutlines;
    impl Outlines for NoOutlines {
        fn outline(
            &self,
            _instance: tympan_model::text::FontInstance,
            _glyph: u16,
        ) -> Option<tympan_model::text::Outline> {
            None
        }
    }

    #[test]
    fn linear_vector_compositing_removes_gamma_darkening_on_diagonal_and_curved_dark_strokes() {
        let dark_paper = Rgb8 {
            r: 0x0E,
            g: 0x13,
            b: 0x22,
        };
        let blue_stroke = Rgb8 {
            r: 0x7C,
            g: 0xAE,
            b: 0xFF,
        };
        let orange_stroke = Rgb8 {
            r: 0xED,
            g: 0x6F,
            b: 0x14,
        };
        let pt = |x: i32, y: i32| Point {
            x: x * PIXEL,
            y: y * PIXEL,
        };
        let ops = [
            // 45-degree diagonal stroke across the dark canvas.
            OpKind::Line {
                points: vec![pt(4, 4), pt(28, 28)],
                width: 2 * PIXEL,
                color: blue_stroke,
                group: 0,
            },
            // 90-degree orthogonal route with a curved bend.
            OpKind::Route {
                points: vec![pt(4, 24), pt(16, 24), pt(16, 8)],
                radius: 8 * PIXEL,
                width: 2 * PIXEL,
                color: orange_stroke,
                dash: None,
                stem: None,
                gaps: Vec::new(),
            },
        ];

        let mut srgb_canvas = Canvas::new(32, 32, dark_paper).expect("canvas");
        let mut linear_canvas = Canvas::new(32, 32, dark_paper).expect("canvas");
        linear_canvas.linear_vectors = true;

        for op in &ops {
            srgb_canvas.op(op, &NoOutlines).expect("srgb op");
            linear_canvas.op(op, &NoOutlines).expect("linear op");
        }

        let mut anti_aliased_pixels = 0_u32;
        let mut srgb_energy = 0_u64;
        let mut linear_energy = 0_u64;
        let energy = |px: &[u8; 3]| u64::from(light(px[0]) + light(px[1]) + light(px[2]));
        let paper_px = [dark_paper.r, dark_paper.g, dark_paper.b];
        let blue_px = [blue_stroke.r, blue_stroke.g, blue_stroke.b];
        let orange_px = [orange_stroke.r, orange_stroke.g, orange_stroke.b];

        let (srgb_pixels, _) = srgb_canvas.data.as_chunks::<3>();
        let (linear_pixels, _) = linear_canvas.data.as_chunks::<3>();
        for (s, l) in srgb_pixels.iter().zip(linear_pixels) {
            if *s == paper_px || *s == blue_px || *s == orange_px {
                // Fully uncovered paper and fully covered interior pixels match exactly.
                assert_eq!(s, l);
                continue;
            }
            anti_aliased_pixels += 1;
            let es = energy(s);
            let el = energy(l);
            assert!(
                el >= es,
                "linear edge pixel ({l:?}) should never be dimmer than sRGB ({s:?})"
            );
            srgb_energy += es;
            linear_energy += el;
        }
        assert!(
            anti_aliased_pixels > 40,
            "expected diagonal + curved bend anti-aliased edge pixels, found {anti_aliased_pixels}"
        );
        assert!(
            linear_energy > srgb_energy + 200_000,
            "linear compositing ({linear_energy}) should significantly exceed gamma-darkened sRGB ({srgb_energy})"
        );

        // Default `png()` matches `png_with_options(..., PngRenderOptions::default())` byte-for-byte.
        let drawing = Drawing {
            width: 32 * PIXEL,
            height: 32 * PIXEL,
            background: dark_paper,
            ops: ops
                .into_iter()
                .map(|kind| tympan_model::drawing::Op {
                    item: 0,
                    parts: false,
                    kind,
                })
                .collect(),
        };
        let default_bytes = png(&drawing, &NoOutlines).expect("default png");
        let explicit_default =
            png_with_options(&drawing, &NoOutlines, PngRenderOptions::default()).expect("opt png");
        assert_eq!(default_bytes, explicit_default);
        let linear_bytes = png_with_options(
            &drawing,
            &NoOutlines,
            PngRenderOptions {
                linear_vectors: true,
                ..PngRenderOptions::default()
            },
        )
        .expect("linear png");
        assert_ne!(default_bytes, linear_bytes);
    }

    #[test]
    fn fit_text_option_controls_raster_vertical_fitting() {
        use tympan_kernel::fit::{Lines, Takes};
        use tympan_model::kit::FontId;
        use tympan_model::text::{FontInstance, Glyph, Heights, Outline};

        struct BarOutline;
        impl Outlines for BarOutline {
            fn outline(&self, _instance: FontInstance, _glyph: u16) -> Option<Outline> {
                // Solid rectangle from y=0 to y=700 (cap height) in 1000-upem font units.
                Some(Outline {
                    commands: vec![
                        PathCommand::MoveTo(Point { x: 0, y: 0 }),
                        PathCommand::LineTo(Point { x: 400, y: 0 }),
                        PathCommand::LineTo(Point { x: 400, y: 700 }),
                        PathCommand::LineTo(Point { x: 0, y: 700 }),
                        PathCommand::Close,
                    ],
                })
            }
        }

        // At 13px and 1000 upem, cap=700 is 9.1px unfitted, which vertical fitting snaps to 9.0px.
        let run = Run {
            text: "I".to_owned(),
            instance: FontInstance {
                font: FontId(0),
                weight: 400,
                optical_size: 13 * PIXEL,
            },
            upem: 1000,
            size: 13 * PIXEL,
            glyphs: vec![Glyph {
                id: 1,
                x: 0,
                y: 0,
                cluster: 0,
                takes: Takes {
                    x: false,
                    cap: true,
                },
            }],
            advance: 6 * PIXEL,
            ascent: 10 * PIXEL,
            descent: 3 * PIXEL,
            ink: Rect {
                x0: 0,
                y0: -10 * PIXEL,
                x1: 6 * PIXEL,
                y1: 0,
            },
            unfitted: Rect {
                x0: 0,
                y0: -10 * PIXEL,
                x1: 6 * PIXEL,
                y1: 0,
            },
            heights: Some(Heights {
                lines: Lines {
                    x: 500,
                    cap: 700,
                    over: 15,
                },
                high: 700,
                low: 0,
                level: true,
            }),
        };
        let drawing = Drawing {
            width: 16 * PIXEL,
            height: 16 * PIXEL,
            background: WHITE,
            ops: vec![tympan_model::drawing::Op {
                item: 0,
                parts: false,
                kind: OpKind::Glyphs {
                    line: Line::from(run),
                    origin: Point {
                        x: 2 * PIXEL,
                        y: 12 * PIXEL,
                    },
                    color: BLACK,
                },
            }],
        };

        let fitted = png_with_options(&drawing, &BarOutline, PngRenderOptions::default())
            .expect("fitted png");
        let unfitted = png_with_options(
            &drawing,
            &BarOutline,
            PngRenderOptions {
                fit_text: false,
                ..PngRenderOptions::default()
            },
        )
        .expect("unfitted png");
        assert_eq!(fitted, png(&drawing, &BarOutline).expect("default png"));
        assert_ne!(fitted, unfitted);
    }
}
