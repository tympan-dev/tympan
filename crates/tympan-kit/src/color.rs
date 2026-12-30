//! Colours: authored as hex or OKLCH, compiled to sRGB ([source and kit RFC, "A kit"]).
//!
//! The conversion is Björn Ottosson's OKLab (2020) with the sRGB transfer function of
//! IEC 61966-2-1. It is floating point and lives here, outside the kernel. A colour outside the
//! sRGB gamut keeps its lightness and hue and loses chroma until it fits. Results are rounded
//! to 8 bits a channel, which is what makes them stable; a test pins the built-in kit's bytes.
//!
//! [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit

use tympan_model::color_clamp::{ensure_border_lc, ensure_solid_fill_lc, ensure_text_on_fill};
use tympan_model::contrast::{APCA_BODY, APCA_NON_TEXT, apca_lc, solid_ink};
use tympan_model::kit::{ColorRole, Rgb8};

/// A colour in OKLCH: lightness from 0 to 1, chroma, hue in degrees.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Oklch {
    /// Perceptual lightness in `[0, 1]`.
    pub l: f64,
    /// Perceptual chroma (`>= 0`).
    pub c: f64,
    /// Hue angle in degrees (`[0, 360)`).
    pub h: f64,
}

/// A colour as the kit file gave it: its sRGB bytes and where it sits in OKLCH.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Color {
    pub(crate) rgb: Rgb8,
    pub(crate) lch: Oklch,
}

/// How a tint is made from a role's base: an absolute lightness and a multiple of the base's
/// chroma, or a paper-relative OKLab `mix` weight, with optional dark-mode warm `hue_shift`.
/// An absent part keeps the base's.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(crate) struct Rule {
    pub(crate) lightness: Option<f64>,
    pub(crate) chroma: Option<f64>,
    pub(crate) mix: Option<f64>,
    pub(crate) hue_shift: bool,
}

/// The largest chroma a kit may write; the sRGB gamut ends below 0.33.
const CHROMA_LIMIT: f64 = 0.5;
/// How far outside `[0, 1]` a linear channel may be and still count as in gamut. Covers the
/// rounding of a colour that went from sRGB to OKLCH and back.
const GAMUT_SLACK: f64 = 1e-6;
/// Halvings of the chroma interval when a colour is brought into gamut: finer than 8 bits.
const GAMUT_STEPS: u32 = 24;

/// `#RRGGBB`, or `oklch(L C H)` with `L` a number from 0 to 1 or a percentage, `C` from 0 to
/// 0.5 and `H` in degrees. `None` for anything else.
pub(crate) fn parse(text: &str) -> Option<Color> {
    if let Some(hex) = text.strip_prefix('#') {
        let rgb = parse_hex(hex)?;
        return Some(Color {
            rgb,
            lch: from_rgb(rgb),
        });
    }
    let inner = text.strip_prefix("oklch(")?.strip_suffix(')')?;
    let mut parts = inner.split_ascii_whitespace();
    let l = parts.next()?;
    let c = number(parts.next()?)?;
    let h = number(parts.next()?)?;
    if parts.next().is_some() {
        return None;
    }
    let l = match l.strip_suffix('%') {
        Some(percent) => number(percent)? / 100.0,
        None => number(l)?,
    };
    if !(0.0..=1.0).contains(&l) || !(0.0..=CHROMA_LIMIT).contains(&c) {
        return None;
    }
    let lch = Oklch {
        l,
        c,
        h: h.rem_euclid(360.0),
    };
    Some(Color {
        rgb: to_rgb(lch),
        lch,
    })
}

/// A plain decimal: digits with at most one point, no sign, exponent or name.
fn number(text: &str) -> Option<f64> {
    let plain = !text.is_empty()
        && text.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        && text.bytes().any(|b| b.is_ascii_digit());
    let value: f64 = if plain {
        text.parse().ok()?
    } else {
        return None;
    };
    value.is_finite().then_some(value)
}

fn parse_hex(hex: &str) -> Option<Rgb8> {
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let channel = |at: usize| {
        let end = at.checked_add(2)?;
        u8::from_str_radix(hex.get(at..end)?, 16).ok()
    };
    Some(Rgb8 {
        r: channel(0)?,
        g: channel(2)?,
        b: channel(4)?,
    })
}

/// The tint a rule makes of a base. Without a rule, the base as written.
#[cfg(test)]
pub(crate) fn derive(base: Color, rule: Option<Rule>) -> Rgb8 {
    derive_on(
        base,
        rule,
        Rgb8 {
            r: 255,
            g: 255,
            b: 255,
        },
        false,
    )
}

