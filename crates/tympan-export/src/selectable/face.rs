//! One embedded font as it is gathered: which glyphs it has and what maps to them.

use std::collections::BTreeMap;

use tympan_model::text::{FontInstance, Outline};

use crate::woff2::{SubsetFont, SubsetGlyph};

/// Key identifying one static subsetted font face inside an SVG document.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct FaceKey {
    pub(super) instance: FontInstance,
    pub(super) upem: u16,
    pub(super) dark: bool,
    pub(super) fitted_size: Option<i32>,
    /// Conflict slot: `0` normally; increments only when the same Unicode scalar maps to a
    /// different glyph outline in the same cut (such as proportional vs tabular `tnum` digits).
    pub(super) slot: usize,
}

/// Key identifying one unique glyph outline inside a [`FaceBuilder`].
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct GlyphKey {
    pub(super) source_id: u16,
    /// Present only when vertical pixel-fitting is active (`--snap-width`).
    pub(super) fitted_y_x: Option<(i32, bool)>,
}

/// Accumulates the glyphs, `cmap`, and ligatures for one embedded WOFF2 font.
pub(super) struct FaceBuilder {
    pub(super) family_name: String,
    pub(super) upem: u16,
    pub(super) ascender: i16,
    pub(super) descender: i16,
    pub(super) glyphs: Vec<SubsetGlyph>,
    pub(super) by_source: BTreeMap<GlyphKey, u16>,
    pub(super) cmap: BTreeMap<char, u16>,
    pub(super) cmap_source: BTreeMap<char, Option<GlyphKey>>,
    pub(super) ligatures: BTreeMap<Vec<u16>, u16>,
    pub(super) ligature_source: BTreeMap<Vec<u16>, GlyphKey>,
}

impl FaceBuilder {
    pub(super) fn new(family_name: String, upem: u16, ascender: i16, descender: i16) -> Self {
        let notdef_advance = upem.checked_div(2).unwrap_or(500);
        Self {
            family_name,
            upem,
            ascender,
            descender,
            glyphs: vec![SubsetGlyph {
                outline: Outline::default(),
                advance: notdef_advance,
            }],
            by_source: BTreeMap::new(),
            cmap: BTreeMap::new(),
            cmap_source: BTreeMap::new(),
            ligatures: BTreeMap::new(),
            ligature_source: BTreeMap::new(),
        }
    }

    pub(super) fn update_metrics(&mut self, ascender: i16, descender: i16) {
        self.ascender = self.ascender.max(ascender);
        self.descender = self.descender.min(descender);
    }

    pub(super) fn can_map_char(&self, ch: char, key: GlyphKey) -> bool {
        match self.cmap_source.get(&ch) {
            None => true,
            Some(Some(existing)) => *existing == key,
            Some(None) => false,
        }
    }

    pub(super) fn ensure_glyph(&mut self, key: GlyphKey, outline: Outline, advance: u16) -> u16 {
        if let Some(&gid) = self.by_source.get(&key) {
            return gid;
        }
        let gid = u16::try_from(self.glyphs.len()).unwrap_or(u16::MAX);
        self.glyphs.push(SubsetGlyph { outline, advance });
        self.by_source.insert(key, gid);
        gid
    }

    pub(super) fn insert_char(&mut self, ch: char, key: GlyphKey, outline: Outline, advance: u16) {
        let gid = self.ensure_glyph(key, outline, advance);
        self.cmap.insert(ch, gid);
        self.cmap_source.insert(ch, Some(key));
    }

    pub(super) fn can_map_ligature(&self, chars: &[char], key: GlyphKey) -> bool {
        let mut comp_gids = Vec::with_capacity(chars.len());
        for &ch in chars {
            let Some(&gid) = self.cmap.get(&ch) else {
                // Component not mapped yet: a new empty component glyph cannot conflict.
                return true;
            };
            comp_gids.push(gid);
        }
        match self.ligature_source.get(&comp_gids) {
            None => true,
            Some(existing) => *existing == key,
        }
    }

    pub(super) fn insert_ligature(
        &mut self,
        chars: &[char],
        key: GlyphKey,
        outline: Outline,
        advance: u16,
    ) {
        let mut comp_gids = Vec::with_capacity(chars.len());
        for &ch in chars {
            let gid = match self.cmap.get(&ch) {
                Some(&existing) => existing,
                None => {
                    let placeholder = u16::try_from(self.glyphs.len()).unwrap_or(u16::MAX);
                    self.glyphs.push(SubsetGlyph {
                        outline: Outline::default(),
                        advance: 0,
                    });
                    self.cmap.insert(ch, placeholder);
                    self.cmap_source.insert(ch, None);
                    placeholder
                }
            };
            comp_gids.push(gid);
        }
        let lig_gid = self.ensure_glyph(key, outline, advance);
        self.ligatures.insert(comp_gids.clone(), lig_gid);
        self.ligature_source.insert(comp_gids, key);
    }

    pub(super) fn to_subset_font(&self) -> SubsetFont {
        SubsetFont {
            family_name: self.family_name.clone(),
            upem: self.upem,
            ascender: self.ascender,
            descender: self.descender,
            glyphs: self.glyphs.clone(),
            cmap: self.cmap.clone(),
            ligatures: self.ligatures.clone(),
        }
    }
}
