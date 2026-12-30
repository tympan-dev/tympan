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
//! A figure that states a `reveal` is animated another way ([`gif_frames`], [frames RFC]): each
//! of its frames is held, and faded into the next. A frame paints what the one before paints and
//! more, so a fade changes nothing but what is new. A blend has colours of its own.
//!
//! [frames RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-25-frames.md
//! [export RFC, "GIF"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md#gif

mod film;
mod motion;

use tympan_model::drawing::{Drawing, OpKind};
use tympan_model::geom::{Point, Rect};
use tympan_model::text::Outlines;

use crate::png::Canvas;
use crate::snapdraw::{ExportError, PIXEL, size};
use film::{Film, encode, own_colours};
use motion::{frames_of, length, pale, swept};

/// The most pixels of all frames together.
pub const GIF_PIXEL_LIMIT: u64 = 512_000_000;

/// Hundredths of a second: the still figure, a step of a trace and a finished edge.
const STILL: u16 = 200;

const TRACE: u16 = 4;

const HELD: u16 = 70;

/// Hundredths of a second of a stepped figure: a frame held, each blend of the fade to the next,
/// and the whole figure at the end.
const READ: u16 = 150;

const BLEND: u16 = 10;

const WHOLE: u16 = 300;

/// The blends of one fade.
const BLENDS: u16 = 4;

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

/// The pixels of `drawing`.
fn still(drawing: &Drawing, outlines: &dyn Outlines) -> Result<Canvas, ExportError> {
    let across = drawing.width.checked_div(PIXEL).unwrap_or(0);
    let down = drawing.height.checked_div(PIXEL).unwrap_or(0);
    let (width, height) = size(across, down, u64::try_from(across).unwrap_or(0))?;
    let mut canvas = Canvas::new(width, height, drawing.background)?;
    for op in &drawing.ops {
        canvas.op(&op.kind, outlines)?;
    }
    Ok(canvas)
}

/// The blend `step` of the fade from `was` to `now`: a pixel the two share is kept.
fn blend(was: &Canvas, now: &Canvas, step: u16) -> Canvas {
    let parts = u32::from(BLENDS).saturating_add(1);
    let of_now = u32::from(step).min(parts);
    let of_was = parts.saturating_sub(of_now);
    let mut mixed = now.clone();
    for (to, &from) in mixed.data.iter_mut().zip(&was.data) {
        let sum = u32::from(from)
            .saturating_mul(of_was)
            .saturating_add(u32::from(*to).saturating_mul(of_now))
            .saturating_add(parts >> 1);
        *to = u8::try_from(sum.checked_div(parts).unwrap_or(0)).unwrap_or(u8::MAX);
    }
    mixed
}

/// The animated GIF of a stepped figure: `frames` are its drawings in device pixels, each the
/// one before and more, on one canvas. Each is held and faded into the next, the last held
/// longest; then it starts again with the first.
///
/// # Errors
///
/// As [`gif`].
pub fn gif_frames(frames: &[Drawing], outlines: &dyn Outlines) -> Result<Vec<u8>, ExportError> {
    let Some(first) = frames.first() else {
        return Err(ExportError::TooSmall);
    };
    let start = still(first, outlines)?;
    let (width, height) = (start.width, start.height);
    let fades = u64::try_from(frames.len().saturating_sub(1)).unwrap_or(u64::MAX);
    let count = fades
        .saturating_mul(u64::from(BLENDS).saturating_add(1))
        .saturating_add(1);
    within(count, width, height)?;
    let mut film = Film::over(&start);
    let mut before: Option<Canvas> = None;
    for (at, drawing) in frames.iter().enumerate() {
        let now = still(drawing, outlines)?;
        if let Some(was) = &before {
            for step in 1..=BLENDS {
                film.shoot(&blend(was, &now, step), BLEND, true);
            }
            // The held frame is told from the one held before, not from the last blend, so
            // that every new pixel is written again in the shared palette.
            film.before.clone_from(&was.data);
        }
        let last = at.saturating_add(1) == frames.len();
        film.shoot(&now, if last { WHOLE } else { READ }, false);
        before = Some(now);
    }
    let short = |v: u32| u16::try_from(v).ok().ok_or(ExportError::TooSmall);
    let drawn = frames.last().unwrap_or(first);
    encode(
        short(width)?,
        short(height)?,
        own_colours(drawn, &[]),
        &film,
    )
}

