//! The tables of measures and names: everything but the outlines and the ligatures.

use std::collections::BTreeMap;

use super::SubsetFont;
use super::SubsetGlyph;
use super::glyf::{BBox, clamp_i16};

pub(super) struct HmtxBuilt {
    pub(super) data: Vec<u8>,
    pub(super) advance_width_max: u16,
    pub(super) min_lsb: i16,
    pub(super) min_rsb: i16,
    pub(super) x_max_extent: i16,
    pub(super) avg_char_width: i16,
}

pub(super) fn build_hmtx(glyphs: &[SubsetGlyph], bboxes: &[Option<BBox>]) -> HmtxBuilt {
    let mut data = Vec::with_capacity(glyphs.len().saturating_mul(4));
    let mut advance_width_max = 0_u16;
    let mut min_lsb: Option<i16> = None;
    let mut min_rsb: Option<i16> = None;
    let mut x_max_extent: Option<i16> = None;
    let mut sum_adv = 0_u64;
    let mut non_zero_adv = 0_u64;

    for (glyph, bbox) in glyphs.iter().zip(bboxes) {
        let lsb = bbox.map_or(0, |b| b.x_min);
        let adv = glyph.advance;
        data.extend_from_slice(&adv.to_be_bytes());
        data.extend_from_slice(&lsb.to_be_bytes());
        advance_width_max = advance_width_max.max(adv);
        if adv > 0 {
            sum_adv = sum_adv.saturating_add(u64::from(adv));
            non_zero_adv = non_zero_adv.saturating_add(1);
        }
        if let Some(b) = bbox {
            let width = i32::from(b.x_max).saturating_sub(i32::from(b.x_min));
            let rsb =
                clamp_i16(i32::from(adv).saturating_sub(i32::from(lsb).saturating_add(width)));
            let extent = clamp_i16(i32::from(lsb).saturating_add(width));
            min_lsb = Some(min_lsb.map_or(lsb, |m| m.min(lsb)));
            min_rsb = Some(min_rsb.map_or(rsb, |m| m.min(rsb)));
            x_max_extent = Some(x_max_extent.map_or(extent, |m| m.max(extent)));
        }
    }

    let avg = sum_adv
        .checked_div(non_zero_adv)
        .and_then(|v| i32::try_from(v).ok())
        .map_or(500, clamp_i16);

    HmtxBuilt {
        data,
        advance_width_max,
        min_lsb: min_lsb.unwrap_or(0),
        min_rsb: min_rsb.unwrap_or(0),
        x_max_extent: x_max_extent.unwrap_or(0),
        avg_char_width: avg,
    }
}

fn build_cmap_format4(cmap: &BTreeMap<char, u16>) -> Vec<u8> {
    // Group contiguous BMP runs with constant `(gid - cp) mod 65536`.
    let mut segments: Vec<(u16, u16, i16)> = Vec::new();
    for (&ch, &gid) in cmap {
        let Ok(cp) = u16::try_from(u32::from(ch)) else {
            continue;
        };
        if cp == 0xffff {
            continue;
        }
        let delta_u16 = gid.wrapping_sub(cp);
        let delta = i16::from_be_bytes(delta_u16.to_be_bytes());
        if let Some(last) = segments.last_mut()
            && last.1.saturating_add(1) == cp
            && last.2 == delta
        {
            last.1 = cp;
        } else {
            segments.push((cp, cp, delta));
        }
    }
    // Required sentinel segment.
    segments.push((0xffff, 0xffff, 1));

    let seg_count = u16::try_from(segments.len()).unwrap_or(1);
    let seg_count_x2 = seg_count.saturating_mul(2);
    let entry_selector = u16::try_from(
        15_u32.saturating_sub(u32::from(seg_count).leading_zeros().saturating_sub(16)),
    )
    .unwrap_or(0);
    let search_range = 2_u16.saturating_mul(1_u16.wrapping_shl(u32::from(entry_selector)));
    let range_shift = seg_count_x2.saturating_sub(search_range);
    let length = 16_u16.saturating_add(seg_count.saturating_mul(8));

    let mut out = Vec::with_capacity(usize::from(length));
    out.extend_from_slice(&4_u16.to_be_bytes()); // format
    out.extend_from_slice(&length.to_be_bytes());
    out.extend_from_slice(&0_u16.to_be_bytes()); // language
    out.extend_from_slice(&seg_count_x2.to_be_bytes());
    out.extend_from_slice(&search_range.to_be_bytes());
    out.extend_from_slice(&entry_selector.to_be_bytes());
    out.extend_from_slice(&range_shift.to_be_bytes());
    for &(_, end, _) in &segments {
        out.extend_from_slice(&end.to_be_bytes());
    }
    out.extend_from_slice(&0_u16.to_be_bytes()); // reservedPad
    for &(start, _, _) in &segments {
        out.extend_from_slice(&start.to_be_bytes());
    }
    for &(_, _, delta) in &segments {
        out.extend_from_slice(&delta.to_be_bytes());
    }
    for _ in &segments {
        out.extend_from_slice(&0_u16.to_be_bytes()); // idRangeOffset = 0
    }
    out
}

