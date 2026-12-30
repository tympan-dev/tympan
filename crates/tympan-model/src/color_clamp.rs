//! Exact integer linear-light sRGB interpolation and APCA contrast projection (`#442`, `#443`).
//!
//! Shared by `tympan-kit` (custom `[colors]` derivation) and `tympan-layout` (surface/role
//! painting) via `tympan-model` so sibling stage crates remain independent.
//!
//! **Identity guarantee:** every projection returns its input bytes unchanged whenever the pair
//! already meets `min_lc`, preserving byte-identical output on all already-passing figures.

use crate::contrast::{LINEAR, apca_lc};
use crate::kit::Rgb8;

/// Maximum interpolation weight (`1000` = 100% of `to`).
const PERMILLE: u32 = 1000;

/// Linear-light value (`0..=100_000`) of an 8-bit sRGB channel.
fn to_linear(ch: u8) -> u32 {
    LINEAR.get(usize::from(ch)).copied().unwrap_or_default()
}

/// Nearest 8-bit sRGB channel for a linear-light value in `0..=100_000` via binary search on
/// [`LINEAR`].
fn from_linear(val: u32) -> u8 {
    let mut lo = 0_usize;
    let mut hi = 255_usize;
    while lo < hi {
        let mid = lo.saturating_add(hi.saturating_sub(lo) / 2);
        if LINEAR.get(mid).copied().unwrap_or(100_000) < val {
            lo = mid.saturating_add(1);
        } else {
            hi = mid;
        }
    }
    if lo == 0 {
        return 0;
    }
    let above = LINEAR.get(lo).copied().unwrap_or(100_000);
    let below = LINEAR.get(lo.saturating_sub(1)).copied().unwrap_or(0);
    let idx = if above.saturating_sub(val) < val.saturating_sub(below) {
        lo
    } else {
        lo.saturating_sub(1)
    };
    u8::try_from(idx).unwrap_or(u8::MAX)
}

/// Linear-light channel blend: `permille / 1000` of `to`, rest `from`.
#[must_use]
pub fn blend_linear(from: Rgb8, to: Rgb8, permille: u32) -> Rgb8 {
    let t = permille.min(PERMILLE);
    if t == 0 {
        return from;
    }
    if t == PERMILLE {
        return to;
    }
    let keep = PERMILLE.saturating_sub(t);
    let ch = |a: u8, b: u8| {
        let la = u64::from(to_linear(a));
        let lb = u64::from(to_linear(b));
        let mix = la
            .saturating_mul(u64::from(keep))
            .saturating_add(lb.saturating_mul(u64::from(t)))
            .saturating_add(500)
            / u64::from(PERMILLE);
        from_linear(u32::try_from(mix).unwrap_or(100_000))
    };
    Rgb8 {
        r: ch(from.r, to.r),
        g: ch(from.g, to.g),
        b: ch(from.b, to.b),
    }
}

/// Unsigned APCA `|L^c|` in tenths.
fn lc_abs(fg: Rgb8, bg: Rgb8) -> u32 {
    apca_lc(fg, bg).unsigned_abs()
}

/// Smallest `t in 0..=1000` where `pred(blend_linear(from, to, t))` holds, assuming `pred` holds
/// at `t = 1000`.
fn bisect_toward(from: Rgb8, to: Rgb8, pred: impl Fn(Rgb8) -> bool) -> Rgb8 {
    let mut lo = 0_u32;
    let mut hi = PERMILLE;
    while lo < hi {
        let mid = lo.saturating_add(hi.saturating_sub(lo) / 2);
        if pred(blend_linear(from, to, mid)) {
            hi = mid;
        } else {
            lo = mid.saturating_add(1);
        }
    }
    blend_linear(from, to, hi)
}

/// Ensures `fg` clears `min_lc` against `bg`, moving `fg` toward `target_fg` only as far as
/// needed. Returns `fg` unchanged when it already clears `min_lc`.
#[must_use]
pub fn ensure_pair_lc(fg: Rgb8, bg: Rgb8, target_fg: Rgb8, min_lc: u32) -> Rgb8 {
    if lc_abs(fg, bg) >= min_lc {
        return fg;
    }
    if lc_abs(target_fg, bg) < min_lc {
        return target_fg;
    }
    bisect_toward(fg, target_fg, |cand| lc_abs(cand, bg) >= min_lc)
}

