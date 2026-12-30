//! Dates and times on the x axis.

use super::data::{Data, bad_cell};
use super::xvalues::no_rows;
use crate::read::Table;
use crate::sink::{Sink, quote};
use tympan_model::chart::{Number, TimeForm, XColumn, civil_from_days, days_from_civil};
use tympan_model::span::Located;

/// The unit of Unix time a column counts.
#[derive(Clone, Copy)]
pub(super) enum Unix {
    Seconds,
    Millis,
}

impl Unix {
    /// The time a number stands for, in microseconds from 1970.
    pub(super) fn micros(self, n: Number) -> Result<i64, &'static str> {
        // A number counts 10^-12, so a microsecond is 10^6 of a second and 10^9 of a millisecond.
        let per: i128 = match self {
            Unix::Seconds => 1_000_000,
            Unix::Millis => 1_000_000_000,
        };
        if n.parts().rem_euclid(per) != 0 {
            return Err("is finer than a microsecond, the finest step a chart holds");
        }
        // The years 1 to 9999.
        i64::try_from(n.parts().div_euclid(per))
            .ok()
            .filter(|micro| (-62_135_596_800 * SECOND..253_402_300_800 * SECOND).contains(micro))
            .ok_or(match self {
                Unix::Seconds => {
                    "is past the year 9999 as seconds; milliseconds are time = \"unix-ms\""
                }
                Unix::Millis => "is past the year 9999 as milliseconds",
            })
    }
}

/// The microseconds of a second and of a day.
pub(crate) const SECOND: i64 = 1_000_000;

pub(crate) const DAY: i64 = 86_400 * SECOND;

/// A date or a time as one cell writes it.
#[derive(Clone, Copy)]
pub(crate) struct Stamp {
    pub(crate) form: TimeForm,
    /// In the unit of the form.
    pub(crate) point: i64,
    /// From UTC, in minutes.
    pub(crate) offset: Option<i16>,
    /// Written finer than a microsecond, so `point` is not all of it.
    pub(crate) finer: bool,
}

pub(super) fn digits(s: &str, n: usize) -> Option<i64> {
    (s.len() == n && s.bytes().all(|b| b.is_ascii_digit()))
        .then(|| s.parse::<i64>().ok())
        .flatten()
}

/// `Z`, `+02`, `+0200` or `+02:00`, in minutes.
fn offset_of(text: &str) -> Option<i16> {
    if text == "Z" || text == "z" {
        return Some(0);
    }
    let (sign, rest) = match (text.strip_prefix('+'), text.strip_prefix('-')) {
        (Some(rest), _) => (1, rest),
        (_, Some(rest)) => (-1, rest),
        (None, None) => return None,
    };
    let (hours, minutes) = match rest.len() {
        2 => (rest, "00"),
        4 => rest.split_at_checked(2)?,
        5 => rest.split_once(':')?,
        _ => return None,
    };
    let hours = digits(hours, 2).filter(|h| *h < 24)?;
    let minutes = digits(minutes, 2).filter(|m| *m < 60)?;
    let all = hours.saturating_mul(60).saturating_add(minutes);
    i16::try_from(all.saturating_mul(sign)).ok()
}

/// `14:00`, `14:00:30` or `14:00:30.25`, as microseconds of the day, and whether digits past
/// the sixth of a second say more.
fn clock(text: &str) -> Option<(i64, bool)> {
    let mut parts = text.split(':');
    let hour = digits(parts.next()?, 2).filter(|h| *h < 24)?;
    let minute = digits(parts.next()?, 2).filter(|m| *m < 60)?;
    let (second, fraction) = match parts.next() {
        Some(last) => match last.split_once('.') {
            Some((second, fraction)) if !fraction.is_empty() => (second, fraction),
            Some(_) => return None,
            None => (last, ""),
        },
        None => ("00", ""),
    };
    let second = digits(second, 2).filter(|s| *s < 60)?;
    if parts.next().is_some() || !fraction.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let held = fraction.get(..6).unwrap_or(fraction);
    let finer = fraction.bytes().skip(6).any(|b| b != b'0');
    let micro = format!("{held:0<6}").parse::<i64>().ok()?;
    let seconds = hour
        .saturating_mul(3600)
        .saturating_add(minute.saturating_mul(60))
        .saturating_add(second);
    Some((seconds.saturating_mul(SECOND).saturating_add(micro), finer))
}

