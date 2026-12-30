//! Text: shaping with locked font files, integer measurement rounded outward, glyph outlines
//! for export. Implements [`Measure`] and [`Outlines`] from `tympan-model`.
//!
//! # One location for shaping and drawing
//!
//! A [`FontInstance`] becomes one `harfrust::Font` (see `Face::at`). HarfRust shapes with that
//! object and the outlines are drawn at the normalized coordinates read back from it, so the
//! two cannot disagree about weight or optical size.
//!
//! # Why `Run::ink` contains the ink
//!
//! Every outline point, on the curve or off it, is rounded away from the glyph to whole font
//! units. A Bezier curve lies inside the convex hull of its points, so that box contains the
//! curve, and it also contains the path [`Outlines::outline`] returns, whose points are the
//! same points rounded to the nearest unit. The box of the line is then converted to
//! sub-units once, in exact integers, rounding down on the low sides and up on the high ones.
//!
//! That box is `Run::unfitted`. Words are painted with their heights fitted to the grid, and
//! `Run::ink` has the top and the bottom that the kernel's fit gives the box: the fit reverses
//! no two heights, so what held the points holds the fitted ones (T8, `docs/spec/kernel.md`).

mod cuts;
mod face;
mod figures;
mod heights;
mod join;
mod marks;
pub mod markup;
pub mod math;
mod outline;
mod shaping;
mod units;

use tympan_model::kit::{Feature, FontData, MathFace, TextStyle};
use tympan_model::text::{
    FontInstance, Line, Measure, MissingChar, Outline, Outlines, Run, TextError, merge_missing,
};

use crate::cuts::Cuts;
use crate::figures::Figures;

/// The family a font file says it is of: the name that takes in all its weights, where it has one.
#[must_use]
pub fn family(bytes: &[u8]) -> Option<String> {
    face::family(bytes)
}

/// The fonts of one kit, ready to measure and to outline.
#[derive(Clone)]
pub struct Fonts {
    cuts: Cuts,
    /// Set for a figure with math.
    math: Option<MathFace>,
}

impl Fonts {
    pub fn new(fonts: &[FontData]) -> Fonts {
        Fonts {
            cuts: Cuts::new(fonts),
            math: None,
        }
    }

    pub fn with_math(mut self, face: Option<MathFace>) -> Fonts {
        self.math = face;
        self
    }

    /// As [`Fonts::run`], for a number that stands in a column with others: with the font's own
    /// tabular figures, or, where it has none, with digits set in cells of one width.
    ///
    /// # Errors
    ///
    /// A [`TextError`].
    pub fn figures(&self, line: &str, style: &TextStyle) -> Result<Run, TextError> {
        let mut style = style.clone();
        style.features.extend(Feature::new("tnum", 1));
        let mut run = self.run(line, &style)?;
        let mut digits = Vec::new();
        for digit in '0'..='9' {
            // In a pair, so that the advance is the one between two digits.
            let pair = self.run(&format!("{digit}{digit}"), &style)?;
            if let [a, b] = pair.glyphs.as_slice() {
                digits.push((digit, a.id, b.x.saturating_sub(a.x)));
            }
        }
        let figures = Figures::new(&digits);
        if !figures.even_already() {
            figures.set(&mut run);
        }
        Ok(run)
    }

    /// Shapes one line of words, which holds no `\n`, in the style's one cut.
    ///
    /// # Errors
    ///
    /// A [`TextError`].
    pub fn run(&self, line: &str, style: &TextStyle) -> Result<Run, TextError> {
        self.cuts.run(line, style, None)
    }

    /// As [`Fonts::run`], for words that follow something else on their line, as the words
    /// after a formula do: `before` is the character they follow, any letter for a formula.
    /// A quotation mark at their start then closes, and an apostrophe is one.
    ///
    /// # Errors
    ///
    /// A [`TextError`].
    pub fn run_after(&self, line: &str, style: &TextStyle, before: char) -> Result<Run, TextError> {
        self.cuts.run(line, style, Some(before))
    }

