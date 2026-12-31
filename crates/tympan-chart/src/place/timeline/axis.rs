//! The time axis of a timeline: its ends and its ticks, by the calendar.

use tympan_model::chart::{TimeForm, civil_from_days, days_from_civil};
use tympan_model::timeline::{Item, Timeline};

use crate::scale::{self, Tick};

/// Microseconds.
const MINUTE: i128 = 60_000_000;
const HOUR: i128 = 3_600_000_000;
const DAY: i128 = 86_400_000_000;
const MONTH: i128 = 2_592_000_000_000;

/// The least width between two ticks, in sub-units.
const APART: i32 = 76 * 1024;

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// The axis: from `low` to `high` on the items' scale, with its ticks.
pub(super) struct Axis {
    low: i128,
    high: i128,
    pub ticks: Vec<Tick>,
}

impl Axis {
    /// How far from the start of a plot `width` wide the position `v` stands.
    pub(super) fn along(&self, v: i128, width: i32) -> i32 {
        scale::along(v, self.low, self.high, width).unwrap_or(0)
    }
}

/// A step between ticks of dates.
#[derive(Clone, Copy)]
enum Step {
    /// Of this length, counted from a moment that is one.
    Even(i128, i128),
    Months(i64),
}

impl Step {
    /// The last tick at or before `v`.
    fn floor(self, v: i128) -> i128 {
        match self {
            Step::Even(length, from) => {
                let steps = v.saturating_sub(from).div_euclid(length);
                from.saturating_add(steps.saturating_mul(length))
            }
            Step::Months(every) => month_start(month_of(v).div_euclid(every).saturating_mul(every)),
        }
    }

    fn next(self, v: i128) -> i128 {
        match self {
            Step::Even(length, _) => v.saturating_add(length),
            Step::Months(every) => month_start(month_of(v).saturating_add(every)),
        }
    }

    /// The first tick at or after `v`.
    fn ceil(self, v: i128) -> i128 {
        let at = self.floor(v);
        if at == v { at } else { self.next(at) }
    }
}

/// The month of a moment, counted as `year * 12 + month - 1`.
fn month_of(v: i128) -> i64 {
    let days = i64::try_from(v.div_euclid(DAY)).unwrap_or(0);
    let (year, month, _) = civil_from_days(days);
    year.saturating_mul(12)
        .saturating_add(month.saturating_sub(1))
}

fn month_start(months: i64) -> i128 {
    let (year, month) = (
        months.div_euclid(12),
        months.rem_euclid(12).saturating_add(1),
    );
    i128::from(days_from_civil(year, month, 1)).saturating_mul(DAY)
}

/// The axis of a timeline on a plot `width` wide: the stated ends, else whole ticks round the
/// items, the lines and the bands.
pub(super) fn of(timeline: &Timeline, width: i32) -> Axis {
    let lines = || timeline.lines.iter().map(|l| l.x.begins);
    let begins = timeline.bands.iter().map(|b| b.from.begins);
    let ends = timeline.bands.iter().map(|b| b.to.ends);
    let items = || timeline.items.iter();
    let least = items().map(Item::begins).chain(lines()).chain(begins).min();
    let greatest = items().map(Item::ends).chain(lines()).chain(ends).max();
    let stated = &timeline.axis;
    let low = stated
        .from
        .as_ref()
        .map(|w| w.begins)
        .or(least)
        .unwrap_or(0);
    let high = stated.to.as_ref().map(|w| w.ends).or(greatest).unwrap_or(1);
    let high = high.max(low.saturating_add(1));
    let most = i128::from(width.div_euclid(APART).max(2));
    if !timeline.dated {
        let stated_ends = [&stated.from, &stated.to].into_iter().flatten();
        let written = items()
            .flat_map(|i| [i.begins(), i.ends()])
            .chain(lines())
            .chain(
                timeline
                    .bands
                    .iter()
                    .flat_map(|b| [b.from.begins, b.to.ends]),
            )
            .chain(stated_ends.flat_map(|w| [w.begins, w.ends]));
        let step = scale::step((low, high), false, false, most, scale::grain(written)).max(1);
        let floor = low.div_euclid(step).saturating_mul(step);
        let low = stated.from.as_ref().map_or(floor, |_| low);
        let ceil = scale::up(high, step).saturating_mul(step);
        let high = stated.to.as_ref().map_or(ceil, |_| high);
        return Axis {
            low,
            high,
            ticks: scale::numbers(low, high, step),
        };
    }
    let step = step(timeline.finest, high.saturating_sub(low), most);
    let low = stated
        .from
        .as_ref()
        .map_or_else(|| step.floor(low), |_| low);
    let high = stated.to.as_ref().map_or_else(|| step.ceil(high), |_| high);
    Axis {
        low,
        high,
        ticks: ticks(step, low, high),
    }
}