/// [`ExportError::TooLong`] past [`GIF_PIXEL_LIMIT`].
fn within(frames: u64, width: u32, height: u32) -> Result<(), ExportError> {
    let pixels = frames
        .saturating_mul(u64::from(width))
        .saturating_mul(u64::from(height));
    if pixels > GIF_PIXEL_LIMIT {
        return Err(ExportError::TooLong { frames });
    }
    Ok(())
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
    let count = steps
        .iter()
        .flat_map(|s| s.lines.iter().filter_map(|&n| line_of(drawing_px, n)))
        .map(|(points, _)| frames_of(length(points), width))
        .fold(1_i64, i64::saturating_add);
    within(u64::try_from(count).unwrap_or(u64::MAX), width, height)?;

    let whole = still(drawing_px, outlines)?;
    let mut film = Film::over(&whole);
    film.shoot(&whole, STILL, false);

    let scene = Traced {
        drawing: drawing_px,
        steps,
        outlines,
        width,
        height,
    };
    for (at, step) in steps.iter().enumerate() {
        scene.trace(at, step, &mut film)?;
    }
    let short = |v: u32| u16::try_from(v).ok().ok_or(ExportError::TooSmall);
    encode(
        short(width)?,
        short(height)?,
        own_colours(drawing_px, steps),
        &film,
    )
}

/// The route at entry `n`: its points and width.
fn line_of(drawing: &Drawing, n: usize) -> Option<(&[Point], i32)> {
    match drawing.ops.get(n).map(|op| &op.kind) {
        Some(OpKind::Route { points, width, .. }) => Some((points.as_slice(), *width)),
        _ => None,
    }
}

/// What the frames of the traced steps are drawn from.
struct Traced<'a> {
    drawing: &'a Drawing,
    steps: &'a [Step],
    outlines: &'a dyn Outlines,
    width: u32,
    height: u32,
}

impl Traced<'_> {
    /// Shoots the trace of each line of the step at `at`, and its heads at the end.
    fn trace(&self, at: usize, step: &Step, film: &mut Film) -> Result<(), ExportError> {
        let mut base = self.base(at)?;
        // What is traced stays while the next line of the same step is.
        for (place, n) in step.lines.iter().enumerate() {
            let last = place.saturating_add(1) == step.lines.len();
            let Some((points, line_width)) = line_of(self.drawing, *n) else {
                continue;
            };
            let long = length(points);
            let shots = frames_of(long, self.width);
            for shot in 1..=shots {
                let drawn = long.saturating_mul(shot).checked_div(shots).unwrap_or(long);
                let mut canvas = self.part_drawn(&base, *n, swept(points, line_width, drawn))?;
                if shot < shots {
                    film.shoot(&canvas, TRACE, false);
                } else if last {
                    for op in step.heads.iter().filter_map(|h| self.drawing.ops.get(*h)) {
                        canvas.op(&op.kind, self.outlines)?;
                    }
                    film.shoot(&canvas, HELD, false);
                } else {
                    film.shoot(&canvas, TRACE, false);
                    base = canvas;
                }
            }
        }
        Ok(())
    }

    /// The figure as the step at `at` starts.
    fn base(&self, at: usize) -> Result<Canvas, ExportError> {
        // Everything of the other edges is faded, and this one's line and head until traced.
        let faint = |n: usize| {
            self.steps.iter().enumerate().any(|(other, s)| {
                s.lines.contains(&n)
                    || s.heads.contains(&n)
                    || (other != at && s.labels.contains(&n))
            })
        };
        let background = self.drawing.background;
        let mut base = Canvas::new(self.width, self.height, background)?;
        for (n, op) in self.drawing.ops.iter().enumerate() {
            if faint(n) {
                base.op(&pale(&op.kind, background), self.outlines)?;
            } else {
                base.op(&op.kind, self.outlines)?;
            }
        }
        Ok(base)
    }

    /// `base` with the line at entry `n` drawn within `clip`.
    fn part_drawn(&self, base: &Canvas, n: usize, clip: Vec<Rect>) -> Result<Canvas, ExportError> {
        let mut canvas = base.clone();
        canvas.clip = Some(clip);
        if let Some(op) = self.drawing.ops.get(n) {
            canvas.op(&op.kind, self.outlines)?;
        }
        // What the still paints over the line stays over it.
        for op in self.drawing.ops.iter().skip(n.saturating_add(1)) {
            if matches!(op.kind, OpKind::Rect { .. }) {
                canvas.op(&op.kind, self.outlines)?;
            }
        }
        canvas.clip = None;
        Ok(canvas)
    }
}
