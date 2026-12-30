//! Lengths as the sentences of a report say them.

use tympan_kernel::SUBUNITS_PER_UNIT;

use crate::block::to_i32;

/// A length the figure states, in scene units, as it was written.
pub(crate) fn written(subunits: i64) -> String {
    let exact = f64::from(to_i32(subunits)) / f64::from(SUBUNITS_PER_UNIT);
    format!("{exact}")
}

/// A length that is needed, painted or to be moved, for a sentence: two places at most, away
/// from zero, so that doing what the message says is enough.
pub(crate) fn needed(subunits: i64) -> String {
    places(subunits, |hundredths| hundredths.div_ceil(PER_UNIT))
}

/// A length there is, for a sentence: two places at most, towards zero, so that no more is
/// promised than there is.
pub(crate) fn there(subunits: i64) -> String {
    places(subunits, |hundredths| {
        hundredths.checked_div(PER_UNIT).unwrap_or_default()
    })
}

const PER_UNIT: u64 = 1024;

/// `subunits` in units, its hundredths rounded by `round` from hundredths of sub-units.
fn places(subunits: i64, round: impl Fn(u64) -> u64) -> String {
    let amount = round(subunits.unsigned_abs().saturating_mul(100));
    let sign = if subunits < 0 && amount > 0 { "-" } else { "" };
    let whole = amount.checked_div(100).unwrap_or_default();
    let rest = amount.checked_rem(100).unwrap_or_default();
    if rest == 0 {
        return format!("{sign}{whole}");
    }
    let digits = format!("{rest:02}");
    format!("{sign}{whole}.{}", digits.trim_end_matches('0'))
}

#[cfg(test)]
mod tests {
    use super::{needed, there, written};

    #[test]
    fn a_sentence_rounds_needs_up_and_room_down() {
        // 72 units and one sub-unit, and 3.125 units.
        assert_eq!(
            (needed(73_729), there(73_729)),
            ("72.01".into(), "72".into())
        );
        assert_eq!((needed(3200), there(3200)), ("3.13".into(), "3.12".into()));
        assert_eq!((needed(-1), there(-1)), ("-0.01".into(), "0".into()));
        assert_eq!(written(3200), "3.125");
    }
}
