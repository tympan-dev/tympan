//! Export: the drawing to SVG, and, snapped for one size, to PNG ([export RFC]).
//!
//! The crate does no I/O: it takes a [`tympan_model::drawing::Drawing`] and returns bytes.
//!
//! [export RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md

mod decimal;
mod gif;
mod png;
mod snapdraw;
mod svg;

pub use decimal::decimal;
pub use gif::{GIF_PIXEL_LIMIT, Step, gif};
pub use png::png;
pub use snapdraw::{
    AREA_LIMIT, ExportError, SIDE_LIMIT, glyph_ink, size, snapped, snapped_scene, symbol_ink,
};
pub use svg::{SvgError, SvgOptions, svg};

/// The size a PNG is asked for ([export RFC, "PNG"]).
///
/// [export RFC, "PNG"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md#png
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PngOptions {
    /// The width, before the scale.
    pub width_px: u32,
    /// Device pixels to one of `width_px`.
    pub scale: u32,
}

impl PngOptions {
    /// The device pixels across.
    #[must_use]
    pub fn pixels(self) -> u64 {
        u64::from(self.width_px).saturating_mul(u64::from(self.scale))
    }
}
