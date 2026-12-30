//! One plain span, split over the style's fonts where the first lacks a character.

use tympan_model::kit::TextStyle;
use tympan_model::text::{FontInstance, Run, TextError};

use super::{Cuts, Lacking, ShapeFail, instance_of};
use crate::face::Located;
use crate::marks::Set;

/// The primary font and its fallbacks in deterministic order: `[primary, ...fallbacks]`.
struct Chain<'a> {
    cuts: Vec<(FontInstance, Located<'a>)>,
}

impl Chain<'_> {
    /// The first font that has `ch`.
    fn holding(&self, ch: char) -> Option<usize> {
        self.cuts
            .iter()
            .position(|(_, loc)| loc.font().charmap().map_unicode(ch).is_some())
    }

    /// `text` as stretches of bytes `(font, start, end)`, each in the first font that has its
    /// characters.
    fn segments(&self, cased: &Set, text: &str) -> Result<Vec<(usize, usize, usize)>, TextError> {
        let mut segments: Vec<(usize, usize, usize)> = Vec::new();
        let mut missing = Lacking::default();
        for (byte, ch) in cased.text.char_indices() {
            let end = byte.saturating_add(ch.len_utf8());
            let Some(idx) = self.holding(ch) else {
                let cluster = cased.source(byte);
                missing.add(text, cluster, ch, |orig| self.holding(orig).is_some());
                continue;
            };
            match segments.last_mut() {
                Some((last_idx, _, last_end)) if *last_idx == idx && *last_end == byte => {
                    *last_end = end;
                }
                _ => segments.push((idx, byte, end)),
            }
        }
        missing.check()?;
        Ok(segments)
    }
}

impl Cuts {
    /// Shapes one plain (already styled, non-markup) span, splitting contiguous sub-runs across
    /// `[style.font, ...style.fallbacks]` when the primary font lacks a character.
    pub(crate) fn span(
        &self,
        text: &str,
        style: &TextStyle,
        before: Option<char>,
        smart_marks: bool,
    ) -> Result<Vec<Run>, TextError> {
        let primary_instance = instance_of(style)?;
        let primary = self.located(primary_instance)?;
        let primary_charmap = primary.font().charmap();
        let cased = if smart_marks {
            Set::new(text, before, style.uppercase, |c| {
                primary_charmap.map_unicode(c).is_some()
            })
        } else {
            Set::plain(text)
        };

        // Fast path: no fallbacks, or the primary font covers every character.
        let primary_covers = style.fallbacks.is_empty()
            || cased
                .text
                .chars()
                .all(|ch| primary_charmap.map_unicode(ch).is_some());
        if primary_covers {
            match self.shape(&primary, primary_instance, &cased.text, style) {
                Ok(run) => return Ok(vec![run]),
                Err(ShapeFail::Error(err)) => return Err(err),
                Err(ShapeFail::Lacks(lacks)) if style.fallbacks.is_empty() => {
                    let has = |orig| primary_charmap.map_unicode(orig).is_some();
                    return Err(Lacking::of(&cased, text, lacks, has));
                }
                Err(ShapeFail::Lacks(_)) => {}
            }
        }

        let chain = self.chain((primary_instance, primary), style)?;
        let segments = chain.segments(&cased, text)?;
        self.segmented(&chain, &cased, text, segments, style)
    }

    fn chain<'a>(
        &'a self,
        primary: (FontInstance, Located<'a>),
        style: &TextStyle,
    ) -> Result<Chain<'a>, TextError> {
        let mut cuts = Vec::with_capacity(style.fallbacks.len().saturating_add(1));
        cuts.push(primary);
        for &fb_id in &style.fallbacks {
            let fb_inst = FontInstance {
                font: fb_id,
                weight: self.clamp_weight(fb_id, style.weight),
                optical_size: style.optical_size.unwrap_or(style.size),
            };
            let fb_loc = self.located(fb_inst)?;
            cuts.push((fb_inst, fb_loc));
        }
        Ok(Chain { cuts })
    }

    /// The run of each stretch in its font.
    fn segmented(
        &self,
        chain: &Chain<'_>,
        cased: &Set,
        text: &str,
        segments: Vec<(usize, usize, usize)>,
        style: &TextStyle,
    ) -> Result<Vec<Run>, TextError> {
        if segments.is_empty() {
            let Some((inst, loc)) = chain.cuts.first() else {
                return Err(TextError::UnknownFont(style.font));
            };
            return match self.shape(loc, *inst, "", style) {
                Ok(run) => Ok(vec![run]),
                Err(ShapeFail::Error(err)) => Err(err),
                Err(ShapeFail::Lacks(_)) => Ok(Vec::new()),
            };
        }

        let mut runs = Vec::with_capacity(segments.len());
        let mut missing = Lacking::default();
        for (idx, start, end) in segments {
            let Some((inst, loc)) = chain.cuts.get(idx) else {
                return Err(TextError::UnknownFont(style.font));
            };
            let slice = cased.text.get(start..end).unwrap_or_default();
            match self.shape(loc, *inst, slice, style) {
                Ok(run) => {
                    if missing.is_empty() {
                        runs.push(run);
                    }
                }
                Err(ShapeFail::Error(err)) => return Err(err),
                Err(ShapeFail::Lacks(lacks)) => {
                    for (rel_byte, cased_ch) in lacks {
                        let cluster = cased.source(start.saturating_add(rel_byte));
                        missing.add(text, cluster, cased_ch, |orig| {
                            chain.holding(orig).is_some()
                        });
                    }
                }
            }
        }
        missing.check()?;
        Ok(runs)
    }
}
