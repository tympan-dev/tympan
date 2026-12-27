//! `--format text`: the report for a person.

use tympan_engine::{
    AppliedFix, ChangeOp, Changes, ChartChanges, Comparison, Contrast, Diagnostic, Edit, Excused,
    Fix, NotKeptFix, Ratio, Report, RouteChange, Severity, Units,
};

pub fn render(report: &Report) -> String {
    let counts = report.counts();
    let verdict = if report.ok() { "ok" } else { "failed" };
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
        "{}: {verdict}, {} error(s), {} warning(s){excused}{frames}{canvas}\n",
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
        .chain(found)
        .chain(report.excused().iter().map(excused_entry))
        .chain(moved)
        .chain(applied_section(report))
        .chain(not_kept_section(report))
        .chain(std::iter::once(changed))
        .chain(clamping(report, "add --upscale"))
        .chain(written)
        .collect()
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

/// `contrast, light: ...`, or `None` for a figure without text.
fn contrast(measured: &Contrast) -> Option<String> {
    let parts = [
        ("text on a fill", &measured.text_on_fill),
        ("text on the paper", &measured.text_on_paper),
        ("paper on a solid", &measured.paper_on_solid),
    ];
    let number = |ratio: Ratio| {
        let part = ratio.0.checked_rem(100).unwrap_or(0);
        let whole = ratio.0.checked_div(100).unwrap_or(0);
        match (part, part.checked_rem(10)) {
            (0, _) => whole.to_string(),
            (_, Some(0)) => format!("{whole}.{}", part.saturating_div(10)),
            _ => format!("{whole}.{part:02}"),
        }
    };
    let said: Vec<String> = parts
        .iter()
        .filter_map(|&(what, nearest)| Some((what, nearest.as_ref()?)))
        .enumerate()
        .map(|(n, (what, nearest))| {
            let least = if n == 0 { " at the least" } else { "" };
            format!(
                "{what} {} to 1{least} ('{}'; needs {})",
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
        .flat_map(|chart| &chart.shared_files)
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
