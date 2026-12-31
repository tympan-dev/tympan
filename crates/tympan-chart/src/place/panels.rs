//! Small multiples: each series in its own plot, on shared scales ([charts RFC, "Small
//! multiples"]). Every plot is the same size to the sub-unit, whatever is written in it.
//!
//! [charts RFC, "Small multiples"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-charts.md#small-multiples

use tympan_model::chart::Chart;
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::figure::Figure;
use tympan_model::id::ItemTable;
use tympan_model::kit::{ColorRole, Kit};
use tympan_model::placed::Placed;
use tympan_model::text::Measure;

use self::data::data;
use self::draw::{Axes, Scales, frames, panels_in_rows, tints, x_title};
use self::layout::{Job, columns_of_plots, outer, rows_of_plots, y_labels};
use self::names::{Plots, gridlines_again, marks, shared_names};
use crate::place::colors::{no_colour, role};
use crate::place::frame::source_line;
use crate::place::geometry::U;
use crate::place::look::{HUES, QUIET};
use crate::place::sheet::{Sheet, finished};
use crate::place::span;
use crate::place::words::with_x_unit;
use crate::scale;
use crate::scale::Tick;

mod data;
mod draw;
mod grid;
mod layout;
mod names;
pub use grid::default_size;

/// Between two plots side by side, and between a row's plots and the next row's headings.
const BETWEEN_COLUMNS: i32 = 22 * U;
/// Between the x label at one plot's end and the nearest label of the next, at least.
const CLEAR: i32 = 8 * U;
const BETWEEN_ROWS: i32 = 24 * U;
/// From the top of a heading to the top of its plot.
const HEADING: i32 = 30 * U;
/// The default height a row adds once the single chart's height is passed.
const ROW: i32 = 150 * U;
/// The room between two columns of plots whose end labels reach `(left, right)` past them.
fn column_gap((left, right): (i32, i32)) -> i32 {
    BETWEEN_COLUMNS.max(left.saturating_add(right).saturating_add(CLEAR))
}

/// What the `t`th tick of x says: the last carries the unit.
fn x_label(chart: &Chart, ticks: &[Tick], t: usize) -> String {
    let label = ticks
        .get(t)
        .map_or_else(String::new, |tick| tick.label.clone());
    if t.saturating_add(1) == ticks.len() {
        with_x_unit(chart, label)
    } else {
        label
    }
}
/// The colour of each panel: one hue for all, as their headings name them, unless a series
/// states its own.
#[expect(
    clippy::result_large_err,
    reason = "a diagnostic is what a run returns"
)]
fn hues(figure: &Figure, chart: &Chart, kit: &Kit) -> Result<Vec<ColorRole>, Diagnostic> {
    chart
        .series
        .iter()
        .map(|series| match &series.color {
            Some(color) => role(figure, chart, kit, Some(color)),
            None => {
                let first = HUES.first().copied().unwrap_or(QUIET);
                let found = kit.palette.colors.iter().find(|(n, _)| n.as_str() == first);
                found.map(|(_, role)| *role).ok_or_else(|| {
                    let path = &series.column.path;
                    let mut diagnostic = Diagnostic::new(Code::K003, no_colour(kit, path, first));
                    let span = series.column.span;
                    diagnostic.subjects.push(figure.subject(None, path, span));
                    diagnostic
                })
            }
        })
        .collect()
}

pub(super) fn place(
    figure: &Figure,
    chart: &Chart,
    kit: &Kit,
    measure: &dyn Measure,
) -> Result<Placed, Vec<Diagnostic>> {
    let mut sheet = Sheet {
        figure,
        measure,
        items: Vec::new(),
        table: ItemTable::default(),
        ops: Vec::new(),
    };
    let job = Job::of(figure, chart, kit);
    let outer = outer(&job, &mut sheet)?;
    let frame = outer.frame;

    let (mut rows, y) = rows_of_plots(&job, &mut sheet, frame)?;
    let labels = y_labels(&job, &sheet, &y, frame)?;
    let points = scale::points(&chart.x.values);
    let at = (rows.columns, labels.left_edge);
    let across = columns_of_plots(&job, &sheet, frame, at, &points)?;
    let colors = hues(figure, chart, kit).map_err(|d| vec![d])?;
    let titled = rows.titled.take();
    let scales = Scales {
        points,
        tall: rows.tall,
        wide: across.wide,
        y,
    };
    let mut panels = panels_in_rows(&colors, &rows, &across, &scales, labels.left_edge);

    tints(&job, &mut sheet, &mut panels, &scales)?;
    let axes = Axes {
        job: &job,
        scales: &scales,
        across: &across,
        labels: &labels.set,
        frame,
    };
    let gridlines = frames(&axes, &mut sheet, &panels, rows.columns)?;
    if let Some(set) = titled {
        x_title(&job, &mut sheet, set, frame, (labels.left_edge, rows.under));
    }
    data(&job, &mut sheet, &panels, &scales)?;

    let plots = Plots {
        job: &job,
        panels: &panels,
        scales: &scales,
        canvas: outer.canvas.x1,
        across: outer.across,
    };
    marks(&plots, &mut sheet)?;
    shared_names(&plots, &mut sheet, &gridlines, rows.columns)?;
    gridlines_again(&plots, &mut sheet, &gridlines);
    let edges: Vec<i32> = panels.iter().map(|panel| panel.x0).collect();
    span::starts(&mut sheet, figure, chart, kit, &edges)?;
    let named = (&chart.name.value, chart.source.as_ref());
    let canvas = source_line(&mut sheet, figure, named, kit, outer.canvas)?;
    Ok(finished(sheet, canvas, kit)?.with_axis(labels.written))
}
