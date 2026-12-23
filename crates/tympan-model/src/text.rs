//! Measured text and glyph outlines: what `tympan-text` provides to layout and export
//! ([architecture RFC, "Pipeline"]; [kernel RFC, "Types"], the rounding rule).
//!
//! [architecture RFC, "Pipeline"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-architecture.md#pipeline
//! [kernel RFC, "Types"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-kernel-and-checker.md#types

use tympan_kernel::Rect;

use crate::geom::PathCommand;
use crate::kit::{FontId, TextStyle};

/// One cut of a variable font: what an outline depends on ([export RFC, "SVG"]: each distinct
/// glyph is defined once).
///
/// [export RFC, "SVG"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md#svg
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct FontInstance {
    /// The face.
    pub font: FontId,
    /// The weight.
    pub weight: u16,
    /// The optical size in sub-units.
    pub optical_size: i32,
}

/// A shaped glyph, in **font units**, x to the right and y upwards from the start of the
/// baseline ([architecture RFC, "Pipeline"]).
///
/// [architecture RFC, "Pipeline"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-architecture.md#pipeline
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Glyph {
    /// The glyph in the font.
    pub id: u16,
    /// Its origin, tracking included.
    pub x: i32,
    /// Its origin above the baseline.
    pub y: i32,
    /// The byte of [`Run::text`] it comes from, for selectable text.
    pub cluster: usize,
}

/// One shaped line, the same for measuring and for drawing ([architecture RFC, "Pipeline"]).
/// A font unit is `size / upem` sub-units.
///
/// The sub-unit fields are **rounded outward**: each is at least what it stands for, so the
/// ink is never outside `ink`. `advance` is the sum of the advances rounded once, and
/// `ascent` and `descent` are the font's, both positive: layout stacks and aligns lines with
/// these three. `ink` is what the kernel is told the line paints; it may leave the advance
/// box, as an overhanging `j` does.
///
/// [architecture RFC, "Pipeline"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-architecture.md#pipeline
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Run {
    /// The characters shaped, after any capitalisation.
    pub text: String,
    /// The cut they were shaped with.
    pub instance: FontInstance,
    /// Font units per em, at least 1.
    pub upem: u16,
    /// The em size in sub-units.
    pub size: i32,
    /// In drawing order.
    pub glyphs: Vec<Glyph>,
    /// Width of the line for placing it.
    pub advance: i32,
    /// Above the baseline.
    pub ascent: i32,
    /// Below the baseline.
    pub descent: i32,
    /// Contains every glyph outline: sub-units from the start of the baseline, y downwards.
    pub ink: Rect,
}

/// Why text could not be measured; the engine reports these in class T ([diagnostics RFC, "The
/// report"]).
///
/// [diagnostics RFC, "The report"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#the-report-tympanreportv1
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TextError {
    /// The font has no glyph for the character at this byte: T001, never a fallback box.
    MissingGlyph {
        /// The byte offset in the text given.
        cluster: usize,
    },
    /// The style names a font the measurer was not given.
    UnknownFont(FontId),
    /// The font file cannot be read.
    BadFont(FontId),
    /// A measurement does not fit in sub-units.
    TooLarge,
}

/// Measures text ([architecture RFC, "Pipeline", step 3]). Layout takes this so that it can be
/// tested without fonts.
///
/// [architecture RFC, "Pipeline", step 3]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-architecture.md#pipeline
pub trait Measure {
    /// Shapes one line, which holds no `\n`.
    ///
    /// # Errors
    ///
    /// A [`TextError`].
    fn shape(&self, line: &str, style: &TextStyle) -> Result<Run, TextError>;

    /// Shapes a label, one run for each `\n`-separated line. A `cluster` in an error or a
    /// glyph counts from the start of its own line.
    ///
    /// # Errors
    ///
    /// The first [`TextError`].
    fn shape_lines(&self, text: &str, style: &TextStyle) -> Result<Vec<Run>, TextError> {
        text.split('\n')
            .map(|line| self.shape(line, style))
            .collect()
    }
}

/// The path of one glyph, in font units with y upwards ([export RFC, "SVG"]).
///
/// [export RFC, "SVG"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md#svg
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Outline {
    /// The contours; empty for a blank glyph.
    pub commands: Vec<PathCommand>,
}

/// Gives the outlines export draws text with ([export RFC, "SVG"]).
///
/// [export RFC, "SVG"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md#svg
/// Heights the letters of a cut share, in font units above the baseline (prototype).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Zones {
    /// The flat top of the lowercase.
    pub x_height: i32,
    /// The flat top of the capitals.
    pub cap_height: i32,
    /// How far round letters reach past a flat one.
    pub overshoot: i32,
}

pub trait Outlines {
    /// The glyph's path in this cut, or `None` when the font or glyph does not exist.
    fn outline(&self, instance: FontInstance, glyph: u16) -> Option<Outline>;

    /// The heights the letters of a cut share; `None` when the font has no Latin letters.
    fn zones(&self, _instance: FontInstance) -> Option<Zones> {
        None
    }
}
