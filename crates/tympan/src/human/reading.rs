//! How the figure reads, in words.

use super::*;

/// Maximum number of lines printed after `reading:`.
pub(super) const MAX_READING_LINES: usize = 12;

/// Formats the `reading:` block (at most [`MAX_READING_LINES`] lines after `reading:`).
pub(super) fn reading(reading: &Reading) -> Option<String> {
    let lines = match reading {
        Reading::Diagram(diagram) => diagram_reading_lines(diagram),
        Reading::Sequence(sequence) => vec![sequence_reading_line(sequence)],
        Reading::Chart(chart) => vec![chart_reading_line(chart)],
        Reading::Timeline(timeline) => vec![timeline_reading_line(timeline)],
    };
    if lines.is_empty() {
        return None;
    }
    let mut out = String::from("reading:\n");
    for line in lines.into_iter().take(MAX_READING_LINES) {
        out.push_str("  ");
        out.push_str(&line);
        out.push('\n');
    }
    Some(out)
}

pub(super) fn diagram_label<'a>(diagram: &'a DiagramReading, id: &'a str) -> &'a str {
    diagram.labels.get(id).map_or(id, String::as_str)
}

pub(super) fn is_against_flow(diagram: &DiagramReading, line: &ReadingLine) -> bool {
    let (Some(flow), Some(dir)) = (diagram.flow, line.direction) else {
        return false;
    };
    match flow.most {
        FlowDirection::Right | FlowDirection::Down => {
            matches!(dir, FlowDirection::Left | FlowDirection::Up)
        }
        FlowDirection::Left | FlowDirection::Up => {
            matches!(dir, FlowDirection::Right | FlowDirection::Down)
        }
    }
}

pub(super) fn format_reading_line(diagram: &DiagramReading, line: &ReadingLine) -> String {
    let from = diagram_label(diagram, &line.from);
    let to = diagram_label(diagram, &line.to);
    let label = match &line.label {
        Some(text) => format!(" \"{text}\""),
        None => String::new(),
    };
    let way = match line.way {
        RouteWay::Straight => match line.direction {
            Some(FlowDirection::Up) => "straight up".to_owned(),
            Some(FlowDirection::Down) => "straight down".to_owned(),
            Some(FlowDirection::Left) => "straight left".to_owned(),
            Some(FlowDirection::Right) | None => "straight".to_owned(),
        },
        RouteWay::OneBend => "one bend".to_owned(),
        RouteWay::Above => "round above".to_owned(),
        RouteWay::Below => "round below".to_owned(),
        RouteWay::Left => "round left".to_owned(),
        RouteWay::Right => "round right".to_owned(),
        RouteWay::Loop => "loop".to_owned(),
        RouteWay::Legs => format!("{} legs", line.legs),
    };
    let heads = match (line.heads[0].as_str(), line.heads[1].as_str()) {
        ("none", "triangle") => String::new(),
        ("none", "none") => ", no heads".to_owned(),
        (a, "none") => format!(", {a} head at start"),
        ("none", b) => format!(", {b} head"),
        (_, _) => ", heads at both ends".to_owned(),
    };
    format!("{from} -> {to}{label}, {way}{heads}")
}

/// Formats diagram lines, collapsing plain shared-stem forks/joins into one sentence.
pub(super) fn collapsed_lines(diagram: &DiagramReading) -> Vec<String> {
    let mut emitted_stems = BTreeSet::new();
    let mut out = Vec::new();
    for line in &diagram.lines {
        if let Some(stem_id) = &line.stem {
            let group: Vec<&ReadingLine> = diagram
                .lines
                .iter()
                .filter(|other| other.stem.as_deref() == Some(stem_id.as_str()))
                .collect();
            let plain_stem = group.len() > 1
                && group
                    .iter()
                    .all(|l| l.label.is_none() && l.heads[0] == "none" && l.heads[1] == "triangle");
            let same_from = group.iter().all(|l| l.from == line.from);
            let same_to = group.iter().all(|l| l.to == line.to);
            if plain_stem && (same_from || same_to) {
                if !emitted_stems.insert(stem_id.as_str()) {
                    continue;
                }
                if same_from {
                    let targets: Vec<&str> = group
                        .iter()
                        .map(|l| diagram_label(diagram, &l.to))
                        .collect();
                    out.push(format!(
                        "{} -> {}, one stem",
                        diagram_label(diagram, &line.from),
                        targets.join(", ")
                    ));
                } else {
                    let sources: Vec<&str> = group
                        .iter()
                        .map(|l| diagram_label(diagram, &l.from))
                        .collect();
                    out.push(format!(
                        "{} -> {}, one stem",
                        sources.join(", "),
                        diagram_label(diagram, &line.to)
                    ));
                }
                continue;
            }
        }
        out.push(format_reading_line(diagram, line));
    }
    out
}

