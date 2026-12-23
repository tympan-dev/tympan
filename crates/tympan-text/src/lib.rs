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

mod face;
mod outline;

use std::collections::BTreeMap;

use harfrust::{Buffer, BufferFlags, ShapeOptions, ShaperFont, Tag};
use tympan_model::geom::Rect;
use tympan_model::kit::{Feature, FontData, FontId, TextStyle};
use tympan_model::text::{
    FontInstance, Glyph, Measure, Outline, Outlines, Run, TextError, Zones,
};

use crate::face::{Face, Located};
use crate::outline::Bounds;

/// The fonts of one kit, ready to measure and to outline.
#[derive(Clone)]
pub struct Fonts {
    faces: BTreeMap<FontId, Option<Face>>,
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
        Fonts { faces }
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
    fn shape(&self, line: &str, style: &TextStyle) -> Result<Run, TextError> {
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
        let cased = Cased::new(line, style.uppercase);

        let shaped = shape_buffer(&located, &cased.text, &style.features)?;
        if let Some(byte) = first_missing(&located, &cased.text, &shaped) {
            return Err(TextError::MissingGlyph {
                cluster: cased.source(byte),
            });
        }

        let bad = TextError::BadFont(style.font);
        let upem = located.upem();
        // Every sum and product below is in i128 over values from i32 and u16, so none can
        // reach the limit; a saturated one would still fail `to_i32` as `TooLarge`.
        let size = i128::from(style.size);
        let per_em = i128::from(upem);
        let tracking = i128::from(style.tracking);

        let infos = shaped.glyph_infos();
        let mut glyphs = Vec::with_capacity(infos.len());
        let mut boxes: BTreeMap<u16, Option<Bounds>> = BTreeMap::new();
        let mut ink: Option<Bounds> = None;
        // In font units; `clusters` counts the clusters already set, for the tracking.
        let (mut pen_x, mut pen_y, mut clusters) = (0_i128, 0_i128, 0_i128);
        let mut following = infos.iter().skip(1);
        for (info, position) in infos.iter().zip(shaped.glyph_positions()) {
            let id = u16::try_from(info.glyph_id).map_err(|_overflow| bad)?;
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
            };
            let bounds = match boxes.get(&id) {
                Some(bounds) => *bounds,
                None => {
                    let (_, bounds) = located.draw(id).ok_or(bad)?;
                    boxes.insert(id, bounds);
                    bounds
                }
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
        let (ascender, descender) = located.line_metrics().ok_or(bad)?;
        let ink = ink.unwrap_or_default();
        // Font units have y upwards and the rectangle y downwards, so the sides swap.
        let ink = Rect::new(
            to_i32(div_floor(scaled(ink.x_min, size), per_em))?,
            to_i32(div_floor(scaled(ink.y_max, size).saturating_neg(), per_em))?,
            to_i32(div_ceil(scaled(ink.x_max, size), per_em))?,
            to_i32(div_ceil(scaled(ink.y_min, size).saturating_neg(), per_em))?,
        )
        .ok_or(TextError::TooLarge)?;

        Ok(Run {
            text: cased.text,
            instance,
            upem,
            size: style.size,
            glyphs,
            advance: to_i32(advance)?,
            ascent: to_i32(div_ceil(scaled(ascender.into(), size), per_em))?,
            descent: to_i32(div_ceil(scaled(descender.into(), size), per_em))?,
            ink,
        })
    }
}

impl Outlines for Fonts {
    fn outline(&self, instance: FontInstance, glyph: u16) -> Option<Outline> {
        let (outline, _) = self.located(instance).ok()?.draw(glyph)?;
        Some(outline)
    }

    fn zones(&self, instance: FontInstance) -> Option<Zones> {
        let located = self.located(instance).ok()?;
        let x = located.top_of('x')?;
        let cap = located.top_of('H')?;
        let round = located.top_of('o')?;
        Some(Zones {
            x_height: i32::try_from(x).ok()?,
            cap_height: i32::try_from(cap).ok()?,
            overshoot: i32::try_from(round.saturating_sub(x).max(0)).ok()?,
        })
    }
}

/// The line as it is shaped, and where each of its characters was in the line given.
struct Cased {
    text: String,
    /// `(byte in text, byte in the line given)` for each character given; empty when the two
    /// are the same.
    starts: Vec<(usize, usize)>,
}

impl Cased {
    fn new(line: &str, uppercase: bool) -> Cased {
        // Prototype: typewriter quotes become the marks a compositor sets.
        let curly = std::env::var_os("TYMPAN_SMART").is_some() && line.contains(['\'', '"']);
        if !uppercase && !curly {
            return Cased {
                text: line.to_owned(),
                starts: Vec::new(),
            };
        }
        let mut text = String::with_capacity(line.len());
        let mut starts = Vec::new();
        let mut before: Option<char> = None;
        for (byte, c) in line.char_indices() {
            starts.push((text.len(), byte));
            // After a digit the marks are feet, inches, minutes and seconds, and stay.
            let opens = before.is_none_or(|b| b.is_whitespace() || "([{\u{2014}\u{2013}".contains(b));
            let measure = before.is_some_and(|b| b.is_ascii_digit());
            let set = match c {
                '\'' if curly && !measure => {
                    if opens { '\u{2018}' } else { '\u{2019}' }
                }
                '"' if curly && !measure => {
                    if opens { '\u{201C}' } else { '\u{201D}' }
                }
                other => other,
            };
            if uppercase {
                text.extend(set.to_uppercase());
            } else {
                text.push(set);
            }
            before = Some(c);
        }
        Cased { text, starts }
    }

    /// The byte of the line given that this byte of [`Cased::text`] comes from.
    fn source(&self, byte: usize) -> usize {
        self.starts
            .iter()
            .take_while(|(at, _)| *at <= byte)
            .last()
            .map_or(byte, |(_, source)| *source)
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

/// The first byte of `text` that the font has no glyph for.
fn first_missing(located: &Located<'_>, text: &str, shaped: &Buffer) -> Option<usize> {
    let infos = shaped.glyph_infos();
    let start = infos
        .iter()
        .filter(|info| info.glyph_id == 0)
        .filter_map(|info| usize::try_from(info.cluster).ok())
        .min()?;
    // A cluster may hold several characters, such as a letter and its accents: name the one
    // the font lacks.
    let end = infos
        .iter()
        .filter_map(|info| usize::try_from(info.cluster).ok())
        .filter(|cluster| *cluster > start)
        .min()
        .unwrap_or(text.len());
    let charmap = located.font().charmap();
    let within = text.get(start..end).and_then(|cluster| {
        cluster
            .char_indices()
            .find(|(_, c)| charmap.map_unicode(*c).is_none())
    });
    Some(start.saturating_add(within.map_or(0, |(byte, _)| byte)))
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

    #[test]
    fn an_offset_in_capitals_maps_back_to_the_line_given() {
        // The sharp s grows into two letters and the dotless i shrinks to one byte.
        let cased = Cased::new("a\u{df}\u{131}z", true);
        assert_eq!(cased.text, "ASSIZ");
        assert_eq!(
            [0, 1, 2, 3, 4].map(|byte| cased.source(byte)),
            [0, 1, 1, 3, 5]
        );
    }
}