/// A date or time of ISO 8601, a space allowed for its `T`.
pub(crate) fn date(text: &str) -> Option<Stamp> {
    let (day, time) = match text.split_once(['T', ' ']) {
        Some((day, time)) => (day, Some(time)),
        None => (text, None),
    };
    let stamp = |form, point| Stamp {
        form,
        point,
        offset: None,
        finer: false,
    };
    let mut parts = day.split('-');
    let year = digits(parts.next()?, 4)?;
    let month = parts.next();
    let number = parts.next();
    if parts.next().is_some() {
        return None;
    }
    let Some(month) = month else {
        return (time.is_none() && (1000..3000).contains(&year))
            .then(|| stamp(TimeForm::Year, year));
    };
    let month = digits(month, 2).filter(|m| (1..=12).contains(m))?;
    let Some(number) = number else {
        let months = year
            .saturating_mul(12)
            .saturating_add(month)
            .saturating_sub(1);
        return time.is_none().then(|| stamp(TimeForm::Month, months));
    };
    let number = digits(number, 2).filter(|d| (1..=31).contains(d))?;
    let days = days_from_civil(year, month, number);
    // The 30th of February is no date.
    if civil_from_days(days) != (year, month, number) {
        return None;
    }
    let Some(time) = time else {
        return Some(stamp(TimeForm::Day, days));
    };
    // `+02:00` and `Z` may stand after a space, and UTC and GMT always do.
    let zone = time
        .strip_suffix(" UTC")
        .or_else(|| time.strip_suffix(" GMT"));
    let (time, offset) = match (zone, time.find(['Z', 'z', '+', '-'])) {
        (Some(time), _) => (time, Some(0)),
        (None, Some(at)) => {
            let (time, offset) = time.split_at_checked(at)?;
            let time = time.strip_suffix(' ').unwrap_or(time);
            (time, Some(offset_of(offset)?))
        }
        (None, None) => (time, None),
    };
    let (of_day, finer) = clock(time)?;
    Some(Stamp {
        form: TimeForm::Clock,
        point: days.saturating_mul(DAY).saturating_add(of_day),
        offset,
        finer,
    })
}

/// What to say of a cell that was meant for a date and is written as none is read.
pub(crate) fn why_no_date(text: &str) -> Option<&'static str> {
    let day = text.split([' ', 'T']).next().unwrap_or_default();
    let mut parts = day.split('/');
    let number = |p: &str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
    if parts.clone().count() == 3 && parts.all(number) {
        return Some(
            "is written with slashes, so the order of day and month cannot be known: write it as \
             2026-03-04",
        );
    }
    let (before, zone) = text.rsplit_once(' ')?;
    let named = (2..=5).contains(&zone.len()) && zone.bytes().all(|b| b.is_ascii_alphabetic());
    (named && date(before).is_some_and(|s| s.form == TimeForm::Clock)).then_some(
        "names a time zone, and only UTC and GMT are read, since a name such as CST means more \
         than one: write the offset, such as +02:00, or export in UTC",
    )
}

/// Where a `x` the author writes stands on an axis of times: of the column's form, no finer than
/// it is held, and with the column's offset or none.
pub(super) fn on_the_axis(
    text: &str,
    form: TimeForm,
    offset: Option<i16>,
    unix: Option<Unix>,
) -> Option<i64> {
    // On a column of Unix time, a number is one as the column counts it.
    if let Some(unix) = unix
        && let Ok(n) = Number::parse(text)
    {
        return unix.micros(n).ok();
    }
    date(text)
        .filter(|s| s.form == form && !s.finer)
        .filter(|s| s.offset.is_none() || s.offset == offset)
        .map(|s| s.point)
}

/// Why a time of one row cannot stand with those before it.
pub(super) fn mixed(data: &Data, column: &str, first: (usize, &str), now: (usize, &str)) -> String {
    format!(
        "Rows {} and {} of column {} in {} give different UTC offsets: {} and {}. The chart \
         shows the clock time as written, so every row has the same offset or none. Export the \
         times in UTC.",
        data.row_number(first.0),
        data.row_number(now.0),
        quote(column),
        data.place,
        quote(first.1),
        quote(now.1)
    )
}

/// The x of a column of Unix time, drawn as UTC.
pub(super) fn unix_times(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    data: &Data,
    named: &Located<String>,
    (cells, rising): (&[Option<String>], bool),
    unix: Unix,
) -> Option<XColumn> {
    let mut at: Vec<i64> = Vec::with_capacity(cells.len());
    for (row, cell) in cells.iter().enumerate() {
        let text = cell.as_deref().map(str::trim).unwrap_or_default();
        let found = match cell {
            None => Err("is empty, and every row needs an x"),
            Some(_) => data.number(text).and_then(|n| unix.micros(n)),
        };
        let why = match found {
            Ok(micro) if !rising || at.last().is_none_or(|last| *last < micro) => {
                at.push(micro);
                continue;
            }
            Ok(_) => "does not come after the row before it: sort the rows by this column",
            Err(why) => why,
        };
        bad_cell(sink, table, data, named, row, text, why);
        return None;
    }
    if at.is_empty() {
        no_rows(sink, table, data, named);
        return None;
    }
    Some(XColumn::Times {
        form: TimeForm::Clock,
        offset: Some(0),
        at,
    })
}
