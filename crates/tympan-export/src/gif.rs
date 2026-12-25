//! The animated GIF ([export RFC, "GIF"]): the edges of a figure drawn in the order the source
//! states them, over the still figure that was checked.
//!
//! The first frame is the whole figure, as in the PNG. Then, for each edge in turn, the other
//! edges and their labels are faded and the edge's own line is traced from its start, ending
//! with its arrowhead. Frames change paint only: nothing is moved, and no pixel is painted that
//! the still figure does not paint, so what was checked for the still holds for every frame.
//!
//! One palette serves all frames. The figure's own colours, and their faded forms, are in it
//! exactly; the rest of its room goes to the commonest blends of antialiasing. Nothing is
//! dithered. A frame holds only the rectangle that changed.
//!
//! [export RFC, "GIF"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md#gif

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use tympan_model::drawing::{Drawing, OpKind};
use tympan_model::geom::{Point, Rect};
use tympan_model::kit::{Paint, Rgb8};
use tympan_model::text::Outlines;

use crate::png::Canvas;
use crate::snapdraw::{ExportError, PIXEL, size};

/// The most pixels of all frames together.
pub const GIF_PIXEL_LIMIT: u64 = 512_000_000;

/// Hundredths of a second: the still figure, a step of a trace and a finished edge.
const STILL: u16 = 200;
const TRACE: u16 = 4;
const HELD: u16 = 70;

/// The fewest and most frames of one trace; between them one for each fortieth of the width.
const FEWEST: i64 = 6;
const MOST: i64 = 24;

/// The share of its own colour, in 256ths, a faded line or label keeps.
const KEPT: u32 = 112;

/// The colours of a GIF, less one for the unchanged pixels of a frame.
const COLOURS: usize = 255;

/// One edge of the figure: the entries of the drawing that are its line, its arrowhead and its
/// label.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Step {
    /// The routes of the edge.
    pub lines: Vec<usize>,
    /// Its arrowheads.
    pub heads: Vec<usize>,
    /// The glyph runs of its label.
    pub labels: Vec<usize>,
}

/// The rectangle of one frame that differs from the one before.
struct Frame {
    left: usize,
    top: usize,
    width: usize,
    height: usize,
    /// `None` where the pixel is as it was.
    pixels: Vec<Option<[u8; 3]>>,
    delay: u16,
}

fn faded(colour: Rgb8, background: Rgb8) -> Rgb8 {
    let mix = |c: u8, under: u8| {
        let kept = u32::from(c).saturating_mul(KEPT);
        let rest = u32::from(under).saturating_mul(256_u32.saturating_sub(KEPT));
        u8::try_from(kept.saturating_add(rest) >> 8).unwrap_or(u8::MAX)
    };
    Rgb8 {
        r: mix(colour.r, background.r),
        g: mix(colour.g, background.g),
        b: mix(colour.b, background.b),
    }
}

/// An entry of an edge in its faded colour.
fn pale(kind: &OpKind, background: Rgb8) -> OpKind {
    let mut kind = kind.clone();
    if let OpKind::Route {
        stem: Some(stem), ..
    } = &mut kind
    {
        stem.color = faded(stem.color, background);
    }
    match &mut kind {
        OpKind::Route { color, .. }
        | OpKind::Head { color, .. }
        | OpKind::Glyphs { color, .. }
        | OpKind::Rule { color, .. }
        | OpKind::Line { color, .. }
        | OpKind::Dot { color, .. } => {
            *color = faded(*color, background);
        }
        OpKind::Polygon { fill, .. } | OpKind::Area { fill, .. } => {
            *fill = faded(*fill, background)
        }
        OpKind::Rect { .. } | OpKind::Outline { .. } | OpKind::Symbol { .. } => {}
    }
    kind
}

/// The length of a route in pixels, along its corners.
fn length(points: &[Point]) -> i64 {
    points
        .windows(2)
        .map(|leg| match leg {
            [a, b] => i64::from(b.x.saturating_sub(a.x).saturating_abs())
                .saturating_add(i64::from(b.y.saturating_sub(a.y).saturating_abs())),
            _ => 0,
        })
        .fold(0_i64, i64::saturating_add)
        >> 10
}