pub(super) fn line_summary(diagram: &DiagramReading) -> String {
    let (mut above, mut below, mut left, mut right, mut one_bend, mut loops, mut multi) = (
        0_usize, 0_usize, 0_usize, 0_usize, 0_usize, 0_usize, 0_usize,
    );
    for line in &diagram.lines {
        match line.way {
            RouteWay::Straight => {}
            RouteWay::OneBend => one_bend = one_bend.saturating_add(1),
            RouteWay::Above => above = above.saturating_add(1),
            RouteWay::Below => below = below.saturating_add(1),
            RouteWay::Left => left = left.saturating_add(1),
            RouteWay::Right => right = right.saturating_add(1),
            RouteWay::Loop => loops = loops.saturating_add(1),
            RouteWay::Legs => multi = multi.saturating_add(1),
        }
    }
    let mut parts = Vec::new();
    if above > 0 {
        parts.push(format!("{above} round above"));
    }
    if below > 0 {
        parts.push(format!("{below} round below"));
    }
    if left > 0 {
        parts.push(format!("{left} round left"));
    }
    if right > 0 {
        parts.push(format!("{right} round right"));
    }
    if one_bend > 0 {
        parts.push(format!("{one_bend} one bend"));
    }
    if loops > 0 {
        parts.push(format!(
            "{loops} {}",
            if loops == 1 { "loop" } else { "loops" }
        ));
    }
    if multi > 0 {
        parts.push(format!("{multi} multi-leg"));
    }
    if parts.is_empty() {
        format!("{} lines; --format json lists them", diagram.lines.len())
    } else {
        format!(
            "{} lines; {}; --format json lists them",
            diagram.lines.len(),
            parts.join(", ")
        )
    }
}

