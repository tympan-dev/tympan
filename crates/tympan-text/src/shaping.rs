//! One call of the shaper, and the characters it found no glyph for.

use std::collections::BTreeSet;
use std::ops::Bound;

use harfrust::{Buffer, BufferFlags, ShapeOptions, ShaperFont, Tag};
use tympan_model::kit::Feature;
use tympan_model::text::TextError;

use crate::face::Located;

pub(crate) fn shape_buffer(
    located: &Located<'_>,
    text: &str,
    features: &[Feature],
) -> Result<Buffer, TextError> {
    let features: Vec<harfrust::Feature> = features
        .iter()
        .map(|f| harfrust::Feature::new(Tag::new(&f.tag()), f.value(), ..))
        .collect();
    let mut buffer = Buffer::new();
    buffer.push_str(text);
    buffer.set_flags(BufferFlags::BEGINNING_OF_TEXT | BufferFlags::END_OF_TEXT);
    // Script and direction come from the text alone; no language is taken from anywhere.
    buffer.guess_segment_properties();
    harfrust::shape(
        &ShaperFont::new(located.font()),
        &mut buffer,
        ShapeOptions::new().features(&features),
    )
    .map_err(|_unshaped| TextError::BadFont(located.id()))?;
    if buffer.allocation_successful() {
        Ok(buffer)
    } else {
        Err(TextError::TooLarge)
    }
}

/// Every `(byte, char)` in `text` that the font has no glyph for, in logical byte order.
pub(crate) fn all_missing(
    located: &Located<'_>,
    text: &str,
    shaped: &Buffer,
) -> Vec<(usize, char)> {
    let infos = shaped.glyph_infos();
    if infos.iter().all(|info| info.glyph_id != 0) {
        return Vec::new();
    }
    let mut clusters = BTreeSet::new();
    let mut missing = BTreeSet::new();
    for info in infos {
        if let Ok(cluster) = usize::try_from(info.cluster) {
            clusters.insert(cluster);
            if info.glyph_id == 0 {
                missing.insert(cluster);
            }
        }
    }
    let charmap = located.font().charmap();
    let mut out = Vec::new();
    for start in missing {
        // A cluster may hold several characters, such as a letter and its accents: name each one
        // the font lacks.
        let end = clusters
            .range((Bound::Excluded(start), Bound::Unbounded))
            .next()
            .copied()
            .unwrap_or(text.len());
        let Some(slice) = text.get(start..end) else {
            continue;
        };
        let before = out.len();
        for (rel, ch) in slice.char_indices() {
            if charmap.map_unicode(ch).is_none() {
                out.push((start.saturating_add(rel), ch));
            }
        }
        if out.len() == before
            && let Some(first) = slice.chars().next()
        {
            out.push((start, first));
        }
    }
    out
}
