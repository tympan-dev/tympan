//! Exact numbers: from the written digits to a count of 1024ths, or a refusal. No float.

#[cfg(test)]
use tympan_model::refined::{NonNegSubUnits, PositiveSubUnits};

/// Sub-units to a scene unit (and to one millimetre or point of a target).
const SCALE: i128 = 1024;
/// The largest magnitude of a length, in scene units: the kernel's largest canvas.
pub(crate) const LIMIT_UNITS: i128 = 65_536;

/// Why a number cannot be held.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Refusal {
    /// `inf`, `nan` or not a number.
    NotANumber,
    /// More than three decimal places.
    Places,
    /// Not a whole number of 1024ths: with three places, not a multiple of 0.125.
    Inexact,
    /// Beyond [`LIMIT_UNITS`].
    TooLarge,
}

impl Refusal {
    /// The rest of a sentence that begins with the value.
    pub(crate) fn explain(self, text: &str) -> String {
        match self {
            Refusal::NotANumber => "is not a number that can be used".to_owned(),
            Refusal::Places => format!(
                "has more than three decimal places; use a multiple of 0.125{}",
                neighbours(text)
            ),
            Refusal::Inexact => format!(
                "cannot be held exactly (sizes are 1/1024ths); use a multiple of 0.125{}",
                neighbours(text)
            ),
            Refusal::TooLarge => format!("is out of range; the limit is {LIMIT_UNITS}"),
        }
    }
}

/// `, such as 85.5 or 85.625`: the multiples of 0.125 on both sides of a plain decimal.
fn neighbours(text: &str) -> String {
    let unsigned = text.trim_start_matches(['+', '-']);
    let sign = if text.starts_with('-') { "-" } else { "" };
    let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    let digits: String = fraction.chars().chain("000000".chars()).take(6).collect();
    let (Ok(whole), Ok(millionths)) = (whole.parse::<u32>(), digits.parse::<u32>()) else {
        return String::new();
    };
    let below = u64::from(millionths.saturating_div(125_000));
    let eighths = u64::from(whole).saturating_mul(8).saturating_add(below);
    let show = |n: u64| {
        let rest = n.rem_euclid(8).saturating_mul(125);
        let text = format!("{}.{rest:03}", n.saturating_div(8));
        format!("{sign}{}", text.trim_end_matches('0').trim_end_matches('.'))
    };
    let (a, b) = (show(eighths), show(eighths.saturating_add(1)));
    format!(", such as {a} or {b}")
}

