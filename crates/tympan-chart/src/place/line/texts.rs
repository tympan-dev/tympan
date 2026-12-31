//! The texts that take room beside the plot: the value labels and the names.

use tympan_model::chart::Number;
use tympan_model::diag::Diagnostic;
use tympan_model::id::ChartPart;

use super::Need;
use super::job::Job;
use crate::place::colors::{band_role, role};
use crate::place::frame::too_wide;
use crate::place::geometry::U;
use crate::place::naming::Level;
use crate::place::scatter;
use crate::place::sheet::{Set, Sheet};
use crate::place::words::{end_value, series_name, styled, with_level, with_unit, worded};
use crate::place::yaxis::Range;
use crate::scale;

/// The labels of the value axis.
pub(super) struct YLabels {
    /// Each tick with its label.
    pub(super) set: Vec<(i128, Set)>,
    /// The ticks as written, without the unit.
    pub(super) written: Vec<String>,
    /// The widest label.
    pub(super) width: i32,
}

/// Sets the labels of the value axis.
pub(super) fn y_labels(
    job: &Job<'_>,
    sheet: &Sheet<'_>,
    y: &Range,
) -> Result<YLabels, Vec<Diagnostic>> {
    let &Job {
        chart, ref note, ..
    } = job;
    let one = |d: Diagnostic| vec![d];
    // Room to the left for the y labels, to the right for the names, below for the x labels.
    let mut y_labels = Vec::new();
    let mut y_width = 0;
    let mut written: Vec<String> = y
        .ticks
        .iter()
        .map(|&t| {
            let n = Number::from_parts(t);
            n.map_or_else(String::new, |n| {
                n.written(if y.log { n.places() } else { y.places })
            })
        })
        .collect();
    written.iter_mut().for_each(scale::group_four);
    let axis: Vec<String> = written.iter().map(|w| scale::minus(w)).collect();
    let top = y.ticks.len().saturating_sub(1);
    for (n, (&tick, written)) in y.ticks.iter().zip(written).enumerate() {
        let written = scale::minus(&written);
        // A unit is seen at least once: on the topmost label of the axis.
        let written = if n == top {
            with_unit(chart, written)
        } else {
            written
        };
        let mut set = sheet
            .set(&written, note, &chart.name.path, chart.span)
            .map_err(one)?;
        set.even(sheet.measure, &written, note);
        y_width = y_width.max(set.width());
        y_labels.push((tick, set));
    }
    Ok(YLabels {
        set: y_labels,
        written: axis,
        width: y_width,
    })
}

/// The names of the series and of the lines and bands, sorted by where each will stand.
pub(super) struct Names<'a> {
    /// The name and last value of each series named at the end of its line.
    pub(super) ends: EndNames,
    /// The names of a stack's layers that stand in them, and that stand at the right.
    pub(super) in_layers: Vec<(usize, Set)>,
    pub(super) beside_layers: Vec<(usize, Set)>,
    /// The names of lines and bands that stand outside the plot, and inside it.
    pub(super) outside: Vec<(Level<'a>, Set)>,
    pub(super) inside: Vec<Level<'a>>,
    /// The widest of what stands at the right.
    pub(super) width: i32,
}

/// Sets the names; G002 for one too wide to stand anywhere.
pub(super) fn names<'a>(
    job: &Job<'a>,
    sheet: &Sheet<'_>,
    need: &Need,
    axis_places: u32,
) -> Result<Names<'a>, Vec<Diagnostic>> {
    let &Job {
        figure,
        chart,
        ref strong,
        ..
    } = job;
    let mut end_width = 0;
    let (ends, in_layers, beside_layers) = {
        let (ends, width) = end_names(job, sheet)?;
        end_width = end_width.max(width);
        let layers = layer_names(job, sheet, need)?;
        end_width = end_width.max(layers.width);
        (ends, layers.inside, layers.beside)
    };
    let (outside, inside): (Vec<_>, Vec<_>) = level_names(job, axis_places)?
        .into_iter()
        .partition(|l| need.outside.contains(&l.key));
    let across_chart = job.across_chart;
    let one = |d: Diagnostic| vec![d];
    let mut outside_sets = Vec::new();
    for level in outside {
        let set = sheet
            .set(&level.text, strong, &level.label.path, level.label.span)
            .map_err(one)?;
        if set.width() > across_chart >> 1 {
            let at = level.label;
            let found = too_wide(
                figure,
                (&at.path, at.span),
                set.width(),
                across_chart,
                false,
            );
            return Err(vec![found]);
        }
        end_width = end_width.max(set.width());
        outside_sets.push((level, set));
    }
    if end_width > across_chart >> 1 {
        let at = &chart.name;
        let found = too_wide(
            figure,
            (&at.path, chart.span),
            end_width,
            across_chart,
            true,
        );
        return Err(vec![found]);
    }
    Ok(Names {
        ends,
        in_layers,
        beside_layers,
        outside: outside_sets,
        inside,
        width: end_width,
    })
}

