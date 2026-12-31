//! A chart as the source states it: exact numbers, columns of data and what to do with them
//! ([charts RFC]).
//!
//! `tympan-source` builds a [`Chart`], data included, so that no later stage reads a file or
//! meets a number it has to round.
//!
//! [charts RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-charts.md

use crate::geom::Point;
use crate::id::{ChartPart, Drawn, Name};
use crate::span::{Located, Span};

/// The most values of one chart, all series together.
pub const MAX_VALUES: usize = 65_536;
/// The most points of a scatter chart: past them nearly all lie under others.
pub const MAX_POINTS: usize = 20_000;
/// The most cells of a heat map, calendar or waffle chart.
pub const MAX_CELLS: usize = 400;
/// The most series of one chart.
pub const MAX_SERIES: usize = 8;
/// With a panel a series, a chart takes more.
pub const MAX_PANELS: usize = 16;
/// The most ranges inside one another: each is a deeper tint, and with more of them two that are
/// next to one another would look alike.
pub const MAX_NESTED: usize = 3;
/// The most bytes of one data file.
pub const MAX_DATA_BYTES: usize = 8 << 20;
/// The most significant digits of a number.
const MAX_DIGITS: u32 = 15;
/// The decimal places a [`Number`] holds.
const PLACES: u32 = 12;

/// The files beside a figure: the data of its charts and the kit it names. The edge implements
/// it over the figure's directory.
pub trait DataFiles {
    /// The bytes of the file at `path`, or `None` when there is none. A caller only asks for a
    /// relative path without `..`, empty parts or backslashes.
    fn read(&self, path: &str) -> Option<Vec<u8>>;

    /// What the file at `path` is, however it is reached: two paths with one identity are one
    /// file. `None` where the files have none, as when they are not on a disk.
    fn identity(&self, path: &str) -> Option<String> {
        let _ = path;
        None
    }

    /// Opens the kit directory that `[figure] kit` names, by a relative path that may hold `..`.
    ///
    /// # Errors
    ///
    /// Why it cannot be used: there are no files, it leads where it may not, or it holds no kit.
    fn kit(&self, directory: &str) -> Result<(), String> {
        let _ = directory;
        Err("no kit files were given. Pass the kit's directory with --kit.".to_owned())
    }

    /// The bytes of the file at `path` inside the kit `directory`, which [`DataFiles::kit`] has
    /// opened. `path` has no `..`, empty parts or backslashes.
    fn kit_file(&self, directory: &str, path: &str) -> Option<Vec<u8>> {
        let _ = (directory, path);
        None
    }

    /// How a report names the file at `path` inside the kit `directory`.
    fn kit_file_name(&self, directory: &str, path: &str) -> String {
        format!("{directory}/{path}")
    }
}

/// No files: for a figure given as bytes alone.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoData;

impl DataFiles for NoData {
    fn read(&self, _path: &str) -> Option<Vec<u8>> {
        None
    }
}

/// Why text is not a [`Number`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NumberError {
    /// Not a decimal number.
    NotANumber,
    /// More significant digits, or a digit further from the point, than a number holds.
    OutOfRange,
}

/// An exact decimal, held as a count of 10^-12. Its magnitude is below 10^13.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub struct Number(i128);

impl Number {
    /// One.
    pub const ONE: Number = Number(1_000_000_000_000);

    /// The number of this count of 10^-12, or `None` past the range.
    #[must_use]
    pub fn from_parts(count: i128) -> Option<Number> {
        // 10^13 units of 10^-12.
        let limit = 10_i128.checked_pow(13 + PLACES)?;
        (count.unsigned_abs() < limit.unsigned_abs()).then_some(Number(count))
    }

    /// The count of 10^-12.
    #[must_use]
    pub fn parts(self) -> i128 {
        self.0
    }

    /// A whole number.
    #[must_use]
    pub fn whole(n: i32) -> Number {
        Number(i128::from(n).saturating_mul(Number::ONE.0))
    }