pub(super) fn diagram_reading_lines(diagram: &DiagramReading) -> Vec<String> {
    let mut structure = Vec::new();
    for (idx, row) in diagram.rows.iter().enumerate() {
        let num = idx.saturating_add(1);
        let entries: Vec<String> = row
            .iter()
            .map(|id| {
                let name = diagram_label(diagram, id);
                let mut parts = Vec::new();
                if let Some(chart) = diagram.charts.get(id) {
                    parts.push(chart_reading_line(chart));
                }
                if let Some(&count) = diagram.spans.get(id) {
                    parts.push(format!("spans {count} rows"));
                }
                if parts.is_empty() {
                    name.to_owned()
                } else {
                    format!("{name} ({})", parts.join("; "))
                }
            })
            .collect();
        if row.len() == 1 {
            let entry = entries.first().map_or("", String::as_str);
            if let Some(above) = row.first().and_then(|id| diagram.under.get(id)) {
                structure.push(format!(
                    "row {num}: {entry}, under {}",
                    diagram_label(diagram, above)
                ));
            } else {
                structure.push(format!("row {num}: {entry}"));
            }
        } else {
            structure.push(format!("row {num}, left to right: {}", entries.join(", ")));
        }
    }
    for group in &diagram.groups {
        let kids: Vec<&str> = group
            .children
            .iter()
            .map(|id| diagram_label(diagram, id))
            .collect();
        structure.push(format!(
            "{} holds: {}",
            diagram_label(diagram, &group.id),
            kids.join(", ")
        ));
    }
    if !diagram.alone.is_empty() {
        let alone: Vec<&str> = diagram
            .alone
            .iter()
            .map(|id| diagram_label(diagram, id))
            .collect();
        structure.push(format!("alone: {}", alone.join(", ")));
    }

    let totals = if diagram.lines.is_empty() {
        None
    } else if let Some(flow) = diagram.flow {
        let axis = match flow.most {
            FlowDirection::Right | FlowDirection::Down => "right or down",
            FlowDirection::Left | FlowDirection::Up => "left or up",
        };
        Some(format!(
            "{} of {} lines run {axis}; {} cross",
            flow.with,
            diagram.lines.len(),
            diagram.crossings
        ))
    } else {
        let n = diagram.lines.len();
        let noun = if n == 1 { "loop" } else { "loops" };
        Some(format!("{n} {noun}; {} cross", diagram.crossings))
    };

    let line_entries = collapsed_lines(diagram);
    let total_count = structure
        .len()
        .saturating_add(line_entries.len())
        .saturating_add(usize::from(totals.is_some()));
    if total_count <= MAX_READING_LINES {
        structure.extend(line_entries);
        structure.extend(totals);
        return structure;
    }

    // Past 12 lines: keep rows and groups, count all lines, and still name non-straight or
    // against-flow lines up to the limit.
    let footer_slots =
        usize::from(!diagram.lines.is_empty()).saturating_add(usize::from(totals.is_some()));
    let max_structure = MAX_READING_LINES.saturating_sub(footer_slots);
    if structure.len() > max_structure {
        structure.truncate(max_structure);
    }
    let remaining = MAX_READING_LINES
        .saturating_sub(structure.len())
        .saturating_sub(footer_slots);
    if remaining > 0 {
        for line in diagram
            .lines
            .iter()
            .filter(|l| l.way != RouteWay::Straight || is_against_flow(diagram, l))
            .take(remaining)
        {
            structure.push(format_reading_line(diagram, line));
        }
    }
    if !diagram.lines.is_empty() {
        structure.push(line_summary(diagram));
    }
    structure.extend(totals);
    structure
}

pub(super) fn sequence_reading_line(sequence: &SequenceReading) -> String {
    let n = sequence.lifelines.len();
    let noun = if n == 1 { "lifeline" } else { "lifelines" };
    let dir = if n > 1 { ", left to right" } else { "" };
    let names: Vec<&str> = sequence
        .lifelines
        .iter()
        .map(|id| sequence.labels.get(id).map_or(id.as_str(), String::as_str))
        .collect();
    let msg_noun = if sequence.messages == 1 {
        "message"
    } else {
        "messages"
    };
    let frames = if sequence.frames.is_empty() {
        String::new()
    } else {
        format!("; frames: {}", sequence.frames.join(", "))
    };
    format!(
        "{n} {noun}{dir}: {}; {} {msg_noun}{frames}",
        names.join(", "),
        sequence.messages
    )
}

pub(super) fn chart_reading_line(chart: &ChartReading) -> String {
    let mut parts = vec![format!("{} chart", chart.kind)];
    if !chart.series.is_empty() {
        parts.push(format!("series: {}", chart.series.join(", ")));
    }
    if let Some([from, to]) = &chart.x {
        parts.push(format!("x: {from} to {to}"));
    }
    if let Some([from, to]) = &chart.y {
        parts.push(format!("y: {from} to {to}"));
    }
    parts.join("; ")
}

pub(super) fn timeline_reading_line(timeline: &TimelineReading) -> String {
    let mut parts = vec![timeline.kind.clone()];
    if !timeline.lanes.is_empty() {
        parts.push(format!("lanes: {}", timeline.lanes.join(", ")));
    }
    let item_noun = if timeline.items == 1 { "item" } else { "items" };
    let arrow_noun = if timeline.arrows == 1 {
        "arrow"
    } else {
        "arrows"
    };
    parts.push(format!(
        "{} {item_noun}, {} {arrow_noun}",
        timeline.items, timeline.arrows
    ));
    if let Some([from, to]) = &timeline.x {
        parts.push(format!("x: {from} to {to}"));
    }
    parts.join("; ")
}
