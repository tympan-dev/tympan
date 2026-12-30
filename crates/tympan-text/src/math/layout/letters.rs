//! Which of the font's forms draws a character, and words shaped in them.

use harfrust::Buffer;
use tympan_model::kit::Feature;
use tympan_model::text::TextError;

use super::Style;
use super::block::Block;
use super::metrics::{Metrics, scaled};
use crate::math::MathError;
use crate::math::parse::Node;
use crate::outline::Bounds;
use crate::shaping::{all_missing, shape_buffer};

/// The weight of a formula's letters and signs.
#[derive(Clone, Copy)]
pub(super) struct Letters<'m, 'a> {
    pub(super) metrics: &'m Metrics<'a>,
    pub(super) bold: bool,
    /// The formula has a sign with no heavier form, so none of its signs takes one.
    pub(super) plain_signs: bool,
    /// The heaviest of the script forms whose stems are light enough for this formula's
    /// scripts in a label of ordinary weight; 0 is the plain glyph.
    pub(super) script_form: u8,
}

/// The heaviest a script form's stem may be on paper, in hundredths of the stem of the letters
/// it stands beside. A script is smaller than its base, so a stem as thick as the base's
/// reads as bold.
const SCRIPT_STEM: i128 = 85;

/// The bold letters and digits of `\mathbf`, which are heavy as they are.
fn bold_alphabet(c: char) -> bool {
    matches!(c, '\u{1d400}'..='\u{1d433}' | '\u{1d6a8}'..='\u{1d6e1}' | '\u{1d7ce}'..='\u{1d7d7}')
}

/// Where a heavier glyph goes in the room of the plain one, as its shift and advance: what
/// its ink gains in width comes out of the two side spaces alike, and neither side is left
/// with less than a fortieth of an em, so the ink of two neighbours never meets.
fn fit(plain: Bounds, advance: i64, heavy: Bounds, upem: u16) -> (i64, i64) {
    let floor = i64::from(upem).checked_div(40).unwrap_or(0);
    let width = heavy.x_max.saturating_sub(heavy.x_min);
    let gain = width.saturating_sub(plain.x_max.saturating_sub(plain.x_min));
    let half = gain.checked_div(2).unwrap_or(0);
    let side = |had: i64, take: i64| had.saturating_sub(take).max(floor);
    let left = side(plain.x_min, half);
    let right = side(
        advance.saturating_sub(plain.x_max),
        gain.saturating_sub(half),
    );
    (
        left.saturating_sub(heavy.x_min),
        left.saturating_add(width).saturating_add(right),
    )
}

impl Letters<'_, '_> {
    /// Which of the font's script forms sets `style` in a label of ordinary weight: 0 is the
    /// plain glyph, 1 and 2 are drawn for scripts, each heavier than the last
    /// ([`Setter::heaviest_form`]).
    pub(super) fn regular(&self, style: Style) -> u8 {
        style.level.min(self.script_form)
    }

    /// The stem of an upright `l` in a script form, in font units; `None` where the font has
    /// no `l` to measure. That letter is one upright bar, as wide as its ink.
    pub(super) fn stem(&self, form: u8) -> Option<i64> {
        let shaped = self.shape("l", form).ok()?;
        let glyph = u16::try_from(shaped.glyph_infos().first()?.glyph_id).ok()?;
        let (_, bounds) = self.metrics.font.draw(glyph)?;
        bounds.map(|b| b.x_max.saturating_sub(b.x_min))
    }

    /// The heaviest script form whose stem, at the size the first scripts are really set at,
    /// is no more than [`SCRIPT_STEM`] hundredths of the plain stem at the label's size. One
    /// measure holds for a whole formula, so no deeper script is heavier than the one it
    /// hangs from.
    pub(super) fn heaviest_form(&self) -> u8 {
        let first = Style {
            level: 1,
            cramped: false,
            display: false,
        };
        let Some(base) = self.stem(0) else { return 0 };
        let most = i128::from(base)
            .saturating_mul(i128::from(self.metrics.size))
            .saturating_mul(SCRIPT_STEM);
        let fits = |form| {
            self.stem(form).is_some_and(|stem| {
                i128::from(stem)
                    .saturating_mul(i128::from(self.metrics.em(first)))
                    .saturating_mul(100)
                    <= most
            })
        };
        if !fits(1) {
            0
        } else if fits(2) {
            2
        } else {
            1
        }
    }

    /// Which of the font's script forms draws `text`. A bold label takes the heaviest at
    /// every size, for letters, digits and signs alike: whatever a sign lacks, a letter or a
    /// digit beside it keeps its weight.
    pub(super) fn form(&self, text: &str, style: Style) -> u8 {
        let sign = !text.starts_with(char::is_alphanumeric);
        if !self.bold {
            self.regular(style)
        } else if text.starts_with(bold_alphabet) || sign && self.plain_signs {
            style.level.min(2)
        } else {
            2
        }
    }

