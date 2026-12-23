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

/// The x column as points on one scale.
#[must_use]
pub fn points(x: &XColumn) -> Vec<i128> {
    match x {
        XColumn::Numbers(values) => values.iter().map(|v| v.parts()).collect(),
        XColumn::Times { at, .. } => at.iter().map(|&v| i128::from(v)).collect(),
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
            let written = all.get(row).map(|v| v.written(v.places()));
            return written.unwrap_or_default();
        }
        XColumn::Times { form, at } => (*form, at),
    };
    let Some(&point) = at.get(row) else {
        return String::new();
    };
    let per_day = match form {
        TimeForm::Year => return point.to_string(),
        TimeForm::Month => {
            let month = point.rem_euclid(12).saturating_add(1);
            return format!("{} {}", month_name(month), point.div_euclid(12));
        }
        TimeForm::Day => 1,
        TimeForm::Minute => 24 * 60,
    };
    let day_of = |p: i64| civil_from_days(p.checked_div_euclid(per_day).unwrap_or(0));
    let (year, month, day) = day_of(point);
    let mut text = format!("{day} {}", month_name(month));
    let ends = at.first().zip(at.last());
    if ends.is_none_or(|(&a, &b)| day_of(a).0 != day_of(b).0) {
        text = format!("{text} {year}");
    }
    if form == TimeForm::Minute {
        let minutes = point.rem_euclid(per_day);
        let hour = minutes.checked_div_euclid(60).unwrap_or(0);
        let minute = minutes.rem_euclid(60);
        text = format!("{text}, {hour:02}:{minute:02}");
    }
    text
}

/// One style of grouping: where any number is long enough to have a separator, those of four
/// digits have one too.
pub fn alike(labels: &mut [String]) {
    if labels.iter().any(|l| l.contains(',')) {
        labels.iter_mut().for_each(group_four);
    }
}

/// Gives a written number of four digits its separator.
pub fn group_four(label: &mut String) {
    let start = usize::from(label.starts_with('-'));
    let whole = label.find('.').unwrap_or(label.len());
    if whole.saturating_sub(start) == 4 && !label.contains(',') {
        label.insert(start.saturating_add(1), ',');
    }
}

/// Ticks of plain numbers, at most `most` of them.
fn numbers(low: i128, high: i128, most: usize) -> Vec<Tick> {
    let most = i128::try_from(most.max(2)).unwrap_or(2).saturating_sub(1);
    let step = step(low, high, false, false, most);
    let places = Number::from_parts(step).map_or(0, Number::places);
    let at = multiples(low, high, step);
    let mut labels: Vec<String> = at
        .iter()
        .map(|&at| Number::from_parts(at).map_or_else(String::new, |v| v.written(places)))
        .collect();
    alike(&mut labels);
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
    let (Some(&low), Some(&high)) = (all.first(), all.last()) else {
        return Vec::new();
    };
    let most = most.max(2);
    let form = match x {
        // One value has no step: it is written as it is.
        XColumn::Numbers(all) if low == high => {
            let label = all.first().map(|v| v.written(v.places()));
            return vec![Tick {
                at: low,
                label: label.unwrap_or_default(),
                period: None,
            }];
        }
        XColumn::Numbers(_) => return numbers(low, high, most),
        XColumn::Times { form, .. } => *form,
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
        TimeForm::Minute => {
            let span = last.saturating_sub(first);
            let every = [1, 5, 10, 15, 30, 60, 120, 180, 360, 720]
                .into_iter()
                .find(|e| fits(steps_within(0, span, *e)));
            let Some(every) = every else {
                let from = first.saturating_add(1439).div_euclid(1440);
                let to = last.div_euclid(1440);
                return match [1, 2, 7, 14]
                    .into_iter()
                    .find(|e| fits(steps_within(from, to, *e)))
                {
                    Some(every) => ticks(days(from, to, every), 1440, 0),
                    None => month_starts(from, to, 1440, most),
                };
            };
            let mut at = next_multiple(first, every);
            let mut list = Vec::new();
            let mut shown = None;
            while at <= last {
                let day = at.div_euclid(1440);
                let of_day = at.rem_euclid(1440);
                let starts = shown != Some(day);
                shown = Some(day);
                let (_, month, number) = civil_from_days(day);
                list.push((
                    at,
                    format!("{:02}:{:02}", of_day.div_euclid(60), of_day.rem_euclid(60)),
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
    fn months_carry_their_year_at_the_start_and_each_january() {
        let x = XColumn::Times {
            form: TimeForm::Month,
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
