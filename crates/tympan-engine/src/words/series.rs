//! The readings of a sequence, a chart and a timeline.

use super::*;

pub(super) fn sequence_reading(sequence: &Sequence, placed: &Placed) -> SequenceReading {
    // Participant order from placed boxes left to right, falling back to declared order.
    let mut placed_lifelines: Vec<(i64, Name)> = placed
        .scene()
        .items
        .iter()
        .zip(placed.items().iter())
        .filter_map(|(item, what)| {
            let ItemRef::Box(name) = what else {
                return None;
            };
            (item.role == Role::Box).then(|| (mid_x2(item.rect), name.clone()))
        })
        .collect();
    placed_lifelines.sort_by_key(|(mx, _)| *mx);
    let mut seen = BTreeSet::new();
    let mut names: Vec<Name> = placed_lifelines
        .into_iter()
        .filter_map(|(_, name)| seen.insert(name.clone()).then_some(name))
        .collect();
    if names.is_empty() {
        names = sequence
            .participants
            .iter()
            .map(|p| p.name.value.clone())
            .collect();
    }

    let raw: Vec<(String, String)> = names
        .iter()
        .map(|name| {
            let text = sequence
                .participants
                .iter()
                .find(|p| p.name.value == *name)
                .map(|p| plain_label(&p.label.value))
                .unwrap_or_default();
            let display = if text.is_empty() {
                name.to_string()
            } else {
                text
            };
            (name.to_string(), display)
        })
        .collect();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for (_, label) in &raw {
        let n = counts.entry(label.clone()).or_default();
        *n = n.saturating_add(1);
    }
    let labels: BTreeMap<String, String> = raw
        .into_iter()
        .map(|(id, label)| {
            let display = if counts.get(label.as_str()).copied().unwrap_or(0) > 1 {
                format!("{label} ({id})")
            } else {
                label
            };
            (id, display)
        })
        .collect();

    let messages = sequence
        .steps
        .iter()
        .filter(|step| matches!(step.kind, StepKind::Message(_)))
        .count();
    let mut frames = Vec::new();
    for step in &sequence.steps {
        if let StepKind::Open { group, .. } = step.kind {
            let word = group.word().to_owned();
            if !frames.contains(&word) {
                frames.push(word);
            }
        }
    }

    SequenceReading {
        lifelines: names.into_iter().map(|n| n.to_string()).collect(),
        labels,
        messages,
        frames,
    }
}

pub(super) fn chart_reading(chart: &Chart, placed: &Placed) -> ChartReading {
    chart_reading_for(chart, placed.axis())
}

pub(super) fn chart_reading_for(chart: &Chart, axis: &[String]) -> ChartReading {
    let kind = match chart.kind {
        ChartKind::Line => "line",
        ChartKind::Bar => "bar",
        ChartKind::Area => "area",
        ChartKind::Scatter => "scatter",
        ChartKind::Heatmap => "heatmap",
        ChartKind::Waffle => "waffle",
    }
    .to_owned();
    let series = if let Some(waffle) = &chart.waffle {
        waffle
            .parts
            .iter()
            .map(|p| plain_label(&p.label.value))
            .collect()
    } else if let Some(heatmap) = &chart.heatmap {
        vec![plain_label(&heatmap.value_column.value)]
    } else {
        chart
            .series
            .iter()
            .map(|s| {
                let text = s
                    .label
                    .as_ref()
                    .map_or(s.column.value.as_str(), |l| l.value.as_str());
                plain_label(text)
            })
            .collect()
    };
    let x = if chart.x.values.is_empty() {
        None
    } else {
        let points = scale::points(&chart.x.values);
        let least = points
            .iter()
            .enumerate()
            .min_by_key(|(_, at)| **at)
            .map_or(0, |(row, _)| row);
        let most = points
            .iter()
            .enumerate()
            .max_by_key(|(_, at)| **at)
            .map_or(0, |(row, _)| row);
        Some([
            scale::moment(&chart.x.values, least),
            scale::moment(&chart.x.values, most),
        ])
    };
    let y = axis
        .first()
        .zip(axis.last())
        .map(|(a, b)| [a.clone(), b.clone()]);
    ChartReading { kind, series, x, y }
}

pub(super) fn timeline_reading(timeline: &Timeline) -> TimelineReading {
    let lanes = timeline
        .lanes
        .iter()
        .map(|l| plain_label(&l.name.value))
        .collect();
    let from = timeline
        .axis
        .from
        .as_ref()
        .map(|w| w.written.value.clone())
        .or_else(|| {
            timeline
                .items
                .iter()
                .map(|item| {
                    let w = match &item.extent {
                        Extent::Span { from, .. } => from,
                        Extent::Point { at } => at,
                    };
                    (w.begins, w.written.value.as_str())
                })
                .chain(
                    timeline
                        .lines
                        .iter()
                        .map(|l| (l.x.begins, l.x.written.value.as_str())),
                )
                .chain(
                    timeline
                        .bands
                        .iter()
                        .map(|b| (b.from.begins, b.from.written.value.as_str())),
                )
                .min_by_key(|&(at, _)| at)
                .map(|(_, s)| s.to_owned())
        });
    let to = timeline
        .axis
        .to
        .as_ref()
        .map(|w| w.written.value.clone())
        .or_else(|| {
            timeline
                .items
                .iter()
                .map(|item| {
                    let (at, w) = match &item.extent {
                        Extent::Span { to, .. } => (to.ends, to),
                        Extent::Point { at } => (at.begins, at),
                    };
                    (at, w.written.value.as_str())
                })
                .chain(
                    timeline
                        .lines
                        .iter()
                        .map(|l| (l.x.begins, l.x.written.value.as_str())),
                )
                .chain(
                    timeline
                        .bands
                        .iter()
                        .map(|b| (b.to.ends, b.to.written.value.as_str())),
                )
                .max_by_key(|&(at, _)| at)
                .map(|(_, s)| s.to_owned())
        });
    TimelineReading {
        kind: "timeline".to_owned(),
        lanes,
        items: timeline.items.len(),
        arrows: timeline.arrows().len(),
        x: from.zip(to).map(|(a, b)| [a, b]),
    }
}
