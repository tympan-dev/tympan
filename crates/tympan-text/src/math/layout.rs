//! A tree of math set as TeX sets it in text style, with the constants of the font's `MATH`
//! table (Appendix G of The `TeXbook`, as OpenType restates it).
//!
//! Lengths are sub-units, y upwards until [`set`] turns them over.

use harfrust::Buffer;
use skrifa::raw::TableProvider;
use skrifa::raw::tables::math::{Math, MathConstants};
use tympan_model::geom::Rect;
use tympan_model::kit::Feature;
use tympan_model::text::{FontInstance, TextError};

use super::parse::{Class, Node};
use super::{Formula, MathError, MathStyle, Set};
mod constructs;

use crate::face::Located;
use crate::outline::Bounds;
use crate::{Fonts, div_ceil, div_floor, first_missing, round_div, shape_buffer, to_i32};

/// Where a formula is being set.
#[derive(Clone, Copy)]
struct Style {
    /// 0 for the line, 1 for a script, 2 for a script of a script.
    level: u8,
    /// Under something, where superscripts are raised less.
    cramped: bool,
    /// Display style: larger fractions and operators, limits above and below.
    display: bool,
}

impl Style {
    fn script(self, cramped: bool) -> Style {
        Style {
            level: self.level.saturating_add(1).min(2),
            cramped: self.cramped || cramped,
            display: false,
        }
    }

    fn cramped(self) -> Style {
        Style {
            cramped: true,
            ..self
        }
    }
}

/// A glyph in a box: its origin from the box's, y upwards.
#[derive(Clone, Copy)]
struct Placed {
    glyph: u16,
    x: i64,
    y: i64,
    size: i64,
}

/// A rule from its lower left to its upper right.
#[derive(Clone, Copy)]
struct Bar {
    left: i64,
    bottom: i64,
    right: i64,
    top: i64,
}

#[derive(Default)]
struct Block {
    glyphs: Vec<Placed>,
    rules: Vec<Bar>,
    width: i64,
    /// The highest and lowest ink, the second counted downwards; `None` while nothing paints.
    ink: Option<Bar>,
    /// The italic correction of the last glyph.
    italic: i64,
    /// Characters standing on the line, one or a word of them, which scripts are placed on by
    /// the font's shifts alone: a `_2` sits as low after `\log` as after `x`.
    characters: bool,
    /// A large operator, whose italic correction moves its subscript in.
    large: bool,
}

impl Block {
    fn height(&self) -> i64 {
        self.ink.map_or(0, |ink| ink.top.max(0))
    }

    fn depth(&self) -> i64 {
        self.ink.map_or(0, |ink| ink.bottom.saturating_neg().max(0))
    }

    fn cover(&mut self, bar: Bar) {
        self.ink = Some(self.ink.map_or(bar, |ink| Bar {
            left: ink.left.min(bar.left),
            bottom: ink.bottom.min(bar.bottom),
            right: ink.right.max(bar.right),
            top: ink.top.max(bar.top),
        }));
    }

    fn rule(&mut self, bar: Bar) {
        self.rules.push(bar);
        self.cover(bar);
    }

    /// Puts `other` at (`x`, `y`) without moving the width.
    fn place(&mut self, other: &Block, x: i64, y: i64) {
        let moved = |bar: Bar| Bar {
            left: bar.left.saturating_add(x),
            bottom: bar.bottom.saturating_add(y),
            right: bar.right.saturating_add(x),
            top: bar.top.saturating_add(y),
        };
        self.glyphs.extend(other.glyphs.iter().map(|g| Placed {
            x: g.x.saturating_add(x),
            y: g.y.saturating_add(y),
            ..*g
        }));
        self.rules.extend(other.rules.iter().map(|bar| moved(*bar)));
        if let Some(ink) = other.ink {
            self.cover(moved(ink));
        }
    }

    fn append(&mut self, other: &Block) {
        self.place(other, self.width, 0);
        self.width = self.width.saturating_add(other.width);
    }
}

struct Setter<'a> {
    font: Located<'a>,
    math: Math<'a>,
    constants: MathConstants<'a>,
    size: i64,
    /// Below this no script shrinks.
    smallest: i64,
    bold: bool,
    /// The formula has a sign with no heavier form, so none of its signs takes one.
    plain_signs: bool,
    /// The heaviest of the script forms whose stems are light enough for this formula's
    /// scripts in a label of ordinary weight; 0 is the plain glyph.
    script_form: u8,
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

/// A length of the font, at an em of `size`.
fn scaled(units: i64, size: i64, upem: u16) -> i64 {
    let value = round_div(
        i128::from(units).saturating_mul(i128::from(size)),
        i128::from(upem),
    );
    i64::try_from(value).unwrap_or(i64::MAX)
}

