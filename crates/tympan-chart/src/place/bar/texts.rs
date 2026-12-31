//! Every text of a bar chart, set before any place is chosen.

use tympan_model::chart::{Chart, Number};
use tympan_model::diag::Diagnostic;
use tympan_model::id::ChartPart;
use tympan_model::kit::{ColorRole, TextStyle};
use tympan_model::text::{literal, outside_math};

use super::data::{fills, sums, total_of};
use super::job::{Job, Naming, Styles};
use crate::place::colors::{band_role, role};
use crate::place::sheet::{Set, Sheet};
use crate::place::words::{places, series_name, styled, with_level, worded};

/// The category names, shaped.
pub(super) struct Texts {
    /// Each category's name, on one line or two.
    pub(super) categories: Vec<Vec<Set>>,
    /// The widest of their lines.
    pub(super) widest: i32,
}

/// `text` on one line when it fits `room`, else on the two that are narrowest at their widest.
pub(super) fn wrapped(
    sheet: &Sheet<'_>,
    text: &str,
    style: &TextStyle,
    room: i32,
    chart: &Chart,
) -> Result<Vec<Set>, Vec<Diagnostic>> {
    let set = |t: &str| {
        sheet
            .set(t, style, &chart.name.path, chart.span)
            .map_err(|d| vec![d])
    };
    let one = set(text)?;
    if one.width() <= room {
        return Ok(vec![one]);
    }
    let mut best: Option<(i32, Set, Set)> = None;
    for (at, _) in text.match_indices(' ') {
        let (first, second) = text.split_at(at);
        let (first, second) = (set(first.trim())?, set(second.trim())?);
        let wide = first.width().max(second.width());
        if best.as_ref().is_none_or(|b| wide < b.0) {
            best = Some((wide, first, second));
        }
    }
    Ok(match best {
        Some((wide, first, second)) if wide < one.width() => vec![first, second],
        Some(_) | None => vec![one],
    })
}

/// A marked bar's name and note: the mark, its series and row, and the two texts.
pub(super) type MarkText = (usize, usize, usize, Set, Option<Set>);

/// The name of a line or band: its value on the axis, the text, its colour and its part.
pub(super) type LevelText = (i128, Set, ColorRole, ChartPart);

/// The texts of the values and the names, with the widest of each kind.
pub(super) struct Words {
    /// The bars drawn, and the value of each.
    pub(super) bars: Vec<(usize, usize)>,
    pub(super) values: Vec<Set>,
    pub(super) value_width: i32,
    pub(super) totals: Vec<Option<(Set, bool)>>,
    pub(super) names: Vec<Vec<Set>>,
    pub(super) name_width: i32,
    pub(super) levels: Vec<LevelText>,
    pub(super) level_width: i32,
    pub(super) marked: Vec<MarkText>,
    pub(super) mark_width: i32,
}

