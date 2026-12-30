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

mod blend;
mod canvas;
mod ops;
mod paint;
mod path;

use tympan_model::drawing::Drawing;
use tympan_model::text::Outlines;

pub use blend::blend_linear;
pub(crate) use canvas::Canvas;

use crate::snapdraw::{ExportError, PIXEL, size};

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

#[cfg(test)]
mod tests {
    use super::blend::light;
    use super::*;
    use tympan_model::drawing::OpKind;
    use tympan_model::geom::{PathCommand, Point, Rect};
    use tympan_model::kit::Rgb8;
    use tympan_model::text::{Line, Run};

    const WHITE: Rgb8 = Rgb8 {
        r: 255,
        g: 255,
        b: 255,
    };
    const BLACK: Rgb8 = Rgb8 { r: 0, g: 0, b: 0 };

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
