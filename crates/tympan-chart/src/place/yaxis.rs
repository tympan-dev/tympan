//! The value axis: what it must hold, its range and ticks, and what a stated range or a
//! logarithmic scale cannot show.

use tympan_model::chart::{Chart, Kind, Number, XColumn};
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::figure::Figure;
use tympan_model::span::{Located, Span};

use crate::place::geometry::U;
use crate::place::line::Need;
use crate::place::look::SIZE;
use crate::place::stack;
use crate::scale;

/// The y axis: its range, its ticks and the decimals they are written with.
pub(super) struct Range {
    pub(super) low: i128,
    pub(super) high: i128,
    pub(super) ticks: Vec<i128>,
    pub(super) places: u32,
    /// Places follow the logarithm of a value.
    pub(super) log: bool,
}

/// An end of a stated range.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Side {
    From,
    To,
}

/// Every value the y axis must hold, with what names it in a message: the data, the reference
/// lines, both ends of each band and those of each range at every row.
pub(super) fn shown(chart: &Chart) -> impl Iterator<Item = (Number, Shown<'_>)> {
    // Of a stack the axis holds each row's sum, which no layer of it is above.
    let stacked = stack::is(chart);
    let sums = stack::totals(chart).enumerate();
    let sums = sums.map(|(row, v)| (v, Shown::Stack(row)));
    let sums = sums.filter(move |_| stacked);
    let data = chart.series.iter().filter(move |_| !stacked).flat_map(|s| {
        let name = s.label.as_ref().unwrap_or(&s.column).value.as_str();
        let rows = s.values.iter().enumerate();
        rows.filter_map(move |(row, v)| Some(((*v)?, Shown::Row(name, row))))
    });
    let lines = chart.overlays.lines.iter().map(|l| l.y.value).enumerate();
    let lines = lines.map(|(n, v)| (v, Shown::Line(n)));
    let bands = chart.overlays.bands.iter().enumerate().flat_map(|(n, b)| {
        let (low, high) = b.y.value;
        [(low, Shown::Band(n)), (high, Shown::Band(n))]
    });
    let ranges = chart.overlays.ranges.iter().flat_map(|r| {
        let rows = r.rows.iter().enumerate();
        rows.filter_map(|(row, ends)| Some((row, (*ends)?)))
            .flat_map(move |(row, (low, high))| {
                let (a, b) = (r.low.value.as_str(), r.high.value.as_str());
                [(low, Shown::Row(a, row)), (high, Shown::Row(b, row))]
            })
    });
    data.chain(sums).chain(lines).chain(bands).chain(ranges)
}

/// The grain of the y axis: whole where all it holds and its stated ends are.
pub(super) fn grain(chart: &Chart) -> i128 {
    let stated = [&chart.y.from, &chart.y.to].into_iter().flatten();
    let held = shown(chart).map(|(v, _)| v.parts());
    scale::grain(held.chain(stated.map(|n| n.value.parts())))
}

#[derive(Clone, Copy)]
pub(super) enum Shown<'a> {
    Row(&'a str, usize),
    Stack(usize),
    Line(usize),
    Band(usize),
}

/// The values past one end of the stated range: how many, and the furthest.
pub(super) struct Past<'a> {
    pub(super) count: usize,
    pub(super) value: Number,
    pub(super) what: Shown<'a>,
}

pub(super) fn past(chart: &Chart, side: Side) -> Option<Past<'_>> {
    let bound = match side {
        Side::From => chart.y.from.as_ref(),
        Side::To => chart.y.to.as_ref(),
    }?
    .value;
    let mut found: Option<Past<'_>> = None;
    for (value, what) in shown(chart) {
        let beyond = match side {
            Side::From => value < bound,
            Side::To => value > bound,
        };
        if !beyond {
            continue;
        }
        let count = found.as_ref().map_or(0, |p| p.count).saturating_add(1);
        let further = found.as_ref().is_none_or(|p| match side {
            Side::From => value < p.value,
            Side::To => value > p.value,
        });
        match &mut found {
            Some(p) if !further => p.count = count,
            _ => found = Some(Past { count, value, what }),
        }
    }
    found
}

