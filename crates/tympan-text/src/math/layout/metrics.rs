//! The font's measures at a style's size, and single glyphs put down by them.

use skrifa::raw::tables::math::{Math, MathConstants, MathValueRecord};
use tympan_model::text::TextError;

use super::Style;
use super::block::{Bar, Block, Placed};
use crate::face::Located;
use crate::math::MathError;
use crate::units::{div_ceil, div_floor, round_div};

/// The face a formula is set in, and its size.
pub(super) struct Metrics<'a> {
    pub(super) font: Located<'a>,
    pub(super) math: Math<'a>,
    pub(super) constants: MathConstants<'a>,
    pub(super) size: i64,
    /// Below this no script shrinks.
    pub(super) smallest: i64,
}

/// A length of the font, at an em of `size`.
pub(super) fn scaled(units: i64, size: i64, upem: u16) -> i64 {
    let value = round_div(
        i128::from(units).saturating_mul(i128::from(size)),
        i128::from(upem),
    );
    i64::try_from(value).unwrap_or(i64::MAX)
}

impl Metrics<'_> {
    pub(super) fn em(&self, style: Style) -> i64 {
        let percent = match style.level {
            0 => 100,
            1 => self.constants.script_percent_scale_down(),
            _ => self.constants.script_script_percent_scale_down(),
        };
        self.size
            .saturating_mul(i64::from(percent))
            .checked_div(100)
            .unwrap_or(self.size)
            .max(self.smallest)
    }

    /// A value of the `MATH` table at the style's size.
    pub(super) fn at(&self, units: i16, style: Style) -> i64 {
        scaled(i64::from(units), self.em(style), self.font.upem())
    }

    pub(super) fn value(&self, record: &MathValueRecord, style: Style) -> i64 {
        self.at(record.value().to_i16(), style)
    }

    /// Eighteenths of the style's em.
    pub(super) fn mu(&self, mu: i32, style: Style) -> i64 {
        self.em(style)
            .saturating_mul(i64::from(mu))
            .checked_div(18)
            .unwrap_or(0)
    }

    pub(super) fn italic_correction(&self, glyph: u16) -> Option<i16> {
        let table = self.math.math_glyph_info().ok()?;
        let corrections = table.math_italics_correction_info()?.ok()?;
        let index = corrections.coverage().ok()?.get(glyph)?;
        let record = corrections
            .italics_correction()
            .get(usize::try_from(index).ok()?)?;
        Some(record.value().to_i16())
    }

    /// Where an accent sits over a glyph, or under it for the accent itself.
    pub(super) fn attachment(&self, glyph: u16) -> Option<i16> {
        let table = self.math.math_glyph_info().ok()?;
        let accents = table.math_top_accent_attachment()?.ok()?;
        let index = accents.top_accent_coverage().ok()?.get(glyph)?;
        let record = accents
            .top_accent_attachment()
            .get(usize::try_from(index).ok()?)?;
        Some(record.value().to_i16())
    }

    /// Puts a glyph in `block` with its origin at (`x`, `y`), and covers its ink.
    pub(super) fn set_glyph(
        &self,
        block: &mut Block,
        glyph: u16,
        x: i64,
        y: i64,
        style: Style,
    ) -> Result<(), MathError> {
        let (em, upem) = (self.em(style), self.font.upem());
        let (_, bounds) = self
            .font
            .draw(glyph)
            .ok_or(TextError::BadFont(self.font.id()))?;
        block.glyphs.push(Placed {
            glyph,
            x,
            y,
            size: em,
        });
        if let Some(b) = bounds {
            let out = |units: i64, up: bool| {
                let n = i128::from(units).saturating_mul(i128::from(em));
                let d = i128::from(upem);
                let v = if up { div_ceil(n, d) } else { div_floor(n, d) };
                i64::try_from(v).unwrap_or(i64::MAX)
            };
            block.cover(Bar {
                left: x.saturating_add(out(b.x_min, false)),
                bottom: y.saturating_add(out(b.y_min, false)),
                right: x.saturating_add(out(b.x_max, true)),
                top: y.saturating_add(out(b.y_max, true)),
            });
        }
        Ok(())
    }

    /// One glyph on the baseline, chosen by its number rather than shaped.
    pub(super) fn glyph(&self, glyph: u16, style: Style) -> Result<Block, MathError> {
        let (em, upem) = (self.em(style), self.font.upem());
        let advance = self
            .font
            .advance(glyph)
            .ok_or(TextError::BadFont(self.font.id()))?;
        let mut block = Block::default();
        self.set_glyph(&mut block, glyph, 0, 0, style)?;
        block.width = scaled(advance, em, upem);
        block.italic = self
            .italic_correction(glyph)
            .map_or(0, |units| self.at(units, style));
        Ok(block)
    }

    /// `block`, moved so that the middle of its ink is on the axis.
    pub(super) fn centred(&self, block: &Block, style: Style) -> Block {
        let axis = self.value(self.constants.axis_height(), style);
        let middle = block.ink.map_or(axis, |ink| {
            ink.top
                .saturating_add(ink.bottom)
                .checked_div(2)
                .unwrap_or(axis)
        });
        let mut moved = Block {
            width: block.width,
            italic: block.italic,
            ..Block::default()
        };
        moved.place(block, 0, axis.saturating_sub(middle));
        moved
    }
}
