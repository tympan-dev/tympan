//! A tree of math set as TeX sets it in text style, with the constants of the font's `MATH`
//! table (Appendix G of The `TeXbook`, as OpenType restates it).
//!
//! Lengths are sub-units, y upwards until [`set`] turns them over.

use skrifa::raw::TableProvider;
use tympan_model::geom::Rect;
use tympan_model::text::{FontInstance, TextError};

use super::parse::{Class, Node};
use super::{Formula, MathError, MathStyle, Set};
mod block;
mod constructs;
mod letters;
mod metrics;
mod stacks;
mod stretch;

use self::block::{Bar, Block};
use self::letters::Letters;
use self::metrics::Metrics;
use crate::Fonts;
use crate::units::to_i32;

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

/// Sets the nodes of one formula.
struct Setter<'m, 'a> {
    metrics: &'m Metrics<'a>,
    letters: Letters<'m, 'a>,
}

impl Setter<'_, '_> {
    fn node(&self, node: &Node, style: Style) -> Result<Block, MathError> {
        match node {
            Node::Symbol { c, .. } => self.letters.word(c.encode_utf8(&mut [0; 4]), style),
            Node::Word { text, .. } => self.letters.word(text, style),
            Node::Space(mu) => Ok(Block {
                width: self.metrics.mu(*mu, style),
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
                let gap = self.metrics.mu(space(before, class, style.level), style);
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
    let located = fonts.cuts.located(FontInstance {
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
    let metrics = Metrics {
        font: located,
        math,
        constants,
        size: i64::from(size),
        smallest: i64::from(smallest.min(size)),
    };
    let mut letters = Letters {
        metrics: &metrics,
        bold,
        plain_signs: false,
        script_form: 0,
    };
    letters.script_form = letters.heaviest_form();
    letters.plain_signs = bold && letters.has_slim_sign(nodes)?;
    let setter = Setter {
        metrics: &metrics,
        letters,
    };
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