    /// Reads `-12.50`, `3`, `1e-3`: every digit is kept, or the text is refused.
    ///
    /// # Errors
    ///
    /// A [`NumberError`].
    pub fn parse(text: &str) -> Result<Number, NumberError> {
        let (negative, unsigned) = match text.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, text.strip_prefix('+').unwrap_or(text)),
        };
        let (mantissa, exponent) = match unsigned.split_once(['e', 'E']) {
            Some((m, e)) => (m, Some(e)),
            None => (unsigned, None),
        };
        let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
        let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
        if whole.is_empty() || !digits(whole) || !digits(fraction) {
            return Err(NumberError::NotANumber);
        }
        let power: i64 = match exponent {
            None => 0,
            Some(e) => {
                let body = e.strip_prefix(['+', '-']).unwrap_or(e);
                if body.is_empty() || !digits(body) {
                    return Err(NumberError::NotANumber);
                }
                e.parse()
                    .unwrap_or(if e.starts_with('-') { -999 } else { 999 })
            }
        };
        let all = format!("{whole}{fraction}");
        let significant = all.trim_start_matches('0');
        let trimmed = significant.trim_end_matches('0');
        if trimmed.is_empty() {
            return Ok(Number(0));
        }
        let length = |s: &str| i64::try_from(s.len()).unwrap_or(i64::MAX);
        // The value is `trimmed * 10^ten`.
        let ten = power
            .saturating_sub(length(fraction))
            .saturating_add(length(significant).saturating_sub(length(trimmed)));
        let shift = ten.saturating_add(i64::from(PLACES));
        if length(trimmed) > i64::from(MAX_DIGITS) || !(0..=40).contains(&shift) {
            return Err(NumberError::OutOfRange);
        }
        let value: i128 = trimmed
            .parse()
            .map_err(|_too_long| NumberError::OutOfRange)?;
        let count = u32::try_from(shift)
            .ok()
            .and_then(|s| 10_i128.checked_pow(s))
            .and_then(|s| value.checked_mul(s))
            .and_then(Number::from_parts)
            .ok_or(NumberError::OutOfRange)?;
        Ok(Number(if negative {
            count.0.saturating_neg()
        } else {
            count.0
        }))
    }

    /// The decimal places needed to write the number exactly.
    #[must_use]
    pub fn places(self) -> u32 {
        let mut rest = self.0.unsigned_abs();
        let mut places = PLACES;
        while places > 0 && rest.is_multiple_of(10) {
            rest /= 10;
            places = places.saturating_sub(1);
        }
        places
    }

    /// The number with this many decimal places, rounded half away from zero, with a comma
    /// between thousands from 10,000 up.
    #[must_use]
    pub fn written(self, places: u32) -> String {
        let places = places.min(PLACES);
        let unit = 10_u128.pow(PLACES.saturating_sub(places));
        let half_up = self.0.unsigned_abs().saturating_add(unit >> 1);
        let rounded = half_up.checked_div(unit).unwrap_or(0);
        let one = 10_u128.pow(places);
        let whole = rounded.checked_div(one).unwrap_or(0);
        let fraction = rounded.checked_rem(one).unwrap_or(0);
        let mut digits = whole.to_string();
        if whole >= 10_000 {
            let mut grouped = String::new();
            for (i, c) in digits.chars().enumerate() {
                if i > 0 && digits.len().saturating_sub(i).is_multiple_of(3) {
                    grouped.push(',');
                }
                grouped.push(c);
            }
            digits = grouped;
        }
        let sign = if self.0 < 0 && rounded > 0 { "-" } else { "" };
        if places == 0 {
            format!("{sign}{digits}")
        } else {
            let width = usize::try_from(places).unwrap_or(0);
            format!("{sign}{digits}.{fraction:0width$}")
        }
    }
}

/// How the dates of a column are written.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TimeForm {
    /// `2026`: a point is a year.
    Year,
    /// `2026-09`: a point is a count of months, `year * 12 + month - 1`.
    Month,
    /// `2026-09-01`: a point is a count of days from 1970-01-01.
    Day,
    /// `2026-09-01T14:00`, with seconds and a fraction of them if written: a point is a count
    /// of microseconds from 1970-01-01T00:00, on the clock the column is written by.
    Clock,
}

