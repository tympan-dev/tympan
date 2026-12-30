//! How a colour is laid over another: on the sRGB values, as light, and between the two.

use tympan_model::kit::{Rgb8, Stop};

use crate::snapdraw::PIXEL;

/// The em, in pixels, from which light text on dark is mixed wholly as light.
const FULL: i32 = 14;

/// The em, in pixels, at and under which its coverage is raised instead.
const SMALL: i32 = 9;

/// How much the coverage of small light text on dark is raised, in 256ths.
const RAISE: u32 = 144;

/// The light of each sRGB value, from 0 to 65535: the transfer curve of IEC 61966-2-1, to the
/// nearest whole number. A table, so that no byte of a PNG depends on a platform's `powf`.
const LIGHT: [u16; 256] = [
    0, 20, 40, 60, 80, 99, 119, 139, 159, 179, 199, 219, 241, 264, 288, 313, 340, 367, 396, 427,
    458, 491, 526, 562, 599, 637, 677, 718, 761, 805, 851, 898, 947, 997, 1048, 1101, 1156, 1212,
    1270, 1330, 1391, 1453, 1517, 1583, 1651, 1720, 1790, 1863, 1937, 2013, 2090, 2170, 2250, 2333,
    2418, 2504, 2592, 2681, 2773, 2866, 2961, 3058, 3157, 3258, 3360, 3464, 3570, 3678, 3788, 3900,
    4014, 4129, 4247, 4366, 4488, 4611, 4736, 4864, 4993, 5124, 5257, 5392, 5530, 5669, 5810, 5953,
    6099, 6246, 6395, 6547, 6700, 6856, 7014, 7174, 7335, 7500, 7666, 7834, 8004, 8177, 8352, 8528,
    8708, 8889, 9072, 9258, 9445, 9635, 9828, 10022, 10219, 10417, 10619, 10822, 11028, 11235,
    11446, 11658, 11873, 12090, 12309, 12530, 12754, 12980, 13209, 13440, 13673, 13909, 14146,
    14387, 14629, 14874, 15122, 15371, 15623, 15878, 16135, 16394, 16656, 16920, 17187, 17456,
    17727, 18001, 18277, 18556, 18837, 19121, 19407, 19696, 19987, 20281, 20577, 20876, 21177,
    21481, 21787, 22096, 22407, 22721, 23038, 23357, 23678, 24002, 24329, 24658, 24990, 25325,
    25662, 26001, 26344, 26688, 27036, 27386, 27739, 28094, 28452, 28813, 29176, 29542, 29911,
    30282, 30656, 31033, 31412, 31794, 32179, 32567, 32957, 33350, 33745, 34143, 34544, 34948,
    35355, 35764, 36176, 36591, 37008, 37429, 37852, 38278, 38706, 39138, 39572, 40009, 40449,
    40891, 41337, 41785, 42236, 42690, 43147, 43606, 44069, 44534, 45002, 45473, 45947, 46423,
    46903, 47385, 47871, 48359, 48850, 49344, 49841, 50341, 50844, 51349, 51858, 52369, 52884,
    53401, 53921, 54445, 54971, 55500, 56032, 56567, 57105, 57646, 58190, 58737, 59287, 59840,
    60396, 60955, 61517, 62082, 62650, 63221, 63795, 64372, 64952, 65535,
];

/// The first whole number not above `v`, within `[0, 255]`.
pub(super) fn step(v: f32) -> u8 {
    (1..=u8::MAX)
        .take_while(|&n| f32::from(n) <= v)
        .last()
        .unwrap_or(0)
}

/// `value / 255`, to the nearest.
fn over_255(value: u32) -> u32 {
    value.saturating_add(127).checked_div(255).unwrap_or(0)
}

/// The alpha of a pixel of `alpha` once a shape covers `coverage` of it, and the share, in
/// 255ths, the shape's colour has in the pixel's.
pub(super) fn laid_over(alpha: u8, coverage: u8) -> (u8, u8) {
    let (a, c) = (u32::from(alpha), u32::from(coverage));
    let kept = over_255(a.saturating_mul(255_u32.saturating_sub(c)));
    let whole = kept.saturating_add(c).min(255);
    let share = c
        .saturating_mul(255)
        .saturating_add(whole >> 1)
        .checked_div(whole)
        .unwrap_or(0);
    let byte = |v: u32| u8::try_from(v).unwrap_or(u8::MAX);
    (byte(whole), byte(share))
}