fn build_cmap_format12(cmap: &BTreeMap<char, u16>) -> Vec<u8> {
    let mut groups: Vec<(u32, u32, u32)> = Vec::new();
    for (&ch, &gid) in cmap {
        let cp = u32::from(ch);
        let gid = u32::from(gid);
        if let Some(last) = groups.last_mut()
            && last.1.saturating_add(1) == cp
            && last.2.saturating_add(cp.saturating_sub(last.0)) == gid
        {
            last.1 = cp;
        } else {
            groups.push((cp, cp, gid));
        }
    }
    let num_groups = u32::try_from(groups.len()).unwrap_or(0);
    let length = 16_u32.saturating_add(num_groups.saturating_mul(12));
    let mut out = Vec::with_capacity(usize::try_from(length).unwrap_or(16));
    out.extend_from_slice(&12_u16.to_be_bytes()); // format
    out.extend_from_slice(&0_u16.to_be_bytes()); // reserved
    out.extend_from_slice(&length.to_be_bytes());
    out.extend_from_slice(&0_u32.to_be_bytes()); // language
    out.extend_from_slice(&num_groups.to_be_bytes());
    for (start, end, start_gid) in groups {
        out.extend_from_slice(&start.to_be_bytes());
        out.extend_from_slice(&end.to_be_bytes());
        out.extend_from_slice(&start_gid.to_be_bytes());
    }
    out
}

pub(super) fn build_cmap(cmap: &BTreeMap<char, u16>) -> Vec<u8> {
    let has_non_bmp = cmap.keys().any(|&ch| u32::from(ch) > 0xffff);
    let format4 = build_cmap_format4(cmap);
    if !has_non_bmp {
        let f4_offset = 4_u32.saturating_add(2 * 8);
        let mut out = Vec::with_capacity(format4.len().saturating_add(20));
        out.extend_from_slice(&0_u16.to_be_bytes()); // version
        out.extend_from_slice(&2_u16.to_be_bytes()); // numTables
        // (0, 3) Unicode BMP
        out.extend_from_slice(&0_u16.to_be_bytes());
        out.extend_from_slice(&3_u16.to_be_bytes());
        out.extend_from_slice(&f4_offset.to_be_bytes());
        // (3, 1) Windows Unicode BMP
        out.extend_from_slice(&3_u16.to_be_bytes());
        out.extend_from_slice(&1_u16.to_be_bytes());
        out.extend_from_slice(&f4_offset.to_be_bytes());
        out.extend_from_slice(&format4);
        out
    } else {
        let format12 = build_cmap_format12(cmap);
        let f4_offset = 4_u32.saturating_add(3 * 8);
        let f12_offset = f4_offset.saturating_add(u32::try_from(format4.len()).unwrap_or(0));
        let mut out = Vec::with_capacity(
            format4
                .len()
                .saturating_add(format12.len())
                .saturating_add(28),
        );
        out.extend_from_slice(&0_u16.to_be_bytes()); // version
        out.extend_from_slice(&3_u16.to_be_bytes()); // numTables
        // (0, 4) Unicode full
        out.extend_from_slice(&0_u16.to_be_bytes());
        out.extend_from_slice(&4_u16.to_be_bytes());
        out.extend_from_slice(&f12_offset.to_be_bytes());
        // (3, 1) Windows Unicode BMP
        out.extend_from_slice(&3_u16.to_be_bytes());
        out.extend_from_slice(&1_u16.to_be_bytes());
        out.extend_from_slice(&f4_offset.to_be_bytes());
        // (3, 10) Windows Unicode full
        out.extend_from_slice(&3_u16.to_be_bytes());
        out.extend_from_slice(&10_u16.to_be_bytes());
        out.extend_from_slice(&f12_offset.to_be_bytes());
        out.extend_from_slice(&format4);
        out.extend_from_slice(&format12);
        out
    }
}

