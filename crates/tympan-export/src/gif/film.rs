//! The frames as a file: what changes from one to the next, and the colours.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use tympan_model::drawing::{Drawing, OpKind};
use tympan_model::kit::Paint;

use super::Step;
use super::motion::faded;
use crate::png::Canvas;
use crate::snapdraw::ExportError;

/// The colours of a GIF, less one for the unchanged pixels of a frame.
const COLOURS: usize = 255;

/// The rectangle of one frame that differs from the one before.
struct Frame {
    left: usize,
    top: usize,
    width: usize,
    height: usize,
    /// `None` where the pixel is as it was.
    pixels: Vec<Option<[u8; 3]>>,
    delay: u16,
    /// A blend of a fade: its colours are its own, not the shared palette's.
    blend: bool,
}

/// The frames as they are made: each is compared with the one before.
pub(super) struct Film {
    pub(super) before: Vec<u8>,
    width: usize,
    frames: Vec<Frame>,
}

impl Film {
    /// A film of nothing yet, whose first frame is the whole of `first`.
    pub(super) fn over(first: &Canvas) -> Self {
        Film {
            // Unlike it in every pixel, so that the first frame is the whole image.
            before: first.data.iter().map(|b| !b).collect(),
            width: usize::try_from(first.width).unwrap_or(0),
            frames: Vec::new(),
        }
    }

    pub(super) fn shoot(&mut self, canvas: &Canvas, delay: u16, blend: bool) {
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
            blend,
        });
        self.before.clone_from(&canvas.data);
    }
}

/// The colours the figure is made of, and the faded forms of those of its edges.
pub(super) fn own_colours(drawing: &Drawing, steps: &[Step]) -> Vec<[u8; 3]> {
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
            OpKind::Curve { color, .. }
            | OpKind::Head { color, .. }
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
fn palette<'f>(own: Vec<[u8; 3]>, frames: impl Iterator<Item = &'f Frame>) -> Vec<[u8; 3]> {
    let mut counts: BTreeMap<[u8; 3], u64> = BTreeMap::new();
    for colour in frames.flat_map(|f| f.pixels.iter().flatten()) {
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

/// A colour table, and the index of the nearest of its colours to each colour asked for.
struct Table {
    colours: Vec<[u8; 3]>,
    nearest: BTreeMap<[u8; 3], u8>,
}

impl Table {
    fn new(colours: Vec<[u8; 3]>) -> Self {
        Table {
            colours,
            nearest: BTreeMap::new(),
        }
    }

    /// The index after the last colour stands for a pixel that does not change.
    fn same(&self) -> u8 {
        u8::try_from(self.colours.len()).unwrap_or(u8::MAX)
    }

    fn bytes(&self) -> Vec<u8> {
        let mut bytes: Vec<u8> = self.colours.iter().flatten().copied().collect();
        bytes.extend_from_slice(&[0, 0, 0]);
        bytes
    }

    fn indices(&mut self, pixels: &[Option<[u8; 3]>]) -> Vec<u8> {
        let same = self.same();
        let colours = &self.colours;
        let nearest = &mut self.nearest;
        pixels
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
            .collect()
    }
}

pub(super) fn encode(
    width: u16,
    height: u16,
    own: Vec<[u8; 3]>,
    film: &Film,
) -> Result<Vec<u8>, ExportError> {
    let failed = |error: gif::EncodingError| ExportError::Encode(error.to_string());
    let mut shared = Table::new(palette(own, film.frames.iter().filter(|f| !f.blend)));
    let mut out = Vec::new();
    let mut encoder =
        gif::Encoder::new(&mut out, width, height, &shared.bytes()).map_err(failed)?;
    encoder.set_repeat(gif::Repeat::Infinite).map_err(failed)?;
    let short = |v: usize| u16::try_from(v).unwrap_or(u16::MAX);
    for frame in &film.frames {
        let mut its_own = frame
            .blend
            .then(|| Table::new(palette(Vec::new(), std::iter::once(frame))));
        let table = its_own.as_mut().unwrap_or(&mut shared);
        let indices = table.indices(&frame.pixels);
        let same = table.same();
        let written = gif::Frame {
            left: short(frame.left),
            top: short(frame.top),
            width: short(frame.width),
            height: short(frame.height),
            delay: frame.delay,
            dispose: gif::DisposalMethod::Keep,
            transparent: Some(same),
            palette: its_own.as_ref().map(Table::bytes),
            buffer: Cow::Owned(indices),
            ..gif::Frame::default()
        };
        encoder.write_frame(&written).map_err(failed)?;
    }
    drop(encoder);
    Ok(out)
}
