//! What a report says a chart holds.

use crate::place;
use tympan_model::chart::{Chart, Kind};
use tympan_model::diag::{ChartSummary, Code, SeriesSummary};
use tympan_model::drawing::OpKind;
use tympan_model::id::{ChartPart, ItemRef};
use tympan_model::placed::Placed;

/// The columns of a stack of areas whose names are not in their layers but at the right.
fn named_at_right(chart: &Chart, placed: &Placed) -> Vec<String> {
    if !place::stack::is(chart) {
        return Vec::new();
    }
    let ends = placed.drawing().ops.iter().filter_map(|op| match &op.kind {
        OpKind::Area { upper, .. } => upper.last().map(|p| p.x),
        OpKind::Line { .. }
        | OpKind::Rule { .. }
        | OpKind::Dot { .. }
        | OpKind::Rect { .. }
        | OpKind::Route { .. }
        | OpKind::Head { .. }
        | OpKind::Polygon { .. }
        | OpKind::Glyphs { .. }
        | OpKind::Outline { .. }
        | OpKind::Curve { .. }
        | OpKind::Symbol { .. } => None,
    });
    let Some(end) = ends.max() else {
        return Vec::new();
    };
    let items = placed.scene().items.iter().enumerate();
    items
        .filter(|(_, item)| item.rect.x0 > end)
        .filter_map(|(n, _)| {
            let ItemRef::Chart(_, ChartPart::SeriesName(n)) = placed.items().get(n)? else {
                return None;
            };
            chart.series.get(*n)
        })
        .map(|s| s.column.value.clone())
        .collect()
}

/// What a report says a chart holds.
#[must_use]
pub fn summary(chart: &Chart, placed: &Placed) -> ChartSummary {
    let cells = place::cells::cell_summary(chart);
    let (domain, steps, rows, tested_only) = match chart.kind {
        Kind::Heatmap => {
            let (domain, steps, rows, has_values) = match &chart.heatmap {
                Some(spec) => {
                    let scale = place::cells::HeatmapScale::of(spec);
                    (
                        Some(scale.domain_strings()),
                        scale.step_strings(),
                        spec.data_rows,
                        spec.values,
                    )
                }
                None => (None, Vec::new(), 0, false),
            };
            let tested = has_values.then_some(Code::W015).into_iter().collect();
            (domain, steps, rows, tested)
        }
        Kind::Waffle => {
            let rows = chart.waffle.as_ref().map_or(0, |w| w.parts.len());
            (None, Vec::new(), rows, vec![Code::W008])
        }
        Kind::Line | Kind::Bar | Kind::Area | Kind::Scatter => {
            let tested = [
                Code::G013,
                Code::G016,
                Code::W007,
                Code::W008,
                Code::W009,
                Code::W010,
            ]
            .into_iter()
            .chain((chart.kind == Kind::Bar).then_some(Code::W015))
            .chain((chart.kind != Kind::Bar).then_some(Code::W016))
            .chain((chart.bars.stack && chart.kind != Kind::Line).then_some(Code::W019))
            .chain(
                chart
                    .overlays
                    .ranges
                    .iter()
                    .any(|r| r.inside.is_some())
                    .then_some(Code::W020),
            )
            .collect();
            (None, Vec::new(), chart.x.values.len(), tested)
        }
    };
    ChartSummary {
        id: chart.name.value.to_string(),
        kind: match chart.kind {
            Kind::Line => "line",
            Kind::Bar => "bar",
            Kind::Area => "area",
            Kind::Scatter => "scatter",
            Kind::Heatmap => "heatmap",
            Kind::Waffle => "waffle",
        }
        .to_owned(),
        rows,
        series: chart
            .series
            .iter()
            .map(|s| SeriesSummary {
                column: s.column.value.clone(),
                drawn: s.values.iter().flatten().count(),
                missing: s.values.iter().filter(|v| v.is_none()).count(),
                missing_at_end: s.values.iter().rev().take_while(|v| v.is_none()).count(),
            })
            .collect(),
        named_at_right: named_at_right(chart, placed),
        cells,
        domain,
        steps,
        tested_only,
    }
}
