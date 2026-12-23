//! Exact decimals, written with integers only: no float ever reaches the bytes ([export RFC,
//! "SVG"]). Candidates for the kernel later (T7, `decimal_roundtrip`).
//!
//! [export RFC, "SVG"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md#svg

/// Sub-units in a scene unit.
const UNIT: u64 = 1024;

/// One sub-unit in units of the tenth decimal place: `10^10 / 1024`, which is exact.
const SUBUNIT_E10: u64 = 9_765_625;

/// The most decimal places of a glyph's scale.
const SCALE_PLACES: usize = 20;

/// Quotient and remainder; both zero for a zero divisor, which no caller passes.
fn divide(a: u64, b: u64) -> (u64, u64) {
    (a.checked_div(b).unwrap_or(0), a.checked_rem(b).unwrap_or(0))
}

/// A length in sub-units as exact scene units, trailing zeros removed: 1536 is `"1.5"`.
#[must_use]
pub fn decimal(subunits: i32) -> String {
    let magnitude = u64::from(subunits.unsigned_abs());
    let sign = if subunits < 0 { "-" } else { "" };
    let (whole, rest) = divide(magnitude, UNIT);
    let part = rest.saturating_mul(SUBUNIT_E10);
    if part == 0 {
        return format!("{sign}{whole}");
    }
    let places = format!("{part:010}");
    format!("{sign}{whole}.{}", places.trim_end_matches('0'))
}

/// The scene units one font unit covers, `size / (1024 * upem)`, to twenty places rounded
/// towards zero. It is exact when `upem` is a power of two, and otherwise within `10^-20`,
/// far below what a viewer's arithmetic keeps.
#[must_use]
pub(crate) fn font_scale(size: i32, upem: u16) -> String {
    let divisor = u64::from(upem.max(1)).saturating_mul(UNIT);
    let magnitude = u64::from(size.unsigned_abs());
    let sign = if size < 0 { "-" } else { "" };
    let (whole, mut rest) = divide(magnitude, divisor);
    let mut places = String::new();
    while rest != 0 && places.len() < SCALE_PLACES {
        let (digit, left) = divide(rest.saturating_mul(10), divisor);
        places.extend(char::from_digit(u32::try_from(digit).unwrap_or(0), 10));
        rest = left;
    }
    let places = places.trim_end_matches('0');
    let point = if places.is_empty() { "" } else { "." };
    format!("{sign}{whole}{point}{places}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_scales_are_long_divisions() {
        assert_eq!(font_scale(14 * 1024, 2048), "0.0068359375");
        assert_eq!(font_scale(14 * 1024, 1000), "0.014");
        assert_eq!(font_scale(1024, 1), "1");
        assert_eq!(font_scale(0, 1000), "0");
        assert_eq!(font_scale(1024, 3), "0.33333333333333333333");
        // A font that claims no units per em must not divide by zero.
        assert_eq!(font_scale(2048, 0), "2");
    }
}
