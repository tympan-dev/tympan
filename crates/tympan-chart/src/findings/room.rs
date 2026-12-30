//! W015: values with no room to be written.

use super::common::SHOWN;
use crate::place;
use std::collections::BTreeSet;
use tympan_kernel::Scene;
use tympan_model::chart::{Chart, Kind, XColumn};
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::figure::Figure;
use tympan_model::id::{ChartPart, ItemRef, ItemTable};

/// W015: a bar chart or heat map that writes its values has some with no room, and did not write
/// them.
pub(super) fn left_out(
    figure: &Figure,
    chart: &Chart,
    scene: &Scene,
    items: &ItemTable,
) -> Option<Diagnostic> {
    if chart.kind == Kind::Heatmap {
        let spec = chart.heatmap.as_ref()?;
        if !spec.values {
            return None;
        }
        let written: BTreeSet<&ItemRef> = (0..scene.items.len())
            .filter_map(|n| items.get(n))
            .collect();
        let part = |idx| ItemRef::Chart(chart.name.value.clone(), ChartPart::CellValue(idx));
        let mut missing: Vec<String> = place::cells::filled_cell_names(spec)
            .into_iter()
            .filter(|(idx, _)| !written.contains(&part(*idx)))
            .map(|(_, label)| label)
            .collect();
        let all = missing.len();
        if all == 0 {
            return None;
        }
        let rest = all.saturating_sub(SHOWN);
        missing.truncate(SHOWN);
        let more = if rest == 0 {
            String::new()
        } else {
            format!(" and {rest} more")
        };
        let mut diagnostic = Diagnostic::new(
            Code::W015,
            format!(
                "{all} cell value{} of {} {} no room and {} not written: {}{more}. Give the chart \
                 a larger `size`, or set `values = false`.",
                if all == 1 { "" } else { "s" },
                chart.name.value,
                if all == 1 { "has" } else { "have" },
                if all == 1 { "is" } else { "are" },
                missing.join(", "),
            ),
        );
        diagnostic
            .subjects
            .push(figure.subject(None, &chart.name.path, chart.name.span));
        return Some(diagnostic);
    }
    if chart.kind != Kind::Bar || !chart.bars.values {
        return None;
    }
    let written: BTreeSet<&ItemRef> = (0..scene.items.len())
        .filter_map(|n| items.get(n))
        .collect();
    let part = |part| ItemRef::Chart(chart.name.value.clone(), part);
    let XColumn::Names(categories) = &chart.x.values else {
        return None;
    };
    let category = |row: usize| categories.get(row).map_or("", String::as_str);
    let mut missing = Vec::new();
    for (series, row) in place::fills(chart) {
        // A zero in a stack has no segment to label, and the total says the sum.
        let zero = chart
            .series
            .get(series)
            .and_then(|s| s.values.get(row).copied().flatten())
            .is_some_and(|v| v.parts() == 0);
        if chart.bars.stack && zero {
            continue;
        }
        if !written.contains(&part(ChartPart::Value(series, row))) {
            let name = chart.series.get(series).map_or("", |s| &s.column.value);
            missing.push(format!("{name} of {}", category(row)));
        }
    }
    for row in place::totalled(chart) {
        if !written.contains(&part(ChartPart::Total(row))) {
            missing.push(format!("the total of {}", category(row)));
        }
    }
    let all = missing.len();
    if all == 0 {
        return None;
    }
    let rest = all.saturating_sub(SHOWN);
    missing.truncate(SHOWN);
    let more = if rest == 0 {
        String::new()
    } else {
        format!(" and {rest} more")
    };
    let mut diagnostic = Diagnostic::new(
        Code::W015,
        format!(
            "{all} value{} of {} {} no room and {} not written: {}{more}. The value axis is \
             drawn so that the bars can still be read. Give the chart a larger `size`, set \
             `horizontal = true`, or drop `values`.",
            if all == 1 { "" } else { "s" },
            chart.name.value,
            if all == 1 { "has" } else { "have" },
            if all == 1 { "is" } else { "are" },
            missing.join(", "),
        ),
    );
    diagnostic
        .subjects
        .push(figure.subject(None, &chart.name.path, chart.name.span));
    Some(diagnostic)
}