pub(super) fn build_head(upem: u16, bbox: &BBox, long_loca: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(54);
    out.extend_from_slice(&1_u16.to_be_bytes()); // majorVersion
    out.extend_from_slice(&0_u16.to_be_bytes()); // minorVersion
    out.extend_from_slice(&0x0001_0000_u32.to_be_bytes()); // fontRevision
    out.extend_from_slice(&0_u32.to_be_bytes()); // checksumAdjustment (filled later)
    out.extend_from_slice(&0x5f0f_3cf5_u32.to_be_bytes()); // magicNumber
    out.extend_from_slice(&0x000b_u16.to_be_bytes()); // flags
    out.extend_from_slice(&upem.to_be_bytes());
    out.extend_from_slice(&0_i64.to_be_bytes()); // created (deterministic epoch)
    out.extend_from_slice(&0_i64.to_be_bytes()); // modified
    out.extend_from_slice(&bbox.x_min.to_be_bytes());
    out.extend_from_slice(&bbox.y_min.to_be_bytes());
    out.extend_from_slice(&bbox.x_max.to_be_bytes());
    out.extend_from_slice(&bbox.y_max.to_be_bytes());
    out.extend_from_slice(&0_u16.to_be_bytes()); // macStyle
    out.extend_from_slice(&8_u16.to_be_bytes()); // lowestRecPPEM
    out.extend_from_slice(&2_i16.to_be_bytes()); // fontDirectionHint
    out.extend_from_slice(&i16::from(long_loca).to_be_bytes()); // indexToLocFormat
    out.extend_from_slice(&0_i16.to_be_bytes()); // glyphDataFormat
    out
}

pub(super) fn build_hhea(
    ascender: i16,
    descender: i16,
    num_glyphs: u16,
    hmtx: &HmtxBuilt,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(36);
    out.extend_from_slice(&1_u16.to_be_bytes()); // majorVersion
    out.extend_from_slice(&0_u16.to_be_bytes()); // minorVersion
    out.extend_from_slice(&ascender.to_be_bytes());
    out.extend_from_slice(&descender.to_be_bytes());
    out.extend_from_slice(&0_i16.to_be_bytes()); // lineGap
    out.extend_from_slice(&hmtx.advance_width_max.to_be_bytes());
    out.extend_from_slice(&hmtx.min_lsb.to_be_bytes());
    out.extend_from_slice(&hmtx.min_rsb.to_be_bytes());
    out.extend_from_slice(&hmtx.x_max_extent.to_be_bytes());
    out.extend_from_slice(&1_i16.to_be_bytes()); // caretSlopeRise
    out.extend_from_slice(&0_i16.to_be_bytes()); // caretSlopeRun
    out.extend_from_slice(&0_i16.to_be_bytes()); // caretOffset
    for _ in 0..4 {
        out.extend_from_slice(&0_i16.to_be_bytes()); // reserved
    }
    out.extend_from_slice(&0_i16.to_be_bytes()); // metricDataFormat
    out.extend_from_slice(&num_glyphs.to_be_bytes()); // numberOfHMetrics
    out
}