pub(super) fn mix(under: u8, over: u8, coverage: u8) -> u8 {
    let kept = u32::from(under).saturating_mul(u32::from(255_u8.saturating_sub(coverage)));
    let added = u32::from(over).saturating_mul(u32::from(coverage));
    u8::try_from(over_255(kept.saturating_add(added))).unwrap_or(u8::MAX)
}

/// Rec. 709 luma of the sRGB values, from 0 to 255.
pub(super) fn luma(c: Rgb8) -> u32 {
    u32::from(c.r)
        .saturating_mul(54)
        .saturating_add(u32::from(c.g).saturating_mul(183))
        .saturating_add(u32::from(c.b).saturating_mul(19))
        >> 8
}

/// The light of an sRGB value.
pub(super) fn light(value: u8) -> u32 {
    LIGHT.get(usize::from(value)).copied().map_or(0, u32::from)
}

/// The sRGB value whose light is nearest to `light`.
fn coded(light: u32) -> u8 {
    let above = LIGHT.partition_point(|&l| u32::from(l) < light).min(255);
    let below = above.saturating_sub(1);
    let off = |n: usize| {
        LIGHT
            .get(n)
            .map_or(u32::MAX, |&l| u32::from(l).abs_diff(light))
    };
    u8::try_from(if off(below) <= off(above) {
        below
    } else {
        above
    })
    .unwrap_or(u8::MAX)
}

/// The coverage of small text of colour `over` on `under`: raised in the middle of its range,
/// where an edge is, in proportion to how much lighter the text is than its ground. A faint
/// pixel between two letters is hardly raised.
pub(super) fn raised(coverage: u8, over: Rgb8, under: Rgb8) -> u8 {
    let lighter = luma(over).saturating_sub(luma(under));
    let a = u32::from(coverage);
    // a + a (255 - a) / 255 * lighter / 255 * RAISE / 256
    let room = over_255(a.saturating_mul(255_u32.saturating_sub(a)));
    let raise = over_255(room.saturating_mul(lighter)).saturating_mul(RAISE) >> 8;
    u8::try_from(a.saturating_add(raise)).unwrap_or(u8::MAX)
}

/// How far text of an em of `size`, in 1024ths of a pixel, is mixed as light when it is
/// lighter than its ground, in 256ths: all the way from [`FULL`] pixels up, not at all at
/// [`SMALL`] and under, and in proportion between.
pub(super) fn as_light(size: i32) -> u32 {
    let span = FULL.saturating_sub(SMALL).saturating_mul(PIXEL);
    let past = size
        .saturating_sub(SMALL.saturating_mul(PIXEL))
        .clamp(0, span);
    let share = past.saturating_mul(256).checked_div(span).unwrap_or(256);
    u32::try_from(share).unwrap_or(256)
}

/// One channel mixed as light: the text covers what its outline covers.
pub(super) fn mix_light(under: u8, over: u8, coverage: u8) -> u8 {
    let cover = u32::from(coverage);
    let kept = light(under).saturating_mul(255_u32.saturating_sub(cover));
    let added = light(over).saturating_mul(cover);
    coded(over_255(kept.saturating_add(added)))
}

/// Composites `over` onto `under` with `coverage` (`0..=255`) in linear sRGB light via [`LIGHT`].
///
/// Blending anti-aliased vector edges in linear light preserves physical energy across diagonal
/// lines and curved bends, avoiding the sRGB gamma darkening that thins light strokes on dark
/// grounds.
#[must_use]
pub fn blend_linear(under: Rgb8, over: Rgb8, coverage: u8) -> Rgb8 {
    Rgb8 {
        r: mix_light(under.r, over.r, coverage),
        g: mix_light(under.g, over.g, coverage),
        b: mix_light(under.b, over.b, coverage),
    }
}

/// A pixel of text lighter than its ground: between the mix of small type, on the sRGB values
/// with a raised coverage, and the mix as light, `share` 256ths of the way to the second.
pub(super) fn light_text(under: Rgb8, over: Rgb8, coverage: u8, share: u32) -> Rgb8 {
    let share = share.min(256);
    let small = raised(coverage, over, under);
    let channel = |under: u8, over: u8| {
        let both = u32::from(mix(under, over, small))
            .saturating_mul(256_u32.saturating_sub(share))
            .saturating_add(u32::from(mix_light(under, over, coverage)).saturating_mul(share));
        u8::try_from(both.saturating_add(128) >> 8).unwrap_or(u8::MAX)
    };
    Rgb8 {
        r: channel(under.r, over.r),
        g: channel(under.g, over.g),
        b: channel(under.b, over.b),
    }
}