/// G014 for one end of the range, if values lie past it.
pub(super) fn outside(figure: &Figure, chart: &Chart, side: Side) -> Option<Diagnostic> {
    let past = past(chart, side)?;
    let (key, bound, beyond, furthest) = match side {
        Side::From => ("from", chart.y.from.as_ref()?, "below", "least"),
        Side::To => ("to", chart.y.to.as_ref()?, "above", "greatest"),
    };
    let what = match past.what {
        Shown::Row(name, row) => format!("{name}, row {}", row.saturating_add(1)),
        Shown::Stack(row) => format!("the stack at row {}", row.saturating_add(1)),
        Shown::Line(n) => format!("lines[{n}]"),
        Shown::Band(n) => format!("bands[{n}]"),
    };
    let (values, are) = if past.count == 1 {
        ("value", "is")
    } else {
        ("values", "are")
    };
    let mut diagnostic = Diagnostic::new(
        Code::G014,
        format!(
            "{} {values} of the chart {are} {beyond} {} = {}; the {furthest} is {} ({what}). \
             Every value must be shown: widen `{key}` or remove it.",
            past.count,
            bound.path,
            bound.value.written(bound.value.places()),
            past.value.written(past.value.places()),
        ),
    );
    diagnostic
        .subjects
        .push(figure.subject(None, &bound.path, bound.span));
    Some(diagnostic)
}

/// A wider end for a stated range that leaves values out.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Widening {
    /// The key: `chart.sales.y.to`.
    pub path: String,
    /// Where its value was written.
    pub span: Span,
    /// The new value as TOML: the next step past the furthest value.
    pub value: String,
}

/// For each end of the y axis that values lie past, the value that would hold them. It is a
/// candidate: whoever offers it runs it first.
#[must_use]
pub fn widenings(chart: &Chart) -> Vec<Widening> {
    let values = || shown(chart).map(|(v, _)| v.parts());
    let (Some(least), Some(greatest)) = (values().min(), values().max()) else {
        return Vec::new();
    };
    [Side::From, Side::To]
        .into_iter()
        .filter_map(|side| {
            past(chart, side)?;
            let stated = |n: &Option<Located<Number>>| n.as_ref().map(|n| n.value.parts());
            let (bound, low, high) = match side {
                Side::From => (&chart.y.from, None, stated(&chart.y.to)),
                Side::To => (&chart.y.to, stated(&chart.y.from), None),
            };
            let bound = bound.as_ref()?;
            let ends = (
                low.unwrap_or(least).min(least),
                high.unwrap_or(greatest).max(greatest),
            );
            let step = scale::step(ends, low.is_none(), high.is_none(), 6, grain(chart));
            let to = match side {
                Side::From => least.div_euclid(step).saturating_mul(step),
                Side::To => scale::up(greatest, step).saturating_mul(step),
            };
            let to = Number::from_parts(to)?;
            Some(Widening {
                path: bound.path.clone(),
                span: bound.span,
                value: to.written(to.places()).replace(',', ""),
            })
        })
        .collect()
}

