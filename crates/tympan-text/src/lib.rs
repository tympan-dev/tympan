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

mod face;
mod figures;
mod heights;
mod marks;
pub mod math;
mod outline;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Bound;

use harfrust::{Buffer, BufferFlags, ShapeOptions, ShaperFont, Tag};
use tympan_model::geom::Rect;
use tympan_model::kit::{Feature, FontData, FontId, MathFace, TextStyle};
use tympan_model::text::{
    FontInstance, Glyph, Heights, Line, Lines, Measure, MissingChar, Outline, Outlines, Run, Takes,
    TextError,
};

use crate::face::{Face, Located};
use crate::figures::Figures;
use crate::marks::Set;
use crate::outline::Bounds;

/// The family a font file says it is of: the name that takes in all its weights, where it has one.
#[must_use]
pub fn family(bytes: &[u8]) -> Option<String> {
    face::family(bytes)
}

/// The fonts of one kit, ready to measure and to outline.
#[derive(Clone)]
pub struct Fonts {
    faces: BTreeMap<FontId, Option<Face>>,
    /// Set for a figure with math.
    math: Option<MathFace>,
    /// The lines each cut's letters share, once they have been asked for: they are measured by
    /// drawing three glyphs, which a label of very many lines would otherwise do for each.
    lines: RefCell<BTreeMap<FontInstance, Option<Lines>>>,
}

impl Fonts {
    /// Takes the kit's font files. A file that cannot be used is remembered and reported as
    /// [`TextError::BadFont`] by the first line that asks for it.
    #[must_use]
    pub fn new(fonts: &[FontData]) -> Fonts {
        let faces = fonts
            .iter()
            .map(|data| (data.id, Face::new(&data.bytes)))
            .collect();
        Fonts {
            faces,
            math: None,
            lines: RefCell::default(),
        }
    }

    /// The same fonts for a figure with math: every label is cut at its dollars, and what is
    /// between them is set in `face`.
    #[must_use]
    pub fn with_math(mut self, face: Option<MathFace>) -> Fonts {
        self.math = face;
        self
    }

    fn located(&self, instance: FontInstance) -> Result<Located<'_>, TextError> {
        let id = instance.font;
        self.faces
            .get(&id)
            .ok_or(TextError::UnknownFont(id))?
            .as_ref()
            .and_then(|face| face.at(instance))
            .ok_or(TextError::BadFont(id))
    }
}

impl Measure for Fonts {
    fn shape(&self, line: &str, style: &TextStyle) -> Result<Line, TextError> {
        match self.math {
            Some(face) => self.mathed(line, style, face),
            None => self.run(line, style).map(Line::from),
        }
    }

    fn shape_figures(&self, line: &str, style: &TextStyle) -> Result<Line, TextError> {
        // A number holds no dollar; a line with math keeps the places math gave it.
        if self.math.is_some() && line.contains('$') {
            return self.shape(line, style);
        }
        self.figures(line, style).map(Line::from)
    }
}

