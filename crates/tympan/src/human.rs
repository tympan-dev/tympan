//! `--format text`: the report for a person.

use std::collections::BTreeSet;

use tympan_engine::{
    AppliedFix, ChangeOp, Changes, ChartChanges, ChartReading, Comparison, Contrast, Diagnostic,
    DiagramReading, Edit, Excused, Fix, FlowDirection, NotKeptFix, Ratio, Reading, ReadingLine,
    Report, RouteChange, RouteWay, SequenceReading, Severity, TimelineChanges, TimelineReading,
    Units,
};

/// Maximum number of lines printed after `reading:`.
const MAX_READING_LINES: usize = 12;

pub fn render(report: &Report) -> String {
    let counts = report.counts();
    let verdict = if report.ok() { "ok" } else { "failed" };
    let cleanliness = if report.sound() && !report.clean() {
        ", not clean"
    } else {
        ""
    };
    let canvas = report.canvas().map_or_else(String::new, |canvas| {
        let units = |v: i32| f64::from(v) / 1024.0;
        let (width, height) = (units(canvas.width.0), units(canvas.height.0));
        format!(", canvas {width} x {height}")
    });
    let excused = excused_count(counts.excused);
    let frames = report
        .frames()
        .map_or_else(String::new, |frames| format!(", {} frame(s)", frames.len()));
    let head = format!(
        "{}: {verdict}{cleanliness}, {} error(s), {} warning(s){excused}{frames}{canvas}\n",
        report.figure(),
        counts.error,
        counts.warning
    );
    let diagnostics = report.diagnostics();
    let found = diagnostics.iter().map(|diagnostic| {
        let cause = diagnostic.cause.and_then(|i| diagnostics.get(i));
        let follows = cause.map_or_else(String::new, |cause| {
            let place = cause
                .subjects
                .first()
                .and_then(|s| s.location)
                .map_or_else(String::new, |l| format!(" at line {}", l.line()));
            format!("  follows from the {}{place}: fix that one\n", cause.code())
        });
        format!("{}{follows}", described(diagnostic))
    });
    let written = report
        .artifacts()
        .iter()
        .map(|artifact| format!("wrote {}\n", artifact.path));
    let changed = match report.changes() {
        Comparison::Made(changes) => compared(changes),
        Comparison::Impossible => "\nchanges: nothing was compared\n".to_owned(),
        Comparison::NotAsked => String::new(),
    };
    let moved = report.colors().iter().map(|c| {
        format!(
            "colour {}: {} is drawn {} in the {} theme\n",
            c.name, c.written, c.drawn, c.theme
        )
    });
    std::iter::once(head)
        .chain(report.contrast().iter().filter_map(contrast))
        .chain(report.reading().and_then(reading))
        .chain(found)
        .chain(report.excused().iter().map(excused_entry))
        .chain(moved)
        .chain(applied_section(report))
        .chain(not_kept_section(report))
        .chain(arranged_section(report))
        .chain(std::iter::once(changed))
        .chain(clamping(report, "add --upscale"))
        .chain(written)
        .collect()
}

fn arranged_section(report: &Report) -> Option<String> {
    let summary = report.arranged()?;
    let wrote = if summary.written.is_empty() {
        "wrote nothing".to_owned()
    } else {
        format!("wrote {}", summary.written.join(", "))
    };
    Some(format!(
        "arranged: {} grids scored, {} checked; {wrote}\n",
        summary.scored, summary.checked
    ))
}

fn edit_lines(edits: &[Edit]) -> String {
    let lines: Vec<String> = edits
        .iter()
        .map(|edit| format!("line {}", edit.line))
        .collect();
    lines.join(", ")
}

fn applied_section(report: &Report) -> Option<String> {
    let applied = report.applied()?;
    let lead = if report.diagnostics().is_empty() && report.excused().is_empty() {
        ""
    } else {
        "\n"
    };
    if applied.is_empty() {
        return Some(format!("{lead}applied 0 fixes\n"));
    }
    let noun = if applied.len() == 1 { "fix" } else { "fixes" };
    let mut out = format!("{lead}applied {} {noun}:\n", applied.len());
    for entry in applied {
        out.push_str(&applied_entry(entry));
    }
    Some(out)
}

fn applied_entry(entry: &AppliedFix) -> String {
    format!(
        "  {} {} ({})\n",
        entry.code,
        entry.title,
        edit_lines(&entry.edits)
    )
}