/// The x column.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum XColumn {
    /// Plain numbers.
    Numbers(Vec<Number>),
    /// Dates or times of one form.
    Times {
        /// Their form.
        form: TimeForm,
        /// The offset from UTC every row is written with, in minutes; `None` without one.
        /// Nothing is converted by it.
        offset: Option<i16>,
        /// The points, in the unit the form says.
        at: Vec<i64>,
    },
    /// The categories of a bar chart, each once, in the order written.
    Names(Vec<String>),
}

impl XColumn {
    /// The number of rows.
    #[must_use]
    pub fn len(&self) -> usize {
        match self {
            XColumn::Numbers(values) => values.len(),
            XColumn::Times { at, .. } => at.len(),
            XColumn::Names(names) => names.len(),
        }
    }

    /// Whether there is no row.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// `a * b + c`. The years of a date are four digits, so no sum of the calendar saturates.
fn times_plus(a: i64, b: i64, c: i64) -> i64 {
    a.saturating_mul(b).saturating_add(c)
}

/// The days from 1970-01-01 of a date of the proleptic Gregorian calendar.
#[must_use]
pub fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    // Years start in March here, so that the leap day is the last one.
    let year = year.saturating_sub(i64::from(month <= 2));
    let era = year.div_euclid(400);
    let of_era = year.rem_euclid(400);
    let month = month.saturating_add(9).rem_euclid(12);
    let of_year = times_plus(153, month, 2)
        .div_euclid(5)
        .saturating_add(day)
        .saturating_sub(1);
    let leaps = of_era.div_euclid(4).saturating_sub(of_era.div_euclid(100));
    let of_era_days = times_plus(of_era, 365, leaps).saturating_add(of_year);
    times_plus(era, 146_097, of_era_days).saturating_sub(719_468)
}

/// The date of a count of days from 1970-01-01: year, month, day.
#[must_use]
pub fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days.saturating_add(719_468);
    let era = z.div_euclid(146_097);
    let of_era = z.rem_euclid(146_097);
    let year_of_era = of_era
        .saturating_sub(of_era.div_euclid(1460))
        .saturating_add(of_era.div_euclid(36_524))
        .saturating_sub(of_era.div_euclid(146_096))
        .div_euclid(365);
    let before = times_plus(365, year_of_era, year_of_era.div_euclid(4))
        .saturating_sub(year_of_era.div_euclid(100));
    let of_year = of_era.saturating_sub(before);
    let m = times_plus(5, of_year, 2).div_euclid(153);
    let day = of_year
        .saturating_sub(times_plus(153, m, 2).div_euclid(5))
        .saturating_add(1);
    let month = m.saturating_add(if m < 10 { 3 } else { -9 });
    let year = times_plus(era, 400, year_of_era).saturating_add(i64::from(month <= 2));
    (year, month, day)
}

/// One line of a chart.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Series {
    /// The column its values come from.
    pub column: Located<String>,
    /// Its name in the chart; the column's when absent.
    pub label: Option<Located<String>>,
    /// A kit colour role.
    pub color: Option<Located<Name>>,
    /// One value for each row; `None` where it is missing.
    pub values: Vec<Option<Number>>,
    /// Whether its name and last value stand at the end of its line.
    pub end_label: bool,
}

/// A level on the y axis, drawn as a dashed line.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Level {
    /// The level.
    pub y: Located<Number>,
    /// Its name; `{y}` stands for the level.
    pub label: Option<Located<String>>,
    /// A kit colour role.
    pub color: Option<Located<Name>>,
    /// `label_offset`: moves the name from where it was placed.
    pub offset: Option<Located<Point>>,
}

/// A range on the y axis, drawn as a tinted band.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Band {
    /// The lower and the upper end.
    pub y: Located<(Number, Number)>,
    /// Its name; `{y}` stands for the range.
    pub label: Option<Located<String>>,
    /// A kit colour role.
    pub color: Option<Located<Name>>,
    /// `label_offset`: moves the name from where it was placed.
    pub offset: Option<Located<Point>>,
}

