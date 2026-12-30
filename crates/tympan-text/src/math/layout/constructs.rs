//! Roots, delimiters, accents, rules and large operators: the parts of a formula that take
//! glyphs made to measure.

use super::block::{Bar, Block, Placed};
use super::metrics::scaled;
use super::{Setter, Style};
use crate::math::MathError;
use crate::math::parse::Node;

impl Setter<'_, '_> {
    pub(super) fn fenced(
        &self,
        left: Option<char>,
        body: &[Node],
        right: Option<char>,
        style: Style,
    ) -> Result<Block, MathError> {
        let body = self.list(body, style)?;
        let axis = self
            .metrics
            .value(self.metrics.constants.axis_height(), style);
        let extent = body
            .height()
            .saturating_sub(axis)
            .max(body.depth().saturating_add(axis));
        // A tenth of an em short is as good as reaching, as Typst has it.
        let target = extent
            .saturating_mul(2)
            .saturating_sub(self.metrics.em(style).checked_div(10).unwrap_or(0));
        let delimiter = |c: char| -> Result<Block, MathError> {
            let (block, stretched) = self.letters.tall(c, target, style)?;
            Ok(if stretched {
                self.metrics.centred(&block, style)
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
        let c = &self.metrics.constants;
        let thickness = self.metrics.value(c.radical_rule_thickness(), style).max(1);
        let mut gap = if style.display {
            self.metrics
                .value(c.radical_display_style_vertical_gap(), style)
        } else {
            self.metrics.value(c.radical_vertical_gap(), style)
        };
        let target = body
            .height()
            .saturating_add(body.depth())
            .saturating_add(gap)
            .saturating_add(thickness);
        let (sign, _) = self.letters.tall('\u{221a}', target, style)?;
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
            let before = self.metrics.value(c.radical_kern_before_degree(), style);
            let after = self.metrics.value(c.radical_kern_after_degree(), style);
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
        let c = &self.metrics.constants;
        let thickness = self.metrics.value(c.overbar_rule_thickness(), style).max(1);
        let bottom = body
            .height()
            .saturating_add(self.metrics.value(c.overbar_vertical_gap(), style));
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
                let shaped = self.letters.shape_with(text, set)?;
                let info = shaped.glyph_infos().first();
                Ok(info.and_then(|info| u16::try_from(info.glyph_id).ok()))
            };
            // Only a letter that has a dotless form changes, and it keeps the label's weight.
            if first(&[("dtls", 1)])? != first(&[])? {
                let form = u32::from(self.letters.form(text, style));
                if let Some(id) = first(&[("dtls", 1), ("ssty", form)])? {
                    let mut glyph = self.metrics.glyph(id, style)?;
                    glyph.characters = true;
                    base = glyph;
                }
            }
        }
        let over = self.letters.word(mark.encode_utf8(&mut [0; 4]), style)?;
        let at = |block: &Block| -> Option<i64> {
            let [Placed { glyph, x, .. }] = block.glyphs[..] else {
                return None;
            };
            let units = self.metrics.attachment(glyph)?;
            Some(x.saturating_add(self.metrics.at(units, style)))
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
        let expected = self
            .metrics
            .value(self.metrics.constants.accent_base_height(), style);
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
            let least = self
                .metrics
                .constants
                .display_operator_min_height()
                .to_u16();
            scaled(
                i64::from(least),
                self.metrics.em(style),
                self.metrics.font.upem(),
            )
        } else {
            0
        };
        let (block, _) = self.letters.tall(c, target, style)?;
        let mut block = self.metrics.centred(&block, style);
        block.large = true;
        Ok(block)
    }
}