/// Rectangles of whole pixels that hold the first `drawn` pixels of a route `width` units wide.
fn swept(points: &[Point], width: i32, drawn: i64) -> Vec<Rect> {
    // Room for the line and its bends on every side.
    let room = (width >> 10).saturating_add(1);
    let mut left = drawn;
    let mut rects = Vec::new();
    for leg in points.windows(2) {
        let [a, b] = leg else {
            continue;
        };
        if left <= 0 {
            break;
        }
        let (ax, ay) = (a.x >> 10, a.y >> 10);
        let (bx, by) = (b.x >> 10, b.y >> 10);
        let whole = i64::from(bx.saturating_sub(ax).saturating_abs())
            .saturating_add(i64::from(by.saturating_sub(ay).saturating_abs()));
        let along = i32::try_from(left.min(whole)).unwrap_or(0);
        let (ex, ey) = (
            ax.saturating_add(bx.saturating_sub(ax).signum().saturating_mul(along)),
            ay.saturating_add(by.saturating_sub(ay).signum().saturating_mul(along)),
        );
        // A leg drawn in part ends where the trace is; a whole one takes its corner too.
        let ahead = if left > whole { room } else { 0 };
        let upright = ax == bx;
        let (side, end) = if upright {
            (room, ahead)
        } else {
            (ahead, room)
        };
        rects.push(Rect {
            x0: ax.min(ex).saturating_sub(side),
            y0: ay.min(ey).saturating_sub(end),
            x1: ax.max(ex).saturating_add(side).saturating_add(1),
            y1: ay.max(ey).saturating_add(end).saturating_add(1),
        });
        left = left.saturating_sub(whole);
    }
    rects
}

/// The frames as they are made: each is compared with the one before.
struct Film {
    before: Vec<u8>,
    width: usize,
    frames: Vec<Frame>,
}

impl Film {
    fn shoot(&mut self, canvas: &Canvas, delay: u16) {
        let width = self.width.max(1);
        let (now, _) = canvas.data.as_chunks::<3>();
        let (was, _) = self.before.as_chunks::<3>();
        let changed = now
            .iter()
            .zip(was)
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .map(|(n, _)| {
                (
                    n.checked_rem(width).unwrap_or(0),
                    n.checked_div(width).unwrap_or(0),
                )
            });
        let mut bounds: Option<(usize, usize, usize, usize)> = None;
        for (x, y) in changed {
            let (x0, y0, x1, y1) = bounds.unwrap_or((x, y, x, y));
            bounds = Some((x0.min(x), y0.min(y), x1.max(x), y1.max(y)));
        }
        let Some((x0, y0, x1, y1)) = bounds else {
            // Nothing changed: the frame before stays up for longer.
            if let Some(last) = self.frames.last_mut() {
                last.delay = last.delay.saturating_add(delay);
            }
            return;
        };
        let (wide, high) = (
            x1.saturating_sub(x0).saturating_add(1),
            y1.saturating_sub(y0).saturating_add(1),
        );
        let pixels = now
            .chunks_exact(width)
            .zip(was.chunks_exact(width))
            .skip(y0)
            .take(high)
            .flat_map(|(a, b)| a.iter().zip(b).skip(x0).take(wide))
            .map(|(a, b)| (a != b).then_some(*a))
            .collect();
        self.frames.push(Frame {
            left: x0,
            top: y0,
            width: wide,
            height: high,
            pixels,
            delay,
        });
        self.before.clone_from(&canvas.data);
    }
}

/// The colours the figure is made of, and the faded forms of those of its edges.
fn own_colours(drawing: &Drawing, steps: &[Step]) -> Vec<[u8; 3]> {
    let mut colours = vec![drawing.background];
    for (n, op) in drawing.ops.iter().enumerate() {
        let of_edge = steps
            .iter()
            .any(|s| s.lines.contains(&n) || s.heads.contains(&n) || s.labels.contains(&n));
        let mut own = Vec::new();
        match &op.kind {
            OpKind::Rect { fill, stroke, .. } => {
                own.extend(*fill);
                own.extend(stroke.map(|s| s.color));
            }
            OpKind::Outline { fill, stroke, .. } => {
                own.push(*fill);
                own.extend(stroke.map(|s| s.color));
            }
            OpKind::Route { color, stem, .. } => {
                own.push(*color);
                own.extend(stem.map(|s| s.color));
            }
            OpKind::Head { color, .. }
            | OpKind::Glyphs { color, .. }
            | OpKind::Rule { color, .. }
            | OpKind::Line { color, .. }
            | OpKind::Dot { color, .. } => own.push(*color),
            OpKind::Polygon { fill, .. } | OpKind::Area { fill, .. } => own.push(*fill),
            OpKind::Symbol { shapes, .. } => {
                for shape in shapes {
                    if let Some(Paint::Solid(c)) = &shape.fill {
                        own.push(*c);
                    }
                    own.extend(shape.stroke.map(|s| s.color));
                }
            }
        }
        for colour in own {
            colours.push(colour);
            if of_edge {
                colours.push(faded(colour, drawing.background));
            }
        }
    }
    let mut seen = BTreeSet::new();
    colours
        .iter()
        .map(|c| [c.r, c.g, c.b])
        .filter(|c| seen.insert(*c))
        .collect()
}