pub(super) fn build_maxp(num_glyphs: u16, max_points: u16, max_contours: u16) -> Vec<u8> {
    let mut out = Vec::with_capacity(32);
    out.extend_from_slice(&0x0001_0000_u32.to_be_bytes()); // version 1.0
    out.extend_from_slice(&num_glyphs.to_be_bytes());
    out.extend_from_slice(&max_points.to_be_bytes());
    out.extend_from_slice(&max_contours.to_be_bytes());
    out.extend_from_slice(&0_u16.to_be_bytes()); // maxCompositePoints
    out.extend_from_slice(&0_u16.to_be_bytes()); // maxCompositeContours
    out.extend_from_slice(&2_u16.to_be_bytes()); // maxZones
    for _ in 0..8 {
        out.extend_from_slice(&0_u16.to_be_bytes());
    }
    out
}

pub(super) fn build_os2(font: &SubsetFont, upem: u16, hmtx: &HmtxBuilt, bbox: &BBox) -> Vec<u8> {
    let upem_i32 = i32::from(upem);
    let pct = |n: i32, d: i32| clamp_i16(upem_i32.saturating_mul(n).checked_div(d).unwrap_or(0));
    let first_char = font.cmap.keys().next().map_or(0x0020_u16, |&ch| {
        u16::try_from(u32::from(ch)).unwrap_or(0xffff)
    });
    let last_char = font.cmap.keys().next_back().map_or(0x0020_u16, |&ch| {
        u16::try_from(u32::from(ch)).unwrap_or(0xffff)
    });
    let win_ascent =
        u16::try_from(i32::from(font.ascender).max(i32::from(bbox.y_max)).max(0)).unwrap_or(0);
    let win_descent = u16::try_from(
        i32::from(font.descender)
            .min(i32::from(bbox.y_min))
            .min(0)
            .saturating_neg(),
    )
    .unwrap_or(0);
    let max_context = font
        .ligatures
        .keys()
        .map(Vec::len)
        .max()
        .and_then(|n| u16::try_from(n).ok())
        .unwrap_or(0);

    let mut out = Vec::with_capacity(96);
    out.extend_from_slice(&4_u16.to_be_bytes()); // version 4
    out.extend_from_slice(&hmtx.avg_char_width.to_be_bytes());
    // Outlines are already instantiated at their exact weight, so mark Regular (400) to avoid
    // synthetic bolding by viewers.
    out.extend_from_slice(&400_u16.to_be_bytes()); // usWeightClass
    out.extend_from_slice(&5_u16.to_be_bytes()); // usWidthClass
    out.extend_from_slice(&0_u16.to_be_bytes()); // fsType
    out.extend_from_slice(&pct(65, 100).to_be_bytes()); // ySubscriptXSize
    out.extend_from_slice(&pct(60, 100).to_be_bytes()); // ySubscriptYSize
    out.extend_from_slice(&0_i16.to_be_bytes()); // ySubscriptXOffset
    out.extend_from_slice(&pct(75, 1000).to_be_bytes()); // ySubscriptYOffset
    out.extend_from_slice(&pct(65, 100).to_be_bytes()); // ySuperscriptXSize
    out.extend_from_slice(&pct(60, 100).to_be_bytes()); // ySuperscriptYSize
    out.extend_from_slice(&0_i16.to_be_bytes()); // ySuperscriptXOffset
    out.extend_from_slice(&pct(35, 100).to_be_bytes()); // ySuperscriptYOffset
    out.extend_from_slice(&pct(5, 100).max(1).to_be_bytes()); // yStrikeoutSize
    out.extend_from_slice(&pct(30, 100).to_be_bytes()); // yStrikeoutPosition
    out.extend_from_slice(&0_i16.to_be_bytes()); // sFamilyClass
    out.extend_from_slice(&[0_u8; 10]); // panose
    out.extend_from_slice(&1_u32.to_be_bytes()); // ulUnicodeRange1 (Basic Latin)
    out.extend_from_slice(&0_u32.to_be_bytes()); // ulUnicodeRange2
    out.extend_from_slice(&0_u32.to_be_bytes()); // ulUnicodeRange3
    out.extend_from_slice(&0_u32.to_be_bytes()); // ulUnicodeRange4
    out.extend_from_slice(b"TYMP"); // achVendID
    out.extend_from_slice(&0x00c0_u16.to_be_bytes()); // fsSelection (REGULAR | USE_TYPO_METRICS)
    out.extend_from_slice(&first_char.to_be_bytes());
    out.extend_from_slice(&last_char.to_be_bytes());
    out.extend_from_slice(&font.ascender.to_be_bytes()); // sTypoAscender
    out.extend_from_slice(&font.descender.to_be_bytes()); // sTypoDescender
    out.extend_from_slice(&0_i16.to_be_bytes()); // sTypoLineGap
    out.extend_from_slice(&win_ascent.to_be_bytes());
    out.extend_from_slice(&win_descent.to_be_bytes());
    out.extend_from_slice(&1_u32.to_be_bytes()); // ulCodePageRange1 (Latin 1)
    out.extend_from_slice(&0_u32.to_be_bytes()); // ulCodePageRange2
    out.extend_from_slice(&pct(50, 100).to_be_bytes()); // sxHeight
    out.extend_from_slice(&pct(70, 100).to_be_bytes()); // sCapHeight
    out.extend_from_slice(&0_u16.to_be_bytes()); // usDefaultChar
    out.extend_from_slice(&0x0020_u16.to_be_bytes()); // usBreakChar
    out.extend_from_slice(&max_context.to_be_bytes()); // usMaxContext
    out
}