/// The alpha that light text of `coverage` has where its paper is left out: the one with which a
/// viewer, who mixes the sRGB values, gets on that paper what [`light_text`] paints there.
pub(super) fn weighed(paper: Rgb8, over: Rgb8, coverage: u8, share: u32) -> u8 {
    let mixed = light_text(paper, over, coverage, share);
    let channels = [
        (paper.r, mixed.r, over.r),
        (paper.g, mixed.g, over.g),
        (paper.b, mixed.b, over.b),
    ];
    // Of the channel that differs most, which tells it most finely.
    let (from, at, to) = channels
        .into_iter()
        .max_by_key(|(from, _, to)| from.abs_diff(*to))
        .unwrap_or((0, coverage, u8::MAX));
    let whole = u32::from(from.abs_diff(to)).max(1);
    let part = u32::from(from.abs_diff(at)).saturating_mul(255);
    let nearest = part.saturating_add(whole >> 1).checked_div(whole);
    u8::try_from(nearest.unwrap_or(255)).unwrap_or(u8::MAX)
}

/// The colour of a gradient at `t`.
pub(super) fn stop_colour(stops: &[Stop<Rgb8>], t: f32) -> Rgb8 {
    let at = |s: &Stop<Rgb8>| f32::from(s.at) / 1024.0;
    let Some(first) = stops.first() else {
        return Rgb8 { r: 0, g: 0, b: 0 };
    };
    let mut before = first;
    for stop in stops {
        if at(stop) >= t {
            let span = at(stop) - at(before);
            let share = if span > 0.0 {
                ((t - at(before)) / span).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let share = step(share * 255.0 + 0.5);
            return Rgb8 {
                r: mix(before.color.r, stop.color.r, share),
                g: mix(before.color.g, stop.color.g, share),
                b: mix(before.color.b, stop.color.b, share),
            };
        }
        before = stop;
    }
    before.color
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_of_light_is_the_srgb_curve() {
        for (value, &listed) in (0_u8..=255).zip(&LIGHT) {
            let c = f64::from(value) / 255.0;
            if c <= 0.040_45 {
                let off = (c / 12.92 * 65_535.0 - f64::from(listed)).abs();
                assert!(off <= 0.5 + 1e-6, "{value}: {listed}");
            } else {
                // The light is ((c + 0.055) / 1.055) to the power 2.4, so its fifth power is
                // the twelfth of that base: whole powers, the same on every machine. The
                // listed number is the nearest when the base lies between those of the two
                // halves beside it.
                let base = ((c + 0.055) / 1.055).powi(12);
                let below = ((f64::from(listed) - 0.5) / 65_535.0).powi(5);
                let above = ((f64::from(listed) + 0.5) / 65_535.0).powi(5);
                assert!(
                    below * (1.0 - 1e-9) <= base && base <= above * (1.0 + 1e-9),
                    "{value}: {listed}"
                );
            }
            // Every value has its own light, so the way back is exact.
            assert_eq!(coded(light(value)), value);
        }
        assert_eq!((coded(0), coded(u32::MAX)), (0, 255));
        // Half the light of white is 188, not 128.
        assert_eq!(coded(65_535 / 2), 188);
    }

    #[test]
    fn the_share_mixed_as_light_goes_by_the_size_of_the_type() {
        let at = |pixels: i32| as_light(pixels * PIXEL);
        assert_eq!([0, 6, 9].map(at), [0, 0, 0]);
        assert_eq!([14, 17, 400].map(at), [256, 256, 256]);
        // 8.9 pixels, a 14 unit label of a figure shown at 0.64, and 11.5 between the two.
        assert_eq!(as_light(9114), 0);
        assert_eq!(as_light(11 * PIXEL + PIXEL / 2), 128);
        assert!((9..14).all(|pixels| at(pixels) < at(pixels + 1)));
        assert_eq!(as_light(i32::MIN), 0);
    }

    const WHITE: Rgb8 = Rgb8 {
        r: 255,
        g: 255,
        b: 255,
    };
    const BLACK: Rgb8 = Rgb8 { r: 0, g: 0, b: 0 };

    #[test]
    fn light_text_is_mixed_between_the_two_rules() {
        // White on black, half covered: 128 on the sRGB values, 188 as light.
        assert_eq!(mix(0, 255, 128), 128);
        assert_eq!(mix_light(0, 255, 128), 188);
        // Small type: the coverage raised by 144/256 of a quarter, and nothing else.
        assert_eq!(raised(128, WHITE, BLACK), 164);
        assert_eq!(light_text(BLACK, WHITE, 128, 0).g, mix(0, 255, 164));
        assert_eq!(light_text(BLACK, WHITE, 128, 256).g, 188);
        assert_eq!(light_text(BLACK, WHITE, 128, 128).g, 176);
        // A faint pixel between two letters: 26 as it is, 38 raised, 90 as light.
        assert_eq!(light_text(BLACK, WHITE, 26, 0).g, 38);
        assert_eq!(light_text(BLACK, WHITE, 26, 256).g, 90);
        let pale = Rgb8 {
            r: 230,
            g: 200,
            b: 90,
        };
        let deep = Rgb8 {
            r: 20,
            g: 30,
            b: 60,
        };
        for share in [0, 100, 256, 1000] {
            // Nothing covered is the ground and all covered is the text.
            assert_eq!(light_text(deep, pale, 0, share), deep);
            assert_eq!(light_text(deep, pale, 255, share), pale);
            // More coverage is never further from the text, and never under the sRGB mix.
            let off = |coverage| light_text(deep, pale, coverage, share).g.abs_diff(pale.g);
            assert!((0..255).all(|coverage| off(coverage + 1) <= off(coverage)));
            assert!(
                (0..=255).all(|coverage| light_text(deep, pale, coverage, share).g
                    >= mix(deep.g, pale.g, coverage))
            );
        }
    }

    /// Light type without its paper: over that paper a viewer gets what the opaque picture has.
    #[test]
    fn light_type_keeps_its_weight_without_its_paper() {
        let paper = Rgb8 {
            r: 14,
            g: 19,
            b: 34,
        };
        for share in [0, 100, 256] {
            for coverage in 0..=255 {
                let alpha = weighed(paper, WHITE, coverage, share);
                let opaque = light_text(paper, WHITE, coverage, share);
                assert!(alpha >= coverage);
                assert!(mix(paper.r, 255, alpha).abs_diff(opaque.r) <= 1);
                assert!(mix(paper.b, 255, alpha).abs_diff(opaque.b) <= 12);
            }
            let ends = [0, 255].map(|coverage| weighed(paper, WHITE, coverage, share));
            assert_eq!(ends, [0, 255]);
        }
        // Clear, then half covered, then half of what is left.
        assert_eq!(laid_over(0, 128), (128, 255));
        assert_eq!(laid_over(128, 128), (192, 170));
        assert_eq!(laid_over(0, 0), (0, 0));
    }

    #[test]
    fn blend_linear_preserves_light_energy_and_avoids_srgb_gamma_darkening() {
        let dark_paper = Rgb8 {
            r: 0x0E,
            g: 0x13,
            b: 0x22,
        };
        let strokes = [
            WHITE,
            Rgb8 {
                r: 0x7C,
                g: 0xAE,
                b: 0xFF,
            }, // dark blue
            Rgb8 {
                r: 0xED,
                g: 0x6F,
                b: 0x14,
            }, // orange
        ];
        for stroke in strokes {
            assert_eq!(blend_linear(dark_paper, stroke, 0), dark_paper);
            assert_eq!(blend_linear(dark_paper, stroke, 255), stroke);
            assert_eq!(blend_linear(stroke, stroke, 128), stroke);

            // At 50% coverage on dark paper, linear blending retains ~50% linear light energy,
            // whereas sRGB blending suffers severe gamma darkening.
            let lin = blend_linear(dark_paper, stroke, 128);
            let srgb = Rgb8 {
                r: mix(dark_paper.r, stroke.r, 128),
                g: mix(dark_paper.g, stroke.g, 128),
                b: mix(dark_paper.b, stroke.b, 128),
            };
            let energy = |c: Rgb8| light(c.r) + light(c.g) + light(c.b);
            let target = (energy(dark_paper) + energy(stroke)) / 2;
            assert!(
                energy(lin).abs_diff(target) <= 800,
                "linear blend energy {} should track physical midpoint {target}",
                energy(lin)
            );
            assert!(
                energy(lin) > energy(srgb) + 10_000,
                "linear blend ({}) should beat gamma-darkened sRGB ({})",
                energy(lin),
                energy(srgb)
            );

            // Every channel moves monotonically toward `stroke` as coverage increases.
            for c in 0_u8..255 {
                let a = blend_linear(dark_paper, stroke, c);
                let b = blend_linear(dark_paper, stroke, c + 1);
                assert!(
                    b.r.abs_diff(stroke.r) <= a.r.abs_diff(stroke.r)
                        && b.g.abs_diff(stroke.g) <= a.g.abs_diff(stroke.g)
                        && b.b.abs_diff(stroke.b) <= a.b.abs_diff(stroke.b),
                    "non-monotonic channel at coverage {c}: {a:?} -> {b:?} toward {stroke:?}"
                );
            }
        }
    }
}