fn apart(a: [u8; 3], b: [u8; 3]) -> u32 {
    a.iter()
        .zip(b)
        .map(|(x, y)| u32::from(x.abs_diff(y)).saturating_pow(2))
        .fold(0, u32::saturating_add)
}

/// The palette: the figure's own colours first, then, one at a time, the colour of the frames
/// whose pixels are furthest from what is taken, counted as often as they occur and by the
/// square of the distance. No pixel is then far off, and the common blends are exact.
fn palette(own: Vec<[u8; 3]>, film: &Film) -> Vec<[u8; 3]> {
    let mut counts: BTreeMap<[u8; 3], u64> = BTreeMap::new();
    for colour in film.frames.iter().flat_map(|f| f.pixels.iter().flatten()) {
        let count = counts.entry(*colour).or_insert(0);
        *count = count.saturating_add(1);
    }
    let mut taken = own;
    taken.truncate(COLOURS);
    let distance = |colour: [u8; 3], taken: &[[u8; 3]]| {
        taken
            .iter()
            .map(|&t| apart(t, colour))
            .min()
            .unwrap_or(u32::MAX)
    };
    // Each colour with its count and its distance from the nearest one taken.
    let mut rest: Vec<([u8; 3], u64, u32)> = counts
        .into_iter()
        .map(|(colour, count)| (colour, count, distance(colour, &taken)))
        .collect();
    while taken.len() < COLOURS {
        let mut best: Option<([u8; 3], u64)> = None;
        for &(colour, count, far) in &rest {
            let worth = count.saturating_mul(u64::from(far));
            if worth > best.map_or(0, |(_, most)| most) {
                best = Some((colour, worth));
            }
        }
        let Some((chosen, _)) = best else {
            break;
        };
        taken.push(chosen);
        for (colour, _, far) in &mut rest {
            *far = (*far).min(apart(*colour, chosen));
        }
    }
    taken
}

fn encode(width: u16, height: u16, own: Vec<[u8; 3]>, film: &Film) -> Result<Vec<u8>, ExportError> {
    let failed = |error: gif::EncodingError| ExportError::Encode(error.to_string());
    let colours = palette(own, film);
    // The index after the last colour stands for a pixel that does not change.
    let same = u8::try_from(colours.len()).unwrap_or(u8::MAX);
    let mut table: Vec<u8> = colours.iter().flatten().copied().collect();
    table.extend_from_slice(&[0, 0, 0]);
    let mut nearest: BTreeMap<[u8; 3], u8> = BTreeMap::new();
    let mut out = Vec::new();
    let mut encoder = gif::Encoder::new(&mut out, width, height, &table).map_err(failed)?;
    encoder.set_repeat(gif::Repeat::Infinite).map_err(failed)?;
    let short = |v: usize| u16::try_from(v).unwrap_or(u16::MAX);
    for frame in &film.frames {
        let indices: Vec<u8> = frame
            .pixels
            .iter()
            .map(|pixel| {
                pixel.map_or(same, |colour| {
                    *nearest.entry(colour).or_insert_with(|| {
                        let found = colours
                            .iter()
                            .enumerate()
                            .min_by_key(|(_, c)| apart(**c, colour));
                        found.map_or(0, |(n, _)| u8::try_from(n).unwrap_or(0))
                    })
                })
            })
            .collect();
        let written = gif::Frame {
            left: short(frame.left),
            top: short(frame.top),
            width: short(frame.width),
            height: short(frame.height),
            delay: frame.delay,
            dispose: gif::DisposalMethod::Keep,
            transparent: Some(same),
            buffer: Cow::Owned(indices),
            ..gif::Frame::default()
        };
        encoder.write_frame(&written).map_err(failed)?;
    }
    drop(encoder);
    Ok(out)
}

