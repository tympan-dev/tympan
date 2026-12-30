//! The image being painted: its pixels, and its file.

use tympan_model::geom::Rect;
use tympan_model::kit::{Rgb8, Stop};
use zeno::Vector;

use crate::snapdraw::ExportError;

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
    pub(super) alpha: Option<Vec<u8>>,
    /// Whether what is painted now takes away what is under it instead.
    pub(super) cutting: bool,
    /// The paper, painted or left out.
    pub(super) paper: Rgb8,
    /// When given, nothing outside these rectangles of whole pixels is painted.
    pub(crate) clip: Option<Vec<Rect>>,
    /// Whether vector geometry is composited in linear sRGB light via [`blend_linear`].
    pub(crate) linear_vectors: bool,
    /// Whether glyph heights are vertically fitted to device pixels (`fit.rs`).
    pub(crate) fit_text: bool,
}

/// The colour of each pixel a shape covers.
pub(super) enum Source<'a> {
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
    pub(super) fn bare(width: u32, height: u32, background: Rgb8) -> Result<Canvas, ExportError> {
        let whole = Canvas::new(width, height, background)?;
        let count = whole.data.len().checked_div(3).unwrap_or(0);
        Ok(Canvas {
            alpha: Some(vec![0; count]),
            ..whole
        })
    }

    pub(super) fn encode(self, per_metre: Option<u32>) -> Result<Vec<u8>, ExportError> {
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