/// The finest calendar step of which `span` holds no more than `most`.
fn step(finest: Option<TimeForm>, span: i128, most: i128) -> Step {
    let fits = |length: i128| span <= length.saturating_mul(most);
    if finest == Some(TimeForm::Clock) {
        let even = [1, 5, 10, 15, 30]
            .map(|m: i128| m.saturating_mul(MINUTE))
            .into_iter()
            .chain([1, 2, 3, 6, 12].map(|h: i128| h.saturating_mul(HOUR)));
        if let Some(length) = even.into_iter().find(|&l| fits(l)) {
            return Step::Even(length, 0);
        }
    }
    if !matches!(finest, Some(TimeForm::Year | TimeForm::Month)) {
        // Weeks begin on a Monday; 1970-01-01 was a Thursday. Past ten weeks, months read
        // better than every second Monday.
        let monday = DAY.saturating_mul(-3);
        for (length, from) in [
            (DAY, 0),
            (DAY.saturating_mul(2), 0),
            (DAY.saturating_mul(7), monday),
        ] {
            if fits(length) {
                return Step::Even(length, from);
            }
        }
        if span <= DAY.saturating_mul(70) && fits(DAY.saturating_mul(14)) {
            return Step::Even(DAY.saturating_mul(14), monday);
        }
    }
    let every = [1, 2, 3, 6, 12, 24, 60, 120, 240, 600]
        .into_iter()
        .find(|&m| fits(i128::from(m).saturating_mul(MONTH)))
        .unwrap_or(1200);
    if finest == Some(TimeForm::Year) {
        Step::Months(every.max(12))
    } else {
        Step::Months(every)
    }
}

/// The ticks from `low` to `high`, each with its name and, where one starts, the year or day
/// under it.
fn ticks(step: Step, low: i128, high: i128) -> Vec<Tick> {
    let mut all = Vec::new();
    let mut shown = None;
    let mut at = step.ceil(low);
    while at <= high && all.len() < 64 {
        let days = i64::try_from(at.div_euclid(DAY)).unwrap_or(0);
        let (year, month, day) = civil_from_days(days);
        let month = usize::try_from(month.saturating_sub(1))
            .ok()
            .and_then(|m| MONTHS.get(m))
            .copied()
            .unwrap_or("");
        let (label, under) = match step {
            Step::Even(length, _) if length < DAY => {
                let minutes = at.rem_euclid(DAY).div_euclid(MINUTE);
                let label = format!(
                    "{:02}:{:02}",
                    minutes.div_euclid(60),
                    minutes.rem_euclid(60)
                );
                (label, Some((days, format!("{day} {month} {year}"))))
            }
            Step::Even(..) => (format!("{day} {month}"), Some((year, year.to_string()))),
            Step::Months(every) if every >= 12 => (year.to_string(), None),
            Step::Months(_) => (month.to_owned(), Some((year, year.to_string()))),
        };
        let period = under.and_then(|(key, text)| {
            let new = shown != Some(key);
            shown = Some(key);
            new.then_some(text)
        });
        all.push(Tick { at, label, period });
        at = step.next(at);
    }
    all
}