fn not_kept_section(report: &Report) -> Option<String> {
    let not_kept = report.not_kept()?;
    if not_kept.is_empty() {
        return None;
    }
    let mut out = String::from("not kept:\n");
    for entry in not_kept {
        out.push_str(&not_kept_entry(entry));
    }
    Some(out)
}

fn not_kept_entry(entry: &NotKeptFix) -> String {
    format!(
        "  {} {} ({}): {} error(s), {} warning(s) after\n",
        entry.code,
        entry.title,
        edit_lines(&entry.edits),
        entry.errors,
        entry.warnings
    )
}

/// A unified diff between `before` and `after`, for `tympan fix --dry-run --format text`.
pub fn unified_diff(file_name: &str, before: &str, after: &str) -> String {
    let old: Vec<&str> = before.lines().collect();
    let new: Vec<&str> = after.lines().collect();
    if old == new {
        return String::new();
    }
    let ops = diff_lines(&old, &new);
    const CONTEXT: usize = 3;
    let changed: Vec<usize> = ops
        .iter()
        .enumerate()
        .filter_map(|(i, op)| (!matches!(op, DiffOp::Equal(_))).then_some(i))
        .collect();
    if changed.is_empty() {
        return String::new();
    }

    // Group changed indices into hunks with CONTEXT surrounding lines, merging touching hunks.
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    for idx in changed {
        let start = idx.saturating_sub(CONTEXT);
        let end = idx.saturating_add(CONTEXT).saturating_add(1).min(ops.len());
        if let Some(last) = ranges.last_mut()
            && start <= last.1
        {
            last.1 = last.1.max(end);
        } else {
            ranges.push((start, end));
        }
    }

    // Track 0-based line indices into old and new before each op.
    let mut positions: Vec<(usize, usize)> = Vec::with_capacity(ops.len());
    let (mut oi, mut ni) = (0usize, 0usize);
    for op in &ops {
        positions.push((oi, ni));
        match op {
            DiffOp::Equal(_) => {
                oi = oi.saturating_add(1);
                ni = ni.saturating_add(1);
            }
            DiffOp::Delete(_) => oi = oi.saturating_add(1),
            DiffOp::Insert(_) => ni = ni.saturating_add(1),
        }
    }

    let mut out = format!("\n--- {file_name}\n+++ {file_name}\n");
    for (start, end) in ranges {
        let (old_idx, new_idx) = positions.get(start).copied().unwrap_or((0, 0));
        let slice = ops.get(start..end).unwrap_or_default();
        let old_count = slice
            .iter()
            .filter(|op| matches!(op, DiffOp::Equal(_) | DiffOp::Delete(_)))
            .count();
        let new_count = slice
            .iter()
            .filter(|op| matches!(op, DiffOp::Equal(_) | DiffOp::Insert(_)))
            .count();
        let old_start = if old_count == 0 {
            old_idx
        } else {
            old_idx.saturating_add(1)
        };
        let new_start = if new_count == 0 {
            new_idx
        } else {
            new_idx.saturating_add(1)
        };
        out.push_str(&format!(
            "@@ -{old_start},{old_count} +{new_start},{new_count} @@\n"
        ));
        for op in slice {
            match op {
                DiffOp::Equal(line) => {
                    out.push(' ');
                    out.push_str(line);
                    out.push('\n');
                }
                DiffOp::Delete(line) => {
                    out.push('-');
                    out.push_str(line);
                    out.push('\n');
                }
                DiffOp::Insert(line) => {
                    out.push('+');
                    out.push_str(line);
                    out.push('\n');
                }
            }
        }
    }
    out
}