/// Ensures a non-text border clears `min_lc` against `ground`, stepping first toward the role's
/// full-strength `line` and only then toward `fallback` (typically `solid_ink(paper, ink, ground)`).
#[must_use]
pub fn ensure_border_lc(
    border: Rgb8,
    ground: Rgb8,
    line: Rgb8,
    fallback: Rgb8,
    min_lc: u32,
) -> Rgb8 {
    if lc_abs(border, ground) >= min_lc {
        return border;
    }
    if lc_abs(line, ground) >= min_lc {
        return bisect_toward(border, line, |cand| lc_abs(cand, ground) >= min_lc);
    }
    if lc_abs(fallback, ground) >= min_lc {
        return bisect_toward(line, fallback, |cand| lc_abs(cand, ground) >= min_lc);
    }
    fallback
}

/// Two-stage coupled projection for non-solid text `fg` over `fill`:
/// 1. If `(fg, fill)` already clears `min_lc`, return `(fg, fill)` byte-unchanged.
/// 2. If `(ink, fill)` clears `min_lc`, move `fg` toward `ink` while keeping `fill` untouched
///    (preserving chromatic tint richness).
/// 3. Otherwise keep `ink` and move `fill` toward `paper` only as far as needed so `(ink, fill)`
///    clears `min_lc`.
#[must_use]
pub fn ensure_text_on_fill(
    fg: Rgb8,
    fill: Rgb8,
    paper: Rgb8,
    ink: Rgb8,
    min_lc: u32,
) -> (Rgb8, Rgb8) {
    if lc_abs(fg, fill) >= min_lc {
        return (fg, fill);
    }
    if lc_abs(ink, fill) >= min_lc {
        let next_fg = bisect_toward(fg, ink, |cand| lc_abs(cand, fill) >= min_lc);
        return (next_fg, fill);
    }
    if lc_abs(ink, paper) >= min_lc {
        let next_fill = bisect_toward(fill, paper, |cand| lc_abs(ink, cand) >= min_lc);
        return (ink, next_fill);
    }
    (ink, fill)
}

/// Ensures a `surface = "solid"` fill clears `min_lc` against `solid_fg`, moving `fill` toward
/// the opposite pole (`ink` when `solid_fg == paper`, else `paper`) only as far as needed.
#[must_use]
pub fn ensure_solid_fill_lc(
    fill: Rgb8,
    solid_fg: Rgb8,
    paper: Rgb8,
    ink: Rgb8,
    min_lc: u32,
) -> Rgb8 {
    if lc_abs(solid_fg, fill) >= min_lc {
        return fill;
    }
    let away = if solid_fg == paper { ink } else { paper };
    if lc_abs(solid_fg, away) >= min_lc {
        return bisect_toward(fill, away, |cand| lc_abs(solid_fg, cand) >= min_lc);
    }
    fill
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contrast::APCA_NON_TEXT;

    const fn rgb(r: u8, g: u8, b: u8) -> Rgb8 {
        Rgb8 { r, g, b }
    }

    #[test]
    fn identity_preserves_already_passing_pairs() {
        let paper = rgb(255, 255, 255);
        let ink = rgb(0x17, 0x1E, 0x35);
        let fill = rgb(0xEA, 0xEE, 0xF8);
        assert_eq!(ensure_text_on_fill(ink, fill, paper, ink, 800), (ink, fill));
        let border = rgb(0x52, 0x5D, 0x77);
        assert_eq!(
            ensure_border_lc(border, paper, border, ink, APCA_NON_TEXT),
            border
        );
    }

    #[test]
    fn dark_wash_border_and_steel_tint_clear_apca_thresholds() {
        let dark_paper = rgb(0x0E, 0x13, 0x22);
        let dark_ink = rgb(0xEC, 0xEE, 0xF7);
        let wash_slate = rgb(0x5E, 0x65, 0x77);
        let line_slate = rgb(0x88, 0x91, 0xA8);
        let fixed_border =
            ensure_border_lc(wash_slate, dark_paper, line_slate, dark_ink, APCA_NON_TEXT);
        assert!(apca_lc(fixed_border, dark_paper).unsigned_abs() >= APCA_NON_TEXT);

        let light_paper = rgb(255, 255, 255);
        let light_ink = rgb(0x17, 0x1E, 0x35);
        let steel_tint = rgb(0xCA, 0xD7, 0xE1);
        let (fg, bg) = ensure_text_on_fill(light_ink, steel_tint, light_paper, light_ink, 800);
        assert!(apca_lc(fg, bg).unsigned_abs() >= 800);
        assert_ne!(bg, light_paper, "fill stays tinted");
    }
}
