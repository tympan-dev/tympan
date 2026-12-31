//! What a run is asked to produce.

use super::*;
use tympan_model::scale::Scale;

/// What a run is to produce.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Want {
    /// The report alone, checked at the figure's page width and scale 1.
    ReportOnly,
    /// Like [`Want::ReportOnly`], with the options of `check`.
    Check {
        /// The width before scaling. Absent: the figure's screen page, else 830.
        width: Option<u32>,
        /// Device pixels to one of `width`, at least 1.
        scale: Scale,
        /// Allow the page to enlarge the figure before device scaling.
        upscale: bool,
        /// Include a drawing plan, as for [`Want::Plan`].
        plan: bool,
    },
    /// The report and, if the figure passes, its SVG.
    Svg,
    /// The report and, if the figure passes, its SVG with selectable `<text>` and embedded
    /// subsetted WOFF2 fonts (`--selectable-text`).
    SelectableSvg,
    /// The report and, if the figure passes at this size, its PNG.
    Png {
        /// Its width before the scale; `None` is one pixel to a scene unit.
        width: Option<u32>,
        /// Device pixels to one of `width`, at least 1.
        scale: Scale,
        /// Allow a width greater than the canvas.
        upscale: bool,
    },
    /// The animated GIF of the edges in their stated order, snapped as the PNG is.
    Gif {
        /// The width before the scale; the canvas's own when absent.
        width: Option<u32>,
        /// Device pixels to one of `width`.
        scale: Scale,
        /// Allow a width greater than the canvas.
        upscale: bool,
    },
    /// The report and, if the figure passes at this width, its SVG snapped for it.
    SnappedSvg {
        /// The device pixels across.
        width: u32,
        /// Allow a width greater than the canvas.
        upscale: bool,
    },
    /// As [`Want::SnappedSvg`], with selectable `<text>` and embedded subsetted WOFF2 fonts.
    SelectableSnappedSvg {
        /// The device pixels across.
        width: u32,
        /// Allow a width greater than the canvas.
        upscale: bool,
    },
    /// The report and, if the figure passes, a file without its paper ([export RFC, "Without
    /// the paper"]).
    ///
    /// [export RFC, "Without the paper"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md#without-the-paper
    Bare(Bare),
    /// The report, and in it, if the figure passes, how to draw it in another app
    /// ([plan RFC]).
    ///
    /// [plan RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-24-drawing-plan.md
    Plan,
}

/// A file that can be had without the paper. A GIF cannot: its pixels are opaque or clear, so
/// every soft edge would be fringed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bare {
    /// As [`Want::Svg`].
    Svg,
    /// As [`Want::SelectableSvg`].
    SelectableSvg,
    /// As [`Want::SnappedSvg`].
    SnappedSvg {
        /// The device pixels across.
        width: u32,
        /// Allow a width greater than the canvas.
        upscale: bool,
    },
    /// As [`Want::SelectableSnappedSvg`].
    SelectableSnappedSvg {
        /// The device pixels across.
        width: u32,
        /// Allow a width greater than the canvas.
        upscale: bool,
    },
    /// As [`Want::Png`].
    Png {
        /// Its width before the scale; `None` is one pixel to a scene unit.
        width: Option<u32>,
        /// Device pixels to one of `width`, at least 1.
        scale: Scale,
        /// Allow a width greater than the canvas.
        upscale: bool,
    },
}

impl Want {
    /// The same file with its paper, and whether this one has it. The two differ in nothing
    /// but paint: they are laid out, checked, snapped and warned of alike.
    pub(crate) fn on_paper(self) -> (Want, bool) {
        match self {
            Want::Bare(Bare::Svg) => (Want::Svg, false),
            Want::Bare(Bare::SelectableSvg) => (Want::SelectableSvg, false),
            Want::Bare(Bare::SnappedSvg { width, upscale }) => {
                (Want::SnappedSvg { width, upscale }, false)
            }
            Want::Bare(Bare::SelectableSnappedSvg { width, upscale }) => {
                (Want::SelectableSnappedSvg { width, upscale }, false)
            }
            Want::Bare(Bare::Png {
                width,
                scale,
                upscale,
            }) => (
                Want::Png {
                    width,
                    scale,
                    upscale,
                },
                false,
            ),
            Want::ReportOnly
            | Want::Check { .. }
            | Want::Svg
            | Want::SelectableSvg
            | Want::Png { .. }
            | Want::Gif { .. }
            | Want::SnappedSvg { .. }
            | Want::SelectableSnappedSvg { .. }
            | Want::Plan => (self, true),
        }
    }

    /// Whether there is a file to write.
    pub(crate) fn is_file(self) -> bool {
        !matches!(self, Want::ReportOnly | Want::Plan | Want::Check { .. })
    }

    pub(super) fn plan(self) -> bool {
        matches!(self, Want::Plan | Want::Check { plan: true, .. })
    }

    /// The pixel grid to judge. Only a plain SVG has none.
    pub(super) fn grid(self, figure: &Figure, placed: &Placed) -> Option<PngOptions> {
        let page = || {
            figure
                .settings
                .target
                .as_ref()
                .and_then(|t| t.screen.as_ref())
                .map_or(taste::PAGE, |s| raster::whole_width(s.width_px.value))
        };
        let natural = raster::whole_width(placed.drawing().width);
        let (width_px, scale, upscale) = match self {
            Want::ReportOnly | Want::Plan => (page(), Scale::ONE, false),
            Want::Check {
                width,
                scale,
                upscale,
                ..
            } => (width.unwrap_or_else(page), scale, upscale),
            Want::Png {
                width,
                scale,
                upscale,
            }
            | Want::Gif {
                width,
                scale,
                upscale,
            } => (width.unwrap_or(natural), scale, upscale),
            Want::SnappedSvg { width, upscale } | Want::SelectableSnappedSvg { width, upscale } => {
                (width, Scale::ONE, upscale)
            }
            Want::Svg | Want::SelectableSvg | Want::Bare(_) => return None,
        };
        Some(PngOptions { width_px, scale }.fit(natural, upscale))
    }
}

/// The width in pixels the command line asks for.
pub(super) fn asked_width(want: Want) -> Option<u32> {
    match want {
        Want::Check { width, .. } | Want::Png { width, .. } | Want::Gif { width, .. } => width,
        Want::SnappedSvg { width, .. } | Want::SelectableSnappedSvg { width, .. } => Some(width),
        Want::Svg | Want::SelectableSvg | Want::Bare(_) | Want::ReportOnly | Want::Plan => None,
    }
}

/// Even a page wider than the range of scene units can fit the canvas at its own size.
pub(super) fn page_units(asked: u32) -> i32 {
    i32::try_from(asked)
        .unwrap_or(i32::MAX)
        .saturating_mul(1024)
}
