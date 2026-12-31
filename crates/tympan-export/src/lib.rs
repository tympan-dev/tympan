//! Export: the drawing to SVG, and, snapped for one size, to PNG ([export RFC]).
//!
//! The crate does no I/O: it takes a [`tympan_model::drawing::Drawing`] and returns bytes.
//!
//! [export RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md

mod brotli;
mod cut;
mod decimal;
mod gif;
mod png;
mod selectable;
mod snapdraw;
mod svg;
mod woff2;

pub use decimal::decimal;
pub use gif::{GIF_PIXEL_LIMIT, Step, gif, gif_frames};
pub use png::{PngRenderOptions, blend_linear, png, png_at, png_bare, png_with_options};
pub use snapdraw::{
    AREA_LIMIT, ExportError, SIDE_LIMIT, glyph_ink, size, snapped, snapped_figure, snapped_scene,
    symbol_ink,
};
pub use svg::{SvgError, SvgOptions, artwork, artwork_on, hex_color, outline_data, svg};
use tympan_model::scale::Scale;

/// The size a PNG is asked for ([export RFC, "PNG"]).
///
/// [export RFC, "PNG"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md#png
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PngOptions {
    /// The width, before the scale.
    pub width_px: u32,
    /// Device pixels to one of `width_px`.
    pub scale: Scale,
}

/// The pixels to a metre of an image `pixels` wide that is to be shown `across` wide, where
/// `across` is in `per_inch`ths of an inch: to the nearest whole number, and nought when
/// `across` is nought. A figure's unit is a CSS pixel, 96 to the inch; a millimetre is 254
/// tenths to ten inches, so `per_inch` is 254 for a width in tenths of a millimetre.
#[must_use]
pub fn per_metre(pixels: u64, across: u64, per_inch: u64) -> u32 {
    // An inch is 127/5000 of a metre.
    let n = u128::from(pixels)
        .saturating_mul(u128::from(per_inch))
        .saturating_mul(5000);
    let d = u128::from(across).saturating_mul(127);
    let nearest = n
        .saturating_mul(2)
        .saturating_add(d)
        .checked_div(d.saturating_mul(2))
        .unwrap_or(0);
    u32::try_from(nearest).unwrap_or(u32::MAX)
}

impl PngOptions {
    /// Fit the page to the canvas without changing its device pixel density.
    #[must_use]
    pub fn fit(self, natural: u32, upscale: bool) -> Self {
        if upscale {
            self
        } else {
            Self {
                width_px: self.width_px.min(natural),
                ..self
            }
        }
    }

    /// The device pixels across.
    #[must_use]
    pub fn pixels(self) -> u64 {
        self.scale.pixels(self.width_px)
    }
}
