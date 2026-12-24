//! Exact positions and ticks ([charts RFC, "Design and boundaries"]). Everything is integer:
//! a position is the exact place rounded once, half up, to a sub-unit.
//!
//! [charts RFC, "Design and boundaries"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-charts.md#design-and-boundaries

use tympan_model::chart::{Number, TimeForm, XColumn, civil_from_days};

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

/// The smallest of 1, 2, 2.5 and 5 times a power of ten that divides `[low, high]`, widened to
/// its multiples where an end is free, into at most `most` steps.
#[must_use]
pub fn step(low: i128, high: i128, free_low: bool, free_high: bool, most: i128) -> i128 {
    let mut ten = 1_i128;
    loop {
        for tenths in [10, 20, 25, 50] {
            let product = ten.saturating_mul(tenths);
            if product.rem_euclid(10) != 0 {
                continue;
            }
            let step = product.div_euclid(10).max(1);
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
    low: i128,
    high: i128,
    stated_low: bool,
    stated_high: bool,
    most: i128,
    fit: i128,
) -> i128 {
    let usual = step(low, high, !stated_low, !stated_high, most);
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
            if product.rem_euclid(10) != 0 || next >= usual || !holds(next) {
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

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

fn month_name(month: i64) -> &'static str {
    usize::try_from(month.saturating_sub(1))
        .ok()
        .and_then(|i| MONTHS.get(i))
        .copied()
        .unwrap_or("")
}

/// The x of one row as a label writes it: `18 Nov, 17:00`, `18 Nov`, `Sep 2026`. The year of a
/// day or a time is written when the column spans more than one.
#[must_use]
pub fn moment(x: &XColumn, row: usize) -> String {
    let (form, at) = match x {
        XColumn::Numbers(all) => {
            let mut written = all
                .get(row)
                .map_or_else(String::new, |v| v.written(v.places()));
            group_four(&mut written);
            return minus(&written);
        }
        XColumn::Times { form, at, .. } => (*form, at),
        XColumn::Names(names) => return names.get(row).cloned().unwrap_or_default(),
    };
    let Some(&point) = at.get(row) else {
        return String::new();
    };
    let per_day = match form {
        TimeForm::Year => return point.to_string(),
        TimeForm::Month => {
            // Januaries alone say no more than their years.
            if at.iter().all(|&p| p.rem_euclid(12) == 0) {
                return point.div_euclid(12).to_string();
            }
            let month = point.rem_euclid(12).saturating_add(1);
            return format!("{} {}", month_name(month), point.div_euclid(12));
        }
        TimeForm::Day => 1,
        TimeForm::Clock => DAY,
    };
    let day_of = |p: i64| civil_from_days(p.checked_div_euclid(per_day).unwrap_or(0));
    let (year, month, day) = day_of(point);
    // A date is written as finely as the chart's dates need: where every one is a midnight
    // without its time, and where every one begins a month, or a year, as that.
    let midnights = form == TimeForm::Day || at.iter().all(|&p| p.rem_euclid(DAY) == 0);
    if midnights && at.iter().all(|&p| day_of(p).2 == 1) {
        return if at.iter().all(|&p| day_of(p).1 == 1) {
            year.to_string()
        } else {
            format!("{} {year}", month_name(month))
        };
    }
    let mut text = format!("{day} {}", month_name(month));
    let ends = at.iter().min().zip(at.iter().max());
    if ends.is_none_or(|(&a, &b)| day_of(a).0 != day_of(b).0) {
        text = format!("{text} {year}");
    }
    if !midnights {
        // Every row is written as finely as the finest of them needs.
        let finest = at.iter().map(|&p| places_of(p)).max().unwrap_or(None);
        text = format!("{text}, {}", clock(point.rem_euclid(per_day), finest));
    }
    text
}

const SECOND: i64 = 1_000_000;
const MINUTE: i64 = 60_000_000;
const DAY: i64 = 86_400_000_000;

/// The steps of an axis of times below a second, in microseconds.
const FINE_STEPS: [i64; 18] = [
    1, 2, 5, 10, 20, 50, 100, 200, 500, 1_000, 2_000, 5_000, 10_000, 20_000, 50_000, 100_000,
    200_000, 500_000,
];
const SECOND_STEPS: [i64; 6] = [1, 2, 5, 10, 15, 30];
const MINUTE_STEPS: [i64; 10] = [1, 5, 10, 15, 30, 60, 120, 180, 360, 720];

/// How finely a time needs writing: `None` to the minute, else the places of its seconds.
fn places_of(micro: i64) -> Option<u32> {
    if micro.rem_euclid(MINUTE) == 0 {
        return None;
    }
    let mut fraction = micro.rem_euclid(SECOND);
    let mut places = 6_u32;
    while places > 0 && fraction.rem_euclid(10) == 0 {
        fraction = fraction.div_euclid(10);
        places = places.saturating_sub(1);
    }
    Some(places)
}

/// A time of day: `17:00`, `17:00:30`, `17:00:30.25`.
fn clock(of_day: i64, places: Option<u32>) -> String {
    let minutes = of_day.div_euclid(MINUTE);
    let text = format!(
        "{:02}:{:02}",
        minutes.div_euclid(60),
        minutes.rem_euclid(60)
    );
    let Some(places) = places else { return text };
    let second = of_day.rem_euclid(MINUTE).div_euclid(SECOND);
    let text = format!("{text}:{second:02}");
    if places == 0 {
        return text;
    }
    let fraction = format!("{:06}", of_day.rem_euclid(SECOND));
    let width = usize::try_from(places).unwrap_or(6);
    format!("{text}.{}", fraction.get(..width).unwrap_or(&fraction))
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

/// The first multiple of `every` from `first` on.
fn next_multiple(first: i64, every: i64) -> i64 {
    let past = first.checked_rem_euclid(every).unwrap_or(0);
    let to_go = every.saturating_sub(past);
    let to_go = if past == 0 { 0 } else { to_go };
    first.saturating_add(to_go)
}

/// How many multiples of `every` are in `[first, last]`.
fn multiples_within(first: i64, last: i64, every: i64) -> i64 {
    let of = |v: i64| v.checked_div_euclid(every).unwrap_or(0);
    of(last).saturating_sub(of(first.saturating_sub(1)))
}

/// How many steps of `every` from `first` are at most `last`, the first counted.
fn steps_within(first: i64, last: i64, every: i64) -> i64 {
    let span = last.saturating_sub(first);
    span.checked_div_euclid(every)
        .unwrap_or(0)
        .saturating_add(1)
}

/// Every `every`th month from January, as points in months, with the year under the first and
/// under each January.
fn months(first: i64, last: i64, every: i64) -> Vec<(i64, String, Option<String>)> {
    let mut all = Vec::new();
    let mut at = next_multiple(first, every);
    while at <= last {
        let (year, month) = (at.div_euclid(12), at.rem_euclid(12).saturating_add(1));
        if every >= 12 {
            all.push((at, year.to_string(), None));
        } else {
            let starts = month == 1 || all.is_empty();
            all.push((
                at,
                month_name(month).to_owned(),
                starts.then(|| year.to_string()),
            ));
        }
        at = at.saturating_add(every);
    }
    all
}

/// Every `every`th day from the first, labelled `3 Nov`, with the year under the first and
/// under each new one.
fn days(first: i64, last: i64, every: i64) -> Vec<(i64, String, Option<String>)> {
    let mut all = Vec::new();
    let mut shown = None;
    let mut at = first;
    while at <= last {
        let (year, month, day) = civil_from_days(at);
        let starts = shown != Some(year);
        shown = Some(year);
        all.push((
            at,
            format!("{day} {}", month_name(month)),
            starts.then(|| year.to_string()),
        ));
        at = at.saturating_add(every);
    }
    all
}

/// The ticks of the x axis: at most `most`, at the finest calendar or decimal step that allows
/// it.
#[must_use]
pub fn x_ticks(x: &XColumn, most: usize) -> Vec<Tick> {
    let all = points(x);
    let (Some(&low), Some(&high)) = (all.iter().min(), all.iter().max()) else {
        return Vec::new();
    };
    let most = most.max(2);
    let form = match x {
        // One value has no step: it is written as it is.
        XColumn::Numbers(all) if low == high => {
            let mut label = all
                .first()
                .map_or_else(String::new, |v| v.written(v.places()));
            group_four(&mut label);
            return vec![Tick {
                at: low,
                label: minus(&label),
                period: None,
            }];
        }
        XColumn::Numbers(_) => {
            let steps = i128::try_from(most).unwrap_or(2).saturating_sub(1);
            return numbers(low, high, step(low, high, false, false, steps));
        }
        XColumn::Times { form, .. } => *form,
        // Categories are written by the bars that stand for them.
        XColumn::Names(_) => return Vec::new(),
    };
    let (Ok(first), Ok(last)) = (i64::try_from(low), i64::try_from(high)) else {
        return Vec::new();
    };
    let ticks = |list: Vec<(i64, String, Option<String>)>, scale: i64, from: i64| {
        list.into_iter()
            .map(|(at, label, period)| Tick {
                at: i128::from(at.saturating_mul(scale).saturating_add(from)),
                label,
                period,
            })
            .collect::<Vec<_>>()
    };
    let fits = |count: i64| usize::try_from(count).is_ok_and(|c| c <= most);
    match form {
        TimeForm::Year => {
            let every = [1, 2, 5, 10, 20, 25, 50, 100, 200, 500]
                .into_iter()
                .find(|e| fits(multiples_within(first, last, *e)))
                .unwrap_or(1000);
            let mut at = next_multiple(first, every);
            let mut list = Vec::new();
            while at <= last {
                list.push((at, at.to_string(), None));
                at = at.saturating_add(every);
            }
            ticks(list, 1, 0)
        }
        TimeForm::Month => {
            let every = [1, 2, 3, 6, 12, 24, 60, 120]
                .into_iter()
                .find(|e| fits(multiples_within(first, last, *e)))
                .unwrap_or(600);
            ticks(months(first, last, every), 1, 0)
        }
        TimeForm::Day => match [1, 2, 7, 14]
            .into_iter()
            .find(|e| fits(steps_within(first, last, *e)))
        {
            Some(every) => ticks(days(first, last, every), 1, 0),
            None => month_starts(first, last, 1, most),
        },
        TimeForm::Clock => {
            let span = last.saturating_sub(first);
            let fine = FINE_STEPS.into_iter();
            // Labels of fractions of a second are longer, so fewer of them stand side by side.
            let few = |e: i64| {
                if e < SECOND {
                    most.saturating_mul(2).checked_div(3).unwrap_or(most)
                } else {
                    most
                }
            };
            let every = fine
                .chain(SECOND_STEPS.into_iter().map(|s| s.saturating_mul(SECOND)))
                .chain(MINUTE_STEPS.into_iter().map(|m| m.saturating_mul(MINUTE)))
                .find(|&e| {
                    usize::try_from(steps_within(0, span, e)).is_ok_and(|c| c <= few(e).max(2))
                });
            let Some(every) = every else {
                let from = first.saturating_add(DAY.saturating_sub(1)).div_euclid(DAY);
                let to = last.div_euclid(DAY);
                return match [1, 2, 7, 14]
                    .into_iter()
                    .find(|e| fits(steps_within(from, to, *e)))
                {
                    Some(every) => ticks(days(from, to, every), DAY, 0),
                    None => month_starts(from, to, DAY, most),
                };
            };
            let mut at = next_multiple(first, every);
            let mut list = Vec::new();
            let mut shown = None;
            let places = places_of(every);
            while at <= last {
                let day = at.div_euclid(DAY);
                let starts = shown != Some(day);
                shown = Some(day);
                let (_, month, number) = civil_from_days(day);
                list.push((
                    at,
                    clock(at.rem_euclid(DAY), places),
                    starts.then(|| format!("{number} {}", month_name(month))),
                ));
                at = at.saturating_add(every);
            }
            ticks(list, 1, 0)
        }
    }
}

/// Ticks on the first day of months, for a long range of days: `scale` sub-steps to a day.
fn month_starts(first: i64, last: i64, scale: i64, most: usize) -> Vec<Tick> {
    let month_of = |day: i64| {
        let (year, month, _) = civil_from_days(day);
        year.saturating_mul(12)
            .saturating_add(month)
            .saturating_sub(1)
    };
    let start = |month: i64| {
        tympan_model::chart::days_from_civil(
            month.div_euclid(12),
            month.rem_euclid(12).saturating_add(1),
            1,
        )
    };
    let mut from = month_of(first);
    if start(from) < first {
        from = from.saturating_add(1);
    }
    let to = month_of(last);
    let every = [1, 2, 3, 6, 12, 24, 60, 120]
        .into_iter()
        .find(|e| usize::try_from(multiples_within(from, to, *e)).is_ok_and(|c| c <= most))
        .unwrap_or(600);
    months(from, to, every)
        .into_iter()
        .map(|(month, label, period)| Tick {
            at: i128::from(start(month).saturating_mul(scale)),
            label,
            period,
        })
        .collect()
}

#[cfg(test)]
mod tests {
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

    use tympan_model::chart::{Number, TimeForm, XColumn};

    use super::{along, step, x_ticks};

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
        assert_eq!(step(0, n("49.7"), true, true, 6), n("10"));
        assert_eq!(step(n("1.08"), n("2.47"), true, true, 6), n("0.25"));
        assert_eq!(step(n("0.5"), n("3"), false, false, 6), n("0.5"));
    }

    #[test]
    fn times_step_in_seconds_and_fractions_of_them() {
        let labels = |last: i64| {
            let x = XColumn::Times {
                form: TimeForm::Clock,
                offset: None,
                at: vec![0, last],
            };
            let ticks = x_ticks(&x, 8);
            ticks.into_iter().map(|t| t.label).collect::<Vec<_>>()
        };
        assert_eq!(labels(60 * super::SECOND)[1], "00:00:10");
        assert_eq!(labels(super::SECOND)[1], "00:00:00.5");
        assert_eq!(labels(6)[1], "00:00:00.000002");
        assert_eq!(labels(3600 * super::SECOND)[1], "00:10");
    }

    #[test]
    fn a_stated_end_takes_a_finer_step_where_one_fits() {
        use super::axis_step;
        assert_eq!(axis_step(0, 35, true, true, 6, 8), 5);
        // Already a multiple.
        assert_eq!(axis_step(0, 40, true, true, 6, 8), 10);
        // No room for seven steps, or no step that holds the end.
        assert_eq!(axis_step(0, 35, true, true, 6, 6), 10);
        assert_eq!(axis_step(0, 37, true, true, 6, 8), 10);
    }

    #[test]
    fn a_date_is_written_as_finely_as_every_x_of_the_chart_needs() {
        use tympan_model::chart::{TimeForm, XColumn, days_from_civil};
        let at = |form, at: Vec<i64>| XColumn::Times {
            form,
            offset: None,
            at,
        };
        let day = |y, m, d| days_from_civil(y, m, d);
        let clock = |y, m, d| day(y, m, d) * super::DAY;
        let said = |x: &XColumn| super::moment(x, 1);
        let months = vec![clock(2025, 5, 1), clock(2025, 6, 1)];
        assert_eq!(said(&at(TimeForm::Clock, months)), "Jun 2025");
        let years = vec![clock(2024, 1, 1), clock(2025, 1, 1)];
        assert_eq!(said(&at(TimeForm::Clock, years)), "2025");
        let days = vec![clock(2025, 6, 1), clock(2025, 6, 2)];
        assert_eq!(said(&at(TimeForm::Clock, days)), "2 Jun");
        // One time of day anywhere keeps the times.
        let hours = vec![clock(2025, 6, 1), clock(2025, 7, 1) + super::DAY / 2];
        assert_eq!(said(&at(TimeForm::Clock, hours)), "1 Jul, 12:00");
        let dates = vec![day(2025, 5, 1), day(2025, 6, 1)];
        assert_eq!(said(&at(TimeForm::Day, dates)), "Jun 2025");
    }

    #[test]
    fn months_carry_their_year_at_the_start_and_each_january() {
        let x = XColumn::Times {
            form: TimeForm::Month,
            offset: None,
            at: (2024 * 12..2027 * 12).collect(),
        };
        let ticks = x_ticks(&x, 12);
        assert_eq!(ticks.len(), 12);
        assert_eq!(ticks[0].label, "Jan");
        assert_eq!(ticks[0].period.as_deref(), Some("2024"));
        assert_eq!(ticks[1].label, "Apr");
        assert_eq!(ticks[1].period, None);
        assert_eq!(ticks[4].period.as_deref(), Some("2025"));
    }
}