/// G014 for the first thing a logarithmic scale has no place for: a value, a reference
/// level, an end of a band or a stated end of the axis that is zero or below.
pub(super) fn not_positive(figure: &Figure, chart: &Chart) -> Option<Diagnostic> {
    let ends = [&chart.y.from, &chart.y.to].into_iter().flatten();
    let found = shown(chart)
        .find(|(v, _)| v.parts() <= 0)
        .map(|(value, what)| {
            let (path, span) = match what {
                Shown::Row(..) | Shown::Stack(_) => (chart.name.path.as_str(), chart.name.span),
                Shown::Line(n) => chart.overlays.lines.get(n).map_or_else(
                    || (chart.name.path.as_str(), chart.name.span),
                    |l| (l.y.path.as_str(), l.y.span),
                ),
                Shown::Band(n) => chart.overlays.bands.get(n).map_or_else(
                    || (chart.name.path.as_str(), chart.name.span),
                    |b| (b.y.path.as_str(), b.y.span),
                ),
            };
            let what = match what {
                Shown::Row(name, row) => {
                    format!("{name} at {}", scale::moment(&chart.x.values, row))
                }
                Shown::Stack(row) => {
                    format!("the stack at {}", scale::moment(&chart.x.values, row))
                }
                Shown::Line(_) => format!("the reference line {path}"),
                Shown::Band(_) => format!("an end of the band {path}"),
            };
            (value, what, path, span)
        })
        .or_else(|| {
            let end = ends.into_iter().find(|n| n.value.parts() <= 0)?;
            let what = format!("the axis end {}", end.path);
            Some((end.value, what, end.path.as_str(), end.span))
        });
    let (value, what, path, span) = found?;
    let mut diagnostic = Diagnostic::new(
        Code::G014,
        format!(
            "{what} is {}, and a log scale has no place for zero or below. Remove it, or use a \
             linear scale.",
            value.written(value.places())
        ),
    );
    diagnostic.subjects.push(figure.subject(None, path, span));
    Some(diagnostic)
}

/// G014 for an x of a logarithmic axis at or below zero.
pub(super) fn x_not_positive(figure: &Figure, chart: &Chart) -> Option<Diagnostic> {
    let XColumn::Numbers(all) = &chart.x.values else {
        return None;
    };
    let mut rows = all.iter().enumerate().filter(|_| chart.x.log);
    let (row, value) = rows.find(|(_, v)| v.parts() <= 0)?;
    let named = chart.names.as_ref().and_then(|n| n.get(row));
    let named = named.and_then(Option::as_deref);
    let which = named.map_or_else(
        || format!("in row {}", row.saturating_add(1)),
        |name| format!("at {name}"),
    );
    let column = &chart.x.column;
    let mut diagnostic = Diagnostic::new(
        Code::G014,
        format!(
            "{} {which} is {}, and a log scale has no place for zero or below. Remove the row, \
             or use a linear scale.",
            column.value,
            value.written(value.places())
        ),
    );
    let subject = figure.subject(None, &column.path, column.span);
    diagnostic.subjects.push(subject);
    Some(diagnostic)
}

/// A logarithmic axis: between round numbers, or the stated ends.
pub(super) fn log_range(chart: &Chart, need: &Need) -> Range {
    let values = || shown(chart).map(|(v, _)| v.parts());
    let (least, greatest) = (values().min().unwrap_or(1), values().max().unwrap_or(1));
    let low = chart.y.from.as_ref().map(|n| n.value.parts());
    // Over a decade or more the axis starts at a power of ten, so that its foot is labelled.
    let low = low.unwrap_or_else(|| {
        if greatest >= least.saturating_mul(10) {
            scale::decade_down(least)
        } else {
            scale::round_down(least)
        }
    });
    let mut high = chart.y.to.as_ref().map(|n| n.value.parts());
    if high.is_none() {
        let mut top = scale::round_up(greatest.max(low.saturating_add(1)));
        for _ in 0..need.higher {
            top = scale::round_up(top.saturating_add(1));
        }
        high = Some(top);
    }
    let high = high.unwrap_or(greatest);
    Range {
        low,
        high,
        ticks: scale::log_ticks(low, high),
        places: 0,
        log: true,
    }
}