pub(super) fn build_name(family_name: &str) -> Vec<u8> {
    let entries: [(u16, &str); 6] = [
        (1, family_name),
        (2, "Regular"),
        (3, family_name),
        (4, family_name),
        (5, "Version 1.0"),
        (6, family_name),
    ];
    let mut storage = Vec::new();
    let mut records: Vec<(u16, u16, u16)> = Vec::with_capacity(entries.len());
    for (name_id, text) in entries {
        let offset = u16::try_from(storage.len()).unwrap_or(0);
        for unit in text.encode_utf16() {
            storage.extend_from_slice(&unit.to_be_bytes());
        }
        let len = u16::try_from(storage.len())
            .unwrap_or(0)
            .saturating_sub(offset);
        records.push((name_id, len, offset));
    }
    let count = u16::try_from(records.len()).unwrap_or(0);
    let storage_offset = 6_u16.saturating_add(count.saturating_mul(12));
    let mut out = Vec::with_capacity(usize::from(storage_offset).saturating_add(storage.len()));
    out.extend_from_slice(&0_u16.to_be_bytes()); // format
    out.extend_from_slice(&count.to_be_bytes());
    out.extend_from_slice(&storage_offset.to_be_bytes());
    for (name_id, len, offset) in records {
        out.extend_from_slice(&3_u16.to_be_bytes()); // platformID: Windows
        out.extend_from_slice(&1_u16.to_be_bytes()); // encodingID: Unicode BMP
        out.extend_from_slice(&0x0409_u16.to_be_bytes()); // languageID: en-US
        out.extend_from_slice(&name_id.to_be_bytes());
        out.extend_from_slice(&len.to_be_bytes());
        out.extend_from_slice(&offset.to_be_bytes());
    }
    out.extend_from_slice(&storage);
    out
}

pub(super) fn build_post(upem: u16) -> Vec<u8> {
    let underline_pos = clamp_i16(
        i32::from(upem)
            .checked_div(10)
            .unwrap_or(100)
            .saturating_neg(),
    );
    let underline_thick = clamp_i16(i32::from(upem).checked_div(20).unwrap_or(50).max(1));
    let mut out = Vec::with_capacity(32);
    out.extend_from_slice(&0x0003_0000_u32.to_be_bytes()); // version 3.0 (no glyph names)
    out.extend_from_slice(&0_u32.to_be_bytes()); // italicAngle
    out.extend_from_slice(&underline_pos.to_be_bytes());
    out.extend_from_slice(&underline_thick.to_be_bytes());
    out.extend_from_slice(&0_u32.to_be_bytes()); // isFixedPitch
    for _ in 0..4 {
        out.extend_from_slice(&0_u32.to_be_bytes());
    }
    out
}