/// A TOML decimal (underscores already removed, as the parser gives it) in 1024ths.
pub(crate) fn decimal(text: &str) -> Result<i32, Refusal> {
    let (negative, unsigned) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    let (mantissa, exponent) = match unsigned.split_once(['e', 'E']) {
        Some((m, e)) => (m, Some(e)),
        None => (unsigned, None),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let all_digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if whole.is_empty() || !all_digits(whole) || !all_digits(fraction) {
        return Err(Refusal::NotANumber);
    }
    // A power beyond this is far out of range or far below a 1024th either way.
    let power = match exponent {
        None => 0,
        Some(e) => match e.parse::<i64>() {
            Ok(p) => p.clamp(-1_000_000_000, 1_000_000_000),
            Err(_) if e.starts_with('-') => -1_000_000_000,
            Err(_) => 1_000_000_000,
        },
    };
    let digits = format!("{whole}{fraction}");
    let significant = digits.trim_start_matches('0');
    let trimmed = significant.trim_end_matches('0');
    if trimmed.is_empty() {
        return Ok(0);
    }
    let length = |s: &str| i64::try_from(s.len()).unwrap_or(i64::MAX);
    // The value is `trimmed * 10^ten`.
    let ten = power
        .saturating_sub(length(fraction))
        .saturating_add(length(significant).saturating_sub(length(trimmed)));
    if ten < -3 {
        return Err(Refusal::Places);
    }
    if length(trimmed).saturating_add(ten) > 6 {
        return Err(Refusal::TooLarge);
    }
    // At most nine digits are left.
    let value: i128 = trimmed.parse().ok().ok_or(Refusal::TooLarge)?;
    let scaled = value.saturating_mul(SCALE);
    let power = 10i128.saturating_pow(u32::try_from(ten.unsigned_abs()).unwrap_or(u32::MAX));
    let subunits = if ten >= 0 {
        scaled.saturating_mul(power)
    } else if scaled.checked_rem(power) == Some(0) {
        scaled.checked_div(power).ok_or(Refusal::Inexact)?
    } else {
        return Err(Refusal::Inexact);
    };
    if subunits > LIMIT_UNITS.saturating_mul(SCALE) {
        return Err(Refusal::TooLarge);
    }
    let signed = if negative {
        subunits.saturating_neg()
    } else {
        subunits
    };
    i32::try_from(signed).ok().ok_or(Refusal::TooLarge)
}

/// A TOML integer of any radix in 1024ths.
pub(crate) fn integer(digits: &str, radix: u32) -> Result<i32, Refusal> {
    let value = i128::from_str_radix(digits, radix)
        .ok()
        .ok_or(Refusal::TooLarge)?;
    if value.unsigned_abs() > LIMIT_UNITS.unsigned_abs() {
        return Err(Refusal::TooLarge);
    }
    i32::try_from(value.saturating_mul(SCALE))
        .ok()
        .ok_or(Refusal::TooLarge)
}

/// Parses a non-negative TOML decimal into a [`NonNegSubUnits`] refinement.
#[cfg(test)]
pub(crate) fn decimal_non_neg(text: &str) -> Result<NonNegSubUnits, Refusal> {
    let raw = decimal(text)?;
    NonNegSubUnits::try_new(raw).ok_or(Refusal::TooLarge)
}

/// Parses a strictly positive TOML decimal into a [`PositiveSubUnits`] refinement.
#[cfg(test)]
pub(crate) fn decimal_positive(text: &str) -> Result<PositiveSubUnits, Refusal> {
    let raw = decimal(text)?;
    PositiveSubUnits::try_new(raw).ok_or(Refusal::TooLarge)
}

#[cfg(test)]
mod tests {
    use super::{Refusal, decimal, integer};

    #[test]
    fn decimals_are_exact_or_refused() {
        assert_eq!(decimal("1.5"), Ok(1536));
        assert_eq!(decimal("12.125"), Ok(12416));
        assert_eq!(decimal("-12.125"), Ok(-12416));
        assert_eq!(decimal("+0.0"), Ok(0));
        assert_eq!(decimal("1.5000000"), Ok(1536));
        assert_eq!(decimal("125e-3"), Ok(128));
        assert_eq!(decimal("1e3"), Ok(1_024_000));
        assert_eq!(decimal("65536.0"), Ok(65_536 * 1024));
        assert_eq!(decimal("0.001"), Err(Refusal::Inexact));
        assert_eq!(decimal("0.0625"), Err(Refusal::Places));
        assert_eq!(decimal("1.00000000000000000000001"), Err(Refusal::Places));
        assert_eq!(decimal("65536.125"), Err(Refusal::TooLarge));
        assert_eq!(decimal("1e999999999999999999999"), Err(Refusal::TooLarge));
        assert_eq!(decimal("1e-999999999999999999999"), Err(Refusal::Places));
        assert_eq!(decimal("0e999999999999999999999"), Ok(0));
        assert_eq!(decimal("inf"), Err(Refusal::NotANumber));
        assert_eq!(decimal("nan"), Err(Refusal::NotANumber));
        assert_eq!(decimal(&"9".repeat(100_000)), Err(Refusal::TooLarge));
    }

    #[test]
    fn integers_of_any_radix() {
        assert_eq!(integer("1F", 16), Ok(31 * 1024));
        assert_eq!(integer("-3", 10), Ok(-3072));
        assert_eq!(integer("65537", 10), Err(Refusal::TooLarge));
        assert_eq!(integer(&"9".repeat(60), 10), Err(Refusal::TooLarge));
    }

    #[test]
    fn a_refusal_names_the_neighbours() {
        assert!(
            Refusal::Inexact
                .explain("85.6")
                .ends_with("such as 85.5 or 85.625")
        );
        assert!(
            Refusal::Inexact
                .explain("-0.1")
                .ends_with("such as -0 or -0.125")
        );
    }

    #[test]
    fn refined_decimal_constructors_enforce_sign_and_bounds() {
        use super::{decimal_non_neg, decimal_positive};
        use tympan_model::refined::{NonNegSubUnits, PositiveSubUnits};

        assert_eq!(decimal_non_neg("0"), Ok(NonNegSubUnits::lit::<0>()));
        assert_eq!(decimal_non_neg("1.5").unwrap().get(), 1536);
        assert_eq!(decimal_non_neg("-1"), Err(Refusal::TooLarge));

        assert_eq!(decimal_positive("0"), Err(Refusal::TooLarge));
        assert_eq!(decimal_positive("1"), Ok(PositiveSubUnits::lit::<1024>()));
        assert_eq!(decimal_positive("-0.5"), Err(Refusal::TooLarge));
    }
}
