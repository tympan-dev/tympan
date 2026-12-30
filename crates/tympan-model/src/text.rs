//! Measured text and glyph outlines: what `tympan-text` provides to layout and export
//! ([architecture RFC, "Pipeline"]; [kernel RFC, "Types"], the rounding rule).
//!
//! [architecture RFC, "Pipeline"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-architecture.md#pipeline
//! [kernel RFC, "Types"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-kernel-and-checker.md#types

mod missing;
mod script;

use tympan_kernel::{Fit, Rect, SUBUNITS_PER_UNIT, fit_bottom, fit_lines, fit_top};

pub use missing::{MissingChar, merge_missing, missing_glyph_message, narrow_span};
pub use script::script_name;
pub use tympan_kernel::{Lines, Takes, fit};

use crate::diag::{Code, Diagnostic};
use crate::figure::Figure;
use crate::geom::{PathCommand, Point};
use crate::id::ItemRef;
use crate::kit::{FontId, TextStyle};
use crate::span::Span;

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
    /// Which of the lines of its cut it is moved to where its run is fitted.
    pub takes: Takes,
}

/// What the heights of a run of words are fitted by ([type RFC, "Fitted heights"]), in font
/// units above the baseline.
///
/// [type RFC, "Fitted heights"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-type-on-the-grid.md#fitted-heights
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Heights {
    /// The lines of the cut, measured from its outlines.
    pub lines: Lines,
    /// No outline point of the run is higher.
    pub high: i32,
    /// No outline point of the run is lower.
    pub low: i32,
    /// Whether an overshoot too small to be a curve is levelled: in a drawing whose unit is a
    /// device pixel, and not in one that is shown at any size.
    pub level: bool,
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
/// Words are painted with their heights fitted to the grid ([`Run::fit`]) and `ink` is that of
/// the fitted outlines. Room is made for the letters as the font draws them, `unfitted`, so
/// that no layout depends on where a grid happens to lie. The two differ in height alone.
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
    /// Contains every glyph outline as it is painted: sub-units from the start of the
    /// baseline, y downwards.
    pub ink: Rect,
    /// The same of the outlines as the font has them, which layout measures by.
    pub unfitted: Rect,
    /// What its heights are fitted by; `None` for what is never fitted, as a formula's glyphs,
    /// whose places come from the math font.
    pub heights: Option<Heights>,
}

/// The least height of capitals, in pixels, that are fitted: smaller type gains nothing.
const LEAST_CAPITALS: i64 = 4;

impl Run {
    /// How the heights of this run are fitted at its size: every point of its outlines is
    /// painted where [`tympan_kernel::fit`] puts it by this, with what its glyph takes. `None`
    /// when they are painted as the font has them.
    #[must_use]
    pub fn fit(&self) -> Option<Fit> {
        let heights = self.heights?;
        let upem = i32::from(self.upem);
        let capitals = i64::from(heights.lines.cap).saturating_mul(i64::from(self.size));
        let least = LEAST_CAPITALS
            .saturating_mul(i64::from(SUBUNITS_PER_UNIT))
            .saturating_mul(i64::from(upem));
        if capitals < least {
            return None;
        }
        fit_lines(&heights.lines, self.size, upem, heights.level)
    }

    /// `unfitted` as it is painted at this run's size: its top and bottom are the highest and
    /// the lowest that the fit puts any letter's.
    #[must_use]
    pub fn painted(&self) -> Rect {
        match (self.heights, self.fit()) {
            (Some(heights), Some(fit)) if self.unfitted.y0 < self.unfitted.y1 => Rect {
                y0: fit_top(heights.high, &fit).saturating_neg(),
                y1: fit_bottom(heights.low, &fit).saturating_neg(),
                ..self.unfitted
            },
            _ => self.unfitted,
        }
    }
}

/// One line as it is drawn: the runs and rules on one baseline ([math RFC, "The contract"]).
/// A line of words is one run at its start; a formula is several glyphs at their own places,
/// with rules between them.
///
/// The lengths are those of [`Run`], in sub-units from the start of the baseline with y
/// downwards, for the whole line.
///
/// [math RFC, "The contract"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-math.md#the-contract-a-line-of-parts
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Line {
    /// In drawing order.
    pub parts: Vec<Part>,
    /// Width of the line for placing it.
    pub advance: i32,
    /// The size the line is set in: that of its words, not of a script or a part of a fraction,
    /// which are smaller by design and read with their base.
    pub em: i32,
    /// Above the baseline.
    pub ascent: i32,
    /// Below the baseline.
    pub descent: i32,
    /// Contains every glyph outline and rule as they are painted.
    pub ink: Rect,
    /// The same with the letters as the font has them, which layout measures by.
    pub unfitted: Rect,
    /// How much of the ascent is above that of the style's words: a formula that is taller
    /// than its line, which the line box grows by. Zero for words.
    pub over: i32,
    /// The same of the descent, below.
    pub under: i32,
}