/// The tint a rule makes of a base on a theme with `paper` and dark polarity `dark`.
/// Supports paper-relative OKLab `mix`, OKLCH `lightness`/`chroma`, and dark warm `hue_shift`.
pub(crate) fn derive_on(base: Color, rule: Option<Rule>, paper: Rgb8, dark: bool) -> Rgb8 {
    let Some(rule) = rule else {
        return base.rgb;
    };
    if rule.lightness.is_none() && rule.chroma.is_none() && rule.mix.is_none() && !rule.hue_shift {
        return base.rgb;
    }
    if let Some(weight) = rule.mix {
        let mixed = mix_oklab(paper, base.rgb, weight);
        if !rule.hue_shift && rule.chroma.is_none() && rule.lightness.is_none() {
            return mixed;
        }
        let mut lch = from_rgb(mixed);
        if let Some(l) = rule.lightness {
            lch.l = l;
        }
        if let Some(c) = rule.chroma {
            lch.c *= c;
        }
        if rule.hue_shift {
            lch = hue_shifted(lch, dark);
        }
        return to_rgb(lch);
    }
    let mut lch = Oklch {
        l: rule.lightness.unwrap_or(base.lch.l),
        c: base.lch.c * rule.chroma.unwrap_or(1.0),
        h: base.lch.h,
    };
    if rule.hue_shift {
        lch = hue_shifted(lch, dark);
    }
    to_rgb(lch)
}

/// Default 3-level container panel depths derived from the theme's base `panel` role, keeping
/// `|ΔL| >= 0.02` between adjacent nesting depths (`0`, `1`, `2+`).
pub(crate) fn default_panel_depths(panel: ColorRole, paper: Rgb8, ink: Rgb8) -> [ColorRole; 3] {
    let dark = from_rgb(paper).l < from_rgb(ink).l;
    let fill0 = from_rgb(panel.fill);
    let line0 = from_rgb(panel.line);
    let border0 = from_rgb(panel.border);
    let shift_l = |lch: Oklch, delta: f64, min_c: f64| {
        to_rgb(Oklch {
            l: (lch.l + delta).clamp(0.0, 1.0),
            c: lch.c.max(min_c),
            h: lch.h,
        })
    };
    if dark {
        let fill1 = shift_l(fill0, 0.026, fill0.c);
        let line1 = shift_l(line0, 0.03, line0.c);
        let border1 = shift_l(border0, 0.03, border0.c);
        let fill2 = shift_l(fill0, 0.054, fill0.c);
        let line2 = shift_l(line0, 0.06, line0.c);
        let border2 = shift_l(border0, 0.06, border0.c);
        [
            panel,
            ColorRole {
                fill: fill1,
                line: line1,
                border: border1,
                ..panel
            },
            ColorRole {
                fill: fill2,
                line: line2,
                border: border2,
                ..panel
            },
        ]
    } else {
        let fill1 = shift_l(fill0, -0.024, 0.006);
        let line1 = shift_l(line0, -0.03, line0.c);
        let border1 = shift_l(border0, -0.03, border0.c);
        let fill1_l = from_rgb(fill1).l;
        let paper_l = from_rgb(paper).l;
        // Depth 2+ lifts back to a clean inner card on the tinted depth-1 ground when paper is
        // at least 0.02 lighter than depth 1; otherwise steps down a further 0.024.
        let fill2 = if (paper_l - fill1_l).abs() >= 0.02 {
            paper
        } else {
            shift_l(fill0, -0.048, 0.006)
        };
        [
            panel,
            ColorRole {
                fill: fill1,
                line: line1,
                border: border1,
                ..panel
            },
            ColorRole {
                fill: fill2,
                ..panel
            },
        ]
    }
}

