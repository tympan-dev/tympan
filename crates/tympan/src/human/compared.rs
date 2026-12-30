//! What changed since an earlier version, in words.

use super::*;

/// An exact number of 1024ths, for reading: at most two decimals.
pub(super) fn short(value: Units) -> String {
    let text = format!("{:.2}", f64::from(value.0) / 1024.0);
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0" } else { text }.to_owned()
}

/// A displacement: `120 right, 4 up`.
pub(super) fn went(dx: Units, dy: Units) -> String {
    let way = |v: Units, less: &str, more: &str| {
        (v.0 != 0).then(|| {
            let way = if v.0 < 0 { less } else { more };
            format!("{} {way}", short(Units(v.0.saturating_abs())))
        })
    };
    [way(dx, "left", "right"), way(dy, "up", "down")]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(", ")
}

/// `changes` for a person: the source, the canvas, what the edit names and what followed.
pub(super) fn compared(changes: &Changes) -> String {
    let shared: String = changes
        .chart
        .iter()
        .chain(changes.charts.values())
        .flat_map(|chart| &chart.shared_files)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(|file| format!("  data: {file} is the same file for both versions, as it is now\n"))
        .collect();
    if changes.same {
        return format!("\nno changes against {}\n{shared}", changes.before);
    }
    let mut out = format!("\nchanges against {}:\n", changes.before);
    let mut line = |text: String| {
        out.push_str(&text);
        out.push('\n');
    };
    let quoted = |v: &Option<String>| {
        v.as_deref()
            .unwrap_or_default()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    for change in &changes.source {
        let path = &change.path;
        line(match change.op {
            ChangeOp::Set => format!(
                "  source: {path} {} -> {}",
                quoted(&change.old),
                quoted(&change.new)
            ),
            ChangeOp::Add => format!("  source: {path} added {}", quoted(&change.new))
                .trim_end()
                .to_owned(),
            ChangeOp::Remove => format!("  source: {path} removed {}", quoted(&change.old))
                .trim_end()
                .to_owned(),
            ChangeOp::Move => format!("  source: {path} was {} before", quoted(&change.old)),
        });
    }
    if let Some(canvas) = &changes.canvas {
        line(format!(
            "  canvas: {} x {} -> {} x {}",
            short(canvas.before.width),
            short(canvas.before.height),
            short(canvas.after.width),
            short(canvas.after.height)
        ));
    }
    shared.lines().map(str::to_owned).for_each(&mut line);
    if let Some(chart) = &changes.chart {
        data(chart).into_iter().for_each(&mut line);
    }
    for (id, chart) in &changes.charts {
        line(format!("  chart {id}:"));
        for detail in data(chart) {
            line(format!("  {detail}"));
        }
    }
    if let Some(timeline) = &changes.timeline {
        timeline_data(timeline).into_iter().for_each(&mut line);
    }
    if !changes.added.is_empty() {
        line(format!("  new: {}", changes.added.join(", ")));
    }
    if !changes.removed.is_empty() {
        line(format!("  gone: {}", changes.removed.join(", ")));
    }
    for named in [true, false] {
        let head = if named {
            "  what the edit names:"
        } else {
            "  what followed:"
        };
        let moved = changes
            .moved
            .iter()
            .filter(|m| m.named == named)
            .map(|m| format!("    moved {}: {}", went(m.dx, m.dy), m.ids.join(", ")));
        let resized = changes
            .resized
            .iter()
            .filter(|r| r.named == named)
            .map(|r| {
                let (a, b) = (r.before, r.after);
                let by = went(
                    Units(b.x.0.saturating_sub(a.x.0)),
                    Units(b.y.0.saturating_sub(a.y.0)),
                );
                let by = if by.is_empty() {
                    by
                } else {
                    format!(", its corner {by}")
                };
                format!(
                    "    resized {}: {} x {} -> {} x {}{by}",
                    r.id,
                    short(a.width),
                    short(a.height),
                    short(b.width),
                    short(b.height)
                )
            });
        // Routes that only stretched are one line; each of the others says what happened.
        let stretched: Vec<&str> = changes
            .routes
            .iter()
            .filter(|r| r.named == named && r.notes.is_empty())
            .map(|r| r.id.as_str())
            .collect();
        let stretched = (!stretched.is_empty())
            .then(|| format!("    same path, new lengths: {}", stretched.join(", ")));
        let routes = changes
            .routes
            .iter()
            .filter(|r| r.named == named && !r.notes.is_empty())
            .map(|r| {
                let what = match r.change {
                    RouteChange::Rerouted => "rerouted",
                    RouteChange::Reshaped => "reshaped",
                    RouteChange::Crossing => "crossings of",
                };
                let notes = r.notes.join("; ");
                format!("    {what} {} ({} -> {}): {notes}", r.id, r.from, r.to)
            })
            .chain(stretched);
        let all: Vec<String> = moved.chain(resized).chain(routes).collect();
        if !all.is_empty() {
            line(head.to_owned());
            all.into_iter().for_each(&mut line);
        }
    }
    line(format!("  unmoved: {} other(s)", changes.unmoved));
    out
}

/// The data and axes of a chart, one line to each thing that differs, and what stayed.
pub(super) fn data(chart: &ChartChanges) -> Vec<String> {
    let mut lines = Vec::new();
    if chart.rows_added > 0 || chart.rows_removed > 0 {
        lines.push(format!(
            "  data: {} row(s) added, {} removed",
            chart.rows_added, chart.rows_removed
        ));
    }
    if !chart.series_added.is_empty() {
        lines.push(format!("  new series: {}", chart.series_added.join(", ")));
    }
    if !chart.series_removed.is_empty() {
        let gone = chart.series_removed.join(", ");
        lines.push(format!("  series gone: {gone}"));
    }
    for series in &chart.values {
        let mut said: Vec<String> = [(series.added, "added"), (series.removed, "removed")]
            .into_iter()
            .filter(|&(n, _)| n > 0)
            .map(|(n, what)| format!("{n} {what}"))
            .collect();
        if let Some(most) = &series.largest {
            said.push(format!(
                "{} changed, most at {}: {} -> {}",
                series.changed, most.x, most.before, most.after
            ));
        }
        lines.push(format!(
            "  values of {}: {}",
            series.column,
            said.join(", ")
        ));
    }
    if let Some(x) = &chart.x {
        let (a, b) = (&x.before, &x.after);
        lines.push(format!(
            "  x axis: {} to {} -> {} to {}",
            a.from, a.to, b.from, b.to
        ));
    }
    if let Some(y) = &chart.y {
        let (a, b) = (&y.before, &y.after);
        lines.push(format!(
            "  y axis: {} to {} ({} ticks) -> {} to {} ({} ticks)",
            a.from, a.to, a.count, b.from, b.to, b.count
        ));
    }
    for mark in &chart.marks {
        let (a, b) = (&mark.before, &mark.after);
        lines.push(format!(
            "  point of {}: {}, {} -> {}, {}",
            mark.id, a.x, a.value, b.x, b.value
        ));
    }
    let mut stayed = Vec::new();
    if !chart.series_same.is_empty() {
        stayed.push(format!("the values of {}", chart.series_same.join(", ")));
    }
    if chart.x.is_none() {
        stayed.push("the x axis".to_owned());
    }
    if chart.y.is_none() {
        stayed.push("the y axis".to_owned());
    }
    if !stayed.is_empty() {
        lines.push(format!("  stayed: {}", stayed.join(", ")));
    }
    lines
}

/// What changed in a timeline's items and time axis.
pub(super) fn timeline_data(timeline: &TimelineChanges) -> Vec<String> {
    let mut lines = Vec::new();
    if !timeline.items_added.is_empty() {
        lines.push(format!("  new items: {}", timeline.items_added.join(", ")));
    }
    if !timeline.items_removed.is_empty() {
        lines.push(format!(
            "  items gone: {}",
            timeline.items_removed.join(", ")
        ));
    }
    for item in &timeline.items {
        let mut parts: Vec<String> = item
            .dates
            .iter()
            .map(|d| format!("{} {} -> {}", d.field, d.before, d.after))
            .collect();
        if let Some([before, after]) = &item.lane {
            parts.push(format!("lane {before} -> {after}"));
        }
        if let Some([before, after]) = item.row {
            parts.push(format!("row {before} -> {after}"));
        }
        let note = if item.by_label {
            " (matched by lane, label and order)"
        } else {
            ""
        };
        lines.push(format!("  {}: {}{note}", item.id, parts.join(", ")));
    }
    if !timeline.matched_by_label.is_empty() {
        lines.push(format!(
            "  matched without id (by lane, label and order): {}",
            timeline.matched_by_label.join(", ")
        ));
    }
    if let Some(x) = &timeline.x {
        let (a, b) = (&x.before, &x.after);
        lines.push(format!(
            "  x axis: {} to {} -> {} to {}",
            a.from, a.to, b.from, b.to
        ));
    }
    lines
}
