//! How a message writes numbers, lengths, areas and lists.

use super::*;

/// The most characters of a label quoted in a message.
pub(super) const QUOTED: usize = 40;

/// An exact number of scene units in decimal, as a source value is written back.
pub(crate) fn number(value: i32) -> String {
    let magnitude = value.unsigned_abs();
    let sign = if value < 0 { "-" } else { "" };
    let whole = magnitude.checked_div(1024).unwrap_or_default();
    let rest = magnitude.checked_rem(1024).unwrap_or_default();
    if rest == 0 {
        return format!("{sign}{whole}");
    }
    // 10^10 / 1024 is whole, so ten places are exact.
    let places = format!("{:010}", u64::from(rest).saturating_mul(9_765_625));
    format!("{sign}{whole}.{}", places.trim_end_matches('0'))
}

/// `hundredths` of a unit in decimal.
pub(super) fn hundredths(value: u64) -> String {
    let whole = value.checked_div(100).unwrap_or_default();
    let rest = value.checked_rem(100).unwrap_or_default();
    if rest == 0 {
        return whole.to_string();
    }
    let places = format!("{rest:02}");
    format!("{whole}.{}", places.trim_end_matches('0'))
}

/// An amount as a message shows it: two places, away from zero. For what is painted, what is
/// needed and what must move.
pub(super) fn up(value: i32) -> String {
    let sign = if value < 0 { "-" } else { "" };
    let amount = u64::from(value.unsigned_abs())
        .saturating_mul(100)
        .div_ceil(1024);
    format!("{sign}{}", hundredths(amount))
}

/// An amount as a message shows it: two places, towards zero. For the room there is.
pub(super) fn down(value: i32) -> String {
    let sign = if value < 0 { "-" } else { "" };
    let amount = u64::from(value.unsigned_abs())
        .saturating_mul(100)
        .checked_div(1024)
        .unwrap_or_default();
    format!("{sign}{}", hundredths(amount))
}

pub(super) fn plural(value: i32, shown: String) -> String {
    let plural = if value == 1024 { "" } else { "s" };
    format!("{shown} unit{plural}")
}

/// An amount needed, painted or to be moved, with its unit.
pub(super) fn units(value: i32) -> String {
    plural(value, up(value))
}

pub(super) fn area(common: Rect) -> String {
    format!(
        "{} x {} unit area",
        up(geom::width(common)),
        up(geom::height(common))
    )
}

/// A text as quoted in a message: one line, cut when long.
pub(super) fn quoted(text: &str) -> String {
    let line = text.replace('\n', " ").replace('"', "'");
    let mut short: String = line.chars().take(QUOTED).collect();
    if short.len() < line.len() {
        short.push_str("...");
    }
    format!("\"{short}\"")
}

/// The message as a sentence: a capital first and a full stop last. No message starts with an
/// id.
pub(super) fn sentence(message: &str) -> String {
    let mut chars = message.chars();
    chars
        .next()
        .into_iter()
        .flat_map(char::to_uppercase)
        .chain(chars)
        .chain(['.'])
        .collect()
}

/// `a`, `a and b`, `a, b and c`.
pub(super) fn listed(parts: &[String]) -> String {
    match parts.split_last() {
        None => String::new(),
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
    }
}
