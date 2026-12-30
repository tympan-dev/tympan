//! A label of a figure with math as one line: its words in the style's cut and its formulas
//! beside them, on one baseline.

use tympan_model::geom::{Point, Rect};
use tympan_model::kit::{MathFace, TextStyle};
use tympan_model::text::{
    FontInstance, Glyph, Line, MissingChar, Part, Run, Takes, TextError, merge_missing,
};

use super::{Formula, MathError, MathStyle, Piece, split};
use crate::Fonts;
use crate::face::Located;
use crate::units::{ink_box, to_i32};

/// A label at least this heavy is bold, and its math takes the font's heavier forms.
const BOLD: u16 = 600;

/// The line as it grows.
struct Pieces {
    parts: Vec<Part>,
    pen: i32,
    ascent: i32,
    descent: i32,
    /// Formula-only ascent and descent, which determine `Line::over` and `Line::under`.
    formula_ascent: i32,
    formula_descent: i32,
    /// As it is painted, and as the font has it.
    ink: Option<Rect>,
    unfitted: Option<Rect>,
}

/// The smallest rectangle containing `all` and `rect`.
fn with(all: Option<Rect>, rect: Rect) -> Rect {
    all.map_or(rect, |all| Rect {
        x0: all.x0.min(rect.x0),
        y0: all.y0.min(rect.y0),
        x1: all.x1.max(rect.x1),
        y1: all.y1.max(rect.y1),
    })
}

impl Pieces {
    /// `rect`, given from where the pen is, from the start of the line.
    fn moved(&self, rect: Rect) -> Result<Rect, TextError> {
        let along = |x: i32| to_i32(i128::from(x).saturating_add(i128::from(self.pen)));
        Ok(Rect {
            x0: along(rect.x0)?,
            x1: along(rect.x1)?,
            ..rect
        })
    }

    fn cover(&mut self, ink: Rect, unfitted: Rect) -> Result<(), TextError> {
        if unfitted.x0 >= unfitted.x1 || unfitted.y0 >= unfitted.y1 {
            return Ok(());
        }
        self.ink = Some(with(self.ink, self.moved(ink)?));
        self.unfitted = Some(with(self.unfitted, self.moved(unfitted)?));
        Ok(())
    }

    fn advance(&mut self, by: i32) -> Result<(), TextError> {
        self.pen = self.pen.checked_add(by).ok_or(TextError::TooLarge)?;
        Ok(())
    }

    fn words(&mut self, run: Run) -> Result<(), TextError> {
        self.cover(run.ink, run.unfitted)?;
        self.ascent = self.ascent.max(run.ascent);
        self.descent = self.descent.max(run.descent);
        let advance = run.advance;
        let at = Point { x: self.pen, y: 0 };
        self.parts.push(Part::Run { at, run });
        self.advance(advance)
    }

    fn formula(
        &mut self,
        formula: &Formula,
        source: &str,
        at: usize,
        font: &FontInstance,
        located: &Located<'_>,
    ) -> Result<(), TextError> {
        let upem = located.upem();
        self.cover(formula.ink, formula.ink)?;
        // The whole formula is the text of its first glyph, so that no reader meets it twice.
        let mut text = Some(source.to_owned());
        for set in &formula.glyphs {
            let start = Point {
                x: to_i32(i128::from(set.x).saturating_add(i128::from(self.pen)))?,
                y: set.y,
            };
            let (_, bounds) = located
                .draw(set.glyph)
                .ok_or(TextError::BadFont(font.font))?;
            let ink = ink_box(bounds.unwrap_or_default(), set.size.into(), upem.into())?;
            let run = Run {
                text: text.take().unwrap_or_default(),
                instance: FontInstance {
                    optical_size: set.size,
                    ..*font
                },
                upem,
                size: set.size,
                glyphs: vec![Glyph {
                    id: set.glyph,
                    x: 0,
                    y: 0,
                    cluster: at,
                    takes: Takes {
                        x: false,
                        cap: false,
                    },
                }],
                advance: 0,
                ascent: 0,
                descent: 0,
                ink,
                unfitted: ink,
                // Its places come from the math font's constants, which must keep agreeing.
                heights: None,
            };
            self.parts.push(Part::Run { at: start, run });
        }
        for rule in &formula.rules {
            let rect = self.moved(*rule)?;
            self.parts.push(Part::Rule { rect });
        }
        self.ascent = self.ascent.max(formula.ascent);
        self.descent = self.descent.max(formula.descent);
        self.formula_ascent = self.formula_ascent.max(formula.ascent);
        self.formula_descent = self.formula_descent.max(formula.descent);
        self.advance(formula.advance)
    }
}

