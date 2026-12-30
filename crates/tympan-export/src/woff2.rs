//! Pure-Rust deterministic static TrueType + WOFF2 subset font encoder and Base64 encoder.
//!
//! Builds a minimal spec-compliant TrueType SFNT (`cmap`, `glyf`, `head`, `hhea`, `hmtx`,
//! `loca`, `maxp`, `name`, `OS/2`, `post`, and optional `GSUB` for ligatures) from measured
//! integer glyph outlines, compresses the concatenated tables with [`crate::brotli`], and
//! wraps them in a WOFF2 (`wOF2`) container for inline `data:font/woff2;base64,...` embedding.

mod container;
mod glyf;
mod gsub;
mod tables;

use std::collections::BTreeMap;

use tympan_model::text::Outline;

use container::{compute_sfnt_checksum, pack_woff2};
use glyf::{build_glyf, build_loca};
use gsub::build_gsub;
use tables::{
    build_cmap, build_head, build_hhea, build_hmtx, build_maxp, build_name, build_os2, build_post,
};

/// One glyph in a subset font.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct SubsetGlyph {
    /// Its integer outline in font units (y upwards); empty for `.notdef` or whitespace.
    pub(crate) outline: Outline,
    /// Its horizontal advance width in font units (for selection highlight boxes).
    pub(crate) advance: u16,
}

/// Everything needed to build one minimal WOFF2 font file.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct SubsetFont {
    /// Deterministic ASCII family name (used in `name` table).
    pub(crate) family_name: String,
    /// Font units per em (`16..=16384`).
    pub(crate) upem: u16,
    /// Typographic ascender in font units (positive).
    pub(crate) ascender: i16,
    /// Typographic descender in font units (negative or zero).
    pub(crate) descender: i16,
    /// Glyphs indexed by subset GID; index `0` is `.notdef`.
    pub(crate) glyphs: Vec<SubsetGlyph>,
    /// Unicode codepoint -> subset GID (`1..glyphs.len()`).
    pub(crate) cmap: BTreeMap<char, u16>,
    /// Ligature substitutions: sequence of component subset GIDs (len >= 2) -> ligature GID.
    pub(crate) ligatures: BTreeMap<Vec<u16>, u16>,
}

/// Encodes `font` as a deterministic WOFF2 byte stream (`wOF2`).
#[must_use]
pub(crate) fn encode(font: &SubsetFont) -> Vec<u8> {
    let upem = font.upem.clamp(16, 16_384);
    let num_glyphs = u16::try_from(font.glyphs.len().max(1)).unwrap_or(u16::MAX);

    let glyf_built = build_glyf(&font.glyphs);
    let long_loca = glyf_built.data.len() > 131_070;
    let loca = build_loca(&glyf_built.offsets, long_loca);
    let hmtx_built = build_hmtx(&font.glyphs, &glyf_built.bboxes);
    let cmap = build_cmap(&font.cmap);
    let maxp = build_maxp(num_glyphs, glyf_built.max_points, glyf_built.max_contours);
    let hhea = build_hhea(font.ascender, font.descender, num_glyphs, &hmtx_built);
    let os2 = build_os2(font, upem, &hmtx_built, &glyf_built.global_bbox);
    let name = build_name(&font.family_name);
    let post = build_post(upem);
    let mut head = build_head(upem, &glyf_built.global_bbox, long_loca);
    let gsub = (!font.ligatures.is_empty()).then(|| build_gsub(&font.ligatures));

    // Assemble tables in ascending ASCII tag order.
    let mut tables: Vec<([u8; 4], Vec<u8>)> = Vec::with_capacity(11);
    if let Some(gsub_bytes) = gsub {
        tables.push((*b"GSUB", gsub_bytes));
    }
    tables.push((*b"OS/2", os2));
    tables.push((*b"cmap", cmap));
    tables.push((*b"glyf", glyf_built.data));
    tables.push((*b"head", Vec::new()));
    tables.push((*b"hhea", hhea));
    tables.push((*b"hmtx", hmtx_built.data));
    tables.push((*b"loca", loca));
    tables.push((*b"maxp", maxp));
    tables.push((*b"name", name));
    tables.push((*b"post", post));

    // Compute exact SFNT checksumAdjustment and write it into `head[8..12]`.
    if let Some(slot) = tables.iter_mut().find(|(tag, _)| tag == b"head") {
        slot.1 = head.clone();
    }
    let sfnt_checksum = compute_sfnt_checksum(&tables);
    let adjustment = 0xb1b0_afba_u32.wrapping_sub(sfnt_checksum);
    if let Some(dst) = head.get_mut(8..12) {
        dst.copy_from_slice(&adjustment.to_be_bytes());
    }
    if let Some(slot) = tables.iter_mut().find(|(tag, _)| tag == b"head") {
        slot.1 = head;
    }

    pack_woff2(&tables)
}