/// One thing a [`Line`] paints.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Part {
    /// Glyphs of one cut at one size.
    Run {
        /// Where its baseline starts, from the line's.
        at: Point,
        /// The glyphs.
        run: Run,
    },
    /// A filled rectangle, as a fraction's bar is.
    Rule {
        /// From the start of the line's baseline, y downwards.
        rect: Rect,
    },
}

impl Line {
    /// The runs, in drawing order.
    pub fn runs(&self) -> impl Iterator<Item = &Run> {
        self.parts.iter().filter_map(|part| match part {
            Part::Run { run, .. } => Some(run),
            Part::Rule { .. } => None,
        })
    }

    /// Whether nothing is painted: no glyph and no rule.
    #[must_use]
    pub fn is_blank(&self) -> bool {
        self.parts.iter().all(|part| match part {
            Part::Run { run, .. } => run.glyphs.is_empty(),
            Part::Rule { .. } => false,
        })
    }
}

impl From<Run> for Line {
    fn from(run: Run) -> Line {
        Line {
            advance: run.advance,
            em: run.size,
            ascent: run.ascent,
            descent: run.descent,
            ink: run.ink,
            unfitted: run.unfitted,
            over: 0,
            under: 0,
            parts: vec![Part::Run {
                at: Point::default(),
                run,
            }],
        }
    }
}

/// `label` of a figure with math with `change` applied to what is outside the dollars.
#[must_use]
pub fn outside_math(label: &str, change: impl Fn(&str) -> String) -> String {
    let mut out = String::with_capacity(label.len());
    let (mut from, mut inside, mut escaped) = (0, false, false);
    for (at, c) in label.char_indices() {
        if c == '$' && !escaped {
            let part = label.get(from..at).unwrap_or_default();
            if inside {
                out.push_str(part);
            } else {
                out.push_str(&change(part));
            }
            out.push('$');
            (from, inside) = (at.saturating_add(1), !inside);
        }
        escaped = c == '\\' && !escaped;
    }
    let part = label.get(from..).unwrap_or_default();
    if inside {
        out.push_str(part);
    } else {
        out.push_str(&change(part));
    }
    out
}

/// `text` as words of a figure with math: a dollar sign of data is not a switch.
#[must_use]
pub fn literal(text: &str) -> String {
    text.replace('$', "\\$")
}

/// Why text could not be measured; the engine reports these in class T ([diagnostics RFC, "The
/// report"]).
///
/// [diagnostics RFC, "The report"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#the-report-tympanreportv1
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TextError {
    /// The font has no glyph for one or more characters: T001, never a fallback box.
    MissingGlyph {
        /// Every distinct missing character, in order of first appearance.
        missing: Vec<MissingChar>,
    },
    /// The style names a font the measurer was not given.
    UnknownFont(FontId),
    /// The font file cannot be read.
    BadFont(FontId),
    /// A measurement does not fit in sub-units.
    TooLarge,
    /// Math that cannot be set and was not refused when the figure was read.
    Math,
    /// An unpaired backtick on a line: T007.
    UnpairedBacktick {
        /// Byte offset of the unpaired backtick in the text.
        at: usize,
    },
    /// Inline `*italic*` in a text role whose kit style names no `italic` font: T008.
    NoItalicFont {
        /// Byte offset of the opening `*` in the text.
        at: usize,
    },
}

impl TextError {
    /// Turns this shaping error into a diagnostic on `figure`, narrowing the subject's span to
    /// the first missing character when it can be found in the source.
    #[must_use]
    pub fn diagnostic(
        self,
        figure: &Figure,
        item: Option<&ItemRef>,
        path: &str,
        span: Span,
        text: &str,
    ) -> Diagnostic {
        let (code, message, span) = match self {
            TextError::MissingGlyph { missing } => {
                let narrowed = missing.first().map_or(span, |first| {
                    narrow_span(figure.source.lines.source(), span, text, *first)
                });
                (Code::T001, missing_glyph_message(path, &missing), narrowed)
            }
            TextError::TooLarge => (Code::G001, format!("{path} is too large to place."), span),
            TextError::Math => (
                Code::I001,
                format!("{path} holds math that was not checked; this is a bug."),
                span,
            ),
            TextError::UnpairedBacktick { .. } => (
                Code::T007,
                format!(
                    "{path}: unpaired backtick '`'; close the code span on the same line, \
                     or write `\\`` for a literal backtick."
                ),
                span,
            ),
            TextError::NoItalicFont { .. } => (
                Code::T008,
                format!(
                    "{path}: inline italic `*...*` cannot be set because this text role has \
                     no `italic` font; use `**...**` for bold or `\\*` for a literal asterisk."
                ),
                span,
            ),
            TextError::UnknownFont(font) | TextError::BadFont(font) => (
                Code::I001,
                format!("{path} could not be shaped with font {}.", font.0),
                span,
            ),
        };
        let mut diagnostic = Diagnostic::new(code, message);
        diagnostic.subjects.push(figure.subject(item, path, span));
        diagnostic
    }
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
    fn shape(&self, line: &str, style: &TextStyle) -> Result<Line, TextError>;

