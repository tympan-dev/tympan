//! The times of a timeline, which are all of one form.

use crate::chart::{DAY, date, why_no_date};
use crate::read::Field;
use crate::sink::{Sink, quote};
use toml::de::DeValue;
use tympan_model::chart::{Number, TimeForm, days_from_civil};
use tympan_model::diag::Code;
use tympan_model::span::Located;
use tympan_model::timeline::When;

/// What has been read of the dates of one timeline: all are dates or all numbers, and the times
/// of day have one offset or none.
#[derive(Default)]
pub(super) struct Dates {
    /// Whether the first was a date, and as what it was written.
    pub(super) first: Option<(bool, String)>,
    pub(super) offset: Option<(Option<i16>, String)>,
    pub(super) finest: Option<TimeForm>,
}

/// One date or number, under `field`.
pub(super) fn when(sink: &mut Sink, field: &Field<'_, '_>, dates: &mut Dates) -> Option<When> {
    let written = |text: String| Located::new(text, field.node.span, field.path.clone());
    let text = match field.node.value {
        DeValue::String(text) => text.to_string(),
        DeValue::Datetime(at) => at.to_string(),
        DeValue::Integer(_) | DeValue::Float(_) => {
            let number: Number = crate::chart::number(sink, field)?.value;
            same_kind(sink, field, dates, false, &number.written(number.places()))?;
            return Some(When {
                begins: number.parts(),
                ends: number.parts(),
                written: written(number.written(number.places())),
            });
        }
        DeValue::Boolean(_) | DeValue::Array(_) | DeValue::Table(_) => {
            field.wrong_type(sink, "a date or a number");
            return None;
        }
    };
    let Some(stamp) = date(&text).filter(|stamp| !stamp.finer) else {
        let why = why_no_date(&text).map_or_else(
            || "is not a date: write 2027, 2027-03, 2027-03-01 or 2027-03-01T14:00".to_owned(),
            str::to_owned,
        );
        field.error(sink, Code::S013, || {
            format!("{} = {} {why}.", field.path, quote(&text))
        });
        return None;
    };
    same_kind(sink, field, dates, true, &text)?;
    if stamp.form == TimeForm::Clock {
        let (offset, first) = dates
            .offset
            .get_or_insert_with(|| (stamp.offset, text.clone()));
        if *offset != stamp.offset {
            let message = format!(
                "{} = {} and {} give different UTC offsets. A timeline shows the clock time as \
                 written, so every time has the same offset or none.",
                field.path,
                quote(&text),
                quote(first)
            );
            field.error(sink, Code::S013, || message);
            return None;
        }
    }
    let finer = |form: TimeForm| match form {
        TimeForm::Year => 0,
        TimeForm::Month => 1,
        TimeForm::Day => 2,
        TimeForm::Clock => 3,
    };
    if dates
        .finest
        .is_none_or(|had| finer(had) < finer(stamp.form))
    {
        dates.finest = Some(stamp.form);
    }
    let (begins, ends) = stretch(stamp.form, stamp.point);
    Some(When {
        begins,
        ends,
        written: written(text),
    })
}

/// All of a timeline's `from`, `to`, `at` and `x` are dates, or all are numbers.
fn same_kind(
    sink: &mut Sink,
    field: &Field<'_, '_>,
    dates: &mut Dates,
    dated: bool,
    text: &str,
) -> Option<()> {
    let (first, was) = dates.first.get_or_insert_with(|| (dated, text.to_owned()));
    if *first == dated {
        return Some(());
    }
    let kind = |dated: bool| if dated { "a date" } else { "a number" };
    let message = format!(
        "{} is {}, and {} before it is {}: one timeline is all dates or all numbers.",
        field.path,
        kind(dated),
        quote(was),
        kind(*first)
    );
    field.error(sink, Code::S013, || message);
    None
}

/// The beginning and the end, in microseconds, of what a point of `form` names.
pub(super) fn stretch(form: TimeForm, point: i64) -> (i128, i128) {
    let day = |year: i64, month: i64| i128::from(days_from_civil(year, month, 1));
    let micro = |days: i128| days.saturating_mul(i128::from(DAY));
    match form {
        TimeForm::Year => (micro(day(point, 1)), micro(day(point.saturating_add(1), 1))),
        TimeForm::Month => {
            let first = |months: i64| {
                day(
                    months.div_euclid(12),
                    months.rem_euclid(12).saturating_add(1),
                )
            };
            (micro(first(point)), micro(first(point.saturating_add(1))))
        }
        TimeForm::Day => (
            micro(i128::from(point)),
            micro(i128::from(point.saturating_add(1))),
        ),
        TimeForm::Clock => (i128::from(point), i128::from(point)),
    }
}
