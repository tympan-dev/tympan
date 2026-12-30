//! A heatmap of days, a week to a column.

use crate::chart::{Data, bad_cell, date, no_rows, why_no_date};
use crate::read::Table;
use crate::sink::{Sink, quote};
use std::collections::BTreeMap;
use tympan_model::chart::{HeatmapLayout, MAX_CELLS, Number, TimeForm, XColumn};
use tympan_model::diag::Code;
use tympan_model::span::Located;

/// The most calendar weeks that fit cleanly within a year and `MAX_CELLS`.
const MAX_CALENDAR_WEEKS: usize = 53;

/// Days since Monday (Mon = 0 .. Sun = 6) for a day count from 1970-01-01 (Thursday = 3).
fn iso_weekday(days: i64) -> i64 {
    days.saturating_add(3).rem_euclid(7)
}

/// Builds an ISO-week calendar heat map (`y` omitted, daily dates `YYYY-MM-DD`).
pub(super) fn build_calendar(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    data: &Data,
    x_name: &Located<String>,
    x_cells: &[Option<String>],
    nums: &[Option<Number>],
) -> Option<(HeatmapLayout, XColumn)> {
    let mut seen: BTreeMap<i64, usize> = BTreeMap::new();
    for (row, cell) in x_cells.iter().enumerate() {
        let Some(text) = cell.as_deref().map(str::trim).filter(|s| !s.is_empty()) else {
            bad_cell(
                sink,
                table,
                data,
                x_name,
                row,
                "",
                "is empty; a calendar heat map needs a YYYY-MM-DD date on every row",
            );
            return None;
        };
        let Some(stamp) = date(text).filter(|s| s.form == TimeForm::Day) else {
            let why = why_no_date(text).unwrap_or(
                "is not a daily date YYYY-MM-DD (without `y`, a heat map is a calendar)",
            );
            bad_cell(sink, table, data, x_name, row, text, why);
            return None;
        };
        if let Some(first) = seen.insert(stamp.point, row) {
            sink.error(
                Code::S012,
                table.id.as_deref(),
                Some(&x_name.path),
                x_name.span,
                || {
                    format!(
                        "Rows {} and {} of {} both give date {}; each calendar day may appear \
                         once.",
                        data.row_number(first),
                        data.row_number(row),
                        data.place,
                        quote(text),
                    )
                },
            );
            return None;
        }
    }

    let (Some(&first_day), Some(&last_day)) = (seen.keys().next(), seen.keys().next_back()) else {
        no_rows(sink, table, data, x_name);
        return None;
    };

    let first_monday = first_day.saturating_sub(iso_weekday(first_day));
    let last_monday = last_day.saturating_sub(iso_weekday(last_day));
    let weeks_span = last_monday
        .saturating_sub(first_monday)
        .div_euclid(7)
        .saturating_add(1);
    let weeks = usize::try_from(weeks_span).unwrap_or(usize::MAX);
    let total = weeks.saturating_mul(7);
    if weeks > MAX_CALENDAR_WEEKS || total > MAX_CELLS {
        sink.error(
            Code::S016,
            table.id.as_deref(),
            Some(&table.path),
            table.span,
            || {
                format!(
                    "{}: the calendar spans {weeks} weeks ({total} cells); at most \
                     {MAX_CALENDAR_WEEKS} weeks ({MAX_CELLS} cells) are drawn.",
                    table.path
                )
            },
        );
        return None;
    }

    let mut cells: Vec<Option<Number>> = vec![None; total];
    for (&day, &row) in &seen {
        let week = usize::try_from(day.saturating_sub(first_monday).div_euclid(7)).ok()?;
        let wd = usize::try_from(iso_weekday(day)).ok()?;
        let idx = wd.saturating_mul(weeks).saturating_add(week);
        if let Some(slot) = cells.get_mut(idx) {
            *slot = nums.get(row).copied().flatten();
        }
    }

    let at: Vec<i64> = seen.keys().copied().collect();
    Some((
        HeatmapLayout::Calendar {
            first_monday,
            weeks,
            first_day,
            last_day,
            cells,
        },
        XColumn::Times {
            form: TimeForm::Day,
            offset: None,
            at,
        },
    ))
}
