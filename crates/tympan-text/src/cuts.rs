//! The fonts as cuts to shape with, and what one of them lacks.

mod fallback;
mod shape;

use std::cell::RefCell;
use std::collections::BTreeMap;

use tympan_model::kit::{FontData, FontId, TextStyle};
use tympan_model::text::{FontInstance, Lines, MissingChar, Run, TextError};

use crate::face::{Face, Located};
use crate::marks::Set;
use crate::markup;

/// The font files of one kit.
#[derive(Clone)]
pub(crate) struct Cuts {
    faces: BTreeMap<FontId, Option<Face>>,
    /// The lines each cut's letters share, once they have been asked for: they are measured by
    /// drawing three glyphs, which a label of very many lines would otherwise do for each.
    lines: RefCell<BTreeMap<FontInstance, Option<Lines>>>,
}

pub(crate) enum ShapeFail {
    Lacks(Vec<(usize, char)>),
    Error(TextError),
}

/// The characters found to be missing, each named once, where it is first.
#[derive(Default)]
struct Lacking {
    missing: Vec<MissingChar>,
}

impl Lacking {
    /// Notes what is at `cluster` of `text`: the character written there where `has` says that
    /// is missing too, and else `shaped`, the one the casing made of it.
    fn add(&mut self, text: &str, cluster: usize, shaped: char, has: impl Fn(char) -> bool) {
        let ch = text
            .get(cluster..)
            .and_then(|rest| rest.chars().next())
            .filter(|orig| !has(*orig))
            .unwrap_or(shaped);
        if !self.missing.iter().any(|existing| existing.ch == ch) {
            self.missing.push(MissingChar::new(cluster, ch));
        }
    }

    /// The error for what one shaping of `cased`, made from `text`, lacked.
    fn of(
        cased: &Set,
        text: &str,
        lacks: Vec<(usize, char)>,
        has: impl Fn(char) -> bool,
    ) -> TextError {
        let mut all = Self::default();
        for (byte, shaped) in lacks {
            all.add(text, cased.source(byte), shaped, &has);
        }
        TextError::MissingGlyph {
            missing: all.missing,
        }
    }

    fn is_empty(&self) -> bool {
        self.missing.is_empty()
    }

    fn check(&mut self) -> Result<(), TextError> {
        if self.is_empty() {
            return Ok(());
        }
        Err(TextError::MissingGlyph {
            missing: std::mem::take(&mut self.missing),
        })
    }
}

/// The cut a style asks for.
fn instance_of(style: &TextStyle) -> Result<FontInstance, TextError> {
    // An em of nothing, or a mirrored one, has no measurement that could be trusted.
    if style.size <= 0 {
        return Err(TextError::TooLarge);
    }
    Ok(FontInstance {
        font: style.font,
        weight: style.weight,
        optical_size: style.optical_size.unwrap_or(style.size),
    })
}

impl Cuts {
    /// Takes the font files; one that cannot be used is remembered.
    pub(crate) fn new(fonts: &[FontData]) -> Self {
        let faces = fonts
            .iter()
            .map(|data| (data.id, Face::new(&data.bytes)))
            .collect();
        Self {
            faces,
            lines: RefCell::default(),
        }
    }

    pub(crate) fn located(&self, instance: FontInstance) -> Result<Located<'_>, TextError> {
        let id = instance.font;
        self.faces
            .get(&id)
            .ok_or(TextError::UnknownFont(id))?
            .as_ref()
            .and_then(|face| face.at(instance))
            .ok_or(TextError::BadFont(id))
    }

    pub(crate) fn located_dark(&self, instance: FontInstance) -> Option<(Located<'_>, bool)> {
        let face = self.faces.get(&instance.font)?.as_ref()?;
        let dark = face.at_dark(instance)?;
        Some((dark, face.has_grad()))
    }

    pub(crate) fn clamp_weight(&self, id: FontId, weight: u16) -> u16 {
        self.faces
            .get(&id)
            .and_then(Option::as_ref)
            .map_or(weight, |face| face.clamp_weight(weight))
    }

    /// Shapes one line of words in the style's one cut; `before` is what it follows.
    pub(crate) fn run(
        &self,
        line: &str,
        style: &TextStyle,
        before: Option<char>,
    ) -> Result<Run, TextError> {
        let instance = instance_of(style)?;
        let located = self.located(instance)?;
        let charmap = located.font().charmap();
        let cased = Set::new(line, before, style.uppercase, |c| {
            charmap.map_unicode(c).is_some()
        });
        match self.shape(&located, instance, &cased.text, style) {
            Ok(run) => Ok(run),
            Err(ShapeFail::Error(err)) => Err(err),
            Err(ShapeFail::Lacks(lacks)) => {
                let has = |orig| charmap.map_unicode(orig).is_some();
                Err(Lacking::of(&cased, line, lacks, has))
            }
        }
    }

    /// The style a span of markup is set in, and whether its quotes are made typographic.
    pub(crate) fn span_style(
        &self,
        style: &TextStyle,
        span: &markup::Span,
    ) -> Result<(TextStyle, bool), TextError> {
        match span.style {
            markup::Style::Plain => Ok((style.clone(), true)),
            markup::Style::Bold => {
                let raised = self.clamp_weight(style.font, markup::bold_weight(style.weight));
                Ok((
                    TextStyle {
                        weight: raised,
                        ..style.clone()
                    },
                    true,
                ))
            }
            markup::Style::Italic => {
                let Some(italic_font) = style.italic else {
                    return Err(TextError::NoItalicFont { at: span.opener });
                };
                Ok((
                    TextStyle {
                        font: italic_font,
                        weight: self.clamp_weight(italic_font, style.weight),
                        ..style.clone()
                    },
                    true,
                ))
            }
            markup::Style::BoldItalic => {
                let Some(italic_font) = style.italic else {
                    return Err(TextError::NoItalicFont { at: span.opener });
                };
                let raised = self.clamp_weight(italic_font, markup::bold_weight(style.weight));
                Ok((
                    TextStyle {
                        font: italic_font,
                        weight: raised,
                        ..style.clone()
                    },
                    true,
                ))
            }
            markup::Style::Code => {
                let font = style.mono.unwrap_or(style.font);
                Ok((
                    TextStyle {
                        font,
                        size: markup::code_size(style.size),
                        weight: self.clamp_weight(font, style.weight),
                        optical_size: None,
                        tracking: 0,
                        uppercase: false,
                        ..style.clone()
                    },
                    false,
                ))
            }
        }
    }
}