#[derive(Clone, Copy)]
enum DiffOp<'a> {
    Equal(&'a str),
    Delete(&'a str),
    Insert(&'a str),
}

fn diff_lines<'a>(old: &[&'a str], new: &[&'a str]) -> Vec<DiffOp<'a>> {
    let prefix = old
        .iter()
        .zip(new.iter())
        .take_while(|(a, b)| a == b)
        .count();
    let old_rest = old.get(prefix..).unwrap_or_default();
    let new_rest = new.get(prefix..).unwrap_or_default();
    let suffix = old_rest
        .iter()
        .rev()
        .zip(new_rest.iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let old_mid = old_rest
        .get(..old_rest.len().saturating_sub(suffix))
        .unwrap_or_default();
    let new_mid = new_rest
        .get(..new_rest.len().saturating_sub(suffix))
        .unwrap_or_default();

    let (m, n) = (old_mid.len(), new_mid.len());
    let mut dp = vec![vec![0usize; n.saturating_add(1)]; m.saturating_add(1)];
    for i in (0..m).rev() {
        for j in (0..n).rev() {
            let next_i = i.saturating_add(1);
            let next_j = j.saturating_add(1);
            let val = if old_mid.get(i) == new_mid.get(j) {
                dp.get(next_i)
                    .and_then(|row| row.get(next_j))
                    .copied()
                    .unwrap_or(0)
                    .saturating_add(1)
            } else {
                let down = dp
                    .get(next_i)
                    .and_then(|row| row.get(j))
                    .copied()
                    .unwrap_or(0);
                let right = dp
                    .get(i)
                    .and_then(|row| row.get(next_j))
                    .copied()
                    .unwrap_or(0);
                down.max(right)
            };
            if let Some(cell) = dp.get_mut(i).and_then(|row| row.get_mut(j)) {
                *cell = val;
            }
        }
    }

    let mut ops = Vec::with_capacity(old.len().saturating_add(new.len()));
    for line in old.get(..prefix).unwrap_or_default() {
        ops.push(DiffOp::Equal(line));
    }
    let (mut i, mut j) = (0usize, 0usize);
    while i < m && j < n {
        if old_mid.get(i) == new_mid.get(j) {
            if let Some(&line) = old_mid.get(i) {
                ops.push(DiffOp::Equal(line));
            }
            i = i.saturating_add(1);
            j = j.saturating_add(1);
        } else {
            let next_i = i.saturating_add(1);
            let next_j = j.saturating_add(1);
            let down = dp
                .get(next_i)
                .and_then(|row| row.get(j))
                .copied()
                .unwrap_or(0);
            let right = dp
                .get(i)
                .and_then(|row| row.get(next_j))
                .copied()
                .unwrap_or(0);
            if down >= right {
                if let Some(&line) = old_mid.get(i) {
                    ops.push(DiffOp::Delete(line));
                }
                i = next_i;
            } else {
                if let Some(&line) = new_mid.get(j) {
                    ops.push(DiffOp::Insert(line));
                }
                j = next_j;
            }
        }
    }
    for &line in old_mid.get(i..).unwrap_or_default() {
        ops.push(DiffOp::Delete(line));
    }
    for &line in new_mid.get(j..).unwrap_or_default() {
        ops.push(DiffOp::Insert(line));
    }
    for line in old_rest
        .get(old_rest.len().saturating_sub(suffix)..)
        .unwrap_or_default()
    {
        ops.push(DiffOp::Equal(line));
    }
    ops
}

/// One note per figure, even when writing several frames or themes.
pub fn clamping(report: &Report, advice: &str) -> Option<String> {
    let asked = report.artifacts().iter().find_map(|a| a.clamped_from)?;
    let width = report.judged().first()?.width_px;
    Some(format!(
        "the figure is {width} wide; it was not enlarged to {asked}: {advice}\n"
    ))
}

/// Formats the `reading:` block (at most [`MAX_READING_LINES`] lines after `reading:`).
fn reading(reading: &Reading) -> Option<String> {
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

fn diagram_label<'a>(diagram: &'a DiagramReading, id: &'a str) -> &'a str {
    diagram.labels.get(id).map_or(id, String::as_str)
}

fn is_against_flow(diagram: &DiagramReading, line: &ReadingLine) -> bool {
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

fn format_reading_line(diagram: &DiagramReading, line: &ReadingLine) -> String {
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
fn collapsed_lines(diagram: &DiagramReading) -> Vec<String> {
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

fn line_summary(diagram: &DiagramReading) -> String {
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

fn diagram_reading_lines(diagram: &DiagramReading) -> Vec<String> {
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

fn sequence_reading_line(sequence: &SequenceReading) -> String {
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

fn chart_reading_line(chart: &ChartReading) -> String {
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

fn timeline_reading_line(timeline: &TimelineReading) -> String {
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

/// `contrast, light: ...`, or `None` for a figure without text or lines.
fn contrast(measured: &Contrast) -> Option<String> {
    let parts = [
        ("text on a fill", &measured.text_on_fill),
        ("text on the paper", &measured.text_on_paper),
        ("paper on a solid", &measured.paper_on_solid),
        ("lines", &measured.lines),
    ];
    let number = |ratio: Ratio| {
        let part = ratio.0.checked_rem(10).unwrap_or(0);
        let whole = ratio.0.checked_div(10).unwrap_or(0);
        if part == 0 {
            whole.to_string()
        } else {
            format!("{whole}.{part}")
        }
    };
    let said: Vec<String> = parts
        .iter()
        .filter_map(|&(what, nearest)| Some((what, nearest.as_ref()?)))
        .enumerate()
        .map(|(n, (what, nearest))| {
            let least = if n == 0 { " at the least" } else { "" };
            format!(
                "{what} Lc {}{least} ('{}'; needs Lc {})",
                number(nearest.ratio),
                nearest.id,
                number(nearest.needs)
            )
        })
        .collect();
    (!said.is_empty()).then(|| format!("contrast, {}: {}\n", measured.theme, said.join(", ")))
}

/// `, 2 excused` for the first line, or nothing.
pub fn excused_count(excused: usize) -> String {
    if excused == 0 {
        return String::new();
    }
    format!(", {excused} excused")
}

/// What an `[[allow]]` excuses, with the reason its author gave.
pub fn excused_entry(entry: &Excused) -> String {
    let finding = &entry.finding;
    let place = finding.subjects.first().map_or_else(String::new, |s| {
        let at = s
            .location
            .map_or_else(String::new, |l| format!(":{}:{}", l.line(), l.column()));
        format!(" at {}{at}", s.file)
    });
    let reason = entry.allow.reason.split_whitespace().collect::<Vec<_>>();
    format!(
        "\nexcused {} {}{place}\n  {}\n  reason: {}\n",
        finding.code(),
        finding.slug(),
        finding.message,
        reason.join(" ")
    )
}

/// An exact number of 1024ths, for reading: at most two decimals.
fn short(value: Units) -> String {
    let text = format!("{:.2}", f64::from(value.0) / 1024.0);
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0" } else { text }.to_owned()
}

/// A displacement: `120 right, 4 up`.
fn went(dx: Units, dy: Units) -> String {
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
fn compared(changes: &Changes) -> String {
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
fn data(chart: &ChartChanges) -> Vec<String> {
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
fn timeline_data(timeline: &TimelineChanges) -> Vec<String> {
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

pub fn described(diagnostic: &Diagnostic) -> String {
    let severity = match diagnostic.severity() {
        Severity::Error => "error",
        Severity::Warning => "warning",
    };
    let place = diagnostic
        .subjects
        .first()
        .map_or_else(String::new, |subject| {
            let at = subject.location.map_or_else(String::new, |location| {
                format!(":{}:{}", location.line(), location.column())
            });
            format!(" at {}{at}", subject.file)
        });
    let fixes: String = diagnostic.fixes.iter().map(offered).collect();
    format!(
        "\n{severity} {} {}{place}\n  {}\n{fixes}",
        diagnostic.code(),
        diagnostic.slug(),
        diagnostic.message
    )
}

fn offered(fix: &Fix) -> String {
    let lines: Vec<String> = fix
        .edits()
        .iter()
        .map(|edit| format!("line {}", edit.line))
        .collect();
    let then = if fix.ok() {
        "ok".to_owned()
    } else {
        format!("{} error(s) left", fix.errors())
    };
    format!(
        "  fix: {} ({}): tried, {then}\n",
        fix.title(),
        lines.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unified_diff_handles_replace_insert_and_unchanged() {
        assert_eq!(unified_diff("a.toml", "a\nb\n", "a\nb\n"), "");

        let before = "[figure]\nareas = \"desk loan\"\n[box.desk]\nlabel = \"Desk\"\nwidth = 180\n[box.loan]\nlabel = \"Loan\"\n";
        let after = "[figure]\nareas = \"desk loan\"\n[box.desk]\nlabel = \"Desk\"\nwidth = 238\n[box.loan]\nlabel = \"Loan\"\n";
        let diff = unified_diff("broken.toml", before, after);
        assert!(
            diff.contains("--- broken.toml\n+++ broken.toml\n"),
            "{diff}"
        );
        assert!(diff.contains("@@ -2,6 +2,6 @@\n"), "{diff}");
        assert!(diff.contains("-width = 180\n+width = 238\n"), "{diff}");

        let appended = unified_diff("a.toml", "line1\n", "line1\nline2\n");
        assert!(
            appended.contains("@@ -1,1 +1,2 @@\n line1\n+line2\n"),
            "{appended}"
        );
    }
}
