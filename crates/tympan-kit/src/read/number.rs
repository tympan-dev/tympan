//! The numbers of a kit: lengths and factors, held exactly or refused.

use super::faults::Faults;
use super::node::Node;
use toml::Value;
use tympan_model::geom::Insets;

/// Sub-units in one scene unit ([kernel RFC, "Numbers"]): the kernel's `SUBUNITS_PER_UNIT`,
/// repeated because a stage crate does not depend on the kernel.
///
/// [kernel RFC, "Numbers"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-kernel-and-checker.md#numbers
pub(super) const SUBUNITS: i64 = 1024;

/// The largest length a kit may state, in thousandths of a scene unit.
pub(super) const LENGTH_LIMIT_MILLI: i64 = 16_384_000;

/// A number as thousandths, when it has at most three decimal places and a sane size.
pub(super) fn milli_of(value: &Value) -> Option<i64> {
    let milli = if let Value::Integer(whole) = value {
        whole.checked_mul(1000)?
    } else {
        decimal_milli(value.as_float()?)?
    };
    (milli.checked_abs()? <= LENGTH_LIMIT_MILLI).then_some(milli)
}

/// A float as thousandths, read from the shortest decimal that gives it back: what the author
/// wrote. `None` for more than three decimal places, and for what is not a plain number.
pub(super) fn decimal_milli(number: f64) -> Option<i64> {
    let text = format!("{number}");
    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.as_str()),
    };
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    if whole.len() > 9 || fraction.len() > 3 {
        return None;
    }
    let thousandths: i64 = format!("{fraction:0<3}").parse().ok()?;
    let magnitude = whole
        .parse::<i64>()
        .ok()?
        .checked_mul(1000)?
        .checked_add(thousandths)?;
    if negative {
        magnitude.checked_neg()
    } else {
        Some(magnitude)
    }
}

/// Thousandths of a unit as sub-units, when that is exact.
pub(super) fn subunits_of(milli: i64) -> Option<i32> {
    let scaled = milli.checked_mul(SUBUNITS)?;
    if scaled.checked_rem(1000)? != 0 {
        return None;
    }
    i32::try_from(scaled.checked_div(1000)?).ok()
}

pub(super) fn length_of(
    faults: &mut Faults,
    path: &str,
    key: &str,
    value: &Value,
    least: i64,
) -> Option<i32> {
    let length = milli_of(value)
        .filter(|&m| m >= least)
        .and_then(subunits_of);
    if length.is_none() {
        let range = match least {
            i64::MIN => "a length",
            0 => "a length of 0 or more",
            _ => "a length above 0",
        };
        let meant = milli_of(value)
            .filter(|&m| m >= least && subunits_of(m).is_none())
            .and_then(rounded)
            .filter(|&m| m >= least)
            .map_or_else(|| ".".to_owned(), |m| format!("; write `{}`", decimal(m)));
        faults.shape(
            path,
            format!("`{key}` must be {range} in scene units that is a multiple of 0.125{meant}"),
        );
    }
    length
}

/// One to four lengths in the order of CSS: all; vertical, horizontal; top, right, bottom,
/// left.
pub(super) fn insets(faults: &mut Faults, node: Node<'_>, key: &str) -> Option<Insets> {
    let value = node.required(faults, key)?;
    let path = node.path_of(key);
    let values: Vec<&Value> = if let Value::Array(items) = value {
        items.iter().collect()
    } else {
        vec![value]
    };
    let sides: Vec<Option<i32>> = values
        .iter()
        .map(|v| length_of(faults, &path, key, v, 0))
        .collect();
    let sides: Vec<i32> = sides.into_iter().collect::<Option<_>>()?;
    match *sides.as_slice() {
        [all] => Some(Insets {
            top: all,
            right: all,
            bottom: all,
            left: all,
        }),
        [vertical, horizontal] => Some(Insets {
            top: vertical,
            right: horizontal,
            bottom: vertical,
            left: horizontal,
        }),
        [top, right, bottom, left] => Some(Insets {
            top,
            right,
            bottom,
            left,
        }),
        _ => {
            faults.shape(&path, format!("`{key}` takes one, two or four lengths"));
            None
        }
    }
}

/// The multiple of 0.125 nearest to `milli` thousandths, in thousandths.
pub(super) fn rounded(milli: i64) -> Option<i64> {
    milli.checked_add(62)?.div_euclid(125).checked_mul(125)
}

/// Thousandths written as a TOML number.
pub(super) fn decimal(milli: i64) -> String {
    let sign = if milli < 0 { "-" } else { "" };
    let milli = milli.unsigned_abs();
    let whole = milli.checked_div(1000).unwrap_or(0);
    let part = format!("{:03}", milli.checked_rem(1000).unwrap_or(0));
    match part.trim_end_matches('0') {
        "" => format!("{sign}{whole}"),
        part => format!("{sign}{whole}.{part}"),
    }
}

#[cfg(test)]
mod tests {
    use super::{milli_of, subunits_of};
    use toml::Value;

    fn length(value: Value) -> Option<i32> {
        milli_of(&value).and_then(subunits_of)
    }

    #[test]
    fn a_length_is_stored_exactly_or_refused() {
        assert_eq!(length(Value::Integer(17)), Some(17 * 1024));
        assert_eq!(length(Value::Float(0.125)), Some(128));
        assert_eq!(length(Value::Float(-0.25)), Some(-256));
        assert_eq!(length(Value::Float(12.5)), Some(12_800));
        assert_eq!(length(Value::Float(0.875)), Some(896));
        assert_eq!(length(Value::Float(-0.0)), Some(0));
        // Not a whole number of sub-units, or more than three decimal places.
        assert_eq!(length(Value::Float(0.1)), None);
        assert_eq!(length(Value::Float(1.001)), None);
        assert_eq!(length(Value::Float(0.0625)), None);
        // Not a size a figure can have, or not a number.
        assert_eq!(length(Value::Integer(16_385)), None);
        assert_eq!(length(Value::Integer(i64::MAX)), None);
        assert_eq!(length(Value::Float(1e300)), None);
        assert_eq!(length(Value::Float(f64::NAN)), None);
        assert_eq!(length(Value::Float(f64::INFINITY)), None);
        assert_eq!(length(Value::String("12".to_owned())), None);
    }
}
