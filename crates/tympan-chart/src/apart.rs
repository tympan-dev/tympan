//! How far apart two colours look: their distance in `OKLab`, in integers, so that the answer is
//! the same everywhere.

use tympan_model::kit::Rgb8;

/// Each sRGB channel value as linear light, in millionths.
const LINEAR: [u32; 256] = [
    0, 304, 607, 911, 1_214, 1_518, 1_821, 2_125, 2_428, 2_732, 3_035, 3_347, 3_677, 4_025, 4_391,
    4_777, 5_182, 5_605, 6_049, 6_512, 6_995, 7_499, 8_023, 8_568, 9_134, 9_721, 10_330, 10_960,
    11_612, 12_286, 12_983, 13_702, 14_444, 15_209, 15_996, 16_807, 17_642, 18_500, 19_382, 20_289,
    21_219, 22_174, 23_153, 24_158, 25_187, 26_241, 27_321, 28_426, 29_557, 30_713, 31_896, 33_105,
    34_340, 35_601, 36_889, 38_204, 39_546, 40_915, 42_311, 43_735, 45_186, 46_665, 48_172, 49_707,
    51_269, 52_861, 54_480, 56_128, 57_805, 59_511, 61_246, 63_010, 64_803, 66_626, 68_478, 70_360,
    72_272, 74_214, 76_185, 78_187, 80_220, 82_283, 84_376, 86_500, 88_656, 90_842, 93_059, 95_307,
    97_587, 99_899, 102_242, 104_616, 107_023, 109_462, 111_932, 114_435, 116_971, 119_538,
    122_139, 124_772, 127_438, 130_136, 132_868, 135_633, 138_432, 141_263, 144_128, 147_027,
    149_960, 152_926, 155_926, 158_961, 162_029, 165_132, 168_269, 171_441, 174_647, 177_888,
    181_164, 184_475, 187_821, 191_202, 194_618, 198_069, 201_556, 205_079, 208_637, 212_231,
    215_861, 219_526, 223_228, 226_966, 230_740, 234_551, 238_398, 242_281, 246_201, 250_158,
    254_152, 258_183, 262_251, 266_356, 270_498, 274_677, 278_894, 283_149, 287_441, 291_771,
    296_138, 300_544, 304_987, 309_469, 313_989, 318_547, 323_143, 327_778, 332_452, 337_164,
    341_914, 346_704, 351_533, 356_400, 361_307, 366_253, 371_238, 376_262, 381_326, 386_429,
    391_572, 396_755, 401_978, 407_240, 412_543, 417_885, 423_268, 428_690, 434_154, 439_657,
    445_201, 450_786, 456_411, 462_077, 467_784, 473_531, 479_320, 485_150, 491_021, 496_933,
    502_886, 508_881, 514_918, 520_996, 527_115, 533_276, 539_479, 545_724, 552_011, 558_340,
    564_712, 571_125, 577_580, 584_078, 590_619, 597_202, 603_827, 610_496, 617_207, 623_960,
    630_757, 637_597, 644_480, 651_406, 658_375, 665_387, 672_443, 679_542, 686_685, 693_872,
    701_102, 708_376, 715_694, 723_055, 730_461, 737_910, 745_404, 752_942, 760_525, 768_151,
    775_822, 783_538, 791_298, 799_103, 806_952, 814_847, 822_786, 830_770, 838_799, 846_873,
    854_993, 863_157, 871_367, 879_622, 887_923, 896_269, 904_661, 913_099, 921_582, 930_111,
    938_686, 947_307, 955_973, 964_686, 973_445, 982_251, 991_102, 1_000_000,
];

/// The cube root, rounded down.
fn cube_root(v: u128) -> u128 {
    let (mut low, mut high) = (0_u128, 1_u128 << 43);
    while low < high {
        let middle = low.saturating_add(high).saturating_add(1) >> 1;
        if middle.saturating_mul(middle).saturating_mul(middle) <= v {
            low = middle;
        } else {
            high = middle.saturating_sub(1);
        }
    }
    low
}

fn weighed(row: [i64; 3], of: [i64; 3]) -> i64 {
    let [a, b, c] = row;
    let [x, y, z] = of;
    a.saturating_mul(x)
        .saturating_add(b.saturating_mul(y))
        .saturating_add(c.saturating_mul(z))
        .div_euclid(1_000_000)
}

/// `OKLab` of a colour, in millionths.
fn oklab(color: Rgb8) -> [i64; 3] {
    let light = |c: u8| LINEAR.get(usize::from(c)).map_or(0, |&v| i64::from(v));
    let linear = [light(color.r), light(color.g), light(color.b)];
    let cone = |row| {
        let v = u128::try_from(weighed(row, linear)).unwrap_or(0);
        i64::try_from(cube_root(v.saturating_mul(1_000_000_000_000))).unwrap_or(0)
    };
    let cones = [
        cone([412_221, 536_333, 51_446]),
        cone([211_903, 680_700, 107_397]),
        cone([88_302, 281_719, 629_979]),
    ];
    [
        weighed([210_454, 793_618, -4_072], cones),
        weighed([1_977_998, -2_428_592, 450_594], cones),
        weighed([25_904, 782_772, -808_676], cones),
    ]
}

/// The distance in `OKLab` in millionths, rounded down.
#[must_use]
pub(crate) fn millionths(a: Rgb8, b: Rgb8) -> u64 {
    let squared = oklab(a)
        .into_iter()
        .zip(oklab(b))
        .map(|(x, y)| {
            let d = u128::from(x.abs_diff(y));
            d.saturating_mul(d)
        })
        .fold(0_u128, u128::saturating_add);
    u64::try_from(squared.isqrt()).unwrap_or(u64::MAX)
}

/// The distance in `OKLab` times a hundred, in tenths, rounded down.
#[must_use]
pub fn tenths(a: Rgb8, b: Rgb8) -> u32 {
    u32::try_from(millionths(a, b).checked_div(1_000).unwrap_or(0)).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use tympan_model::kit::Rgb8;

    use super::tenths;

    fn rgb(r: u8, g: u8, b: u8) -> Rgb8 {
        Rgb8 { r, g, b }
    }

    #[test]
    fn distances_are_those_of_oklab() {
        // Black to white is a lightness of one.
        let ends = tenths(rgb(0, 0, 0), rgb(255, 255, 255));
        assert!((999..=1000).contains(&ends), "{ends}");
        // Red and green of sRGB, 0.520 apart by the published matrices.
        let far = tenths(rgb(255, 0, 0), rgb(0, 255, 0));
        assert!((519..=521).contains(&far), "{far}");
        assert_eq!(tenths(rgb(30, 121, 255), rgb(30, 121, 255)), 0);
    }
}