/// A range between two columns of the data, drawn as a tint from one to the other.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Ranged {
    /// The column of its lower end.
    pub low: Located<String>,
    /// The column of its upper end.
    pub high: Located<String>,
    /// Both ends at each row, the lower first; `None` where either is missing.
    pub rows: Vec<Option<(Number, Number)>>,
    /// The narrowest other range that holds this one at every row, by its number.
    pub inside: Option<usize>,
    /// Its name.
    pub label: Option<Located<String>>,
    /// A kit colour role.
    pub color: Option<Located<Name>>,
}

/// A span of the x axis, drawn as a tinted band. Spans with one label are named once.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Stretch {
    /// Its two ends on the scale of the x column: parts of a number, a point in the unit of the
    /// dates' form, or the index of a category, the second then included.
    pub x: Located<(i128, i128)>,
    /// Its name.
    pub label: Option<Located<String>>,
    /// A kit colour role.
    pub color: Option<Located<Name>>,
}

/// A point of one series that the chart names.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Mark {
    /// Which series.
    pub series: usize,
    /// Which row of the data: one at which the series has a value.
    pub row: usize,
    /// Its name; `{x}`, `{y}` and in a scatter chart `{name}` stand for the point's.
    pub label: Located<String>,
    /// A second, quieter line.
    pub note: Option<Located<String>>,
    /// Where `x` was written.
    pub span: Span,
    /// `label_offset`: moves the name and the note from where they were placed.
    pub offset: Option<Located<Point>>,
}

/// The y axis.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct ValueAxis {
    /// Set above the axis.
    pub title: Option<Located<String>>,
    /// Written after a value in a label.
    pub unit: Option<Located<String>>,
    /// A logarithmic scale: every value is above zero.
    pub log: bool,
    /// The least value shown.
    pub from: Option<Located<Number>>,
    /// The greatest value shown.
    pub to: Option<Located<Number>>,
}

/// What a chart draws its values as.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Kind {
    /// A line through each series.
    #[default]
    Line,
    /// A bar for each value, from zero.
    Bar,
    /// One series, filled down or up to zero.
    Area,
    /// A point for each value, which no line joins.
    Scatter,
    /// A 2D matrix of categories, or an ISO-week daily calendar.
    Heatmap,
    /// A grid of equal unit squares filled by named parts.
    Waffle,
}

/// How a heat map's cells are arranged.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum HeatmapLayout {
    /// Two categorical axes: `x_categories` across (columns) and `y_categories` down (rows).
    Matrix {
        /// Column categories, left to right.
        x_categories: Vec<String>,
        /// Row categories, top to bottom.
        y_categories: Vec<String>,
        /// Values in row-major order (`row * x_categories.len() + col`); `None` for missing pairs.
        cells: Vec<Option<Number>>,
    },
    /// ISO-week calendar grid: 7 weekday rows (Mon = 0 .. Sun = 6) by `weeks` columns.
    Calendar {
        /// Days from 1970-01-01 of the Monday starting week 0.
        first_monday: i64,
        /// Number of week columns (1..=53).
        weeks: usize,
        /// Earliest date present in the data (days from 1970-01-01).
        first_day: i64,
        /// Latest date present in the data (days from 1970-01-01).
        last_day: i64,
        /// Values in row-major order (`weekday * weeks + week`); `None` for missing days.
        cells: Vec<Option<Number>>,
    },
}

/// Specification of a heat map (`kind = "heatmap"`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct HeatmapSpec {
    /// Matrix or ISO-week calendar.
    pub layout: HeatmapLayout,
    /// The column holding numeric cell values.
    pub value_column: Located<String>,
    /// The y category column (absent for calendar heat maps).
    pub y_column: Option<Located<String>>,
    /// Optional unit written after values and on the key.
    pub unit: Option<Located<String>>,
    /// Sequential ramp colour role (default `"blue"`).
    pub color: Option<Located<Name>>,
    /// Number of discrete ramp buckets (`2..=6`, default `5`).
    pub steps: Located<usize>,
    /// Optional pinned `[min, max]` scale domain.
    pub range: Option<Located<(Number, Number)>>,
    /// Optional diverging midpoint.
    pub mid: Option<Located<Number>>,
    /// Low-end colour role for a diverging scale (default `"blue"`).
    pub low_color: Option<Located<Name>>,
    /// High-end colour role for a diverging scale (default `"orange"`).
    pub high_color: Option<Located<Name>>,
    /// Whether to write each cell's formatted value centred inside its cell.
    pub values: bool,
    /// Number of data rows read.
    pub data_rows: usize,
}

