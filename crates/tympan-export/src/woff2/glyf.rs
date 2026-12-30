//! The `glyf` and `loca` tables: outlines as TrueType contours.

use tympan_model::geom::{PathCommand, Point};
use tympan_model::text::Outline;

use super::SubsetGlyph;

/// A point on a TrueType contour.
#[derive(Clone, Copy, PartialEq, Eq)]
struct TtPoint {
    x: i16,
    y: i16,
    on_curve: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct BBox {
    pub(super) x_min: i16,
    pub(super) y_min: i16,
    pub(super) x_max: i16,
    pub(super) y_max: i16,
}

pub(super) struct GlyfBuilt {
    pub(super) data: Vec<u8>,
    pub(super) offsets: Vec<u32>,
    pub(super) bboxes: Vec<Option<BBox>>,
    pub(super) global_bbox: BBox,
    pub(super) max_points: u16,
    pub(super) max_contours: u16,
}

pub(super) fn clamp_i16(v: i32) -> i16 {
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

pub(super) fn build_glyf(glyphs: &[SubsetGlyph]) -> GlyfBuilt {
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

pub(super) fn build_loca(offsets: &[u32], long_format: bool) -> Vec<u8> {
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
