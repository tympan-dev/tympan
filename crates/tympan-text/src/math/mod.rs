//! Math between dollars ([math RFC]): read into a tree here, set over the `MATH` table of an
//! OpenType font, and laid beside the words of its label as one line of parts.
//!
//! [math RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-math.md

mod label;
mod layout;
mod line;
mod parse;
mod symbols;

use std::ops::Range;

use tympan_model::geom::Rect;
use tympan_model::kit::FontId;
use tympan_model::text::TextError;

pub use label::{Piece, split};
pub use parse::{Fault, Refusal};
pub use symbols::Unsupported;

use crate::Fonts;

/// One glyph of a formula. Lengths are sub-units from the start of the baseline, y downwards.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Set {
    /// The glyph in the math font.
    pub glyph: u16,
    /// Its origin.
    pub x: i32,
    /// Its baseline.
    pub y: i32,
    /// Its em size.
    pub size: i32,
}

/// How a formula is to be set.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MathStyle {
    /// The math font.
    pub font: FontId,
    /// The em of the label, in sub-units.
    pub size: i32,
    /// Scripts are not set smaller than this, nor larger than the label for it.
    pub smallest: i32,
    /// The label is bold: every glyph is taken from the font's heavier forms for scripts, one
    /// step up for letters and digits and two for signs, which gives a formula one weight.
    pub bold: bool,
}

/// A formula set in one size.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Formula {
    /// In reading order.
    pub glyphs: Vec<Set>,
    /// Fraction bars.
    pub rules: Vec<Rect>,
    /// Width for placing it.
    pub advance: i32,
    /// Ink above the baseline.
    pub ascent: i32,
    /// Ink below the baseline.
    pub descent: i32,
    /// Holds every glyph outline and rule, rounded outward.
    pub ink: Rect,
    /// Runs of three or more plain letters, as bytes of the source: a word set as a product
    /// of variables, which is worth a warning.
    pub words: Vec<Range<usize>>,
}

/// Why a formula could not be set.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum MathError {
    /// It could not be read.
    Refused(Refusal),
    /// The font has no glyph for this character.
    MissingGlyph(char),
    /// The font has no `MATH` table.
    NoMathTable,
    /// The font or the measurement failed as text does.
    Text(TextError),
}

impl From<TextError> for MathError {
    fn from(error: TextError) -> MathError {
        MathError::Text(error)
    }
}

/// The runs of plain letters in the formula between two dollars that look like words.
///
/// # Errors
///
/// The [`Refusal`] the formula would get when it is set.
pub fn words(source: &str) -> Result<Vec<Range<usize>>, Refusal> {
    parse::parse(source).map(|parsed| parsed.words)
}

impl Fonts {
    /// Sets the text between two dollars.
    ///
    /// # Errors
    ///
    /// A [`MathError`].
    pub fn formula(&self, source: &str, style: &MathStyle) -> Result<Formula, MathError> {
        let parsed = parse::parse(source).map_err(MathError::Refused)?;
        let mut formula = layout::set(self, &parsed.nodes, style)?;
        formula.words = parsed.words;
        Ok(formula)
    }
}
