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

mod curved;
mod heads;
mod ink;
mod moved;
mod op;
mod route;
mod scale;
mod scene;
mod shape;

use std::fmt;

use tympan_model::border::join;
use tympan_model::drawing::{CROSSING_GAP, Drawing, Op, apply_crossings, has_crossings};
use tympan_model::text::FontInstance;

pub use curved::snapped_figure;
pub use ink::{glyph_ink, symbol_ink};
pub use scene::snapped_scene;

use heads::plan;
use op::{baselines, shifts, snapped_op};
use scale::Scale;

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
    tympan_model::chrome::resnap_box_chrome(
        &drawing.ops,
        &mut ops,
        scale.stroke(tympan_model::chrome::ACCENT_THICK),
    );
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
