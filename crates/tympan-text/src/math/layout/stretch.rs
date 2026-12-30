//! Glyphs made to measure: a taller variant, or one put together from pieces.

use skrifa::raw::tables::math::{MathGlyphConstruction, PartFlags};
use tympan_model::text::TextError;

use super::Style;
use super::block::Block;
use super::letters::Letters;
use super::metrics::{Metrics, scaled};
use crate::math::MathError;

/// How often an assembly's extender may be repeated: far past any formula's height.
const REPEATS: usize = 64;

/// One piece of an assembled glyph, in font units.
#[derive(Clone, Copy)]
struct Piece {
    glyph: u16,
    start: i64,
    end: i64,
    advance: i64,
}

impl Metrics<'_> {
    fn construction(&self, glyph: u16) -> Option<MathGlyphConstruction<'_>> {
        let variants = self.math.math_variants().ok()?;
        let index = variants.vert_glyph_coverage()?.ok()?.get(glyph)?;
        variants
            .vert_glyph_constructions()
            .get(usize::try_from(index).ok()?)
            .ok()
    }

    /// Pieces from the bottom up, the extenders repeated until the whole reaches `target`,
    /// with the overlaps shared out among the joints.
    fn assemble(
        &self,
        parts: &[(Piece, bool)],
        target: i64,
        style: Style,
    ) -> Result<Block, MathError> {
        let (em, upem) = (self.em(style), self.font.upem());
        let bad = || TextError::BadFont(self.font.id());
        let least = self
            .math
            .math_variants()
            .map_err(|_bad| bad())?
            .min_connector_overlap()
            .to_u16();
        let least = i64::from(least);
        // The target in font units, rounded up.
        let wanted = target
            .saturating_mul(i64::from(upem))
            .saturating_add(em.saturating_sub(1))
            .checked_div(em)
            .ok_or_else(bad)?;
        let mut pieces: Vec<Piece> = Vec::new();
        let mut full = 0_i64;
        let mut joints = 0_i64;
        for repeat in 0..=REPEATS {
            pieces = parts
                .iter()
                .flat_map(|(piece, extends)| {
                    std::iter::repeat_n(*piece, if *extends { repeat } else { 1 })
                })
                .collect();
            full = pieces
                .iter()
                .fold(0, |sum, p| sum.saturating_add(p.advance));
            joints = i64::try_from(pieces.len().saturating_sub(1)).map_err(|_overflow| bad())?;
            if full.saturating_sub(least.saturating_mul(joints)) >= wanted {
                break;
            }
        }
        let shared = full
            .saturating_sub(wanted)
            .checked_div(joints)
            .unwrap_or(0)
            .max(least);
        let mut block = Block::default();
        let mut foot = 0_i64;
        let mut below: Option<Piece> = None;
        for piece in pieces {
            if let Some(below) = below {
                let most = below.end.min(piece.start).max(least);
                foot = foot.saturating_add(below.advance.saturating_sub(shared.min(most)));
            }
            let (_, bounds) = self.font.draw(piece.glyph).ok_or_else(bad)?;
            let origin = foot.saturating_sub(bounds.map_or(0, |b| b.y_min));
            self.set_glyph(&mut block, piece.glyph, 0, scaled(origin, em, upem), style)?;
            let advance = self.font.advance(piece.glyph).ok_or_else(bad)?;
            block.width = block.width.max(scaled(advance, em, upem));
            below = Some(piece);
        }
        Ok(block)
    }
}

impl Letters<'_, '_> {
    /// The glyph of `c`, or the smallest of the font's taller forms that reaches `target`:
    /// a drawn variant, or one put together from pieces. `None` in the second place when the
    /// plain glyph was tall enough.
    pub(super) fn tall(
        &self,
        c: char,
        target: i64,
        style: Style,
    ) -> Result<(Block, bool), MathError> {
        let plain = self.word(c.encode_utf8(&mut [0; 4]), style)?;
        let reach = |block: &Block| {
            block
                .ink
                .map_or(0, |ink| ink.top.saturating_sub(ink.bottom))
        };
        let Some(id) = plain.glyphs.first().map(|g| g.glyph) else {
            return Ok((plain, false));
        };
        let Some(made) = self
            .metrics
            .construction(id)
            .filter(|_| reach(&plain) < target)
        else {
            return Ok((plain, false));
        };
        let (em, upem) = (self.metrics.em(style), self.metrics.font.upem());
        let variants = made.math_glyph_variant_records();
        let fits = variants
            .iter()
            .find(|v| scaled(i64::from(v.advance_measurement().to_u16()), em, upem) >= target);
        if let Some(variant) = fits {
            return Ok((
                self.metrics
                    .glyph(variant.variant_glyph().to_u16(), style)?,
                true,
            ));
        }
        if let Some(Ok(assembly)) = made.glyph_assembly() {
            let parts: Vec<(Piece, bool)> = assembly
                .part_records()
                .iter()
                .map(|part| {
                    let piece = Piece {
                        glyph: part.glyph_id().to_u16(),
                        start: i64::from(part.start_connector_length().to_u16()),
                        end: i64::from(part.end_connector_length().to_u16()),
                        advance: i64::from(part.full_advance().to_u16()),
                    };
                    (piece, part.part_flags().contains(PartFlags::EXTENDER_FLAG))
                })
                .collect();
            return Ok((self.metrics.assemble(&parts, target, style)?, true));
        }
        match variants.last() {
            Some(variant) => Ok((
                self.metrics
                    .glyph(variant.variant_glyph().to_u16(), style)?,
                true,
            )),
            None => Ok((plain, false)),
        }
    }
}
