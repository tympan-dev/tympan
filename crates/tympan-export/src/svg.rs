//! The SVG writer ([export RFC, "SVG"]).
//!
//! The file uses presentation attributes only: no script, style sheet, font, raster or
//! external reference, so that it draws the same inside an `<img>` under a strict content
//! policy. Every mark stays where the drawing puts it:
//!
//! - a box's border is painted inside its rectangle, as the whole shape in the border's colour
//!   with the inside painted over it, so no half widths and no seam at the outer edge;
//! - a route is stroked with butt ends, centred on its points, with the bends of
//!   [`tympan_model::drawing::bends`], whose ink the scene holds as marks. A segment item is
//!   exactly as wide as its stroke ([kernel RFC, "The segment convention"]), so an odd width in
//!   sub-units is drawn one sub-unit thinner;
//! - a glyph's outline is defined once and placed with `<use>`, under one exact transform for
//!   its line. Its widths are in font units. Its heights are too where the text is not fitted;
//!   where it is ([type RFC, "Fitted heights"]), they are the sub-units the kernel's fit gives,
//!   whole numbers, and a glyph is defined once for each size.
//!
//! [export RFC, "SVG"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md#svg
//! [type RFC, "Fitted heights"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-type-on-the-grid.md#fitted-heights
//! [kernel RFC, "The segment convention"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-kernel-and-checker.md#the-segment-convention

mod data;
mod lettering;
mod page;
mod writer;

use std::fmt;

use tympan_kernel::geom::{height, width};
use tympan_model::drawing::{Drawing, Op};
use tympan_model::geom::{PathCommand, Rect};
use tympan_model::kit::Rgb8;
use tympan_model::text::{FontInstance, Outlines};

pub(crate) use data::escape;
use data::{hex, id_prefix, pair, path_data};
use writer::Writer;

use crate::decimal::decimal;
use crate::selectable::FontBook;

/// What the drawing does not say about the file.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SvgOptions<'a> {
    /// The figure's title, for `<title>`.
    pub title: &'a str,
    /// The figure's `alt`, for `<desc>`.
    pub desc: &'a str,
    /// Starts every `id` in the file, so that figures inlined in one page stay apart. ASCII
    /// letters, digits and `-` are kept; anything else is encoded.
    pub id_prefix: &'a str,
    /// Whether the paper is painted under the figure.
    pub paper: bool,
    /// Whether text is written as `<text>` with embedded subsetted WOFF2 fonts instead of
    /// outlined `<path>` definitions (D5: `false` by default).
    pub selectable_text: bool,
}

/// Why a drawing cannot be written. Text is never left out silently.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SvgError {
    /// The outlines given have no such glyph.
    MissingOutline {
        /// The cut asked for.
        instance: FontInstance,
        /// The glyph asked for.
        glyph: u16,
    },
}

impl fmt::Display for SvgError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SvgError::MissingOutline { instance, glyph } => write!(
                f,
                "no outline for glyph {glyph} of font {} at weight {}",
                instance.font.0, instance.weight
            ),
        }
    }
}

impl std::error::Error for SvgError {}

/// Writes a drawing as an SVG document, the same bytes for the same inputs.
///
/// # Errors
///
/// [`SvgError::MissingOutline`] when `outlines` lacks a glyph of the drawing.
pub fn svg(
    drawing: &Drawing,
    outlines: &dyn Outlines,
    options: &SvgOptions,
) -> Result<Vec<u8>, SvgError> {
    let prefix = id_prefix(options.id_prefix);
    let fonts = options.selectable_text.then(|| FontBook::new(&prefix));
    let mut writer = Writer::new(outlines, drawing.background, prefix, fonts);
    if options.paper {
        for op in &drawing.ops {
            writer.op(op)?;
        }
    } else {
        writer.cut_out(drawing)?;
    }
    let style = writer.lettering.style();
    let (w, h) = (decimal(drawing.width), decimal(drawing.height));
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" \
         viewBox=\"0 0 {w} {h}\" role=\"img\">\n<title>{}</title>\n<desc>{}</desc>\n",
        escape(options.title),
        escape(options.desc),
    );
    if !style.is_empty() || !writer.page.defs.is_empty() {
        out.push_str(&format!("<defs>\n{style}{}</defs>\n", writer.page.defs));
    }
    if options.paper {
        out.push_str(&format!(
            "<rect width=\"{w}\" height=\"{h}\" fill=\"{}\"/>\n",
            hex(drawing.background)
        ));
    }
    out.push_str(&writer.page.body);
    out.push_str("</svg>\n");
    Ok(out.into_bytes())
}

/// Some entries of a drawing as a small SVG of their own, transparent and on one line, whose
/// `viewBox` is `view`, so that every coordinate is the one the whole file has
/// ([plan RFC, "What each kind of step holds"]).
///
/// # Errors
///
/// As [`svg`].
///
/// [plan RFC, "What each kind of step holds"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-24-drawing-plan.md#what-each-kind-of-step-holds
pub fn artwork(
    ops: &[Op],
    view: Rect,
    outlines: &dyn Outlines,
    prefix: &str,
) -> Result<String, SvgError> {
    artwork_on(
        ops,
        view,
        Rgb8 {
            r: 255,
            g: 255,
            b: 255,
        },
        outlines,
        prefix,
    )
}

/// As [`artwork`], given the drawing's paper colour so dark-theme optical weight compensation
/// matches the full SVG export.
///
/// # Errors
///
/// As [`svg`].
pub fn artwork_on(
    ops: &[Op],
    view: Rect,
    background: Rgb8,
    outlines: &dyn Outlines,
    prefix: &str,
) -> Result<String, SvgError> {
    let mut writer = Writer::new(outlines, background, id_prefix(prefix), None);
    for op in ops {
        writer.op(op)?;
    }
    let (w, h) = (decimal(width(view)), decimal(height(view)));
    let defs = match writer.page.defs.as_str() {
        "" => String::new(),
        defs => format!("<defs>{defs}</defs>"),
    };
    let whole = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" \
         viewBox=\"{} {} {w} {h}\">{defs}{}</svg>",
        decimal(view.x0),
        decimal(view.y0),
        writer.page.body
    );
    Ok(whole.replace('\n', ""))
}

/// Path data for a filled outline, in scene units.
#[must_use]
pub fn outline_data(path: &[PathCommand]) -> String {
    path_data(path, pair)
}

/// `#rrggbb`.
#[must_use]
pub fn hex_color(color: Rgb8) -> String {
    hex(color)
}