/// The name and last value of each series that has them at the end of its line.
pub(super) type EndNames = Vec<Option<(Set, Set)>>;

/// The end names, and the widest pair.
pub(super) fn end_names(
    job: &Job<'_>,
    sheet: &Sheet<'_>,
) -> Result<(EndNames, i32), Vec<Diagnostic>> {
    let &Job {
        figure,
        chart,
        stacked,
        ref strong,
        ref edge,
        ..
    } = job;
    let one = |d: Diagnostic| vec![d];
    let mut names = Vec::new();
    let mut end_width = 0;
    for series in &chart.series {
        if !series.end_label || stacked || scatter::is(chart) {
            names.push(None);
            continue;
        }
        let shown = series_name(figure, series);
        let name_set = sheet
            .set(&shown.value, strong, &shown.path, shown.span)
            .map_err(one)?;
        let written = end_value(chart, series, false).unwrap_or_default();
        // A single number keeps the font's own spacing: only a column of them is evened.
        let value_set = sheet
            .set(&written, edge, &series.column.path, series.column.span)
            .map_err(one)?;
        let pair = name_set.width().saturating_add(6 * U);
        end_width = end_width.max(pair.saturating_add(value_set.width()));
        names.push(Some((name_set, value_set)));
    }
    Ok((names, end_width))
}

/// The names of a stack's layers.
pub(super) struct LayerNames {
    pub(super) inside: Vec<(usize, Set)>,
    pub(super) beside: Vec<(usize, Set)>,
    /// The widest of those beside.
    pub(super) width: i32,
}

pub(super) fn layer_names(
    job: &Job<'_>,
    sheet: &Sheet<'_>,
    need: &Need,
) -> Result<LayerNames, Vec<Diagnostic>> {
    let &Job {
        figure,
        chart,
        stacked,
        ref strong,
        ..
    } = job;
    let one = |d: Diagnostic| vec![d];
    let mut end_width = 0;
    // A stack is named in its layers; those with no room there, at the right.
    let mut in_layers = Vec::new();
    let mut beside_layers = Vec::new();
    let layered = chart.series.iter().enumerate();
    for (n, series) in layered.filter(|(_, s)| stacked && s.end_label) {
        let shown = series_name(figure, series);
        let set = sheet
            .set(&shown.value, strong, &shown.path, shown.span)
            .map_err(one)?;
        if need.layers.contains(&n) {
            end_width = end_width.max(set.width());
            beside_layers.push((n, set));
        } else {
            in_layers.push((n, set));
        }
    }
    Ok(LayerNames {
        inside: in_layers,
        beside: beside_layers,
        width: end_width,
    })
}

/// The names the lines, bands and ranges state, with the colour of each.
pub(super) fn level_names<'a>(
    job: &Job<'a>,
    axis_places: u32,
) -> Result<Vec<Level<'a>>, Vec<Diagnostic>> {
    let &Job {
        figure, chart, kit, ..
    } = job;
    let one = |d: Diagnostic| vec![d];
    // The names of the lines and bands, and those of them that stand outside the plot.
    let mut levels_named = Vec::new();
    for (n, level) in chart.overlays.lines.iter().enumerate() {
        let Some(label) = &level.label else { continue };
        let value = worded(chart, level.y.value, axis_places);
        levels_named.push(Level {
            key: (false, n),
            label,
            text: with_level(figure, &label.value, &value),
            part: ChartPart::Line(n),
            color: role(figure, chart, kit, level.color.as_ref()).map_err(one)?,
        });
    }
    for (n, band) in chart.overlays.bands.iter().enumerate() {
        let Some(label) = &band.label else { continue };
        let (low, high) = band.y.value;
        let low = styled(low, axis_places.max(low.places()));
        let range = format!("{low} to {}", worded(chart, high, axis_places));
        levels_named.push(Level {
            key: (true, n),
            label,
            text: with_level(figure, &label.value, &range),
            part: ChartPart::Band(n),
            color: band_role(figure, chart, kit, band.color.as_ref()).map_err(one)?,
        });
    }
    // Ranges between columns are numbered after the bands among names, and after the spans too
    // among the chart's parts.
    let first_range = chart.overlays.bands.len();
    for (n, range) in chart.overlays.ranges.iter().enumerate() {
        let Some(label) = &range.label else { continue };
        let part = first_range.saturating_add(chart.overlays.spans.len());
        levels_named.push(Level {
            key: (true, first_range.saturating_add(n)),
            label,
            text: label.value.clone(),
            part: ChartPart::Band(part.saturating_add(n)),
            color: role(figure, chart, kit, range.color.as_ref()).map_err(one)?,
        });
    }
    Ok(levels_named)
}
