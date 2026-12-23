//! Math between dollars ([math RFC]): read into a tree here, set over the `MATH` table of an
//! OpenType font. Nothing outside the tests calls this yet; the line of parts will.
//!
//! [math RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-math.md

mod layout;
mod parse;

use tympan_model::geom::Rect;
use tympan_model::kit::FontId;
use tympan_model::text::TextError;

pub use parse::{Fault, ParseError};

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
}

/// Why a formula could not be set.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MathError {
    /// It could not be read.
    Parse(ParseError),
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

impl Fonts {
    /// Sets the text between two dollars in the math font `font` at `size` sub-units.
    ///
    /// # Errors
    ///
    /// A [`MathError`].
    pub fn formula(&self, source: &str, font: FontId, size: i32) -> Result<Formula, MathError> {
        let nodes = parse::parse(source).map_err(MathError::Parse)?;
        layout::set(self, &nodes, font, size)
    }
}
