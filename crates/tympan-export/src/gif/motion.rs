//! What moves: how far a line is traced, and what is pale meanwhile.

use tympan_model::drawing::OpKind;
use tympan_model::geom::{Point, Rect};
use tympan_model::kit::Rgb8;

/// The fewest and most frames of one trace; between them one for each fortieth of the width.
const FEWEST: i64 = 6;

const MOST: i64 = 24;

/// The share of its own colour, in 256ths, a faded line or label keeps.
const KEPT: u32 = 112;

pub(super) fn faded(colour: Rgb8, background: Rgb8) -> Rgb8 {
    let mix = |c: u8, under: u8| {
        let kept = u32::from(c).saturating_mul(KEPT);
        let rest = u32::from(under).saturating_mul(256_u32.saturating_sub(KEPT));
        u8::try_from(kept.saturating_add(rest) >> 8).unwrap_or(u8::MAX)
    };
    Rgb8 {
        r: mix(colour.r, background.r),
        g: mix(colour.g, background.g),
        b: mix(colour.b, background.b),
    }
}

/// An entry of an edge in its faded colour.
pub(super) fn pale(kind: &OpKind, background: Rgb8) -> OpKind {
    let mut kind = kind.clone();
    if let OpKind::Route {
        stem: Some(stem), ..
    } = &mut kind
    {
        stem.color = faded(stem.color, background);
    }
    match &mut kind {
        OpKind::Route { color, .. }
        | OpKind::Curve { color, .. }
        | OpKind::Head { color, .. }
        | OpKind::Glyphs { color, .. }
        | OpKind::Rule { color, .. }
        | OpKind::Line { color, .. }
        | OpKind::Dot { color, .. } => {
            *color = faded(*color, background);
        }
        OpKind::Polygon { fill, .. } | OpKind::Area { fill, .. } => {
            *fill = faded(*fill, background)
        }
        OpKind::Rect { .. } | OpKind::Outline { .. } | OpKind::Symbol { .. } => {}
    }
    kind
}

/// The length of a route in pixels, along its corners.
pub(super) fn length(points: &[Point]) -> i64 {
    points
        .windows(2)
        .map(|leg| match leg {
            [a, b] => i64::from(b.x.saturating_sub(a.x).saturating_abs())
                .saturating_add(i64::from(b.y.saturating_sub(a.y).saturating_abs())),
            _ => 0,
        })
        .fold(0_i64, i64::saturating_add)
        >> 10
}

/// Rectangles of whole pixels that hold the first `drawn` pixels of a route `width` units wide.
pub(super) fn swept(points: &[Point], width: i32, drawn: i64) -> Vec<Rect> {
    // Room for the line and its bends on every side.
    let room = (width >> 10).saturating_add(1);
    let mut left = drawn;
    let mut rects = Vec::new();
    for leg in points.windows(2) {
        let [a, b] = leg else {
            continue;
        };
        if left <= 0 {
            break;
        }
        let (ax, ay) = (a.x >> 10, a.y >> 10);
        let (bx, by) = (b.x >> 10, b.y >> 10);
        let whole = i64::from(bx.saturating_sub(ax).saturating_abs())
            .saturating_add(i64::from(by.saturating_sub(ay).saturating_abs()));
        let along = i32::try_from(left.min(whole)).unwrap_or(0);
        let (ex, ey) = (
            ax.saturating_add(bx.saturating_sub(ax).signum().saturating_mul(along)),
            ay.saturating_add(by.saturating_sub(ay).signum().saturating_mul(along)),
        );
        // A leg drawn in part ends where the trace is; a whole one takes its corner too.
        let ahead = if left > whole { room } else { 0 };
        let upright = ax == bx;
        let (side, end) = if upright {
            (room, ahead)
        } else {
            (ahead, room)
        };
        rects.push(Rect {
            x0: ax.min(ex).saturating_sub(side),
            y0: ay.min(ey).saturating_sub(end),
            x1: ax.max(ex).saturating_add(side).saturating_add(1),
            y1: ay.max(ey).saturating_add(end).saturating_add(1),
        });
        left = left.saturating_sub(whole);
    }
    rects
}

/// The frames of one trace of a line `long` pixels long on an image `width` wide.
pub(super) fn frames_of(long: i64, width: u32) -> i64 {
    long.saturating_mul(40)
        .checked_div(i64::from(width))
        .unwrap_or(0)
        .clamp(FEWEST, MOST)
}
