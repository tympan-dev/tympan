//! Charts from data: scales, ticks, exact positions, label placement and the drawing of a chart
//! ([charts RFC]). The crate does no I/O and takes its measurements through the model's
//! `Measure`, as layout does.
//!
//! [`place`] builds the scene and the drawing; the kernel judges the scene as it does a
//! diagram's, and [`findings`] adds what it cannot yet see: a label on a line.
//!
//! [charts RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-charts.md#design-and-boundaries

mod digits;
mod leaders;
mod place;
pub mod scale;
pub mod stroke;

use std::collections::BTreeMap;

use tympan_kernel::{Role, Scene};
use tympan_model::chart::Chart;
use tympan_model::diag::{ChartSummary, Code, Diagnostic, SeriesSummary};
use tympan_model::drawing::Drawing;
use tympan_model::figure::Figure;
use tympan_model::geom::Rect;
use tympan_model::id::ItemTable;

pub use place::{Widening, place, widenings};

/// The most diagnostics of one code of one run.
const SHOWN: usize = 10;

/// What a chart's lines break: a G002 for one that leaves the chart's box, and a G013 for each
/// pair of a label and a group of lines closer than [`stroke::INK_GAP`]. Tested code, not the
/// proved kernel: a report says so in `tested_only`.
#[must_use]
pub fn findings(
    figure: &Figure,
    chart: &Chart,
    scene: &Scene,
    items: &ItemTable,
    drawing: &Drawing,
) -> Vec<Diagnostic> {
    let subject = |diagnostic: &mut Diagnostic, what| {
        diagnostic
            .subjects
            .push(figure.subject(what, &chart.name.path, chart.name.span));
    };
    let strokes = stroke::strokes(drawing);
    if strokes.len() > stroke::MAX_STROKES {
        let mut diagnostic = Diagnostic::new(
            Code::S016,
            format!(
                "The chart is {} straight pieces of line, past the {} that are checked.",
                strokes.len(),
                stroke::MAX_STROKES
            ),
        );
        subject(&mut diagnostic, None);
        return vec![diagnostic];
    }
    let mut found = Vec::new();
    let outside = strokes.iter().find(|s| {
        s.parent
            .and_then(|p| scene.items.get(p))
            .is_some_and(|item| !stroke::within(**s, item.slot))
    });
    if let Some(s) = outside {
        let mut diagnostic = Diagnostic::new(
            Code::G002,
            format!("A line of {} leaves the chart.", group_name(chart, s.group)),
        );
        subject(&mut diagnostic, None);
        found.push(diagnostic);
    }
    for (group, over) in leaders::over(&drawing.ops).into_iter().take(SHOWN) {
        let mut diagnostic = Diagnostic::new(
            Code::G016,
            format!(
                "The line from {} to its name runs over {}. {}",
                group_name(chart, group),
                group_name(chart, over),
                if group
                    >= chart
                        .series
                        .len()
                        .saturating_add(chart.lines.len())
                        .saturating_add(1)
                {
                    "Mark fewer points, or give the chart a larger `size`."
                } else {
                    "Set `end_label = false` on it."
                },
            ),
        );
        subject(&mut diagnostic, None);
        found.push(diagnostic);
    }
    let mut touching = 0_usize;
    for (n, item) in scene.items.iter().enumerate() {
        if item.role != Role::Label || touching >= SHOWN {
            continue;
        }
        let room = Rect {
            x0: item.rect.x0.min(item.slot.x0),
            y0: item.rect.y0.min(item.slot.y0),
            x1: item.rect.x1.max(item.slot.x1),
            y1: item.rect.y1.max(item.slot.y1),
        };
        // The first stroke of each group speaks for it.
        let mut groups: BTreeMap<usize, stroke::Stroke> = BTreeMap::new();
        for &s in &strokes {
            if stroke::meets(s, room) {
                groups.entry(s.group).or_insert(s);
            }
        }
        let Some(what) = items.get(n) else { continue };
        for (group, s) in groups {
            let (dx, dy) = stroke::clearing(s, room);
            let (distance, way) = match (dx, dy) {
                (0, y) if y < 0 => (y.saturating_neg(), "up"),
                (0, y) => (y, "down"),
                (x, _) if x < 0 => (x.saturating_neg(), "left"),
                (x, _) => (x, "right"),
            };
            let mut diagnostic = Diagnostic::new(
                Code::G013,
                format!(
                    "The label {} is less than 1 unit from {}; it would clear {} units {way}. \
                     Shorten the label.",
                    figure.report_id(what),
                    group_name(chart, group),
                    distance.saturating_add(1023).div_euclid(1024),
                ),
            );
            subject(&mut diagnostic, Some(what));
            found.push(diagnostic);
            touching = touching.saturating_add(1);
        }
    }
    found
}

/// A group of lines as a source names it.
fn group_name(chart: &Chart, group: usize) -> String {
    let id = &chart.name.value;
    let Some(n) = group.checked_sub(1) else {
        return format!("the gridlines of {id}");
    };
    let Some(past) = n.checked_sub(chart.series.len()) else {
        return format!("{id}.series[{n}]");
    };
    let Some(mark) = past.checked_sub(chart.lines.len()) else {
        return format!("{id}.line[{past}]");
    };
    match mark.checked_sub(chart.marks.len()) {
        Some(band) => format!("{id}.band[{band}]"),
        None => format!("the point of {id}.mark[{mark}]"),
    }
}

/// What a report says a chart holds.
#[must_use]
pub fn summary(chart: &Chart) -> ChartSummary {
    ChartSummary {
        id: chart.name.value.to_string(),
        rows: chart.x.len(),
        series: chart
            .series
            .iter()
            .map(|s| SeriesSummary {
                column: s.column.value.clone(),
                drawn: s.values.iter().flatten().count(),
                missing: s.values.iter().filter(|v| v.is_none()).count(),
            })
            .collect(),
        tested_only: vec![Code::G013, Code::G016],
    }
}