impl Fonts {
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
        self.set(line, style, None)
    }

    /// As [`Fonts::run`], for words that follow something else on their line, as the words
    /// after a formula do: `before` is the character they follow, any letter for a formula.
    /// A quotation mark at their start then closes, and an apostrophe is one.
    ///
    /// # Errors
    ///
    /// A [`TextError`].
    pub fn run_after(&self, line: &str, style: &TextStyle, before: char) -> Result<Run, TextError> {
        self.set(line, style, Some(before))
    }

    fn set(&self, line: &str, style: &TextStyle, before: Option<char>) -> Result<Run, TextError> {
        // An em of nothing, or a mirrored one, has no measurement that could be trusted.
        if style.size <= 0 {
            return Err(TextError::TooLarge);
        }
        let instance = FontInstance {
            font: style.font,
            weight: style.weight,
            optical_size: style.optical_size.unwrap_or(style.size),
        };
        let located = self.located(instance)?;
        let charmap = located.font().charmap();
        let cased = Set::new(line, before, style.uppercase, |c| {
            charmap.map_unicode(c).is_some()
        });

        // Letters that are spaced apart are not joined: no optional ligature in a tracked role.
        // A later feature of the same tag wins, so these follow the kit's own.
        let unjoined = ["liga", "clig"]
            .into_iter()
            .filter(|_| style.tracking > 0)
            .filter_map(|tag| Feature::new(tag, 0));
        let features: Vec<Feature> = style.features.iter().copied().chain(unjoined).collect();
        let shaped = shape_buffer(&located, &cased.text, &features)?;
        let lacks = all_missing(&located, &cased.text, &shaped);
        if !lacks.is_empty() {
            let mut missing: Vec<MissingChar> = Vec::new();
            for (byte, cased_ch) in lacks {
                let cluster = cased.source(byte);
                let ch = line
                    .get(cluster..)
                    .and_then(|rest| rest.chars().next())
                    .filter(|orig| charmap.map_unicode(*orig).is_none())
                    .unwrap_or(cased_ch);
                if !missing.iter().any(|existing| existing.ch == ch) {
                    missing.push(MissingChar::new(cluster, ch));
                }
            }
            return Err(TextError::MissingGlyph { missing });
        }

        let bad = || TextError::BadFont(style.font);
        let upem = located.upem();
        // Every sum and product below is in i128 over values from i32 and u16, so none can
        // reach the limit; a saturated one would still fail `to_i32` as `TooLarge`.
        let size = i128::from(style.size);
        let per_em = i128::from(upem);
        let tracking = i128::from(style.tracking);

        let infos = shaped.glyph_infos();
        let mut glyphs = Vec::with_capacity(infos.len());
        let lines = *self
            .lines
            .borrow_mut()
            .entry(instance)
            .or_insert_with(|| located.lines());
        // Of each glyph, the box of its points and whether it reaches the lowercase line.
        let mut seen: BTreeMap<u16, (Option<Bounds>, bool)> = BTreeMap::new();
        let mut ink: Option<Bounds> = None;
        // In font units; `clusters` counts the clusters already set, for the tracking.
        let (mut pen_x, mut pen_y, mut clusters) = (0_i128, 0_i128, 0_i128);
        let mut following = infos.iter().skip(1);
        for (info, position) in infos.iter().zip(shaped.glyph_positions()) {
            let id = u16::try_from(info.glyph_id).map_err(|_overflow| bad())?;
            // Rounded from the start of the line each time, so the error never accumulates.
            let shift = round_div(
                clusters.saturating_mul(tracking).saturating_mul(per_em),
                size,
            );
            let x = pen_x
                .saturating_add(i128::from(position.x_offset))
                .saturating_add(shift);
            let y = pen_y.saturating_add(i128::from(position.y_offset));
            let glyph = Glyph {
                id,
                x: to_i32(x)?,
                y: to_i32(y)?,
                cluster: usize::try_from(info.cluster).map_err(|_overflow| TextError::TooLarge)?,
                takes: Takes {
                    x: false,
                    cap: true,
                },
            };
            let (bounds, reaches) = match seen.get(&id) {
                Some(known) => *known,
                None => {
                    let (outline, bounds) = located.draw(id).ok_or_else(bad)?;
                    let reaches = lines.is_some_and(|lines| heights::reaches(&outline, &lines));
                    seen.insert(id, (bounds, reaches));
                    (bounds, reaches)
                }
            };
            let glyph = Glyph {
                takes: Takes {
                    x: reaches && heights::may_reach(&cased.text, glyph.cluster),
                    ..glyph.takes
                },
                ..glyph
            };
            if let Some(bounds) = bounds {
                Bounds::grow(&mut ink, bounds.moved(glyph.x, glyph.y));
            }
            glyphs.push(glyph);

            pen_x = pen_x.saturating_add(i128::from(position.x_advance));
            pen_y = pen_y.saturating_add(i128::from(position.y_advance));
            // Tracking follows a cluster, not each of its glyphs: an accent stays on its base.
            if following
                .next()
                .is_none_or(|next| next.cluster != info.cluster)
            {
                clusters = clusters.saturating_add(1);
            }
        }

        let spread = clusters.saturating_mul(tracking).saturating_mul(per_em);
        let advance = div_ceil(pen_x.saturating_mul(size).saturating_add(spread), per_em).max(0);
        let (ascender, descender) = located.line_metrics().ok_or_else(bad)?;
        heights::share(&mut glyphs);
        let ink = ink.unwrap_or_default();
        let heights = match lines {
            Some(lines) => Some(Heights {
                lines,
                high: to_i32(ink.y_max.into())?,
                low: to_i32(ink.y_min.into())?,
                level: false,
            }),
            None => None,
        };
        let unfitted = ink_box(ink, size, per_em)?;

        let mut run = Run {
            text: cased.text,
            instance,
            upem,
            size: style.size,
            glyphs,
            advance: to_i32(advance)?,
            ascent: to_i32(div_ceil(scaled(ascender.into(), size), per_em))?,
            descent: to_i32(div_ceil(scaled(descender.into(), size), per_em))?,
            ink: unfitted,
            unfitted,
            heights,
        };
        run.ink = run.painted();
        Ok(run)
    }
}