/// A line being set, piece by piece. Once something is missing nothing more is added, and
/// the pieces that follow are only read for what else they lack.
struct Setting<'a> {
    fonts: &'a Fonts,
    style: &'a TextStyle,
    face: MathFace,
    made: Pieces,
    missing: Vec<MissingChar>,
    /// The character the next words follow; any letter after a formula.
    prev_char: Option<char>,
}

impl Setting<'_> {
    /// The words at byte `at` of the line.
    fn words(&mut self, at: usize, words: &str) -> Result<(), TextError> {
        match self
            .fonts
            .shape_markup_runs(words, self.style, self.prev_char)
        {
            Ok(runs) => {
                if self.missing.is_empty() {
                    for run in runs {
                        self.made.words(run)?;
                    }
                }
            }
            Err(TextError::MissingGlyph { missing: found }) => {
                merge_missing(&mut self.missing, found, at);
            }
            Err(TextError::UnpairedBacktick { at: rel }) => {
                return Err(TextError::UnpairedBacktick {
                    at: at.saturating_add(rel),
                });
            }
            Err(TextError::NoItalicFont { at: rel }) => {
                return Err(TextError::NoItalicFont {
                    at: at.saturating_add(rel),
                });
            }
            Err(other) => return Err(other),
        }
        self.prev_char = words.chars().last().or(self.prev_char);
        Ok(())
    }

    /// The formula at byte `at` of the line.
    fn math(&mut self, at: usize, source: &str) -> Result<(), TextError> {
        let (style, face) = (self.style, self.face);
        let math = MathStyle {
            font: face.font,
            size: style.size,
            smallest: face.smallest,
            bold: style.weight >= BOLD,
        };
        let font = FontInstance {
            font: face.font,
            weight: 400,
            optical_size: style.size,
        };
        match self.fonts.formula(source, &math) {
            Ok(formula) => {
                if self.missing.is_empty() {
                    let located = self.fonts.cuts.located(font)?;
                    self.made.formula(&formula, source, at, &font, &located)?;
                    // Tracking follows the last glyph of a formula as of a word.
                    self.made.advance(style.tracking)?;
                }
            }
            Err(MathError::MissingGlyph(c)) => {
                let cluster = at.saturating_add(source.find(c).unwrap_or(0));
                merge_missing(&mut self.missing, vec![MissingChar::new(cluster, c)], 0);
            }
            Err(MathError::Text(TextError::MissingGlyph { missing: found })) => {
                merge_missing(&mut self.missing, found, at);
            }
            Err(MathError::Text(other)) => return Err(other),
            Err(MathError::NoMathTable) => return Err(TextError::BadFont(face.font)),
            Err(MathError::Refused(_)) => return Err(TextError::Math),
        }
        self.prev_char = Some('x');
        Ok(())
    }
}

impl Fonts {
    /// A line of a figure with math.
    pub(crate) fn mathed(
        &self,
        line: &str,
        style: &TextStyle,
        face: MathFace,
    ) -> Result<Line, TextError> {
        // What cannot be cut or set was refused when the figure was read.
        let pieces = split(line).map_err(|_refused| TextError::Math)?;
        match pieces.as_slice() {
            [] => return self.run("", style).map(Line::from),
            [Piece::Text { words, .. }] => return self.shape_markup_line(words, style),
            _ => {}
        }
        // The metrics of the style, which a line of math keeps as its least.
        let plain = self.run("", style)?;
        let mut setting = Setting {
            fonts: self,
            style,
            face,
            made: Pieces {
                parts: Vec::new(),
                pen: 0,
                ascent: plain.ascent,
                descent: plain.descent,
                formula_ascent: plain.ascent,
                formula_descent: plain.descent,
                ink: None,
                unfitted: None,
            },
            missing: Vec::new(),
            prev_char: None,
        };
        for piece in pieces {
            match piece {
                Piece::Text { at, words } => setting.words(at, &words)?,
                Piece::Math { at, source } => setting.math(at, source)?,
            }
        }
        let Setting { made, missing, .. } = setting;
        if !missing.is_empty() {
            return Err(TextError::MissingGlyph { missing });
        }
        Ok(Line {
            parts: made.parts,
            advance: made.pen.max(0),
            em: style.size,
            ascent: made.ascent,
            descent: made.descent,
            ink: made.ink.unwrap_or(plain.ink),
            unfitted: made.unfitted.unwrap_or(plain.unfitted),
            over: made.formula_ascent.saturating_sub(plain.ascent),
            under: made.formula_descent.saturating_sub(plain.descent),
        })
    }
}
