//! One box over another: scripts, fractions and limits.

use super::block::{Bar, Block};
use super::{Setter, Style};
use crate::math::MathError;
use crate::math::parse::Node;

impl Setter<'_, '_> {
    pub(super) fn script(
        &self,
        base: &Block,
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
        let c = &self.metrics.constants;
        let value = |record: &skrifa::raw::tables::math::MathValueRecord| {
            self.metrics.at(record.value().to_i16(), style)
        };

        let mut up = above.as_ref().map(|sup| {
            let shift = if style.cramped {
                value(c.superscript_shift_up_cramped())
            } else {
                value(c.superscript_shift_up())
            };
            let dropped = if base.characters {
                0
            } else {
                base.height()
                    .saturating_sub(value(c.superscript_baseline_drop_max()))
            };
            let clear = value(c.superscript_bottom_min()).saturating_add(sup.depth());
            shift.max(dropped).max(clear)
        });
        let mut down = below.as_ref().map(|sub| {
            let dropped = if base.characters {
                0
            } else {
                base.depth()
                    .saturating_add(value(c.subscript_baseline_drop_min()))
            };
            let under = sub.height().saturating_sub(value(c.subscript_top_max()));
            value(c.subscript_shift_down()).max(dropped).max(under)
        });
        // Both: keep them apart, and then keep the superscript from sinking too far.
        if let (Some(u), Some(v), Some(sup), Some(sub)) =
            (up.as_mut(), down.as_mut(), &above, &below)
        {
            let foot = u.saturating_sub(sup.depth());
            let gap = foot.saturating_sub(sub.height().saturating_sub(*v));
            let short = value(c.sub_superscript_gap_min()).saturating_sub(gap);
            if short > 0 {
                *v = v.saturating_add(short);
                let low = value(c.superscript_bottom_max_with_subscript()).saturating_sub(foot);
                let raise = low.clamp(0, short);
                *u = u.saturating_add(raise);
                *v = v.saturating_sub(raise);
            }
        }

        let mut all = Block::default();
        all.append(base);
        let start = all.width;
        // A letter's correction moves its superscript out; a large sign's, its subscript in.
        let (out, back) = if base.large {
            (0, base.italic)
        } else {
            (base.italic, 0)
        };
        let mut widest = 0;
        if let (Some(sup), Some(up)) = (&above, up) {
            all.place(sup, start.saturating_add(out), up);
            widest = sup.width.saturating_add(out);
        }
        if let (Some(sub), Some(down)) = (&below, down) {
            all.place(sub, start.saturating_sub(back), down.saturating_neg());
            widest = widest.max(sub.width.saturating_sub(back));
        }
        all.width = start
            .saturating_add(widest)
            .saturating_add(value(c.space_after_script()));
        Ok(all)
    }

    pub(super) fn fraction(
        &self,
        num: &[Node],
        den: &[Node],
        style: Style,
    ) -> Result<Block, MathError> {
        // In display style the parts keep the line's size.
        let part = |cramped: bool| {
            if style.display {
                Style {
                    cramped: style.cramped || cramped,
                    display: false,
                    ..style
                }
            } else {
                style.script(cramped)
            }
        };
        let top = self.list(num, part(false))?;
        let bottom = self.list(den, part(true))?;
        let c = &self.metrics.constants;
        let value = |record: &skrifa::raw::tables::math::MathValueRecord| {
            self.metrics.at(record.value().to_i16(), style)
        };
        let axis = value(c.axis_height());
        let thickness = self.letters.thickness(style)?;
        let low = axis.saturating_sub(thickness.checked_div(2).unwrap_or(0));
        let high = low.saturating_add(thickness);
        let (rise, above, fall, under) = if style.display {
            (
                c.fraction_numerator_display_style_shift_up(),
                c.fraction_num_display_style_gap_min(),
                c.fraction_denominator_display_style_shift_down(),
                c.fraction_denom_display_style_gap_min(),
            )
        } else {
            (
                c.fraction_numerator_shift_up(),
                c.fraction_numerator_gap_min(),
                c.fraction_denominator_shift_down(),
                c.fraction_denominator_gap_min(),
            )
        };
        let up = value(rise).max(
            high.saturating_add(value(above))
                .saturating_add(top.depth()),
        );
        let down = value(fall).max(
            bottom
                .height()
                .saturating_add(value(under))
                .saturating_sub(low),
        );

        let width = top.width.max(bottom.width);
        // TeX's space beside a fraction, so that two of them do not run into one bar.
        let side = self.metrics.mu(2, style);
        let centred = |block: &Block| {
            side.saturating_add(
                width
                    .saturating_sub(block.width)
                    .checked_div(2)
                    .unwrap_or(0),
            )
        };
        let mut all = Block::default();
        all.place(&top, centred(&top), up);
        all.place(&bottom, centred(&bottom), down.saturating_neg());
        all.rule(Bar {
            left: side,
            bottom: low,
            right: side.saturating_add(width),
            top: high,
        });
        all.width = width.saturating_add(side).saturating_add(side);
        Ok(all)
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
        let c = &self.metrics.constants;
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
                .metrics
                .value(c.upper_limit_baseline_rise_min(), style)
                .max(
                    self.metrics
                        .value(c.upper_limit_gap_min(), style)
                        .saturating_add(above.depth()),
                )
                .saturating_add(nucleus.height());
            all.place(&above, centre(&above).saturating_add(lean), rise);
        }
        if let Some(below) = below {
            let drop = self
                .metrics
                .value(c.lower_limit_baseline_drop_min(), style)
                .max(
                    self.metrics
                        .value(c.lower_limit_gap_min(), style)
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