/// One named share of a waffle chart.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct WafflePart {
    /// What the part is called in the legend.
    pub label: Located<String>,
    /// How many unit squares this part fills.
    pub count: Located<usize>,
    /// Optional kit colour role.
    pub color: Option<Located<Name>>,
}

/// Specification of a waffle chart (`kind = "waffle"`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct WaffleSpec {
    /// Number of rows (default `10`).
    pub rows: Located<usize>,
    /// Number of columns (default `10`).
    pub columns: Located<usize>,
    /// Named parts, in source order.
    pub parts: Vec<WafflePart>,
}

/// How a bar chart is laid out.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Bars {
    /// The series pile from zero instead of standing side by side.
    pub stack: bool,
    /// Categories down the left and values across.
    pub horizontal: bool,
    /// Each value is written by its bar.
    pub values: bool,
}

impl Default for Bars {
    fn default() -> Bars {
        Bars {
            stack: false,
            horizontal: false,
            values: true,
        }
    }
}

/// The x axis of a chart and the column of the data along it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct XAxis {
    /// The x column: strictly increasing, or for bars the categories as written. The points of
    /// [`Kind::Scatter`] are in any order.
    pub values: XColumn,
    /// A logarithmic x axis, which only [`Kind::Scatter`] has.
    pub log: bool,
    /// The column of the data along x, as `x` names it.
    pub column: Located<String>,
    /// Set under the x axis.
    pub title: Option<Located<String>>,
    /// Written after an x in a label.
    pub unit: Option<Located<String>>,
}

/// What a chart lays over its data, each kind in source order.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Overlays {
    /// Reference lines, in source order.
    pub lines: Vec<Level>,
    /// Bands, in source order.
    pub bands: Vec<Band>,
    /// Spans of the x axis.
    pub spans: Vec<Stretch>,
    /// Ranges between two columns. A label is numbered over bands, spans and these.
    pub ranges: Vec<Ranged>,
    /// Marked points, in source order.
    pub marks: Vec<Mark>,
}

/// How the plots of a chart are arranged and how large its box is.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Layout {
    /// Each series in its own plot, on shared scales: small multiples.
    pub panels: bool,
    /// The columns of panels; chosen from their number when absent.
    pub columns: Option<Located<usize>>,
    /// Width and height of the chart box in sub-units; the default when absent.
    pub size: Option<Located<(i32, i32)>>,
}

/// One `[chart.<id>]`, its data included.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Chart {
    /// Its id.
    pub name: Located<Name>,
    /// The table's header.
    pub span: Span,
    /// A line under the figure's title.
    pub subtitle: Option<Located<String>>,
    /// Where the data is from, in a line under the chart.
    pub source: Option<Located<String>>,
    /// What the values are drawn as.
    pub kind: Kind,
    /// How bars are laid out, read only for [`Kind::Bar`]; but `stack` is read for
    /// [`Kind::Area`] too.
    pub bars: Bars,
    /// The x axis and its column.
    pub x: XAxis,
    /// What the rows of [`Kind::Scatter`] are called, from the column `names` says.
    pub names: Option<Vec<Option<String>>>,
    /// The y axis.
    pub y: ValueAxis,
    /// The lines, in source order.
    pub series: Vec<Series>,
    /// Reference lines, bands, spans, ranges and marks.
    pub overlays: Overlays,
    /// Panels and the size of the box.
    pub layout: Layout,
    /// Heat map details, present only for [`Kind::Heatmap`].
    pub heatmap: Option<HeatmapSpec>,
    /// Waffle chart details, present only for [`Kind::Waffle`].
    pub waffle: Option<WaffleSpec>,
}

