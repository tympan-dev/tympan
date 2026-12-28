//! Pure-Rust deterministic static TrueType + WOFF2 subset font encoder and Base64 encoder.
//!
//! Builds a minimal spec-compliant TrueType SFNT (`cmap`, `glyf`, `head`, `hhea`, `hmtx`,
//! `loca`, `maxp`, `name`, `OS/2`, `post`, and optional `GSUB` for ligatures) from measured
//! integer glyph outlines, compresses the concatenated tables with [`crate::brotli`], and
//! wraps them in a WOFF2 (`wOF2`) container for inline `data:font/woff2;base64,...` embedding.

use std::collections::BTreeMap;

use tympan_model::geom::{PathCommand, Point};
use tympan_model::text::Outline;

use crate::brotli;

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

/// A point on a TrueType contour.
#[derive(Clone, Copy, PartialEq, Eq)]
struct TtPoint {
    x: i16,
    y: i16,
    on_curve: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
struct BBox {
    x_min: i16,
    y_min: i16,
    x_max: i16,
    y_max: i16,
}

struct GlyfBuilt {
    data: Vec<u8>,
    offsets: Vec<u32>,
    bboxes: Vec<Option<BBox>>,
    global_bbox: BBox,
    max_points: u16,
    max_contours: u16,
}

fn clamp_i16(v: i32) -> i16 {
    i16::try_from(v.clamp(i32::from(i16::MIN), i32::from(i16::MAX))).unwrap_or(0)
}

/// Converts a cubic Bézier `(p0, c1, c2, p3)` in `1/16`-font-unit fixed-point coordinates into
/// quadratic curve segments appended to `contour`, stopping once the midpoint deviation is within
/// `<= 0.5` font units (or depth 4).
fn cubic_to_quads(
    p0: (i64, i64),
    c1: (i64, i64),
    c2: (i64, i64),
    p3: (i64, i64),
    depth: u8,
    contour: &mut Vec<TtPoint>,
) {
    let dx =
        p3.0.saturating_sub(c2.0.saturating_mul(3))
            .saturating_add(c1.0.saturating_mul(3))
            .saturating_sub(p0.0);
    let dy =
        p3.1.saturating_sub(c2.1.saturating_mul(3))
            .saturating_add(c1.1.saturating_mul(3))
            .saturating_sub(p0.1);
    let dist_sq = dx.saturating_mul(dx).saturating_add(dy.saturating_mul(dy));
    // 10 * 16 = 160 -> error = ||d|| / (12 * sqrt(3)) <= 0.48 font units.
    if dist_sq <= 25_600 || depth >= 4 {
        let qx =
            c1.0.saturating_add(c2.0)
                .saturating_mul(3)
                .saturating_sub(p0.0.saturating_add(p3.0));
        let qy =
            c1.1.saturating_add(c2.1)
                .saturating_mul(3)
                .saturating_sub(p0.1.saturating_add(p3.1));
        let round_div = |num: i64, den: i64| -> i16 {
            let half = den.checked_div(2).unwrap_or(0);
            let shifted = if num >= 0 {
                num.saturating_add(half)
            } else {
                num.saturating_sub(half)
            };
            let q = shifted.checked_div(den).unwrap_or(0);
            clamp_i16(i32::try_from(q).unwrap_or(0))
        };
        contour.push(TtPoint {
            x: round_div(qx, 64),
            y: round_div(qy, 64),
            on_curve: false,
        });
        contour.push(TtPoint {
            x: round_div(p3.0, 16),
            y: round_div(p3.1, 16),
            on_curve: true,
        });
        return;
    }
    let mid = |a: (i64, i64), b: (i64, i64)| -> (i64, i64) {
        (
            a.0.saturating_add(b.0).checked_div(2).unwrap_or(0),
            a.1.saturating_add(b.1).checked_div(2).unwrap_or(0),
        )
    };
    let p01 = mid(p0, c1);
    let p12 = mid(c1, c2);
    let p23 = mid(c2, p3);
    let p012 = mid(p01, p12);
    let p123 = mid(p12, p23);
    let p0123 = mid(p012, p123);
    let next = depth.saturating_add(1);
    cubic_to_quads(p0, p01, p012, p0123, next, contour);
    cubic_to_quads(p0123, p123, p23, p3, next, contour);
}

fn finish_contour(contours: &mut Vec<Vec<TtPoint>>, current: &mut Vec<TtPoint>) {
    if current.len() >= 2
        && let (Some(first), Some(last)) = (current.first(), current.last())
        && first.x == last.x
        && first.y == last.y
        && first.on_curve
        && last.on_curve
    {
        current.pop();
    }
    if !current.is_empty() {
        contours.push(std::mem::take(current));
    }
}

/// Converts an [`Outline`] into TrueType contours.
fn outline_to_contours(outline: &Outline) -> Vec<Vec<TtPoint>> {
    let mut contours: Vec<Vec<TtPoint>> = Vec::new();
    let mut current: Vec<TtPoint> = Vec::new();
    let mut cursor = Point::default();
    let scale16 = |p: Point| {
        (
            i64::from(p.x).saturating_mul(16),
            i64::from(p.y).saturating_mul(16),
        )
    };

    for &cmd in &outline.commands {
        match cmd {
            PathCommand::MoveTo(p) => {
                finish_contour(&mut contours, &mut current);
                current.push(TtPoint {
                    x: clamp_i16(p.x),
                    y: clamp_i16(p.y),
                    on_curve: true,
                });
                cursor = p;
            }
            PathCommand::LineTo(p) => {
                let pt = TtPoint {
                    x: clamp_i16(p.x),
                    y: clamp_i16(p.y),
                    on_curve: true,
                };
                if current.last() != Some(&pt) {
                    current.push(pt);
                }
                cursor = p;
            }
            PathCommand::QuadTo(c, p) => {
                current.push(TtPoint {
                    x: clamp_i16(c.x),
                    y: clamp_i16(c.y),
                    on_curve: false,
                });
                current.push(TtPoint {
                    x: clamp_i16(p.x),
                    y: clamp_i16(p.y),
                    on_curve: true,
                });
                cursor = p;
            }
            PathCommand::CubicTo(c1, c2, p) => {
                cubic_to_quads(
                    scale16(cursor),
                    scale16(c1),
                    scale16(c2),
                    scale16(p),
                    0,
                    &mut current,
                );
                cursor = p;
            }
            PathCommand::Close => {
                finish_contour(&mut contours, &mut current);
            }
        }
    }
    finish_contour(&mut contours, &mut current);
    contours
}

/// Encodes one TrueType simple glyph record (4-byte aligned), returning its bounding box and
/// `(point_count, contour_count)` when non-empty.
fn encode_simple_glyph(outline: &Outline, out: &mut Vec<u8>) -> Option<(BBox, u16, u16)> {
    let contours = outline_to_contours(outline);
    if contours.is_empty() {
        return None;
    }
    let contour_count = u16::try_from(contours.len()).ok()?;
    let mut total_points = 0_usize;
    let mut bbox: Option<BBox> = None;
    for contour in &contours {
        total_points = total_points.saturating_add(contour.len());
        for pt in contour {
            bbox = Some(match bbox {
                None => BBox {
                    x_min: pt.x,
                    y_min: pt.y,
                    x_max: pt.x,
                    y_max: pt.y,
                },
                Some(b) => BBox {
                    x_min: b.x_min.min(pt.x),
                    y_min: b.y_min.min(pt.y),
                    x_max: b.x_max.max(pt.x),
                    y_max: b.y_max.max(pt.y),
                },
            });
        }
    }
    let bbox = bbox?;
    let point_count = u16::try_from(total_points).ok()?;
    let num_contours_i16 = i16::try_from(contour_count).ok()?;

    // Header: numberOfContours, xMin, yMin, xMax, yMax.
    out.extend_from_slice(&num_contours_i16.to_be_bytes());
    out.extend_from_slice(&bbox.x_min.to_be_bytes());
    out.extend_from_slice(&bbox.y_min.to_be_bytes());
    out.extend_from_slice(&bbox.x_max.to_be_bytes());
    out.extend_from_slice(&bbox.y_max.to_be_bytes());

    // endPtsOfContours.
    let mut end_pt = 0_u16;
    for contour in &contours {
        let count = u16::try_from(contour.len()).unwrap_or(0);
        end_pt = end_pt.saturating_add(count);
        out.extend_from_slice(&end_pt.saturating_sub(1).to_be_bytes());
    }
    // instructionLength = 0.
    out.extend_from_slice(&0_u16.to_be_bytes());

    // Delta-encode points into flags, xCoordinates, yCoordinates.
    let mut raw_flags: Vec<u8> = Vec::with_capacity(total_points);
    let mut x_bytes: Vec<u8> = Vec::with_capacity(total_points.saturating_mul(2));
    let mut y_bytes: Vec<u8> = Vec::with_capacity(total_points.saturating_mul(2));
    let (mut prev_x, mut prev_y) = (0_i32, 0_i32);

    for contour in &contours {
        for pt in contour {
            let mut flag = u8::from(pt.on_curve);
            let dx = i32::from(pt.x).saturating_sub(prev_x);
            let dy = i32::from(pt.y).saturating_sub(prev_y);
            prev_x = i32::from(pt.x);
            prev_y = i32::from(pt.y);

            if dx == 0 {
                flag |= 0x10;
            } else if let Ok(mag) = u8::try_from(dx.unsigned_abs()) {
                flag |= 0x02;
                if dx > 0 {
                    flag |= 0x10;
                }
                x_bytes.push(mag);
            } else {
                x_bytes.extend_from_slice(&clamp_i16(dx).to_be_bytes());
            }

            if dy == 0 {
                flag |= 0x20;
            } else if let Ok(mag) = u8::try_from(dy.unsigned_abs()) {
                flag |= 0x04;
                if dy > 0 {
                    flag |= 0x20;
                }
                y_bytes.push(mag);
            } else {
                y_bytes.extend_from_slice(&clamp_i16(dy).to_be_bytes());
            }
            raw_flags.push(flag);
        }
    }

    // RLE-pack flags with REPEAT_FLAG (0x08).
    let mut i = 0_usize;
    while i < raw_flags.len() {
        let flag = raw_flags.get(i).copied().unwrap_or(0);
        let mut run = 1_usize;
        while run < 256 && raw_flags.get(i.saturating_add(run)) == Some(&flag) {
            run = run.saturating_add(1);
        }
        if run >= 3 {
            out.push(flag | 0x08);
            out.push(u8::try_from(run.saturating_sub(1)).unwrap_or(0));
        } else {
            for _ in 0..run {
                out.push(flag);
            }
        }
        i = i.saturating_add(run);
    }

    out.extend_from_slice(&x_bytes);
    out.extend_from_slice(&y_bytes);
    while !out.len().is_multiple_of(4) {
        out.push(0);
    }
    Some((bbox, point_count, contour_count))
}

fn build_glyf(glyphs: &[SubsetGlyph]) -> GlyfBuilt {
    let mut data = Vec::new();
    let mut offsets = Vec::with_capacity(glyphs.len().saturating_add(1));
    let mut bboxes = Vec::with_capacity(glyphs.len());
    let mut global_bbox: Option<BBox> = None;
    let mut max_points = 0_u16;
    let mut max_contours = 0_u16;

    for glyph in glyphs {
        offsets.push(u32::try_from(data.len()).unwrap_or(u32::MAX));
        if let Some((bbox, pts, ctrs)) = encode_simple_glyph(&glyph.outline, &mut data) {
            max_points = max_points.max(pts);
            max_contours = max_contours.max(ctrs);
            global_bbox = Some(match global_bbox {
                None => bbox,
                Some(g) => BBox {
                    x_min: g.x_min.min(bbox.x_min),
                    y_min: g.y_min.min(bbox.y_min),
                    x_max: g.x_max.max(bbox.x_max),
                    y_max: g.y_max.max(bbox.y_max),
                },
            });
            bboxes.push(Some(bbox));
        } else {
            bboxes.push(None);
        }
    }
    // OTS requires a non-empty `glyf` table (at least 1 byte even when all glyphs are blank).
    if data.is_empty() {
        data.extend_from_slice(&[0, 0, 0, 0]);
        offsets.push(0);
    } else {
        offsets.push(u32::try_from(data.len()).unwrap_or(u32::MAX));
    }

    GlyfBuilt {
        data,
        offsets,
        bboxes,
        global_bbox: global_bbox.unwrap_or_default(),
        max_points,
        max_contours,
    }
}

fn build_loca(offsets: &[u32], long_format: bool) -> Vec<u8> {
    if long_format {
        let mut out = Vec::with_capacity(offsets.len().saturating_mul(4));
        for &off in offsets {
            out.extend_from_slice(&off.to_be_bytes());
        }
        out
    } else {
        let mut out = Vec::with_capacity(offsets.len().saturating_mul(2));
        for &off in offsets {
            let half = u16::try_from(off >> 1).unwrap_or(u16::MAX);
            out.extend_from_slice(&half.to_be_bytes());
        }
        out
    }
}

struct HmtxBuilt {
    data: Vec<u8>,
    advance_width_max: u16,
    min_lsb: i16,
    min_rsb: i16,
    x_max_extent: i16,
    avg_char_width: i16,
}

fn build_hmtx(glyphs: &[SubsetGlyph], bboxes: &[Option<BBox>]) -> HmtxBuilt {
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

fn build_cmap(cmap: &BTreeMap<char, u16>) -> Vec<u8> {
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

fn build_head(upem: u16, bbox: &BBox, long_loca: bool) -> Vec<u8> {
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

fn build_hhea(ascender: i16, descender: i16, num_glyphs: u16, hmtx: &HmtxBuilt) -> Vec<u8> {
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

fn build_maxp(num_glyphs: u16, max_points: u16, max_contours: u16) -> Vec<u8> {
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

fn build_os2(font: &SubsetFont, upem: u16, hmtx: &HmtxBuilt, bbox: &BBox) -> Vec<u8> {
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

fn build_name(family_name: &str) -> Vec<u8> {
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

fn build_post(upem: u16) -> Vec<u8> {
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

/// Builds a minimal `GSUB` v1.0 table with one LookupType 4 (Ligature Substitution) lookup
/// attached to the `liga` feature under `DFLT` and `latn` scripts.
fn build_gsub(ligatures: &BTreeMap<Vec<u16>, u16>) -> Vec<u8> {
    // Group ligatures by first component GID (sorted ascending via BTreeMap).
    let mut by_first: BTreeMap<u16, Vec<(Vec<u16>, u16)>> = BTreeMap::new();
    for (components, &lig_gid) in ligatures {
        if let Some((&first, rest)) = components.split_first()
            && !rest.is_empty()
        {
            by_first
                .entry(first)
                .or_default()
                .push((rest.to_vec(), lig_gid));
        }
    }
    for group in by_first.values_mut() {
        // Longest ligatures first (required by OpenType GSUB LookupType 4 matching order).
        group.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then_with(|| a.0.cmp(&b.0)));
    }

    // Coverage Format 1.
    let mut coverage = Vec::with_capacity(4_usize.saturating_add(by_first.len().saturating_mul(2)));
    coverage.extend_from_slice(&1_u16.to_be_bytes()); // coverageFormat = 1
    coverage.extend_from_slice(&u16::try_from(by_first.len()).unwrap_or(0).to_be_bytes());
    for &first_gid in by_first.keys() {
        coverage.extend_from_slice(&first_gid.to_be_bytes());
    }

    // Build each LigatureSet table.
    let mut lig_sets: Vec<Vec<u8>> = Vec::with_capacity(by_first.len());
    for group in by_first.values() {
        let count = u16::try_from(group.len()).unwrap_or(0);
        let mut lig_tables: Vec<Vec<u8>> = Vec::with_capacity(group.len());
        for (rest, lig_gid) in group {
            let mut tbl = Vec::with_capacity(4_usize.saturating_add(rest.len().saturating_mul(2)));
            tbl.extend_from_slice(&lig_gid.to_be_bytes());
            let comp_count = u16::try_from(rest.len().saturating_add(1)).unwrap_or(2);
            tbl.extend_from_slice(&comp_count.to_be_bytes());
            for &g in rest {
                tbl.extend_from_slice(&g.to_be_bytes());
            }
            lig_tables.push(tbl);
        }
        let header_len = 2_usize.saturating_add(usize::from(count).saturating_mul(2));
        let mut set_bytes = Vec::with_capacity(header_len);
        set_bytes.extend_from_slice(&count.to_be_bytes());
        let mut off = header_len;
        for tbl in &lig_tables {
            set_bytes.extend_from_slice(&u16::try_from(off).unwrap_or(0).to_be_bytes());
            off = off.saturating_add(tbl.len());
        }
        for tbl in lig_tables {
            set_bytes.extend_from_slice(&tbl);
        }
        lig_sets.push(set_bytes);
    }

    // LigatureSubstFormat1 subtable.
    let set_count = u16::try_from(lig_sets.len()).unwrap_or(0);
    let cov_offset = 6_usize.saturating_add(usize::from(set_count).saturating_mul(2));
    let mut subtable = Vec::new();
    subtable.extend_from_slice(&1_u16.to_be_bytes()); // substFormat = 1
    subtable.extend_from_slice(&u16::try_from(cov_offset).unwrap_or(0).to_be_bytes());
    subtable.extend_from_slice(&set_count.to_be_bytes());
    let mut set_off = cov_offset.saturating_add(coverage.len());
    for set in &lig_sets {
        subtable.extend_from_slice(&u16::try_from(set_off).unwrap_or(0).to_be_bytes());
        set_off = set_off.saturating_add(set.len());
    }
    subtable.extend_from_slice(&coverage);
    for set in lig_sets {
        subtable.extend_from_slice(&set);
    }

    // ScriptList: `DFLT` and `latn`, both pointing to the same ScriptTable + LangSysTable.
    let mut script_list = Vec::new();
    script_list.extend_from_slice(&2_u16.to_be_bytes()); // scriptCount = 2
    script_list.extend_from_slice(b"DFLT");
    script_list.extend_from_slice(&14_u16.to_be_bytes()); // offset to ScriptTable
    script_list.extend_from_slice(b"latn");
    script_list.extend_from_slice(&14_u16.to_be_bytes()); // offset to ScriptTable
    // ScriptTable at offset 14 (4 bytes): defaultLangSysOffset = 4, langSysCount = 0.
    script_list.extend_from_slice(&4_u16.to_be_bytes());
    script_list.extend_from_slice(&0_u16.to_be_bytes());
    // LangSysTable at offset 18 (8 bytes): lookupOrder=0, reqFeature=0xFFFF, count=1, [0].
    script_list.extend_from_slice(&0_u16.to_be_bytes());
    script_list.extend_from_slice(&0xffff_u16.to_be_bytes());
    script_list.extend_from_slice(&1_u16.to_be_bytes());
    script_list.extend_from_slice(&0_u16.to_be_bytes());

    // FeatureList: 1 feature (`liga`) -> Lookup 0.
    let mut feature_list = Vec::new();
    feature_list.extend_from_slice(&1_u16.to_be_bytes()); // featureCount = 1
    feature_list.extend_from_slice(b"liga");
    feature_list.extend_from_slice(&8_u16.to_be_bytes()); // offset to FeatureTable
    // FeatureTable at offset 8 (6 bytes): params=0, lookupCount=1, [0].
    feature_list.extend_from_slice(&0_u16.to_be_bytes());
    feature_list.extend_from_slice(&1_u16.to_be_bytes());
    feature_list.extend_from_slice(&0_u16.to_be_bytes());

    // LookupList: 1 lookup (Type 4) -> subtable.
    let mut lookup_list = Vec::new();
    lookup_list.extend_from_slice(&1_u16.to_be_bytes()); // lookupCount = 1
    lookup_list.extend_from_slice(&4_u16.to_be_bytes()); // offset to LookupTable
    // LookupTable at offset 4 (8 bytes): type=4, flag=0, subTableCount=1, subtableOffset=8.
    lookup_list.extend_from_slice(&4_u16.to_be_bytes());
    lookup_list.extend_from_slice(&0_u16.to_be_bytes());
    lookup_list.extend_from_slice(&1_u16.to_be_bytes());
    lookup_list.extend_from_slice(&8_u16.to_be_bytes());
    lookup_list.extend_from_slice(&subtable);

    let script_off = 10_u16;
    let feature_off = script_off.saturating_add(u16::try_from(script_list.len()).unwrap_or(0));
    let lookup_off = feature_off.saturating_add(u16::try_from(feature_list.len()).unwrap_or(0));

    let mut out = Vec::with_capacity(usize::from(lookup_off).saturating_add(lookup_list.len()));
    out.extend_from_slice(&0x0001_0000_u32.to_be_bytes()); // version 1.0
    out.extend_from_slice(&script_off.to_be_bytes());
    out.extend_from_slice(&feature_off.to_be_bytes());
    out.extend_from_slice(&lookup_off.to_be_bytes());
    out.extend_from_slice(&script_list);
    out.extend_from_slice(&feature_list);
    out.extend_from_slice(&lookup_list);
    out
}

/// Big-endian 32-bit word sum used by OpenType table checksums.
fn table_checksum(data: &[u8]) -> u32 {
    let mut sum = 0_u32;
    let (chunks, rem) = data.as_chunks::<4>();
    for &chunk in chunks {
        sum = sum.wrapping_add(u32::from_be_bytes(chunk));
    }
    if !rem.is_empty() {
        let word = u32::from_be_bytes([
            rem.first().copied().unwrap_or(0),
            rem.get(1).copied().unwrap_or(0),
            rem.get(2).copied().unwrap_or(0),
            0,
        ]);
        sum = sum.wrapping_add(word);
    }
    sum
}

fn pad4(len: usize) -> usize {
    len.saturating_add(3) & !3
}

/// Computes the checksum over the reconstructed SFNT (offset table + records + padded tables).
fn compute_sfnt_checksum(tables: &[([u8; 4], Vec<u8>)]) -> u32 {
    let num_tables = u16::try_from(tables.len()).unwrap_or(0);
    let entry_selector = u16::try_from(
        15_u32.saturating_sub(
            u32::from(num_tables.max(1))
                .leading_zeros()
                .saturating_sub(16),
        ),
    )
    .unwrap_or(0);
    let search_range = 16_u16.saturating_mul(1_u16.wrapping_shl(u32::from(entry_selector)));
    let range_shift = num_tables.saturating_mul(16).saturating_sub(search_range);

    let mut header =
        Vec::with_capacity(12_usize.saturating_add(usize::from(num_tables).saturating_mul(16)));
    header.extend_from_slice(&0x0001_0000_u32.to_be_bytes());
    header.extend_from_slice(&num_tables.to_be_bytes());
    header.extend_from_slice(&search_range.to_be_bytes());
    header.extend_from_slice(&entry_selector.to_be_bytes());
    header.extend_from_slice(&range_shift.to_be_bytes());

    let mut offset = header.capacity();
    let mut sum = 0_u32;
    for (tag, data) in tables {
        let check = table_checksum(data);
        header.extend_from_slice(tag);
        header.extend_from_slice(&check.to_be_bytes());
        header.extend_from_slice(&u32::try_from(offset).unwrap_or(0).to_be_bytes());
        header.extend_from_slice(&u32::try_from(data.len()).unwrap_or(0).to_be_bytes());
        sum = sum.wrapping_add(check);
        offset = offset.saturating_add(pad4(data.len()));
    }
    sum.wrapping_add(table_checksum(&header))
}

/// WOFF2 known table tag index (W3C WOFF2 §5 Table 1).
fn woff2_known_tag(tag: &[u8; 4]) -> Option<u8> {
    match tag {
        b"cmap" => Some(0),
        b"head" => Some(1),
        b"hhea" => Some(2),
        b"hmtx" => Some(3),
        b"maxp" => Some(4),
        b"name" => Some(5),
        b"OS/2" => Some(6),
        b"post" => Some(7),
        b"glyf" => Some(10),
        b"loca" => Some(11),
        b"GSUB" => Some(28),
        _ => None,
    }
}

/// Encodes `value` as WOFF2 `UIntBase128` (W3C WOFF2 §4).
fn write_uint_base128(mut value: u32, out: &mut Vec<u8>) {
    if value == 0 {
        out.push(0);
        return;
    }
    let mut bytes = [0_u8; 5];
    let mut len = 0_usize;
    while value > 0 && len < 5 {
        if let Some(slot) = bytes.get_mut(len) {
            *slot = u8::try_from(value & 0x7f).unwrap_or(0);
        }
        value >>= 7;
        len = len.saturating_add(1);
    }
    let mut i = len;
    while i > 0 {
        i = i.saturating_sub(1);
        let b = bytes.get(i).copied().unwrap_or(0);
        if i > 0 {
            out.push(b | 0x80);
        } else {
            out.push(b);
        }
    }
}

/// Packages sorted SFNT tables into a WOFF2 (`wOF2`) file with null transforms and Brotli
/// compression.
fn pack_woff2(tables: &[([u8; 4], Vec<u8>)]) -> Vec<u8> {
    let num_tables = u16::try_from(tables.len()).unwrap_or(0);
    let mut total_sfnt_size = 12_usize.saturating_add(usize::from(num_tables).saturating_mul(16));
    let mut stream_len = 0_usize;
    for (_, data) in tables {
        total_sfnt_size = total_sfnt_size.saturating_add(pad4(data.len()));
        stream_len = stream_len.saturating_add(data.len());
    }

    // WOFF2 Table Directory (null transform for every table: transformVersion = 3 for `glyf`
    // and `loca`, 0 for all others; no `transformLength` field when untransformed).
    let mut directory = Vec::with_capacity(tables.len().saturating_mul(8));
    let mut concatenated = Vec::with_capacity(stream_len);
    for (tag, data) in tables {
        let is_glyf_loca = tag == b"glyf" || tag == b"loca";
        let transform_bits: u8 = if is_glyf_loca { 3 << 6 } else { 0 };
        match woff2_known_tag(tag) {
            Some(index) => directory.push(transform_bits | index),
            None => {
                directory.push(transform_bits | 63);
                directory.extend_from_slice(tag);
            }
        }
        write_uint_base128(u32::try_from(data.len()).unwrap_or(0), &mut directory);
        concatenated.extend_from_slice(data);
    }

    let compressed = brotli::compress(&concatenated);
    let unpadded_len = 48_usize
        .saturating_add(directory.len())
        .saturating_add(compressed.len());
    let total_length = pad4(unpadded_len);

    let mut out = Vec::with_capacity(total_length);
    out.extend_from_slice(b"wOF2"); // signature
    out.extend_from_slice(&0x0001_0000_u32.to_be_bytes()); // flavor (TrueType)
    out.extend_from_slice(&u32::try_from(total_length).unwrap_or(0).to_be_bytes()); // length
    out.extend_from_slice(&num_tables.to_be_bytes());
    out.extend_from_slice(&0_u16.to_be_bytes()); // reserved
    out.extend_from_slice(&u32::try_from(total_sfnt_size).unwrap_or(0).to_be_bytes());
    out.extend_from_slice(&u32::try_from(compressed.len()).unwrap_or(0).to_be_bytes());
    out.extend_from_slice(&1_u16.to_be_bytes()); // majorVersion
    out.extend_from_slice(&0_u16.to_be_bytes()); // minorVersion
    // metaOffset, metaLength, metaOrigLength, privOffset, privLength = 0.
    for _ in 0..5 {
        out.extend_from_slice(&0_u32.to_be_bytes());
    }
    out.extend_from_slice(&directory);
    out.extend_from_slice(&compressed);
    while out.len() < total_length {
        out.push(0);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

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