/// The frames of one trace of a line `long` pixels long on an image `width` wide.
fn frames_of(long: i64, width: u32) -> i64 {
    long.saturating_mul(40)
        .checked_div(i64::from(width))
        .unwrap_or(0)
        .clamp(FEWEST, MOST)
}

/// The animated GIF of a drawing in device pixels, whose edges are `steps` in the order they
/// are drawn. With no steps it is one still frame.
///
/// # Errors
///
/// As [`crate::png()`]; also [`ExportError::TooLong`] past [`GIF_PIXEL_LIMIT`].
pub fn gif(
    drawing_px: &Drawing,
    steps: &[Step],
    outlines: &dyn Outlines,
) -> Result<Vec<u8>, ExportError> {
    let across = drawing_px.width.checked_div(PIXEL).unwrap_or(0);
    let down = drawing_px.height.checked_div(PIXEL).unwrap_or(0);
    let (width, height) = size(across, down, u64::try_from(across).unwrap_or(0))?;
    let background = drawing_px.background;

    let line = |n: &usize| match drawing_px.ops.get(*n).map(|op| &op.kind) {
        Some(OpKind::Route { points, width, .. }) => Some((points.as_slice(), *width)),
        _ => None,
    };
    let count = steps
        .iter()
        .flat_map(|s| s.lines.iter().filter_map(line))
        .map(|(points, _)| frames_of(length(points), width))
        .fold(1_i64, i64::saturating_add);
    let pixels = u64::try_from(count)
        .unwrap_or(u64::MAX)
        .saturating_mul(u64::from(width))
        .saturating_mul(u64::from(height));
    if pixels > GIF_PIXEL_LIMIT {
        return Err(ExportError::TooLong {
            frames: u64::try_from(count).unwrap_or(u64::MAX),
        });
    }

    let mut still = Canvas::new(width, height, background)?;
    for op in &drawing_px.ops {
        still.op(&op.kind, outlines)?;
    }
    let mut film = Film {
        // Unlike the still in every pixel, so that the first frame is the whole image.
        before: still.data.iter().map(|b| !b).collect(),
        width: usize::try_from(width).unwrap_or(0),
        frames: Vec::new(),
    };
    film.shoot(&still, STILL);

    for (at, step) in steps.iter().enumerate() {
        // Everything of the other edges is faded, and this one's line and head until traced.
        let faint = |n: usize| {
            steps.iter().enumerate().any(|(other, s)| {
                s.lines.contains(&n)
                    || s.heads.contains(&n)
                    || (other != at && s.labels.contains(&n))
            })
        };
        let mut base = Canvas::new(width, height, background)?;
        for (n, op) in drawing_px.ops.iter().enumerate() {
            if faint(n) {
                base.op(&pale(&op.kind, background), outlines)?;
            } else {
                base.op(&op.kind, outlines)?;
            }
        }
        // What is traced stays while the next line of the same step is.
        for (place, n) in step.lines.iter().enumerate() {
            let last = place.saturating_add(1) == step.lines.len();
            let Some((points, line_width)) = line(n) else {
                continue;
            };
            let long = length(points);
            let shots = frames_of(long, width);
            for shot in 1..=shots {
                let mut canvas = base.clone();
                let drawn = long.saturating_mul(shot).checked_div(shots).unwrap_or(long);
                canvas.clip = Some(swept(points, line_width, drawn));
                if let Some(op) = drawing_px.ops.get(*n) {
                    canvas.op(&op.kind, outlines)?;
                }
                // What the still paints over the line stays over it.
                for op in drawing_px.ops.iter().skip(n.saturating_add(1)) {
                    if matches!(op.kind, OpKind::Rect { .. }) {
                        canvas.op(&op.kind, outlines)?;
                    }
                }
                canvas.clip = None;
                if shot < shots {
                    film.shoot(&canvas, TRACE);
                } else if last {
                    for op in step.heads.iter().filter_map(|h| drawing_px.ops.get(*h)) {
                        canvas.op(&op.kind, outlines)?;
                    }
                    film.shoot(&canvas, HELD);
                } else {
                    film.shoot(&canvas, TRACE);
                    base = canvas;
                }
            }
        }
    }
    let short = |v: u32| u16::try_from(v).ok().ok_or(ExportError::TooSmall);
    encode(
        short(width)?,
        short(height)?,
        own_colours(drawing_px, steps),
        &film,
    )
}
