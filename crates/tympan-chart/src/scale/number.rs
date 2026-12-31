//! Positions, ticks and axis ends of numbers.

use tympan_model::chart::{Number, XColumn};

/// Where `value` of `[low, high]` falls on `length` sub-units, rounded half up. `None` when
/// the arithmetic does not fit, which the range of a [`Number`] rules out for a canvas.
#[must_use]
pub fn along(value: i128, low: i128, high: i128, length: i32) -> Option<i32> {
    let span = high.checked_sub(low)?;
    if span <= 0 {
        return Some(length >> 1);
    }
    let twice = value
        .checked_sub(low)?
        .checked_mul(i128::from(length))?
        .checked_mul(2)?
        .checked_add(span)?;
    i32::try_from(twice.div_euclid(span.checked_mul(2)?)).ok()
}

/// What every step of an axis is a multiple of: one where every value on the axis is whole, so
/// that its ticks are whole too, and else the finest part of a [`Number`].
#[must_use]
pub fn grain(values: impl IntoIterator<Item = i128>) -> i128 {
    let one = Number::ONE.parts();
    let whole = |v: i128| v.checked_rem(one) == Some(0);
    if values.into_iter().all(whole) {
        one
    } else {
        1
    }
}

/// The smallest of 1, 2, 2.5 and 5 times a power of ten that is a multiple of `grain` and divides
/// `[low, high]`, widened to its multiples where an end is free, into at most `most` steps.
#[must_use]
pub fn step(
    (low, high): (i128, i128),
    free_low: bool,
    free_high: bool,
    most: i128,
    grain: i128,
) -> i128 {
    let mut ten = 1_i128;
    loop {
        for tenths in [10, 20, 25, 50] {
            let product = ten.saturating_mul(tenths);
            if product.rem_euclid(10) != 0 {
                continue;
            }
            let step = product.div_euclid(10).max(1);
            if step.checked_rem(grain) != Some(0) {
                continue;
            }
            let from = if free_low {
                low.div_euclid(step).saturating_mul(step)
            } else {
                low
            };
            let to = if free_high {
                up(high, step).saturating_mul(step)
            } else {
                high
            };
            if up(to.saturating_sub(from), step) <= most.max(1) {
                return step;
            }
        }
        // A range is below 10^26 units, so the loop ends long before this does.
        ten = ten.saturating_mul(10);
        if ten >= i128::MAX.div_euclid(100) {
            return ten;
        }
    }
}

/// `n / d` rounded up, for `d > 0`.
#[must_use]
pub fn up(n: i128, d: i128) -> i128 {
    n.saturating_neg()
        .checked_div_euclid(d)
        .unwrap_or(0)
        .saturating_neg()
}

/// The step of a linear value axis: [`step`] into `most`, unless a stated end is no multiple of that.
/// Then the largest smaller one of 1, 2, 2.5 and 5 times a power of ten that both stated ends are
/// multiples of, in no more steps than `fit`, so that the last label is at the plot's edge. Where
/// there is none, the usual step stands, and the plot runs on past its last label.
#[must_use]
pub fn axis_step(
    (low, high): (i128, i128),
    stated_low: bool,
    stated_high: bool,
    most: i128,
    fit: i128,
    grain: i128,
) -> i128 {
    let usual = step((low, high), !stated_low, !stated_high, most, grain);
    let holds = |step: i128| {
        let on = |stated: bool, end: i128| !stated || end.checked_rem(step) == Some(0);
        on(stated_low, low) && on(stated_high, high)
    };
    if holds(usual) {
        return usual;
    }
    let mut found = usual;
    let mut ten = 1_i128;
    while ten <= usual.saturating_mul(10) {
        for tenths in [10, 20, 25, 50] {
            let product = ten.saturating_mul(tenths);
            let next = product.div_euclid(10);
            if product.rem_euclid(10) != 0
                || next >= usual
                || next.checked_rem(grain) != Some(0)
                || !holds(next)
            {
                continue;
            }
            let from = if stated_low {
                low
            } else {
                low.div_euclid(next.max(1)).saturating_mul(next)
            };
            let to = if stated_high {
                high
            } else {
                up(high, next).saturating_mul(next)
            };
            if up(to.saturating_sub(from), next) <= fit {
                found = next;
            }
        }
        ten = ten.saturating_mul(10);
    }
    found
}

