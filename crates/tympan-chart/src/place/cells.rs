//! Cell-grid charts: categorical matrix heat maps, ISO-week calendar heat maps, and waffle
//! charts ([cells-in-a-grid RFC]).
//!
//! Every cell and key swatch is emitted as a kernel `Role::Box` item, and every axis label,
//! centred cell value and key label as a kernel `Role::Label` item inside its checked slot.
//! The existing Lean-proved kernel checker verifies `G001`–`G005` on both 1x and pixel-snapped
//! scenes.
//!
//! [cells-in-a-grid RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-cells-in-a-grid.md

mod calendar;
mod colors;
mod grid;
mod key;
mod matrix;
mod ramp;
mod scale;
mod summary;
mod waffle;

use tympan_model::chart::{Chart, HeatmapLayout, HeatmapSpec, Kind, Number};
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::figure::Figure;
use tympan_model::kit::{Kit, Rgb8, TextStyle};
use tympan_model::placed::Placed;
use tympan_model::text::Measure;

use crate::place::frame::tabular;
use calendar::Calendar;
use colors::resolve_ramp;
use matrix::Matrix;

pub use ramp::{MIN_STEP_APART, diverging_ramp, pick_text_color, sequential_ramp};
pub(crate) use scale::HeatmapScale;
pub(crate) use summary::{cell_summary, filled_cell_names};

/// Entry point for placing a `Kind::Heatmap` or `Kind::Waffle` chart.
pub(super) fn place(
    figure: &Figure,
    chart: &Chart,
    kit: &Kit,
    measure: &dyn Measure,
) -> Result<Placed, Vec<Diagnostic>> {
    match chart.kind {
        Kind::Heatmap => {
            let Some(spec) = &chart.heatmap else {
                return Err(vec![Diagnostic::new(
                    Code::I001,
                    "Heatmap chart is missing its specification.",
                )]);
            };
            place_heatmap(figure, chart, spec, kit, measure)
        }
        Kind::Waffle => {
            let Some(spec) = &chart.waffle else {
                return Err(vec![Diagnostic::new(
                    Code::I001,
                    "Waffle chart is missing its specification.",
                )]);
            };
            waffle::place(figure, chart, spec, kit, measure)
        }
        Kind::Line | Kind::Bar | Kind::Area | Kind::Scatter => Err(vec![Diagnostic::new(
            Code::I001,
            "Unexpected chart kind routed to cell-grid placement.",
        )]),
    }
}

/// What a heat map of either layout is placed from.
pub(super) struct Heat<'a> {
    pub(super) figure: &'a Figure,
    pub(super) chart: &'a Chart,
    pub(super) spec: &'a HeatmapSpec,
    pub(super) kit: &'a Kit,
    pub(super) measure: &'a dyn Measure,
    pub(super) scale: HeatmapScale,
    pub(super) ramp: Vec<Rgb8>,
}

impl Heat<'_> {
    /// The style of the values in the cells.
    pub(super) fn value_style(&self) -> TextStyle {
        let mut style = tabular(&self.kit.typography.text.edge);
        style.weight = 600;
        style
    }

    /// The fill of the cell holding `value`.
    pub(super) fn fill(&self, value: Number) -> Rgb8 {
        let b = self.scale.bucket(value, self.ramp.len());
        self.ramp.get(b).copied().unwrap_or(self.kit.palette.muted)
    }
}

/// Places a categorical matrix or ISO-week calendar heat map.
fn place_heatmap(
    figure: &Figure,
    chart: &Chart,
    spec: &HeatmapSpec,
    kit: &Kit,
    measure: &dyn Measure,
) -> Result<Placed, Vec<Diagnostic>> {
    let heat = Heat {
        figure,
        chart,
        spec,
        kit,
        measure,
        ramp: resolve_ramp(figure, chart, spec, kit)?,
        scale: HeatmapScale::of(spec),
    };
    match &spec.layout {
        HeatmapLayout::Matrix {
            x_categories,
            y_categories,
            cells,
        } => matrix::place(
            &heat,
            Matrix {
                x_categories,
                y_categories,
                cells,
            },
        ),
        HeatmapLayout::Calendar {
            first_monday,
            weeks,
            first_day,
            last_day,
            cells,
        } => calendar::place(
            &heat,
            Calendar {
                first_monday: *first_monday,
                weeks: *weeks,
                first_day: *first_day,
                last_day: *last_day,
                cells,
            },
        ),
    }
}
