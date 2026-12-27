//! Roots, delimiters, accents, rules, and operators with their limits: the parts of a formula
//! that take glyphs made to measure, or stack one box over another.

use skrifa::raw::tables::math::{MathGlyphConstruction, MathValueRecord, PartFlags};
use tympan_model::text::TextError;

use super::{Bar, Block, Placed, Setter, Style, scaled};
use crate::math::MathError;
use crate::math::parse::Node;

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

impl Setter<'_> {
    fn value(&self, record: &MathValueRecord, style: Style) -> i64 {
        self.at(record.value().to_i16(), style)
    }

    /// One glyph on the baseline, chosen by its number rather than shaped.
    fn glyph(&self, glyph: u16, style: Style) -> Result<Block, MathError> {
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
    fn centred(&self, block: &Block, style: Style) -> Block {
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

    fn construction(&self, glyph: u16) -> Option<MathGlyphConstruction<'_>> {
        let variants = self.math.math_variants().ok()?;
        let index = variants.vert_glyph_coverage()?.ok()?.get(glyph)?;
        variants
            .vert_glyph_constructions()
            .get(usize::try_from(index).ok()?)
            .ok()
    }

    /// The glyph of `c`, or the smallest of the font's taller forms that reaches `target`:
    /// a drawn variant, or one put together from pieces. `None` in the second place when the
    /// plain glyph was tall enough.
    fn tall(&self, c: char, target: i64, style: Style) -> Result<(Block, bool), MathError> {
        let plain = self.word(c.encode_utf8(&mut [0; 4]), style)?;
        let reach = |block: &Block| {
            block
                .ink
                .map_or(0, |ink| ink.top.saturating_sub(ink.bottom))
        };
        let Some(id) = plain.glyphs.first().map(|g| g.glyph) else {
            return Ok((plain, false));
        };
        let Some(made) = self.construction(id).filter(|_| reach(&plain) < target) else {
            return Ok((plain, false));
        };
        let (em, upem) = (self.em(style), self.font.upem());
        let variants = made.math_glyph_variant_records();
        let fits = variants
            .iter()
            .find(|v| scaled(i64::from(v.advance_measurement().to_u16()), em, upem) >= target);
        if let Some(variant) = fits {
            return Ok((self.glyph(variant.variant_glyph().to_u16(), style)?, true));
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
            return Ok((self.assemble(&parts, target, style)?, true));
        }
        match variants.last() {
            Some(variant) => Ok((self.glyph(variant.variant_glyph().to_u16(), style)?, true)),
            None => Ok((plain, false)),
        }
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

    pub(super) fn fenced(
        &self,
        left: Option<char>,
        body: &[Node],
        right: Option<char>,
        style: Style,
    ) -> Result<Block, MathError> {
        let body = self.list(body, style)?;
        let axis = self.value(self.constants.axis_height(), style);
        let extent = body
            .height()
            .saturating_sub(axis)
            .max(body.depth().saturating_add(axis));
        // A tenth of an em short is as good as reaching, as Typst has it.
        let target = extent
            .saturating_mul(2)
            .saturating_sub(self.em(style).checked_div(10).unwrap_or(0));
        let delimiter = |c: char| -> Result<Block, MathError> {
            let (block, stretched) = self.tall(c, target, style)?;
            Ok(if stretched {
                self.centred(&block, style)
            } else {
                block
            })
        };
        let mut all = Block::default();
        if let Some(c) = left {
            all.append(&delimiter(c)?);
        }
        all.append(&body);
        if let Some(c) = right {
            all.append(&delimiter(c)?);
        }
        Ok(all)
    }

    pub(super) fn root(
        &self,
        degree: Option<&[Node]>,
        body: &[Node],
        style: Style,
    ) -> Result<Block, MathError> {
        let body = self.list(body, style.cramped())?;
        let c = &self.constants;
        let thickness = self.value(c.radical_rule_thickness(), style).max(1);
        let mut gap = if style.display {
            self.value(c.radical_display_style_vertical_gap(), style)
        } else {
            self.value(c.radical_vertical_gap(), style)
        };
        let target = body
            .height()
            .saturating_add(body.depth())
            .saturating_add(gap)
            .saturating_add(thickness);
        let (sign, _) = self.tall('\u{221a}', target, style)?;
        let Some(ink) = sign.ink else {
            return Ok(body);
        };
        let reach = ink.top.saturating_sub(ink.bottom);
        // A taller sign than asked for leaves the spare room above and below the body alike.
        gap = gap.saturating_add(
            reach
                .saturating_sub(target)
                .max(0)
                .checked_div(2)
                .unwrap_or(0),
        );
        let top = body.height().saturating_add(gap).saturating_add(thickness);
        let lift = top.saturating_sub(ink.top);

        let mut all = Block::default();
        let mut start = 0;
        if let Some(degree) = degree {
            let small = Style {
                level: 2,
                display: false,
                ..style
            };
            let degree = self.list(degree, small)?;
            let before = self.value(c.radical_kern_before_degree(), style);
            let after = self.value(c.radical_kern_after_degree(), style);
            start = before
                .saturating_add(degree.width)
                .saturating_add(after)
                .max(0);
            let raise = reach
                .saturating_mul(i64::from(c.radical_degree_bottom_raise_percent()))
                .checked_div(100)
                .unwrap_or(0);
            let base = ink
                .bottom
                .saturating_add(lift)
                .saturating_add(raise)
                .saturating_add(degree.depth());
            let x = start.saturating_sub(after).saturating_sub(degree.width);
            all.place(&degree, x, base);
        }
        all.place(&sign, start, lift);
        let from = start.saturating_add(sign.width);
        all.place(&body, from, 0);
        all.rule(Bar {
            left: from,
            bottom: top.saturating_sub(thickness),
            right: from.saturating_add(body.width),
            top,
        });
        all.width = from.saturating_add(body.width);
        Ok(all)
    }

    pub(super) fn overline(&self, body: &[Node], style: Style) -> Result<Block, MathError> {
        let body = self.list(body, style.cramped())?;
        let c = &self.constants;
        let thickness = self.value(c.overbar_rule_thickness(), style).max(1);
        let bottom = body
            .height()
            .saturating_add(self.value(c.overbar_vertical_gap(), style));
        let mut all = Block::default();
        all.append(&body);
        all.rule(Bar {
            left: 0,
            bottom,
            right: body.width,
            top: bottom.saturating_add(thickness),
        });
        Ok(all)
    }

    /// Where an accent sits over a glyph, or under it for the accent itself.
    fn attachment(&self, glyph: u16) -> Option<i16> {
        let table = self.math.math_glyph_info().ok()?;
        let accents = table.math_top_accent_attachment()?.ok()?;
        let index = accents.top_accent_coverage().ok()?.get(glyph)?;
        let record = accents
            .top_accent_attachment()
            .get(usize::try_from(index).ok()?)?;
        Some(record.value().to_i16())
    }

    pub(super) fn accent(
        &self,
        mark: char,
        body: &[Node],
        style: Style,
    ) -> Result<Block, MathError> {
        let mut base = self.list(body, style.cramped())?;
        // An `i` or a `j` gives up its dot to the accent.
        if let [Node::Symbol { c, .. }] = body {
            let mut utf8 = [0; 4];
            let text: &str = c.encode_utf8(&mut utf8);
            let first = |set: &[(&str, u32)]| -> Result<_, MathError> {
                let shaped = self.shape_with(text, set)?;
                let info = shaped.glyph_infos().first();
                Ok(info.and_then(|info| u16::try_from(info.glyph_id).ok()))
            };
            // Only a letter that has a dotless form changes, and it keeps the label's weight.
            if first(&[("dtls", 1)])? != first(&[])? {
                let form = u32::from(self.form(text, style));
                if let Some(id) = first(&[("dtls", 1), ("ssty", form)])? {
                    let mut glyph = self.glyph(id, style)?;
                    glyph.characters = true;
                    base = glyph;
                }
            }
        }
        let over = self.word(mark.encode_utf8(&mut [0; 4]), style)?;
        let at = |block: &Block| -> Option<i64> {
            let [Placed { glyph, x, .. }] = block.glyphs[..] else {
                return None;
            };
            let units = self.attachment(glyph)?;
            Some(x.saturating_add(self.at(units, style)))
        };
        let middle = |block: &Block| {
            block.ink.map_or(0, |ink| {
                ink.left
                    .saturating_add(ink.right)
                    .checked_div(2)
                    .unwrap_or(0)
            })
        };
        let under = at(&base).unwrap_or_else(|| {
            base.width
                .saturating_add(base.italic)
                .checked_div(2)
                .unwrap_or(0)
        });
        let hold = at(&over).unwrap_or_else(|| middle(&over));
        // The mark is drawn to sit over a letter of the accent base height.
        let expected = self.value(self.constants.accent_base_height(), style);
        let lift = base.height().saturating_sub(expected).max(0);
        let mut all = Block {
            italic: base.italic,
            characters: base.characters,
            ..Block::default()
        };
        all.append(&base);
        all.place(&over, under.saturating_sub(hold), lift);
        Ok(all)
    }

    /// A large operator: a taller form in display style, centred on the axis.
    pub(super) fn large(&self, c: char, style: Style) -> Result<Block, MathError> {
        let target = if style.display {
            let least = self.constants.display_operator_min_height().to_u16();
            scaled(i64::from(least), self.em(style), self.font.upem())
        } else {
            0
        };
        let (block, _) = self.tall(c, target, style)?;
        let mut block = self.centred(&block, style);
        block.large = true;
        Ok(block)
    }

    /// An operator with its scripts under and over it.
    pub(super) fn limits(
        &self,
        nucleus: &Block,
        sub: Option<&Node>,
        sup: Option<&Node>,
        style: Style,
    ) -> Result<Block, MathError> {
        let above = sup
            .map(|node| self.node(node, style.script(false)))
            .transpose()?;
        let below = sub
            .map(|node| self.node(node, style.script(true)))
            .transpose()?;
        let c = &self.constants;
        // The limits of a leaning sign lean with it.
        let lean = if nucleus.large {
            nucleus.italic.checked_div(2).unwrap_or(0)
        } else {
            0
        };
        let width = [above.as_ref(), below.as_ref()]
            .into_iter()
            .flatten()
            .fold(nucleus.width, |widest, block| widest.max(block.width));
        let centre = |block: &Block| {
            width
                .saturating_sub(block.width)
                .checked_div(2)
                .unwrap_or(0)
        };
        let mut all = Block::default();
        all.place(nucleus, centre(nucleus), 0);
        if let Some(above) = above {
            let rise = self
                .value(c.upper_limit_baseline_rise_min(), style)
                .max(
                    self.value(c.upper_limit_gap_min(), style)
                        .saturating_add(above.depth()),
                )
                .saturating_add(nucleus.height());
            all.place(&above, centre(&above).saturating_add(lean), rise);
        }
        if let Some(below) = below {
            let drop = self
                .value(c.lower_limit_baseline_drop_min(), style)
                .max(
                    self.value(c.lower_limit_gap_min(), style)
                        .saturating_add(below.height()),
                )
                .saturating_add(nucleus.depth());
            all.place(
                &below,
                centre(&below).saturating_sub(lean),
                drop.saturating_neg(),
            );
        }
        all.width = width;
        Ok(all)
    }
}