/// The multiples of `step` within `[low, high]`.
#[must_use]
pub fn multiples(low: i128, high: i128, step: i128) -> Vec<i128> {
    let mut all = Vec::new();
    let mut at = up(low, step).saturating_mul(step);
    while at <= high && all.len() < 64 {
        all.push(at);
        at = at.saturating_add(step);
    }
    all
}

/// The base 2 logarithm of a count above zero, with 32 bits after the point, by repeated
/// squaring of the mantissa: integers only, so the same bytes everywhere. Zero or less gives
/// zero; an axis holds none.
#[must_use]
pub fn log(value: i128) -> i128 {
    let Ok(v) = u128::try_from(value) else {
        return 0;
    };
    let Some(whole) = v.checked_ilog2() else {
        return 0;
    };
    // The mantissa with 62 bits after the point: in [1, 2).
    let mut mantissa = if whole > 62 {
        v >> whole.saturating_sub(62)
    } else {
        v << 62_u32.saturating_sub(whole)
    };
    let mut fraction = 0_i128;
    for _ in 0..32 {
        mantissa = mantissa.saturating_mul(mantissa) >> 62;
        fraction <<= 1;
        if mantissa >= 1_u128 << 63 {
            mantissa >>= 1;
            fraction |= 1;
        }
    }
    (i128::from(whole) << 32) | fraction
}

/// Every 1, 2 and 5 times a power of ten that a count of 10^-12 can be, in order.
fn round_numbers() -> impl Iterator<Item = i128> {
    (0..=30_u32)
        .filter_map(|n| 10_i128.checked_pow(n))
        .flat_map(|ten| [1, 2, 5].map(|m| ten.saturating_mul(m)))
}

/// The greatest 1, 2 or 5 times a power of ten at or below `v`, above zero.
#[must_use]
pub fn round_down(v: i128) -> i128 {
    round_numbers().take_while(|&n| n <= v).last().unwrap_or(1)
}

/// The least one at or above `v`.
#[must_use]
pub fn round_up(v: i128) -> i128 {
    round_numbers().find(|&n| n >= v).unwrap_or(v)
}

/// The powers of ten a count can be, in order.
fn powers() -> impl Iterator<Item = i128> {
    (0..=30_u32).filter_map(|n| 10_i128.checked_pow(n))
}

/// The greatest power of ten at or below `v`, above zero.
#[must_use]
pub fn decade_down(v: i128) -> i128 {
    powers().take_while(|&n| n <= v).last().unwrap_or(1)
}

/// The labelled ticks of a logarithmic axis from `low` to `high`: the powers of ten; with
/// fewer than two of them, every 1, 2 and 5, or the two ends.
#[must_use]
pub fn log_ticks(low: i128, high: i128) -> Vec<i128> {
    let within = |n: &i128| *n >= low && *n <= high;
    let decades: Vec<i128> = powers().filter(within).collect();
    if decades.len() >= 2 {
        // Every other power, or every third, when there are too many to read.
        let every = decades.len().div_ceil(8);
        return decades.into_iter().step_by(every.max(1)).collect();
    }
    let round: Vec<i128> = round_numbers().filter(within).collect();
    if round.len() >= 2 {
        round
    } else {
        vec![low, high]
    }
}

/// The unlabelled lines between the ticks: at 2 and 5 times each power of ten, or, over more
/// than five decades, at the powers that have no label.
#[must_use]
pub fn log_minor(low: i128, high: i128, ticks: &[i128]) -> Vec<i128> {
    let within = |n: &i128| *n >= low && *n <= high && !ticks.contains(n);
    if powers().filter(|&n| n >= low && n <= high).count() > 5 {
        powers().filter(within).collect()
    } else {
        round_numbers().filter(within).collect()
    }
}

/// The x column as points on one scale.
#[must_use]
pub fn points(x: &XColumn) -> Vec<i128> {
    match x {
        XColumn::Numbers(values) => values.iter().map(|v| v.parts()).collect(),
        XColumn::Times { at, .. } => at.iter().map(|&v| i128::from(v)).collect(),
        XColumn::Names(names) => (0..names.len())
            .map(|n| i128::try_from(n).unwrap_or(0))
            .collect(),
    }
}

/// One tick of the x axis.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Tick {
    /// Its point on the scale of [`points`].
    pub at: i128,
    /// Its label.
    pub label: String,
    /// The year or day under it, where it starts one.
    pub period: Option<String>,
}

/// A number as a chart shows it: with the minus sign, which is as wide as a plus, not a hyphen.
#[must_use]
pub fn minus(written: &str) -> String {
    written.replace('-', "\u{2212}")
}