/// Standard RFC 4648 Base64 encoder, deterministic and dependency-free.
#[must_use]
pub(crate) fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let cap = bytes.len().div_ceil(3).saturating_mul(4);
    let mut out = String::with_capacity(cap);
    let (chunks, rem) = bytes.as_chunks::<3>();
    for &[a, b, c] in chunks {
        let n = (u32::from(a) << 16) | (u32::from(b) << 8) | u32::from(c);
        for shift in [18_u32, 12, 6, 0] {
            let idx = usize::try_from((n >> shift) & 0x3f).unwrap_or(0);
            if let Some(&ch) = TABLE.get(idx) {
                out.push(char::from(ch));
            }
        }
    }
    match rem {
        [a] => {
            let n = u32::from(*a) << 16;
            for shift in [18_u32, 12] {
                let idx = usize::try_from((n >> shift) & 0x3f).unwrap_or(0);
                if let Some(&ch) = TABLE.get(idx) {
                    out.push(char::from(ch));
                }
            }
            out.push_str("==");
        }
        [a, b] => {
            let n = (u32::from(*a) << 16) | (u32::from(*b) << 8);
            for shift in [18_u32, 12, 6] {
                let idx = usize::try_from((n >> shift) & 0x3f).unwrap_or(0);
                if let Some(&ch) = TABLE.get(idx) {
                    out.push(char::from(ch));
                }
            }
            out.push('=');
        }
        _ => {}
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use tympan_model::geom::{PathCommand, Point};

    fn sample_font() -> SubsetFont {
        let rect_outline = Outline {
            commands: vec![
                PathCommand::MoveTo(Point { x: 50, y: 0 }),
                PathCommand::LineTo(Point { x: 50, y: 700 }),
                PathCommand::LineTo(Point { x: 450, y: 700 }),
                PathCommand::LineTo(Point { x: 450, y: 0 }),
                PathCommand::Close,
            ],
        };
        let mut cmap = BTreeMap::new();
        cmap.insert(' ', 1);
        cmap.insert('A', 2);
        SubsetFont {
            family_name: "t1-f0".to_owned(),
            upem: 1000,
            ascender: 800,
            descender: -200,
            glyphs: vec![
                SubsetGlyph {
                    outline: Outline::default(),
                    advance: 500,
                },
                SubsetGlyph {
                    outline: Outline::default(),
                    advance: 280,
                },
                SubsetGlyph {
                    outline: rect_outline,
                    advance: 600,
                },
            ],
            cmap,
            ligatures: BTreeMap::new(),
        }
    }

    #[test]
    fn woff2_header_and_determinism() {
        let font = sample_font();
        let a = encode(&font);
        let b = encode(&font);
        assert_eq!(a, b);
        assert!(a.starts_with(b"wOF2"));
        assert_eq!(a.len() % 4, 0);
        let flavor = u32::from_be_bytes(a[4..8].try_into().unwrap());
        assert_eq!(flavor, 0x0001_0000);
        let declared_len = u32::from_be_bytes(a[8..12].try_into().unwrap());
        assert_eq!(usize::try_from(declared_len).unwrap(), a.len());
        let num_tables = u16::from_be_bytes(a[12..14].try_into().unwrap());
        assert_eq!(num_tables, 10);
    }

    #[test]
    fn base64_matches_rfc_4648_vectors() {
        for (input, expected) in [
            (b"".as_slice(), ""),
            (b"f", "Zg=="),
            (b"fo", "Zm8="),
            (b"foo", "Zm9v"),
            (b"foob", "Zm9vYg=="),
            (b"fooba", "Zm9vYmE="),
            (b"foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64(input), expected);
        }
    }

    #[test]
    fn non_bmp_cmap_and_ligatures_encode_cleanly() {
        let mut font = sample_font();
        font.cmap.insert('\u{1d465}', 2);
        font.ligatures.insert(vec![2, 2], 2);
        let bytes = encode(&font);
        assert!(bytes.starts_with(b"wOF2"));
        let num_tables = u16::from_be_bytes(bytes[12..14].try_into().unwrap());
        assert_eq!(num_tables, 11);
    }
}