/// G015 for bars or an area that would not start at zero: a stated end on the wrong side of it,
/// or a log scale, which has no zero.
pub(super) fn not_zero(figure: &Figure, chart: &Chart) -> Option<Diagnostic> {
    let from = chart.y.from.as_ref().filter(|n| n.value.parts() > 0);
    let to = chart.y.to.as_ref().filter(|n| n.value.parts() < 0);
    let area = chart.kind == Kind::Area;
    let (message, path, span) = match from.or(to) {
        Some(end) => (
            format!(
                "{} = {} leaves zero out: {}",
                end.path,
                end.value.written(end.value.places()),
                if area {
                    "an area's height is its value, so an area starts at zero. Remove it, or \
                     take `kind` out to draw a line."
                } else {
                    "a bar's length is its value, so bars start at zero. Remove it."
                }
            ),
            &end.path,
            end.span,
        ),
        None if chart.y.log => (
            format!(
                "chart.{}.y: {} at zero and a log scale has none. Use a linear scale, or a line \
                 chart.",
                chart.name.value,
                if area { "an area starts" } else { "bars start" }
            ),
            &chart.name.path,
            chart.name.span,
        ),
        None => return None,
    };
    let mut diagnostic = Diagnostic::new(Code::G015, message);
    diagnostic.subjects.push(figure.subject(None, path, span));
    Some(diagnostic)
}

/// How many steps of a value axis the chart's height has room for, 44 units each.
pub(crate) fn steps_that_fit(chart: &Chart) -> i128 {
    let height = chart.layout.size.as_ref().map_or(SIZE.1, |s| s.value.1);
    i128::from(height.div_euclid(44 * U))
}

/// The range that holds every value, or the stated one when every value is inside it.
pub(super) fn range(
    figure: &Figure,
    chart: &Chart,
    need: &Need,
    most: i128,
    fit: i128,
) -> Result<Range, Vec<Diagnostic>> {
    let values = || shown(chart).map(|(v, _)| v.parts());
    if chart.y.log
        && let Some(found) = not_positive(figure, chart)
    {
        return Err(vec![found]);
    }
    let (mut low, mut high) = (values().min().unwrap_or(0), values().max().unwrap_or(0));
    if chart.kind == Kind::Area {
        (low, high) = (low.min(0), high.max(0));
    }
    if chart.kind == Kind::Area && low == high {
        high = Number::ONE.parts();
    } else if low == high {
        let one = Number::ONE.parts();
        (low, high) = (low.saturating_sub(one), high.saturating_add(one));
    }
    let from = chart.y.from.as_ref().map(|n| n.value.parts());
    let to = chart.y.to.as_ref().map(|n| n.value.parts());
    let found: Vec<Diagnostic> = [Side::From, Side::To]
        .into_iter()
        .filter_map(|side| outside(figure, chart, side))
        .collect();
    if !found.is_empty() {
        return Err(found);
    }
    if chart.y.log {
        let range = log_range(chart, need);
        if range.low < range.high {
            return Ok(range);
        }
    }
    let low = from.unwrap_or(low);
    let high = to.unwrap_or(high);
    if low >= high {
        let mut diagnostic = Diagnostic::new(
            Code::G014,
            "The stated end of the y axis leaves no room for the data.",
        );
        diagnostic
            .subjects
            .push(figure.subject(None, &chart.name.path, chart.name.span));
        return Err(vec![diagnostic]);
    }
    let step = scale::axis_step(
        (low, high),
        from.is_some(),
        to.is_some(),
        most,
        fit,
        grain(chart),
    );
    let below = low.div_euclid(step.max(1)).saturating_mul(step);
    let low = from.unwrap_or(below);
    // A step more where a marked point found no room above it.
    let above = i128::from(need.higher).saturating_mul(step);
    let high = to.unwrap_or_else(|| {
        scale::up(high, step)
            .saturating_mul(step)
            .saturating_add(above)
    });
    Ok(Range {
        low,
        high,
        ticks: scale::multiples(low, high, step),
        places: Number::from_parts(step).map_or(0, Number::places),
        log: false,
    })
}
