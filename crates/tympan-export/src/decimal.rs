//! Exact decimals, written with integers only: no float ever reaches the bytes ([export RFC,
//! "SVG"]). Exhaustively roundtrip-tested over all `0..=65536 * 1024` sub-units (replacing T7,
//! [settled rules RFC]).
//!
//! [export RFC, "SVG"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md#svg
//! [settled rules RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-settled-rules-in-the-kernel.md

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

    /// Parses an exact decimal string back into 1/1024ths of a unit using integer arithmetic only.
    fn parse_subunits(text: &str) -> Option<i32> {
        let (neg, rest) = match text.strip_prefix('-') {
            Some(r) => (true, r),
            None => (false, text),
        };
        if rest.is_empty() {
            return None;
        }
        let (whole_str, frac_str) = match rest.split_once('.') {
            Some((w, f)) => {
                if f.is_empty() || f.len() > 10 || f.ends_with('0') {
                    return None;
                }
                (w, f)
            }
            None => (rest, ""),
        };
        if whole_str.is_empty() || (whole_str.len() > 1 && whole_str.starts_with('0')) {
            return None;
        }
        let whole: u64 = whole_str.parse().ok()?;
        let frac_e10: u64 = if frac_str.is_empty() {
            0
        } else {
            let mut val: u64 = frac_str.parse().ok()?;
            for _ in frac_str.len()..10 {
                val = val.checked_mul(10)?;
            }
            val
        };
        if !frac_e10.is_multiple_of(SUBUNIT_E10) {
            return None;
        }
        let subunits_part = frac_e10 / SUBUNIT_E10;
        let magnitude = whole.checked_mul(UNIT)?.checked_add(subunits_part)?;
        if neg {
            if magnitude == 0 {
                return None;
            }
            i32::try_from(-i64::try_from(magnitude).ok()?).ok()
        } else {
            i32::try_from(magnitude).ok()
        }
    }

    #[test]
    fn decimal_roundtrips_boundaries_and_all_subunits_of_a_unit() {
        let limit = 65_536 * 1024_i32;
        for n in 0..=2048_i32 {
            assert_eq!(parse_subunits(&decimal(n)), Some(n), "n={n}");
            assert_eq!(parse_subunits(&decimal(-n)), Some(-n), "n=-{n}");
        }
        for n in (limit - 2048)..=limit {
            assert_eq!(parse_subunits(&decimal(n)), Some(n), "n={n}");
            assert_eq!(parse_subunits(&decimal(-n)), Some(-n), "n=-{n}");
        }
        assert_eq!(parse_subunits(&decimal(i32::MAX)), Some(i32::MAX));
        assert_eq!(parse_subunits(&decimal(i32::MIN)), Some(i32::MIN));
    }

    /// Exhaustive roundtrip over all `0..=65536 * 1024` sub-units and their negatives
    /// (replaces Lean T7; run in release mode by `scripts/proofs`).
    #[test]
    #[ignore = "exhaustive over 67M sub-units; run in release mode via scripts/proofs"]
    fn decimal_roundtrip_exhaustive() {
        const MAX: i32 = 65_536 * 1024;
        const THREADS: i32 = 8;
        let chunk = (MAX / THREADS) + 1;
        std::thread::scope(|scope| {
            for t in 0..THREADS {
                let start = t * chunk;
                let end = ((t + 1) * chunk - 1).min(MAX);
                scope.spawn(move || {
                    for n in start..=end {
                        let s = decimal(n);
                        assert_eq!(parse_subunits(&s), Some(n), "failed at +{n}: {s}");
                        if n > 0 {
                            let neg = decimal(-n);
                            assert_eq!(
                                neg.strip_prefix('-'),
                                Some(s.as_str()),
                                "sign mismatch at -{n}: {neg} vs {s}"
                            );
                            assert_eq!(parse_subunits(&neg), Some(-n), "failed at -{n}: {neg}");
                        }
                    }
                });
            }
        });
    }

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