impl Chart {
    /// How far the source moves this label from where Tympan places it.
    #[must_use]
    pub fn label_offset(&self, part: ChartPart) -> Option<Point> {
        let offset = match part {
            ChartPart::Line(n) => self.overlays.lines.get(n)?.offset.as_ref(),
            ChartPart::Band(n) => self.overlays.bands.get(n)?.offset.as_ref(),
            ChartPart::Mark(n) | ChartPart::MarkNote(n) => {
                self.overlays.marks.get(n)?.offset.as_ref()
            }
            ChartPart::Subtitle
            | ChartPart::Source
            | ChartPart::YTitle
            | ChartPart::XTitle
            | ChartPart::XTick(_)
            | ChartPart::XPeriod(_)
            | ChartPart::PanelXTick(..)
            | ChartPart::PanelXPeriod(..)
            | ChartPart::PanelYTick(..)
            | ChartPart::YTick(_)
            | ChartPart::SeriesName(_)
            | ChartPart::SeriesValue(_)
            | ChartPart::Value(..)
            | ChartPart::Total(_)
            | ChartPart::Item(_)
            | ChartPart::ItemLabel(_)
            | ChartPart::Lane(_)
            | ChartPart::Cell(_)
            | ChartPart::CellValue(_)
            | ChartPart::KeySwatch(_)
            | ChartPart::KeyLabel(_)
            | ChartPart::Drawn(_) => None,
        };
        offset.map(|o| o.value)
    }

    /// Number of stroke groups this chart may use: grid, series, lines, marks, and
    /// bands/spans/ranges.
    #[must_use]
    pub fn stroke_groups(&self) -> usize {
        1_usize
            .saturating_add(self.series.len())
            .saturating_add(self.overlays.lines.len())
            .saturating_add(self.overlays.marks.len())
            .saturating_add(self.overlays.bands.len())
            .saturating_add(self.overlays.spans.len())
            .saturating_add(self.overlays.ranges.len())
    }

    /// What the strokes of a group are: the gridlines, then the series, the reference lines,
    /// the marks and the bands, each in the order written.
    #[must_use]
    pub fn drawn(&self, group: usize) -> Drawn {
        let Some(n) = group.checked_sub(1) else {
            return Drawn::Grid;
        };
        let Some(past) = n.checked_sub(self.series.len()) else {
            return Drawn::Series(n);
        };
        let Some(mark) = past.checked_sub(self.overlays.lines.len()) else {
            return Drawn::Line(past);
        };
        match mark.checked_sub(self.overlays.marks.len()) {
            Some(band) => Drawn::Band(band),
            None => Drawn::Mark(mark),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Number, NumberError, civil_from_days, days_from_civil};

    #[test]
    fn numbers_keep_every_digit_or_are_refused() {
        let n = |s: &str| Number::parse(s).expect(s);
        assert_eq!(n("1.5").parts(), 1_500_000_000_000);
        assert_eq!(n("-0.000000000001").parts(), -1);
        assert_eq!(n("12e-1"), n("1.2"));
        assert_eq!(n("1.200").written(n("1.200").places()), "1.2");
        assert_eq!(n("16.1").written(2), "16.10");
        assert_eq!(n("-0.05").written(1), "-0.1");
        assert_eq!(n("12345").written(0), "12,345");
        assert_eq!(n("999999999999.999").places(), 3);
        assert_eq!(Number::parse("1e13"), Err(NumberError::OutOfRange));
        assert_eq!(
            Number::parse("0.0000000000001"),
            Err(NumberError::OutOfRange)
        );
        assert_eq!(
            Number::parse("1.234567890123456"),
            Err(NumberError::OutOfRange)
        );
        for text in ["", "nan", "inf", "1,5", "1.2.3", "0x1F", "1e", "--1"] {
            assert_eq!(Number::parse(text), Err(NumberError::NotANumber), "{text}");
        }
    }

    #[test]
    fn days_and_dates_agree() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2000, 3, 1), 11_017);
        for days in -800_000..800_000 {
            let (y, m, d) = civil_from_days(days);
            assert_eq!(days_from_civil(y, m, d), days);
        }
    }
}
