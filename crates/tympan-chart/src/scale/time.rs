//! Times along x: how a moment is written and where the ticks of an axis fall.

use super::number::{Tick, grain, group_four, minus, numbers, points, step};
use tympan_model::chart::{TimeForm, XColumn, civil_from_days};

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
            let grain = grain(all.iter().copied());
            return numbers(low, high, step((low, high), false, false, steps, grain));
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
    use tympan_model::chart::{TimeForm, XColumn};

    use super::x_ticks;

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
    fn whole_numbers_get_whole_ticks() {
        use crate::scale::grain;
        use tympan_model::chart::Number;
        let labels = |values: &[&str]| {
            let all = values.iter().map(|v| Number::parse(v).unwrap()).collect();
            let ticks = x_ticks(&XColumn::Numbers(all), 8);
            ticks.into_iter().map(|t| t.label).collect::<Vec<_>>()
        };
        // Weeks 1 to 16 were marked 2.5, 5.0, 7.5.
        assert_eq!(labels(&["1", "16"]), ["5", "10", "15"]);
        assert_eq!(labels(&["0", "2"]), ["0", "1", "2"]);
        assert_eq!(labels(&["0.5", "2"])[..2], ["0.50", "0.75"]);
        let one = Number::ONE.parts();
        assert_eq!(grain([one, 2 * one]), one);
        assert_eq!(grain([one, one / 2]), 1);
    }

    #[test]
    fn a_stated_end_takes_a_finer_step_where_one_fits() {
        use crate::scale::axis_step;
        assert_eq!(axis_step((0, 35), true, true, 6, 8, 1), 5);
        // Already a multiple.
        assert_eq!(axis_step((0, 40), true, true, 6, 8, 1), 10);
        // No room for seven steps, or no step that holds the end.
        assert_eq!(axis_step((0, 35), true, true, 6, 6, 1), 10);
        assert_eq!(axis_step((0, 37), true, true, 6, 8, 1), 10);
    }

    #[test]
    fn a_date_is_written_as_finely_as_every_x_of_the_chart_needs() {
        use tympan_model::chart::days_from_civil;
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