impl Setter<'_> {
    fn em(&self, style: Style) -> i64 {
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
    fn at(&self, units: i16, style: Style) -> i64 {
        scaled(i64::from(units), self.em(style), self.font.upem())
    }

    /// Eighteenths of the style's em.
    fn mu(&self, mu: i32, style: Style) -> i64 {
        self.em(style)
            .saturating_mul(i64::from(mu))
            .checked_div(18)
            .unwrap_or(0)
    }

    fn italic_correction(&self, glyph: u16) -> Option<i16> {
        let table = self.math.math_glyph_info().ok()?;
        let corrections = table.math_italics_correction_info()?.ok()?;
        let index = corrections.coverage().ok()?.get(glyph)?;
        let record = corrections
            .italics_correction()
            .get(usize::try_from(index).ok()?)?;
        Some(record.value().to_i16())
    }

    /// Which of the font's script forms sets `style` in a label of ordinary weight: 0 is the
    /// plain glyph, 1 and 2 are drawn for scripts, each heavier than the last
    /// ([`Setter::heaviest_form`]).
    fn regular(&self, style: Style) -> u8 {
        style.level.min(self.script_form)
    }

    /// The stem of an upright `l` in a script form, in font units; `None` where the font has
    /// no `l` to measure. That letter is one upright bar, as wide as its ink.
    fn stem(&self, form: u8) -> Option<i64> {
        let shaped = self.shape("l", form).ok()?;
        let glyph = u16::try_from(shaped.glyph_infos().first()?.glyph_id).ok()?;
        let (_, bounds) = self.font.draw(glyph)?;
        bounds.map(|b| b.x_max.saturating_sub(b.x_min))
    }

    /// The heaviest script form whose stem, at the size the first scripts are really set at,
    /// is no more than [`SCRIPT_STEM`] hundredths of the plain stem at the label's size. One
    /// measure holds for a whole formula, so no deeper script is heavier than the one it
    /// hangs from.
    fn heaviest_form(&self) -> u8 {
        let first = Style {
            level: 1,
            cramped: false,
            display: false,
        };
        let Some(base) = self.stem(0) else { return 0 };
        let most = i128::from(base)
            .saturating_mul(i128::from(self.size))
            .saturating_mul(SCRIPT_STEM);
        let fits = |form| {
            self.stem(form).is_some_and(|stem| {
                i128::from(stem)
                    .saturating_mul(i128::from(self.em(first)))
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
    fn form(&self, text: &str, style: Style) -> u8 {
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
    fn thickness(&self, style: Style) -> Result<i64, MathError> {
        let plain = self.at(
            self.constants.fraction_rule_thickness().value().to_i16(),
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

    /// Puts a glyph in `block` with its origin at (`x`, `y`), and covers its ink.
    fn set_glyph(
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

    /// `text` in one of the font's script forms, every character found.
    fn shape(&self, text: &str, form: u8) -> Result<Buffer, MathError> {
        self.shape_with(text, &[("ssty", u32::from(form))])
    }

    /// `text` with features of the font set; one whose value is 0 is left out.
    fn shape_with(&self, text: &str, set: &[(&str, u32)]) -> Result<Buffer, MathError> {
        let features: Vec<Feature> = set
            .iter()
            .filter(|(_, value)| *value > 0)
            .filter_map(|&(tag, value)| Feature::new(tag, value))
            .collect();
        let shaped = shape_buffer(&self.font, text, &features)?;
        if let Some(byte) = first_missing(&self.font, text, &shaped) {
            let c = text.get(byte..).and_then(|rest| rest.chars().next());
            return Err(MathError::MissingGlyph(c.unwrap_or_default()));
        }
        Ok(shaped)
    }

    /// Whether a sign anywhere in the formula has no heavier form.
    fn has_slim_sign(&self, nodes: &[Node]) -> Result<bool, MathError> {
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
    fn word(&self, text: &str, style: Style) -> Result<Block, MathError> {
        // The script forms of the font: wider and heavier than the letter merely shrunk.
        let form = self.form(text, style);
        let shaped = self.shape(text, form)?;
        // A form taken for a bold label's weight was spaced for smaller print: it is set in
        // the room of the glyph an ordinary label takes here, centred, as `fit` says.
        let ordinary = self.regular(style);
        let plain = (form > ordinary)
            .then(|| self.shape(text, ordinary))
            .transpose()?;
        let (em, upem) = (self.em(style), self.font.upem());
        let bad = TextError::BadFont(self.font.id());
        let mut block = Block::default();
        let mut pen = 0_i64;
        let glyphs = shaped.glyph_infos().iter().zip(shaped.glyph_positions());
        for (index, (info, position)) in glyphs.enumerate() {
            let glyph = u16::try_from(info.glyph_id).map_err(|_overflow| bad)?;
            let (_, bounds) = self.font.draw(glyph).ok_or(bad)?;
            let mut advance = i64::from(position.x_advance);
            let mut shift = i64::from(position.x_offset);
            let mut leans = glyph;
            let like = plain.as_ref().and_then(|p| {
                p.glyph_infos()
                    .get(index)
                    .zip(p.glyph_positions().get(index))
            });
            if let Some((info, position)) = like {
                let id = u16::try_from(info.glyph_id).map_err(|_overflow| bad)?;
                let (_, slim) = self.font.draw(id).ok_or(bad)?;
                leans = id;
                advance = i64::from(position.x_advance);
                if let (Some(slim), Some(heavy)) = (slim, bounds) {
                    (shift, advance) = fit(slim, advance, heavy, self.font.upem());
                }
            }
            // In font units until here, so that rounding does not build up along the word.
            let origin = pen.saturating_add(shift);
            let x = scaled(origin, em, upem);
            let y = scaled(i64::from(position.y_offset), em, upem);
            self.set_glyph(&mut block, glyph, x, y, style)?;
            pen = pen.saturating_add(advance);
            block.italic = self
                .italic_correction(leans)
                .map_or(0, |units| self.at(units, style));
        }
        block.width = scaled(pen, em, upem);
        block.characters = true;
        Ok(block)
    }

    fn node(&self, node: &Node, style: Style) -> Result<Block, MathError> {
        match node {
            Node::Symbol { c, .. } => self.word(c.encode_utf8(&mut [0; 4]), style),
            Node::Word { text, .. } => self.word(text, style),
            Node::Space(mu) => Ok(Block {
                width: self.mu(*mu, style),
                ..Block::default()
            }),
            Node::Group(nodes) => self.list(nodes, style),
            Node::Script { base, sub, sup } => {
                let (sub, sup) = (sub.as_deref(), sup.as_deref());
                let stacked = if let Node::Operator {
                    movable, limits, ..
                } = **base
                {
                    limits.unwrap_or(movable && style.display)
                } else {
                    false
                };
                let base = self.node(base, style)?;
                if stacked {
                    self.limits(&base, sub, sup, style)
                } else {
                    self.script(&base, sub, sup, style)
                }
            }
            Node::Frac { num, den, display } => {
                let style = Style {
                    display: display.unwrap_or(style.display),
                    ..style
                };
                self.fraction(num, den, style)
            }
            Node::Root { degree, body } => self.root(degree.as_deref(), body, style),
            Node::Operator { nucleus, .. } => {
                if let Node::Symbol { c, .. } = **nucleus {
                    self.large(c, style)
                } else {
                    self.node(nucleus, style)
                }
            }
            Node::Fenced { left, body, right } => self.fenced(*left, body, *right, style),
            Node::Accent { mark, body } => self.accent(*mark, body, style),
            Node::Overline(body) => self.overline(body, style),
            Node::Display => Ok(Block::default()),
        }
    }

    fn list(&self, nodes: &[Node], mut style: Style) -> Result<Block, MathError> {
        let mut all = Block::default();
        let mut before: Option<Class> = None;
        for (index, node) in nodes.iter().enumerate() {
            style.display |= *node == Node::Display;
            let Some(mut class) = class_of(node) else {
                all.append(&self.node(node, style)?);
                continue;
            };
            // A sign with nothing to work on is not a binary operator.
            if class == Class::Bin {
                let after = index
                    .checked_add(1)
                    .and_then(|next| nodes.get(next..))
                    .and_then(|rest| rest.iter().find_map(class_of));
                let left = matches!(
                    before,
                    None | Some(Class::Bin | Class::Op | Class::Rel | Class::Open | Class::Punct)
                );
                let right = matches!(after, None | Some(Class::Rel | Class::Close | Class::Punct));
                if left || right {
                    class = Class::Ord;
                }
            }
            if let Some(before) = before {
                let gap = self.mu(space(before, class, style.level), style);
                all.width = all.width.saturating_add(gap);
            }
            let block = self.node(node, style)?;
            all.append(&block);
            // A leaning letter takes its italic correction with it, as TeX sets it; a script
            // places itself by it instead, and a large sign keeps it for its subscript.
            if !block.large {
                all.width = all.width.saturating_add(block.italic);
            }
            before = Some(class);
        }
        all.characters = nodes.iter().all(|node| match node {
            Node::Symbol { .. } | Node::Word { .. } | Node::Space(_) | Node::Display => true,
            Node::Operator { nucleus, .. } => matches!(**nucleus, Node::Word { .. }),
            Node::Group(_)
            | Node::Script { .. }
            | Node::Frac { .. }
            | Node::Root { .. }
            | Node::Fenced { .. }
            | Node::Accent { .. }
            | Node::Overline(_) => false,
        });
        Ok(all)
    }

    fn script(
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
        let c = &self.constants;
        let value = |record: &skrifa::raw::tables::math::MathValueRecord| {
            self.at(record.value().to_i16(), style)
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

    fn fraction(&self, num: &[Node], den: &[Node], style: Style) -> Result<Block, MathError> {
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
        let c = &self.constants;
        let value = |record: &skrifa::raw::tables::math::MathValueRecord| {
            self.at(record.value().to_i16(), style)
        };
        let axis = value(c.axis_height());
        let thickness = self.thickness(style)?;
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
        let side = self.mu(2, style);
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
}

/// The class of an atom; `None` for a space, which the classes on either side look through.
fn class_of(node: &Node) -> Option<Class> {
    match node {
        Node::Symbol { class, .. } | Node::Word { class, .. } => Some(*class),
        Node::Space(_) => None,
        Node::Group(_) => Some(Class::Ord),
        Node::Script { base, .. } => class_of(base).or(Some(Class::Ord)),
        Node::Operator { nucleus, .. } => class_of(nucleus),
        Node::Root { .. } | Node::Accent { .. } | Node::Overline(_) => Some(Class::Ord),
        Node::Frac { .. } | Node::Fenced { .. } => Some(Class::Inner),
        Node::Display => None,
    }
}

/// The space between two atoms, in eighteenths of an em (The `TeXbook`, chapter 18). The
/// medium and thick spaces, and some thin ones, are left out in scripts.
fn space(left: Class, right: Class, level: u8) -> i32 {
    use Class::{Bin, Close, Inner, Op, Open, Ord, Punct, Rel};
    let always = match (left, right) {
        (Ord | Close | Inner, Op) | (Op, Ord | Op) => 3,
        _ => 0,
    };
    if always > 0 || level > 0 {
        return always;
    }
    match (left, right) {
        (Punct, _) | (Ord | Op | Close | Inner, Inner) | (Inner, Ord | Open | Punct) => 3,
        (Bin, Ord | Op | Open | Inner) | (Ord | Close | Inner, Bin) => 4,
        (Rel, Ord | Op | Open | Inner) | (Ord | Op | Close | Inner, Rel) => 5,
        _ => 0,
    }
}

pub(super) fn set(fonts: &Fonts, nodes: &[Node], style: &MathStyle) -> Result<Formula, MathError> {
    let MathStyle {
        font,
        size,
        smallest,
        bold,
    } = *style;
    if size <= 0 {
        return Err(TextError::TooLarge.into());
    }
    let located = fonts.located(FontInstance {
        font,
        weight: 400,
        optical_size: size,
    })?;
    let math = located
        .tables()
        .math()
        .map_err(|_none| MathError::NoMathTable)?;
    let constants = math
        .math_constants()
        .map_err(|_bad| MathError::NoMathTable)?;
    let mut setter = Setter {
        font: located,
        math,
        constants,
        size: i64::from(size),
        smallest: i64::from(smallest.min(size)),
        bold,
        plain_signs: false,
        script_form: 0,
    };
    setter.script_form = setter.heaviest_form();
    setter.plain_signs = bold && setter.has_slim_sign(nodes)?;
    let block = setter.list(
        nodes,
        Style {
            level: 0,
            cramped: false,
            display: false,
        },
    )?;

    let narrow = |v: i64| to_i32(i128::from(v));
    // y turns over here: what was above the baseline is negative.
    let rect = |bar: Bar| -> Result<Rect, MathError> {
        Rect::new(
            narrow(bar.left)?,
            narrow(bar.top.saturating_neg())?,
            narrow(bar.right)?,
            narrow(bar.bottom.saturating_neg())?,
        )
        .ok_or_else(|| TextError::TooLarge.into())
    };
    let glyphs = block
        .glyphs
        .iter()
        .map(|g| {
            Ok(Set {
                glyph: g.glyph,
                x: narrow(g.x)?,
                y: narrow(g.y.saturating_neg())?,
                size: narrow(g.size)?,
            })
        })
        .collect::<Result<_, TextError>>()?;
    Ok(Formula {
        glyphs,
        rules: block
            .rules
            .iter()
            .map(|bar| rect(*bar))
            .collect::<Result<_, _>>()?,
        advance: narrow(block.width)?,
        ascent: narrow(block.height())?,
        descent: narrow(block.depth())?,
        ink: match block.ink {
            Some(bar) => rect(bar)?,
            None => rect(Bar {
                left: 0,
                bottom: 0,
                right: 0,
                top: 0,
            })?,
        },
        words: Vec::new(),
    })
}