    /// As [`Measure::shape`], for literal text (such as table row cells) where math (`$...$`)
    /// and inline markup (`` `...` ``, `**...**`, `*...*`, escapes) are not parsed, while font
    /// fallbacks still apply.
    ///
    /// # Errors
    ///
    /// A [`TextError`].
    fn shape_plain(&self, line: &str, style: &TextStyle) -> Result<Line, TextError> {
        self.shape(line, style)
    }

    /// As [`Measure::shape`], for a number that stands in a column with others, as at an axis:
    /// with figures that line up. A measurer without its own way shapes it as any line.
    ///
    /// # Errors
    ///
    /// A [`TextError`].
    fn shape_figures(&self, line: &str, style: &TextStyle) -> Result<Line, TextError> {
        self.shape(line, style)
    }

    /// Shapes a label, one [`Line`] for each `\n`-separated line. A `cluster` on a glyph counts
    /// from the start of its own line; a `cluster` in [`TextError::MissingGlyph`] counts from
    /// the start of `text`, and every distinct missing character across all lines is collected.
    ///
    /// # Errors
    ///
    /// The first [`TextError`], or [`TextError::MissingGlyph`] with all distinct missing
    /// characters across all lines.
    fn shape_lines(&self, text: &str, style: &TextStyle) -> Result<Vec<Line>, TextError> {
        let mut lines = Vec::new();
        let mut missing = Vec::new();
        let mut line_start = 0_usize;
        for line in text.split('\n') {
            match self.shape(line, style) {
                Ok(shaped) => {
                    if missing.is_empty() {
                        lines.push(shaped);
                    }
                }
                Err(TextError::MissingGlyph { missing: found }) => {
                    merge_missing(&mut missing, found, line_start);
                }
                Err(TextError::UnpairedBacktick { at }) => {
                    return Err(TextError::UnpairedBacktick {
                        at: at.saturating_add(line_start),
                    });
                }
                Err(TextError::NoItalicFont { at }) => {
                    return Err(TextError::NoItalicFont {
                        at: at.saturating_add(line_start),
                    });
                }
                Err(other) => return Err(other),
            }
            line_start = line_start.saturating_add(line.len()).saturating_add(1);
        }
        if missing.is_empty() {
            Ok(lines)
        } else {
            Err(TextError::MissingGlyph { missing })
        }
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

/// The height of a style's capitals in sub-units: an `H`, from its baseline to its top. Text is
/// centred and spaced by it in a diagram and in a chart, so that a line stands the same
/// whatever it says ([type RFC, "Where a line stands"]). Nothing where the font has no `H`.
///
/// [type RFC, "Where a line stands"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-type-on-the-grid.md#where-a-line-stands
#[must_use]
pub fn capitals(measure: &dyn Measure, style: &TextStyle) -> i32 {
    measure
        .shape("H", style)
        .map_or(0, |capital| capital.unfitted.y0.saturating_neg().max(0))
}

/// The whole scene unit nearest `y`, where every baseline stands; a tie goes down the page
/// ([type RFC, "Where a line stands"]).
///
/// [type RFC, "Where a line stands"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-type-on-the-grid.md#where-a-line-stands
#[must_use]
pub fn whole(y: i32) -> i32 {
    y.saturating_add(SUBUNITS_PER_UNIT >> 1)
        .div_euclid(SUBUNITS_PER_UNIT)
        .saturating_mul(SUBUNITS_PER_UNIT)
}

/// The baseline of a line whose capitals, `capitals` high, are centred on `middle`.
#[must_use]
pub fn centred(middle: i32, capitals: i32) -> i32 {
    whole(middle.saturating_add(capitals >> 1))
}

/// Gives the outlines export draws text with ([export RFC, "SVG"]).
///
/// [export RFC, "SVG"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md#svg
pub trait Outlines {
    /// The glyph's path in this cut, or `None` when the font or glyph does not exist.
    fn outline(&self, instance: FontInstance, glyph: u16) -> Option<Outline>;

    /// The glyph's dark-theme optical cut (using the variable font's `GRAD` axis when present,
    /// or `+35` `wght` centred horizontally on the nominal advance). Defaults to
    /// [`Outlines::outline`].
    fn dark_outline(&self, instance: FontInstance, glyph: u16) -> Option<Outline> {
        self.outline(instance, glyph)
    }
}