/// Gives a written number of four digits its separator: a chart writes 1,000 as it writes
/// 10,000, on its axes, at its values and in its labels.
pub fn group_four(label: &mut String) {
    let start = usize::from(label.starts_with('-'));
    let whole = label.find('.').unwrap_or(label.len());
    if whole.saturating_sub(start) == 4 && !label.contains(',') {
        label.insert(start.saturating_add(1), ',');
    }
}

/// The ends of a logarithmic axis round the values from `least` to `greatest`, above zero: over
/// a decade or more it starts at a power of ten, so that its foot is labelled.
#[must_use]
pub fn log_ends(least: i128, greatest: i128) -> (i128, i128) {
    let low = if greatest >= least.saturating_mul(10) {
        decade_down(least)
    } else {
        round_down(least)
    };
    (low, round_up(greatest.max(low.saturating_add(1))))
}

/// Ticks of plain numbers, each written with the decimals it has.
#[must_use]
pub fn written(at: &[i128]) -> Vec<Tick> {
    let label = |at: i128| {
        let mut label =
            Number::from_parts(at).map_or_else(String::new, |v| minus(&v.written(v.places())));
        group_four(&mut label);
        label
    };
    let tick = |&at: &i128| Tick {
        at,
        label: label(at),
        period: None,
    };
    at.iter().map(tick).collect()
}

/// Ticks of plain numbers at the multiples of `step`.
#[must_use]
pub fn numbers(low: i128, high: i128, step: i128) -> Vec<Tick> {
    let places = Number::from_parts(step).map_or(0, Number::places);
    let at = multiples(low, high, step);
    let mut labels: Vec<String> = at
        .iter()
        .map(|&at| Number::from_parts(at).map_or_else(String::new, |v| minus(&v.written(places))))
        .collect();
    labels.iter_mut().for_each(group_four);
    at.into_iter()
        .zip(labels)
        .map(|(at, label)| Tick {
            at,
            label,
            period: None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use tympan_model::chart::Number;

    use super::{along, step};

    #[test]
    fn the_logarithm_is_close_and_ordered() {
        let one = 1_i128 << 32;
        assert_eq!(super::log(1), 0);
        assert_eq!(super::log(8), 3 * one);
        // log2(10) = 3.321928094887...
        let ten = super::log(10);
        assert!((ten - 14_267_572_527).abs() <= 4, "{ten}");
        let thousand = super::log(1000);
        assert!((thousand - 3 * ten).abs() <= 8, "{thousand}");
        let all: Vec<i128> = (1..5000).map(super::log).collect();
        assert!(all.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn a_log_axis_labels_powers_of_ten_and_rules_between_them() {
        let ticks = super::log_ticks(5, 10_000);
        assert_eq!(ticks, [10, 100, 1000, 10_000]);
        assert_eq!(super::log_minor(5, 10_000, &ticks)[..3], [5, 20, 50]);
        assert_eq!(super::log_ticks(1, 50), [1, 10]);
        assert_eq!(super::log_ticks(2, 20), [2, 5, 10, 20]);
        assert_eq!(super::log_ticks(21, 24), [21, 24]);
        assert_eq!(super::decade_down(420), 100);
        assert_eq!((super::round_down(75), super::round_up(75)), (50, 100));
    }

    #[test]
    fn a_position_is_the_exact_place_rounded_once() {
        assert_eq!(along(1, 0, 3, 1000), Some(333));
        assert_eq!(along(2, 0, 3, 1000), Some(667));
        assert_eq!(along(1, 0, 2, 5), Some(3));
        for length in [1, 7, 1024, 630_784] {
            for high in 1..50 {
                for value in 0..=high {
                    let at = i128::from(along(value, 0, high, length).expect("fits"));
                    // |at - value * length / high| <= 1/2
                    assert!((2 * (at * high - value * i128::from(length))).abs() <= high);
                }
            }
        }
    }

    #[test]
    fn steps_are_one_two_two_and_a_half_or_five() {
        let n = |s: &str| Number::parse(s).expect(s).parts();
        assert_eq!(step((0, n("49.7")), true, true, 6, 1), n("10"));
        assert_eq!(step((n("1.08"), n("2.47")), true, true, 6, 1), n("0.25"));
        assert_eq!(step((n("0.5"), n("3")), false, false, 6, 1), n("0.5"));
    }
}
