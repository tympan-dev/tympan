//! A chart to a placed figure: the title, the plot, its axes, its lines and the names at
//! their ends ([charts RFC, "Axes, labels and looks"]).
//!
//! The scene holds the chart's box and one item for every label. Lines are in the drawing
//! alone, and [`crate::findings`] judges the labels against them.
//!
//! [charts RFC, "Axes, labels and looks"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-charts.md#axes-labels-and-looks

use tympan_model::chart::{Chart, Kind};
use tympan_model::diag::Diagnostic;
use tympan_model::figure::Figure;
use tympan_model::kit::Kit;
use tympan_model::placed::Placed;
use tympan_model::text::Measure;

use crate::place::line::{Need, drawn};
use crate::place::yaxis::{not_zero, x_not_positive};

mod area;
mod bar;
pub(crate) mod cells;
mod colors;
mod frame;
mod geometry;
mod groups;
mod line;
mod look;
mod naming;
mod panels;
mod range;
pub(crate) mod scatter;
mod sheet;
mod span;
pub(crate) mod stack;
mod timeline;
mod tinted;
mod words;
mod yaxis;

pub(crate) use bar::{fills, totalled};
pub use cells::{MIN_STEP_APART, diverging_ramp, pick_text_color, sequential_ramp};
pub use panels::default_size;
pub use range::tints;
pub use scatter::tones;
pub use timeline::{place as place_timeline, timeline_findings, timeline_stroke_finding};
pub use yaxis::{Widening, widenings};

/// Places a figure that is one chart.
///
/// # Errors
///
/// A value outside a stated range (G014), a colour the kit lacks (K003) or text that cannot be
/// set.
pub fn place(
    figure: &Figure,
    chart: &Chart,
    kit: &Kit,
    measure: &dyn Measure,
) -> Result<Placed, Vec<Diagnostic>> {
    match chart.kind {
        Kind::Bar => return bar::place(figure, chart, kit, measure),
        Kind::Heatmap | Kind::Waffle => return cells::place(figure, chart, kit, measure),
        Kind::Area => {
            if let Some(found) = not_zero(figure, chart) {
                return Err(vec![found]);
            }
        }
        Kind::Line => {}
        Kind::Scatter => {
            if let Some(found) = x_not_positive(figure, chart) {
                return Err(vec![found]);
            }
        }
    }
    if chart.layout.panels {
        return panels::place(figure, chart, kit, measure);
    }
    let mut need = Need::default();
    loop {
        let (placed, short) = drawn(figure, chart, kit, measure, &need)?;
        if !need.take(&short) {
            return Ok(placed);
        }
    }
}