    /// Parses inline markup on `line` (outside `$...$`) and shapes every span with fallback
    /// splitting, returning the runs in drawing order.
    pub(crate) fn shape_markup_runs(
        &self,
        line: &str,
        style: &TextStyle,
        initial_before: Option<char>,
    ) -> Result<Vec<Run>, TextError> {
        let spans = markup::parse_line(line).map_err(|at| TextError::UnpairedBacktick { at })?;
        if spans.is_empty() {
            return Ok(Vec::new());
        }
        let mut runs = Vec::new();
        let mut missing = Vec::new();
        let mut before = initial_before;
        for span in &spans {
            let (span_style, smart_marks) = self.cuts.span_style(style, span)?;
            match self.cuts.span(&span.text, &span_style, before, smart_marks) {
                Ok(part_runs) => {
                    if missing.is_empty() {
                        runs.extend(part_runs);
                    }
                }
                Err(TextError::MissingGlyph { missing: found }) => {
                    let remapped: Vec<MissingChar> = found
                        .into_iter()
                        .map(|m| MissingChar::new(span.source(m.cluster), m.ch))
                        .collect();
                    merge_missing(&mut missing, remapped, 0);
                }
                Err(other) => return Err(other),
            }
            before = if span.style == markup::Style::Code {
                span.text.chars().last().or(Some('x'))
            } else {
                span.text.chars().last().or(before)
            };
        }
        if !missing.is_empty() {
            return Err(TextError::MissingGlyph { missing });
        }
        Ok(runs)
    }

    fn shape_plain_line(&self, line: &str, style: &TextStyle) -> Result<Line, TextError> {
        if style.fallbacks.is_empty() {
            return self.run(line, style).map(Line::from);
        }
        let runs = self.cuts.span(line, style, None, true)?;
        self.join_runs(runs, style)
    }

    pub(crate) fn shape_markup_line(
        &self,
        line: &str,
        style: &TextStyle,
    ) -> Result<Line, TextError> {
        if !line.contains(['`', '*', '\\']) && style.fallbacks.is_empty() {
            return self.run(line, style).map(Line::from);
        }
        let runs = self.shape_markup_runs(line, style, None)?;
        self.join_runs(runs, style)
    }
}

impl Measure for Fonts {
    fn shape(&self, line: &str, style: &TextStyle) -> Result<Line, TextError> {
        match self.math {
            Some(face) => self.mathed(line, style, face),
            None => self.shape_markup_line(line, style),
        }
    }

    fn shape_plain(&self, line: &str, style: &TextStyle) -> Result<Line, TextError> {
        self.shape_plain_line(line, style)
    }

    fn shape_figures(&self, line: &str, style: &TextStyle) -> Result<Line, TextError> {
        // A number holds no dollar; a line with math keeps the places math gave it.
        if self.math.is_some() && line.contains('$') {
            return self.shape(line, style);
        }
        match self.figures(line, style) {
            Ok(run) => Ok(Line::from(run)),
            Err(TextError::MissingGlyph { .. }) if !style.fallbacks.is_empty() => {
                let mut tnum = style.clone();
                tnum.features.extend(Feature::new("tnum", 1));
                self.shape_plain_line(line, &tnum)
            }
            Err(other) => Err(other),
        }
    }
}

impl Outlines for Fonts {
    fn outline(&self, instance: FontInstance, glyph: u16) -> Option<Outline> {
        let (outline, _) = self.cuts.located(instance).ok()?.draw(glyph)?;
        Some(outline)
    }

    fn dark_outline(&self, instance: FontInstance, glyph: u16) -> Option<Outline> {
        let nominal = self.cuts.located(instance).ok()?;
        if let Some((dark, has_grad)) = self.cuts.located_dark(instance) {
            return nominal
                .draw_beside(&dark, has_grad, glyph)
                .map(|(outline, _)| outline);
        }
        nominal.draw(glyph).map(|(outline, _)| outline)
    }
}