impl Outlines for Fonts {
    fn outline(&self, instance: FontInstance, glyph: u16) -> Option<Outline> {
        let (outline, _) = self.located(instance).ok()?.draw(glyph)?;
        Some(outline)
    }
}

fn shape_buffer(
    located: &Located<'_>,
    text: &str,
    features: &[Feature],
) -> Result<Buffer, TextError> {
    let features: Vec<harfrust::Feature> = features
        .iter()
        .map(|f| harfrust::Feature::new(Tag::new(&f.tag()), f.value(), ..))
        .collect();
    let mut buffer = Buffer::new();
    buffer.push_str(text);
    buffer.set_flags(BufferFlags::BEGINNING_OF_TEXT | BufferFlags::END_OF_TEXT);
    // Script and direction come from the text alone; no language is taken from anywhere.
    buffer.guess_segment_properties();
    harfrust::shape(
        &ShaperFont::new(located.font()),
        &mut buffer,
        ShapeOptions::new().features(&features),
    )
    .map_err(|_unshaped| TextError::BadFont(located.id()))?;
    if buffer.allocation_successful() {
        Ok(buffer)
    } else {
        Err(TextError::TooLarge)
    }
}

/// Every `(byte, char)` in `text` that the font has no glyph for, in logical byte order.
fn all_missing(located: &Located<'_>, text: &str, shaped: &Buffer) -> Vec<(usize, char)> {
    let infos = shaped.glyph_infos();
    if infos.iter().all(|info| info.glyph_id != 0) {
        return Vec::new();
    }
    let mut clusters = BTreeSet::new();
    let mut missing = BTreeSet::new();
    for info in infos {
        if let Ok(cluster) = usize::try_from(info.cluster) {
            clusters.insert(cluster);
            if info.glyph_id == 0 {
                missing.insert(cluster);
            }
        }
    }
    let charmap = located.font().charmap();
    let mut out = Vec::new();
    for start in missing {
        // A cluster may hold several characters, such as a letter and its accents: name each one
        // the font lacks.
        let end = clusters
            .range((Bound::Excluded(start), Bound::Unbounded))
            .next()
            .copied()
            .unwrap_or(text.len());
        let Some(slice) = text.get(start..end) else {
            continue;
        };
        let before = out.len();
        for (rel, ch) in slice.char_indices() {
            if charmap.map_unicode(ch).is_none() {
                out.push((start.saturating_add(rel), ch));
            }
        }
        if out.len() == before
            && let Some(first) = slice.chars().next()
        {
            out.push((start, first));
        }
    }
    out
}

/// A box in font units as a rectangle at `size`, rounded outward once. Font units have y upwards
/// and the rectangle y downwards, so the sides swap.
fn ink_box(ink: Bounds, size: i128, per_em: i128) -> Result<Rect, TextError> {
    Rect::new(
        to_i32(div_floor(scaled(ink.x_min, size), per_em))?,
        to_i32(div_floor(scaled(ink.y_max, size).saturating_neg(), per_em))?,
        to_i32(div_ceil(scaled(ink.x_max, size), per_em))?,
        to_i32(div_ceil(scaled(ink.y_min, size).saturating_neg(), per_em))?,
    )
    .ok_or(TextError::TooLarge)
}

/// A length in font units times a size, before the division by units per em.
fn scaled(units: i64, size: i128) -> i128 {
    i128::from(units).saturating_mul(size)
}

/// `n / d` rounded towards negative infinity, for `d > 0`.
fn div_floor(n: i128, d: i128) -> i128 {
    // Callers pass a size or an em, both at least 1, so the division is always defined.
    n.checked_div_euclid(d).unwrap_or(i128::MAX)
}

/// `n / d` rounded towards positive infinity, for `d > 0`.
fn div_ceil(n: i128, d: i128) -> i128 {
    div_floor(n.saturating_neg(), d).saturating_neg()
}

/// `n / d` rounded to the nearest integer, ties upwards, for `d > 0`.
fn round_div(n: i128, d: i128) -> i128 {
    div_floor(n.saturating_mul(2).saturating_add(d), d.saturating_mul(2))
}

fn to_i32(value: i128) -> Result<i32, TextError> {
    i32::try_from(value).map_err(|_overflow| TextError::TooLarge)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn division_rounds_the_stated_way() {
        assert_eq!((div_floor(-7, 2), div_ceil(-7, 2)), (-4, -3));
        assert_eq!((div_floor(7, 2), div_ceil(7, 2)), (3, 4));
        assert_eq!((div_floor(-8, 2), div_ceil(-8, 2)), (-4, -4));
        assert_eq!(
            (round_div(5, 2), round_div(-5, 2), round_div(-7, 3)),
            (3, -2, -2)
        );
    }
}