/// Sets every text but those of the axes.
pub(super) fn words(job: &Job<'_>, sheet: &Sheet<'_>) -> Result<Words, Vec<Diagnostic>> {
    let &Job {
        figure,
        chart,
        kit,
        plan,
        width,
        styles:
            Styles {
                ref note,
                ref edge,
                ref strong,
                ..
            },
        ..
    } = job;
    let one = |d: Diagnostic| vec![d];
    // Every text, before any place is chosen.
    let places_of = chart.series.iter().map(places).max().unwrap_or(0);
    // Zero is written `0`, however many decimals the others take.
    let word = |v: Number| {
        if v.parts() == 0 {
            worded(chart, Number::whole(0), 0)
        } else {
            worded(chart, v, places_of)
        }
    };
    let mut values: Vec<Set> = Vec::new();
    let mut value_width = 0;
    let bars = fills(chart);
    for &(n, row) in &bars {
        let v = chart
            .series
            .get(n)
            .and_then(|s| s.values.get(row).copied().flatten())
            .unwrap_or_default();
        let written = set_text(job, sheet, &word(v), edge)?;
        value_width = value_width.max(written.width());
        values.push(written);
    }
    let mut totals: Vec<Option<(Set, bool)>> = Vec::new();
    for row in 0..chart.x.values.len() {
        let (_, under) = sums(chart, row);
        let total = total_of(chart, row);
        totals.push(match total {
            Some(t) => {
                let written = set_text(job, sheet, &word(t), strong)?;
                value_width = value_width.max(written.width());
                Some((written, under < 0))
            }
            None => None,
        });
    }
    let mut names = Vec::new();
    let mut name_width = 0;
    for s in &chart.series {
        let shown = series_name(figure, s);
        // No room at all asks for two lines, where the name has a space to break at.
        let room = if plan.naming == Naming::Wrapped {
            0
        } else {
            i32::MAX
        };
        let written = wrapped(sheet, &shown.value, strong, room, chart)?;
        name_width = written.iter().map(Set::width).fold(name_width, i32::max);
        names.push(written);
    }
    let mut levels = Vec::new();
    let mut level_width = 0;
    for (n, level) in chart.overlays.lines.iter().enumerate() {
        let Some(label) = &level.label else { continue };
        let value = worded(chart, level.y.value, places_of);
        let color = role(figure, chart, kit, level.color.as_ref()).map_err(one)?;
        let text = with_level(figure, &label.value, &value);
        let written = sheet
            .set(&text, strong, &label.path, label.span)
            .map_err(one)?;
        level_width = level_width.max(written.width());
        levels.push((level.y.value.parts(), written, color, ChartPart::Line(n)));
    }
    for (n, band) in chart.overlays.bands.iter().enumerate() {
        let Some(label) = &band.label else { continue };
        let (a, b) = band.y.value;
        let a_text = styled(a, places_of.max(a.places()));
        let range = format!("{a_text} to {}", worded(chart, b, places_of));
        let color = band_role(figure, chart, kit, band.color.as_ref()).map_err(one)?;
        let text = with_level(figure, &label.value, &range);
        let written = sheet
            .set(&text, strong, &label.path, label.span)
            .map_err(one)?;
        level_width = level_width.max(written.width());
        let middle = a.parts().saturating_add(b.parts()) >> 1;
        levels.push((middle, written, color, ChartPart::Band(n)));
    }
    let mut marked = Vec::new();
    let mut mark_width = 0;
    for (n, mark) in chart.overlays.marks.iter().enumerate() {
        let value = chart
            .series
            .get(mark.series)
            .and_then(|s| s.values.get(mark.row).copied().flatten());
        let Some(value) = value else { continue };
        let fill = |t: &str| {
            let (x, y) = (crate::place::words::along_x(chart, mark.row), word(value));
            let put = |words: &str, x: &str| words.replace("{x}", x).replace("{y}", &y);
            if figure.settings.math {
                outside_math(t, |words| put(words, &literal(&x)))
            } else {
                put(t, &x)
            }
        };
        let label = sheet
            .set(
                &fill(&mark.label.value),
                strong,
                &mark.label.path,
                mark.label.span,
            )
            .map_err(one)?;
        let second = match &mark.note {
            Some(t) => Some(
                sheet
                    .set(&fill(&t.value), note, &t.path, t.span)
                    .map_err(one)?,
            ),
            None => None,
        };
        mark_width = mark_width
            .max(label.width())
            .max(second.as_ref().map_or(0, Set::width));
        marked.push((n, mark.series, mark.row, label, second));
    }
    if [name_width, level_width, mark_width]
        .iter()
        .any(|&w| w > width >> 1)
    {
        return Err(job.too_long(name_width.max(level_width).max(mark_width)));
    }
    Ok(Words {
        bars,
        values,
        value_width,
        totals,
        names,
        name_width,
        levels,
        level_width,
        marked,
        mark_width,
    })
}

/// `text` set in `style`, a fault being the chart's.
pub(super) fn set_text(
    job: &Job<'_>,
    sheet: &Sheet<'_>,
    text: &str,
    style: &TextStyle,
) -> Result<Set, Vec<Diagnostic>> {
    sheet
        .set(text, style, &job.chart.name.path, job.chart.span)
        .map_err(|d| vec![d])
}