    /// The thickness of a rule: the font's, or in a bold label that of its heavier minus sign.
    pub(super) fn thickness(&self, style: Style) -> Result<i64, MathError> {
        let plain = self.metrics.at(
            self.metrics
                .constants
                .fraction_rule_thickness()
                .value()
                .to_i16(),
            style,
        );
        if !self.bold || self.plain_signs {
            return Ok(plain.max(1));
        }
        let minus = self.word("\u{2212}", style)?;
        let ink = minus
            .ink
            .map_or(plain, |ink| ink.top.saturating_sub(ink.bottom));
        Ok(ink.max(plain).max(1))
    }

    /// `text` in one of the font's script forms, every character found.
    pub(super) fn shape(&self, text: &str, form: u8) -> Result<Buffer, MathError> {
        self.shape_with(text, &[("ssty", u32::from(form))])
    }

    /// `text` with features of the font set; one whose value is 0 is left out.
    pub(super) fn shape_with(&self, text: &str, set: &[(&str, u32)]) -> Result<Buffer, MathError> {
        let features: Vec<Feature> = set
            .iter()
            .filter(|(_, value)| *value > 0)
            .filter_map(|&(tag, value)| Feature::new(tag, value))
            .collect();
        let shaped = shape_buffer(&self.metrics.font, text, &features)?;
        if let Some(&(_, c)) = all_missing(&self.metrics.font, text, &shaped).first() {
            return Err(MathError::MissingGlyph(c));
        }
        Ok(shaped)
    }

    /// Whether a sign anywhere in the formula has no heavier form.
    pub(super) fn has_slim_sign(&self, nodes: &[Node]) -> Result<bool, MathError> {
        for node in nodes {
            let slim = match node {
                Node::Symbol { c, .. } if !c.is_alphanumeric() => {
                    let text = c.to_string();
                    let id = |form| -> Result<_, MathError> {
                        Ok(self
                            .shape(&text, form)?
                            .glyph_infos()
                            .first()
                            .map(|g| g.glyph_id))
                    };
                    id(0)? == id(2)?
                }
                Node::Symbol { .. } | Node::Word { .. } | Node::Space(_) | Node::Display => false,
                // Stretched and stacked signs have no heavier form either.
                Node::Root { .. }
                | Node::Fenced { .. }
                | Node::Accent { .. }
                | Node::Overline(_) => true,
                Node::Operator { nucleus, .. } => matches!(**nucleus, Node::Symbol { .. }),
                Node::Group(inner) => self.has_slim_sign(inner)?,
                Node::Script { base, sub, sup } => {
                    let parts = [Some(base), sub.as_ref(), sup.as_ref()];
                    let mut found = false;
                    for part in parts.into_iter().flatten() {
                        found |= self.has_slim_sign(std::slice::from_ref(part))?;
                    }
                    found
                }
                Node::Frac { num, den, .. } => {
                    self.has_slim_sign(num)? || self.has_slim_sign(den)?
                }
            };
            if slim {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Glyphs for `text`, as one box.
    pub(super) fn word(&self, text: &str, style: Style) -> Result<Block, MathError> {
        // The script forms of the font: wider and heavier than the letter merely shrunk.
        let form = self.form(text, style);
        let shaped = self.shape(text, form)?;
        // A form taken for a bold label's weight was spaced for smaller print: it is set in
        // the room of the glyph an ordinary label takes here, centred, as `fit` says.
        let ordinary = self.regular(style);
        let plain = (form > ordinary)
            .then(|| self.shape(text, ordinary))
            .transpose()?;
        let (em, upem) = (self.metrics.em(style), self.metrics.font.upem());
        let bad = || TextError::BadFont(self.metrics.font.id());
        let mut block = Block::default();
        let mut pen = 0_i64;
        let glyphs = shaped.glyph_infos().iter().zip(shaped.glyph_positions());
        for (index, (info, position)) in glyphs.enumerate() {
            let glyph = u16::try_from(info.glyph_id).map_err(|_overflow| bad())?;
            let (_, bounds) = self.metrics.font.draw(glyph).ok_or_else(bad)?;
            let mut advance = i64::from(position.x_advance);
            let mut shift = i64::from(position.x_offset);
            let mut leans = glyph;
            let like = plain.as_ref().and_then(|p| {
                p.glyph_infos()
                    .get(index)
                    .zip(p.glyph_positions().get(index))
            });
            if let Some((info, position)) = like {
                let id = u16::try_from(info.glyph_id).map_err(|_overflow| bad())?;
                let (_, slim) = self.metrics.font.draw(id).ok_or_else(bad)?;
                leans = id;
                advance = i64::from(position.x_advance);
                if let (Some(slim), Some(heavy)) = (slim, bounds) {
                    (shift, advance) = fit(slim, advance, heavy, self.metrics.font.upem());
                }
            }
            // In font units until here, so that rounding does not build up along the word.
            let origin = pen.saturating_add(shift);
            let x = scaled(origin, em, upem);
            let y = scaled(i64::from(position.y_offset), em, upem);
            self.metrics.set_glyph(&mut block, glyph, x, y, style)?;
            pen = pen.saturating_add(advance);
            block.italic = self
                .metrics
                .italic_correction(leans)
                .map_or(0, |units| self.metrics.at(units, style));
        }
        block.width = scaled(pen, em, upem);
        block.characters = true;
        Ok(block)
    }
}