/// The WCAG contrast ratio of two colours.
fn contrast(a: Rgb8, b: Rgb8) -> f64 {
    let luminance = |c: Rgb8| 0.2126 * decode(c.r) + 0.7152 * decode(c.g) + 0.0722 * decode(c.b);
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// The steps of lightness a tone may move.
const SOLID_STEPS: u32 = 200;
/// What a `[colors]` line needs against the paper where the theme states no `line_contrast`: as
/// much as every built-in hue has.
pub(crate) const LINE_CONTRAST: f64 = 3.0;

/// `tone`, darker on a light paper and lighter on a dark one, only as far as it needs to stand
/// at `least` to 1 against the paper.
fn away(tone: Rgb8, paper: Rgb8, least: f64) -> Rgb8 {
    let lch = from_rgb(tone);
    // Away from the paper: toward black where black stands farther from it than white.
    let black = Rgb8 { r: 0, g: 0, b: 0 };
    let white = Rgb8 {
        r: 255,
        g: 255,
        b: 255,
    };
    let step = if contrast(paper, black) >= contrast(paper, white) {
        -0.005
    } else {
        0.005
    };
    let mut moved = tone;
    for n in 1..=SOLID_STEPS {
        if contrast(paper, moved) >= least {
            break;
        }
        let l = (lch.l + step * f64::from(n)).clamp(0.0, 1.0);
        moved = to_rgb(Oklch { l, ..lch });
    }
    moved
}

/// Maximum warm hue shift (in degrees, negative = warmer toward terracotta/red) applied to
/// orange/yellow hues at dark fill lightness.
const MAX_DARK_WARM_SHIFT: f64 = 10.0;
/// Lightness floor of Variant B dark solid fills (staying distinct from dark paper).
const DARK_SOLID_MIN_L: f64 = 0.365;
/// Lightness ceiling of Variant B dark solid fills (keeping quantized sRGB strictly `<= 0.48`).
const DARK_SOLID_MAX_L: f64 = 0.475;

/// Hermite smoothstep clamped to `[0, 1]`.
fn smoothstep(edge0: f64, edge1: f64, x: f64) -> f64 {
    let span = edge1 - edge0;
    if span <= 0.0 {
        return 0.0;
    }
    let t = ((x - edge0) / span).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Paper-relative OKLab tint mixing: interpolates `paper` toward `base` by `weight` (`0.0` =
/// pure `paper`, `1.0` = pure `base`) in Cartesian OKLab `(L, a, b)` and gamut-maps back to sRGB.
///
/// Because mixing happens in OKLab relative to the theme's `paper`, tinted fills automatically
/// adapt to non-white papers such as cream (`kits/drafting` light) and blueprint (`kits/drafting`
/// dark) without hue-wrapping artefacts.
#[must_use]
pub fn mix_oklab(paper: Rgb8, base: Rgb8, weight: f64) -> Rgb8 {
    let t = if weight.is_finite() {
        weight.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if t <= 0.0 {
        return paper;
    }
    if t >= 1.0 {
        return base;
    }
    let [lp, ap, bp] = to_oklab(paper);
    let [lb, ab, bb] = to_oklab(base);
    let l = lp + (lb - lp) * t;
    let a = ap + (ab - ap) * t;
    let b = bp + (bb - bp) * t;
    to_rgb(Oklch {
        l: l.clamp(0.0, 1.0),
        c: libm::hypot(a, b),
        h: libm::atan2(b, a).to_degrees().rem_euclid(360.0),
    })
}

/// Applies the dark-mode warm hue-shift curve to an OKLCH colour.
///
/// In dark themes, dark orange and yellow tones (`H` in roughly `48°..95°`) shift subtly warmer
/// (by up to `-10°` at dark fill lightness `L <= 0.45`, tapering smoothly to `0°` by `L >= 0.65`)
/// so dark orange fills read as rich amber-terracotta instead of muddy brown. Light mode (`dark ==
/// false`) and cool/red hues outside the warm band are returned unchanged.
#[must_use]
pub fn hue_shifted(lch: Oklch, dark: bool) -> Oklch {
    if !dark {
        return lch;
    }
    let h = lch.h.rem_euclid(360.0);
    let hue_weight = smoothstep(25.0, 48.0, h) * (1.0 - smoothstep(95.0, 125.0, h));
    let light_weight = 1.0 - smoothstep(0.45, 0.65, lch.l);
    let shift = MAX_DARK_WARM_SHIFT * hue_weight * light_weight;
    Oklch {
        l: lch.l,
        c: lch.c,
        h: (h - shift).rem_euclid(360.0),
    }
}

/// Variant B solid fill derived under APCA (`|L^c| >= 60`).
///
/// - In dark mode (`paper` darker than `ink`), returns a deep vibrant chromatic fill in the
///   Variant B lightness band (`L` in `0.36..=0.48`, with the dark warm hue shift applied) where
///   light `ink` text clears `|L^c| >= 60` (stepping darker only if a dimmer `ink` requires it).
/// - In light mode, keeps `base` when light `paper` text already clears `|L^c| >= 60`, otherwise
///   darkens only as far as needed.
#[must_use]
pub fn solid_apca(base: Rgb8, paper: Rgb8, ink: Rgb8) -> Rgb8 {
    let min_lc = i32::try_from(APCA_BODY).unwrap_or(600);
    let dark = from_rgb(paper).l < from_rgb(ink).l;
    let base_lch = from_rgb(base);
    if dark {
        let start_l = base_lch.l.clamp(DARK_SOLID_MIN_L, DARK_SOLID_MAX_L);
        let mut cand = to_rgb(hue_shifted(
            Oklch {
                l: start_l,
                ..base_lch
            },
            true,
        ));
        if apca_lc(ink, cand).saturating_neg() >= min_lc {
            return cand;
        }
        for n in 1..=SOLID_STEPS {
            let l = (start_l - 0.005 * f64::from(n)).clamp(0.0, 1.0);
            cand = to_rgb(hue_shifted(Oklch { l, ..base_lch }, true));
            if apca_lc(ink, cand).saturating_neg() >= min_lc || l <= 0.0 {
                break;
            }
        }
        cand
    } else {
        if apca_lc(paper, base).saturating_neg() >= min_lc {
            return base;
        }
        let mut cand = base;
        for n in 1..=SOLID_STEPS {
            let l = (base_lch.l - 0.005 * f64::from(n)).clamp(0.0, 1.0);
            cand = to_rgb(Oklch { l, ..base_lch });
            if apca_lc(paper, cand).saturating_neg() >= min_lc || l <= 0.0 {
                break;
            }
        }
        cand
    }
}

/// The line drawn for a `[colors]` value: the value itself, moved from the paper only as far as
/// it needs to stand at `least` to 1.
pub(crate) fn seen(value: Rgb8, paper: Rgb8, least: f64) -> Rgb8 {
    away(value, paper, least)
}

/// Derives and APCA-clamps a full [`ColorRole`] for a figure-declared custom `[colors]` entry,
/// returning the role plus the moved line colour (`#442`, `#443`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn extra_role(
    value: Color,
    fill_rule: Option<Rule>,
    text_rule: Option<Rule>,
    border_rule: Option<Rule>,
    paper: Rgb8,
    ink: Rgb8,
    dark: bool,
    floor: f64,
) -> (ColorRole, Rgb8) {
    let fill = derive_on(value, fill_rule, paper, dark);
    let text = derive_on(value, text_rule, paper, dark);
    let line = seen(value.rgb, paper, floor);
    let border = border_rule.map_or(line, |r| derive_on(value, Some(r), paper, dark));
    let solid = solid_apca(line, paper, ink);
    let role = clamp_custom_role(
        ColorRole {
            fill,
            line,
            border,
            text,
            solid,
        },
        paper,
        ink,
    );
    (role, line)
}

/// Ensures a derived custom `[colors]` role clears APCA contrast (`W002` at `Lc 80` for small
/// notes/labels on `fill`, `W026` at `Lc 30` for `border` on `paper`, and `APCA_BODY` for `solid`)
/// without altering pairs that already pass (`#442`, `#443`).
pub(crate) fn clamp_custom_role(mut role: ColorRole, paper: Rgb8, ink: Rgb8) -> ColorRole {
    let (text, fill) = ensure_text_on_fill(role.text, role.fill, paper, ink, 800);
    role.text = text;
    role.fill = fill;
    let fallback_border = solid_ink(paper, ink, paper);
    role.border = ensure_border_lc(
        role.border,
        paper,
        role.line,
        fallback_border,
        APCA_NON_TEXT,
    );
    let solid_fg = solid_ink(paper, ink, role.solid);
    role.solid = ensure_solid_fill_lc(role.solid, solid_fg, paper, ink, APCA_BODY);
    role
}

/// Why [`parse`] refused a value, with what to write where one thing was surely meant.
pub(crate) fn why_not(text: &str) -> String {
    let digits = text
        .strip_prefix('#')
        .filter(|hex| hex.bytes().all(|b| b.is_ascii_hexdigit()));
    match digits.map(str::len) {
        Some(3) => {
            let long: String = text.chars().skip(1).flat_map(|c| [c, c]).collect();
            format!(
                "`{text}` is not a colour: a hex colour has six digits; write `#{}`",
                long.to_ascii_uppercase()
            )
        }
        Some(4 | 8) => format!(
            "`{text}` is not a colour: colours are opaque, so a hex colour has six digits and \
             no alpha"
        ),
        _ => format!("`{text}` is not a colour: write #RRGGBB or oklch(L C H)"),
    }
}

fn decode(channel: u8) -> f64 {
    let c = f64::from(channel) / 255.0;
    if c <= 0.040_45 {
        c / 12.92
    } else {
        libm::pow((c + 0.055) / 1.055, 2.4)
    }
}

fn encode(linear: f64) -> u8 {
    let c = linear.clamp(0.0, 1.0);
    let c = if c <= 0.003_130_8 {
        12.92 * c
    } else {
        1.055 * libm::pow(c, 1.0 / 2.4) - 0.055
    };
    let target = (c * 255.0).round();
    // The first byte at or above the rounded value: a conversion without a lossy cast.
    (0..=u8::MAX)
        .find(|&byte| f64::from(byte) >= target)
        .unwrap_or(u8::MAX)
}

/// Cartesian OKLab `(L, a, b)` of an sRGB colour.
fn to_oklab(rgb: Rgb8) -> [f64; 3] {
    let (r, g, b) = (decode(rgb.r), decode(rgb.g), decode(rgb.b));
    let l = libm::cbrt(0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b);
    let m = libm::cbrt(0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b);
    let s = libm::cbrt(0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b);
    let lightness = 0.210_454_255_3 * l + 0.793_617_785_0 * m - 0.004_072_046_8 * s;
    let a = 1.977_998_495_1 * l - 2.428_592_205_0 * m + 0.450_593_709_9 * s;
    let b = 0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766_0 * s;
    [lightness, a, b]
}

/// Where an sRGB colour sits in OKLCH.
#[must_use]
pub fn from_rgb(rgb: Rgb8) -> Oklch {
    let [lightness, a, b] = to_oklab(rgb);
    Oklch {
        l: lightness,
        c: libm::hypot(a, b),
        h: libm::atan2(b, a).to_degrees().rem_euclid(360.0),
    }
}

/// Linear sRGB of an OKLCH colour at a given chroma; the channels may leave `[0, 1]`.
fn linear(lch: Oklch, chroma: f64) -> [f64; 3] {
    let hue = lch.h.to_radians();
    let (a, b) = (chroma * libm::cos(hue), chroma * libm::sin(hue));
    let l = (lch.l + 0.396_337_777_4 * a + 0.215_803_757_3 * b).powi(3);
    let m = (lch.l - 0.105_561_345_8 * a - 0.063_854_172_8 * b).powi(3);
    let s = (lch.l - 0.089_484_177_5 * a - 1.291_485_548_0 * b).powi(3);
    [
        4.076_741_662_1 * l - 3.307_711_591_3 * m + 0.230_969_929_2 * s,
        -1.268_438_004_6 * l + 2.609_757_401_1 * m - 0.341_319_396_5 * s,
        -0.004_196_086_3 * l - 0.703_418_614_7 * m + 1.707_614_701_0 * s,
    ]
}

fn in_gamut(rgb: [f64; 3]) -> bool {
    rgb.iter()
        .all(|c| (-GAMUT_SLACK..=1.0 + GAMUT_SLACK).contains(c))
}

/// The sRGB colour of an OKLCH colour. One that sRGB cannot show keeps its lightness and hue
/// and gets the largest chroma that fits.
#[must_use]
pub fn to_rgb(lch: Oklch) -> Rgb8 {
    let mut rgb = linear(lch, lch.c);
    if !in_gamut(rgb) {
        let (mut low, mut high) = (0.0, lch.c);
        for _ in 0..GAMUT_STEPS {
            let middle = (low + high) / 2.0;
            if in_gamut(linear(lch, middle)) {
                low = middle;
            } else {
                high = middle;
            }
        }
        rgb = linear(lch, low);
    }
    let [r, g, b] = rgb;
    Rgb8 {
        r: encode(r),
        g: encode(g),
        b: encode(b),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Color, Oklch, Rule, derive, from_rgb, hue_shifted, mix_oklab, parse, solid_apca, to_rgb,
    };
    use tympan_model::contrast::{APCA_BODY, apca_lc};
    use tympan_model::kit::Rgb8;

    fn rgb(r: u8, g: u8, b: u8) -> Rgb8 {
        Rgb8 { r, g, b }
    }

    fn color(text: &str) -> Color {
        parse(text).unwrap_or_else(|| panic!("{text} should parse"))
    }

    /// An OKLCH colour as text, its sRGB bytes, and its lightness, chroma and hue.
    type Reference = (&'static str, (u8, u8, u8), (f64, f64, f64));

    /// The sRGB primaries, secondaries, white, black and mid grey in OKLCH, as published in
    /// CSS Color Module Level 4 and by the reference implementations that follow Ottosson.
    const REFERENCE: &[Reference] = &[
        (
            "oklch(0.62796 0.25768 29.234)",
            (255, 0, 0),
            (0.62796, 0.25768, 29.234),
        ),
        (
            "oklch(0.86644 0.29483 142.495)",
            (0, 255, 0),
            (0.86644, 0.29483, 142.495),
        ),
        (
            "oklch(0.45201 0.31321 264.052)",
            (0, 0, 255),
            (0.45201, 0.31321, 264.052),
        ),
        (
            "oklch(0.96798 0.21101 109.769)",
            (255, 255, 0),
            (0.96798, 0.21101, 109.769),
        ),
        (
            "oklch(0.90540 0.15455 194.769)",
            (0, 255, 255),
            (0.90540, 0.15455, 194.769),
        ),
        (
            "oklch(0.70167 0.32249 328.363)",
            (255, 0, 255),
            (0.70167, 0.32249, 328.363),
        ),
        ("oklch(1 0 0)", (255, 255, 255), (1.0, 0.0, 0.0)),
        ("oklch(0 0 0)", (0, 0, 0), (0.0, 0.0, 0.0)),
        ("oklch(0.59987 0 0)", (128, 128, 128), (0.59987, 0.0, 0.0)),
    ];

    #[test]
    fn oklch_to_srgb_matches_the_published_values() {
        for &(text, (r, g, b), _) in REFERENCE {
            assert_eq!(color(text).rgb, rgb(r, g, b), "{text}");
        }
    }

    #[test]
    fn srgb_to_oklch_matches_the_published_values() {
        for &(text, (r, g, b), (l, c, h)) in REFERENCE {
            let got = from_rgb(rgb(r, g, b));
            assert!((got.l - l).abs() < 5e-5, "{text}: lightness {}", got.l);
            assert!((got.c - c).abs() < 5e-5, "{text}: chroma {}", got.c);
            if c > 0.0 {
                assert!((got.h - h).abs() < 5e-3, "{text}: hue {}", got.h);
            }
        }
    }

    #[test]
    fn every_grey_and_a_lattice_of_colours_survive_the_round_trip() {
        for v in 0..=u8::MAX {
            assert_eq!(to_rgb(from_rgb(rgb(v, v, v))), rgb(v, v, v));
        }
        for r in (0..=u8::MAX).step_by(17) {
            for g in (0..=u8::MAX).step_by(17) {
                for b in (0..=u8::MAX).step_by(17) {
                    assert_eq!(to_rgb(from_rgb(rgb(r, g, b))), rgb(r, g, b));
                }
            }
        }
    }

    #[test]
    fn percent_lightness_and_hex_are_read() {
        assert_eq!(color("oklch(100% 0 0)").rgb, rgb(255, 255, 255));
        assert_eq!(color("oklch(62.796% 0.25768 29.234)").rgb, rgb(255, 0, 0));
        assert_eq!(color("oklch(0.62796 0.25768 389.234)").rgb, rgb(255, 0, 0));
        assert_eq!(color("#7846ED").rgb, rgb(0x78, 0x46, 0xED));
        assert_eq!(color("#7846ed").rgb, rgb(0x78, 0x46, 0xED));
    }

    #[test]
    fn what_is_not_a_colour_is_refused() {
        for bad in [
            "",
            "red",
            "#FFF",
            "#GGGGGG",
            "#7846ED00",
            "7846ED",
            "oklch(0.5 0.1)",
            "oklch(0.5 0.1 20 1)",
            "oklch(1.2 0.1 20)",
            "oklch(120% 0.1 20)",
            "oklch(0.5 0.9 20)",
            "oklch(0.5 -0.1 20)",
            "oklch(0.5 0.1 nan)",
            "oklch(0.5 0.1 inf)",
            "oklch(0.5 1e-1 20)",
            "oklch(0.5, 0.1, 20)",
            "rgb(1 2 3)",
            "oklch(0.5 0.1 20",
        ] {
            assert_eq!(parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn a_colour_outside_srgb_keeps_lightness_and_hue() {
        let wanted = Oklch {
            l: 0.7,
            c: 0.4,
            h: 150.0,
        };
        let got = from_rgb(to_rgb(wanted));
        assert!((got.l - wanted.l).abs() < 0.01, "lightness {}", got.l);
        assert!((got.h - wanted.h).abs() < 1.5, "hue {}", got.h);
        assert!(got.c < wanted.c && got.c > 0.15, "chroma {}", got.c);
    }

    #[test]
    fn deriving_keeps_the_base_without_a_rule_and_the_hue_with_one() {
        let base = color("#2470FA");
        assert_eq!(derive(base, None), base.rgb);
        assert_eq!(derive(base, Some(Rule::default())), base.rgb);
        let rule = Rule {
            lightness: Some(0.4),
            chroma: Some(0.5),
            mix: None,
            hue_shift: false,
        };
        let tint = from_rgb(derive(base, Some(rule)));
        assert!((tint.l - 0.4).abs() < 0.01);
        assert!((tint.h - base.lch.h).abs() < 2.0);
        assert!((tint.c - base.lch.c * 0.5).abs() < 0.01);
    }

    #[test]
    fn conversion_is_the_same_on_a_second_run() {
        let once: Vec<Rgb8> = (0..360)
            .map(|h| {
                to_rgb(Oklch {
                    l: 0.7,
                    c: 0.12,
                    h: f64::from(h),
                })
            })
            .collect();
        let again: Vec<Rgb8> = (0..360)
            .map(|h| {
                to_rgb(Oklch {
                    l: 0.7,
                    c: 0.12,
                    h: f64::from(h),
                })
            })
            .collect();
        assert_eq!(once, again);
    }

    /// The 8 built-in chromatic hues of `kits/tympan/kit.toml`.
    const BUILTIN_HUES: &[(&str, &str)] = &[
        ("iris", "#6D37DF"),
        ("orange", "#ED6F14"),
        ("jade", "#00A887"),
        ("blue", "#1E79FF"),
        ("red", "#D02940"),
        ("green", "#247E00"),
        ("pink", "#D446A1"),
        ("cyan", "#008A99"),
    ];

    #[test]
    fn mix_oklab_preserves_endpoints_and_adapts_to_tympan_and_drafting_papers() {
        let themes = [
            ("tympan.light", "#FFFFFF", "oklch(0.24 0.045 270)", 0.10),
            (
                "tympan.dark",
                "oklch(0.19 0.032 270)",
                "oklch(0.95 0.012 275)",
                0.16,
            ),
            ("drafting.light (cream)", "#FBF6EA", "#2B2118", 0.10),
            ("drafting.dark (blueprint)", "#10315C", "#F2F7FF", 0.16),
        ];

        for &(theme, paper_spec, ink_spec, weight) in &themes {
            let paper = color(paper_spec).rgb;
            let ink = color(ink_spec).rgb;
            let paper_l = from_rgb(paper).l;
            for &(name, hex) in BUILTIN_HUES {
                let base = color(hex).rgb;
                assert_eq!(mix_oklab(paper, base, 0.0), paper, "{theme} {name} t=0");
                assert_eq!(mix_oklab(paper, base, 1.0), base, "{theme} {name} t=1");
                assert_eq!(mix_oklab(paper, base, -0.5), paper, "{theme} {name} t<0");
                assert_eq!(mix_oklab(paper, base, 1.5), base, "{theme} {name} t>1");
                assert_eq!(
                    mix_oklab(paper, base, f64::NAN),
                    paper,
                    "{theme} {name} NaN"
                );

                let tint = mix_oklab(paper, base, weight);
                assert_ne!(tint, paper, "{theme} {name}: tint must differ from paper");
                // Lightness moves strictly toward base from paper.
                let tint_l = from_rgb(tint).l;
                let base_l = from_rgb(base).l;
                let expected_l = paper_l + (base_l - paper_l) * weight;
                assert!(
                    (tint_l - expected_l).abs() < 0.015,
                    "{theme} {name}: tint L={tint_l:.4}, expected ~{expected_l:.4}"
                );
                // Near-neutral ink remains comfortably legible on every paper-relative tint.
                let lc = apca_lc(ink, tint).unsigned_abs();
                assert!(
                    lc >= 850,
                    "{theme} {name}: ink on tint L^c={lc} should stay >= 85.0"
                );
            }
        }

        // Cream paper tint stays warmer than white paper tint for the same hue.
        let white = color("#FFFFFF").rgb;
        let cream = color("#FBF6EA").rgb;
        let blue = color("#1E79FF").rgb;
        let on_white = mix_oklab(white, blue, 0.10);
        let on_cream = mix_oklab(cream, blue, 0.10);
        assert_ne!(on_white, on_cream);
        assert!(
            on_cream.r > on_cream.b
                || on_cream.b.saturating_sub(on_cream.r) < on_white.b.saturating_sub(on_white.r)
        );
    }

    #[test]
    fn dark_warm_hue_shift_warms_orange_and_yellow_without_moving_cool_or_light_hues() {
        let orange = color("#ED6F14").lch;
        // Light mode is untouched.
        let light_dark_l = Oklch { l: 0.265, ..orange };
        assert_eq!(hue_shifted(light_dark_l, false), light_dark_l);

        // Dark fill lightness (e.g. Weather mast at L=0.265) shifts orange warmer by ~-10 deg.
        let shifted = hue_shifted(light_dark_l, true);
        let delta = shifted.h - orange.h;
        assert!(
            (-10.01..=-9.5).contains(&delta),
            "dark orange fill should shift ~-10°, got {delta:.2}°"
        );
        assert_eq!(shifted.l, light_dark_l.l);
        assert_eq!(shifted.c, light_dark_l.c);

        // Dark yellow (H=85°) also shifts warmer by -10° at dark fill lightness.
        let dark_yellow = Oklch {
            l: 0.35,
            c: 0.12,
            h: 85.0,
        };
        let shifted_yellow = hue_shifted(dark_yellow, true);
        assert!(
            (shifted_yellow.h - 75.0).abs() < 1e-6,
            "dark yellow should shift to 75°, got {}",
            shifted_yellow.h
        );

        // Bright dark-mode strokes (L >= 0.65) do not shift.
        let bright_orange = Oklch { l: 0.73, ..orange };
        assert!((hue_shifted(bright_orange, true).h - orange.h).abs() < 1e-9);

        // Cool hues and red are untouched even at dark fill lightness.
        for &(name, hex) in BUILTIN_HUES {
            if name == "orange" {
                continue;
            }
            let lch = Oklch {
                l: 0.30,
                ..color(hex).lch
            };
            let after = hue_shifted(lch, true);
            assert!(
                (after.h - lch.h).abs() < 1e-9,
                "{name} (H={:.2}°) should not shift, got {:.2}°",
                lch.h,
                after.h
            );
        }
    }

    #[test]
    fn solid_apca_produces_variant_b_dark_solids_and_legible_light_solids() {
        let dark_themes = [
            (
                "tympan.dark",
                "oklch(0.19 0.032 270)",
                "oklch(0.95 0.012 275)",
            ),
            ("drafting.dark (blueprint)", "#10315C", "#F2F7FF"),
        ];
        for &(theme, paper_spec, ink_spec) in &dark_themes {
            let paper = color(paper_spec).rgb;
            let ink = color(ink_spec).rgb;
            for &(name, hex) in BUILTIN_HUES {
                let base = color(hex).rgb;
                let fill = solid_apca(base, paper, ink);
                let lch = from_rgb(fill);
                assert!(
                    (0.36..=0.48).contains(&lch.l),
                    "{theme} {name}: Variant B lightness must be in 0.36..=0.48, got {:.4}",
                    lch.l
                );
                let lc = apca_lc(ink, fill);
                assert!(
                    lc <= -i32::try_from(APCA_BODY).expect("APCA_BODY fits i32"),
                    "{theme} {name}: ink on dark solid must clear L^c <= -60.0, got {lc}"
                );
                // Must stay chromatic, never crushed to grey.
                assert!(
                    lch.c > 0.05,
                    "{theme} {name}: chroma collapsed to {:.4}",
                    lch.c
                );
            }
        }

        // Dim custom ink forces dark solid lower inside (or below) the band until |L^c| >= 60.
        let dim_paper = color("#0E1322").rgb;
        let dim_ink = color("oklch(0.84 0.01 270)").rgb;
        for &(name, hex) in BUILTIN_HUES {
            let fill = solid_apca(color(hex).rgb, dim_paper, dim_ink);
            let lc = apca_lc(dim_ink, fill);
            assert!(lc <= -600, "dim ink {name}: expected L^c <= -600, got {lc}");
        }

        // Light mode (white and drafting cream): light paper text on solid clears |L^c| >= 60.
        let light_themes = [
            ("tympan.light", "#FFFFFF", "oklch(0.24 0.045 270)"),
            ("drafting.light (cream)", "#FBF6EA", "#2B2118"),
        ];
        for &(theme, paper_spec, ink_spec) in &light_themes {
            let paper = color(paper_spec).rgb;
            let ink = color(ink_spec).rgb;
            for &(name, hex) in BUILTIN_HUES {
                let base = color(hex).rgb;
                let fill = solid_apca(base, paper, ink);
                let lc = apca_lc(paper, fill);
                assert!(
                    lc <= -600,
                    "{theme} {name}: paper on light solid must clear L^c <= -60.0, got {lc}"
                );
            }
        }
    }
}
