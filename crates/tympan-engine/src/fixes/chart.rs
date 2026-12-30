//! Fixes for the problems of a chart.

use super::*;

/// Standing bars whose names or values have no room are tried lying down.
pub(super) fn lie_down(
    source: &str,
    pipeline: &Pipeline<'_>,
    chart: &Chart,
    found: &mut [Diagnostic],
) {
    let crowded = |d: &Diagnostic| matches!(d.code(), Code::G002 | Code::G005);
    let target: Vec<Key> = found.iter().filter(|d| crowded(d)).map(key).collect();
    let standing = match chart.kind {
        ChartKind::Bar => !chart.bars.horizontal,
        ChartKind::Line
        | ChartKind::Area
        | ChartKind::Scatter
        | ChartKind::Heatmap
        | ChartKind::Waffle => false,
    };
    if !standing || target.is_empty() {
        return;
    }
    let mut trial = Trial {
        source,
        pipeline,
        before: errors(found),
        lines: LineIndex::new(source),
        runs: 0,
        limit: MAX_RUNS,
        most: MAX_RUNS,
        work: 0,
        stopped: false,
        uncovering: false,
    };
    let path = format!("chart.{}.horizontal", chart.name.value);
    let Some(edit) = trial.add(&path, chart.name.span.end(), "true".to_owned()) else {
        return;
    };
    let edits = vec![edit];
    let Some(outcome) = trial.solved(&edits, &target) else {
        return;
    };
    if let Some(diagnostic) = found.iter_mut().find(|d| crowded(d)) {
        let fix = Fix::tried(
            format!("Set {path} to true"),
            edits,
            outcome.errors,
            outcome.canvas,
        );
        diagnostic.fixes.push(fix);
    }
}

/// A chart whose labels have no room is tried a quarter and a half larger, and the first size
/// that clears them all is offered.
pub(super) fn enlarge(
    source: &str,
    pipeline: &Pipeline<'_>,
    chart: &Chart,
    found: &mut [Diagnostic],
) {
    let crowded =
        |d: &Diagnostic| matches!(d.code(), Code::G002 | Code::G005 | Code::G013 | Code::G016);
    let target: Vec<Key> = found.iter().filter(|d| crowded(d)).map(key).collect();
    if target.is_empty() {
        return;
    }
    let mut trial = Trial {
        source,
        pipeline,
        before: errors(found),
        lines: LineIndex::new(source),
        runs: 0,
        limit: MAX_RUNS,
        most: MAX_RUNS,
        work: 0,
        stopped: false,
        uncovering: false,
    };
    // Fewer words before a larger chart: a mark without its note.
    for (n, mark) in chart.overlays.marks.iter().enumerate() {
        let Some(note) = &mark.note else { continue };
        let removal = trial.remove(&note.path, note.span);
        let Some(edit) = removal.or_else(|| trial.remove_after(&note.path, note.span)) else {
            continue;
        };
        let edits = vec![edit];
        let Some(outcome) = trial.solved(&edits, &target) else {
            continue;
        };
        if let Some(diagnostic) = found.iter_mut().find(|d| crowded(d)) {
            let fix = Fix::tried(
                format!("Take out chart.{}.marks[{n}].note", chart.name.value),
                edits,
                outcome.errors,
                outcome.canvas,
            );
            diagnostic.fixes.push(fix);
        }
        break;
    }
    let units = |v: i32| v.checked_div(1024).unwrap_or(0);
    let (width, height) = chart.layout.size.as_ref().map_or_else(
        || {
            let (width, height) = tympan_chart::default_size(chart);
            (units(width), units(height))
        },
        |s| (units(s.value.0), units(s.value.1)),
    );
    let path = format!("chart.{}.size", chart.name.value);
    for quarters in [5, 6] {
        let larger = |v: i32| v.saturating_mul(quarters) >> 2;
        let value = format!("[{}, {}]", larger(width), larger(height));
        let edit = match &chart.layout.size {
            Some(stated) => Some(trial.set(&path, stated.span, value.clone())),
            None => trial.add(&path, chart.name.span.end(), value.clone()),
        };
        let Some(edit) = edit else { return };
        let edits = vec![edit];
        let Some(outcome) = trial.solved(&edits, &target) else {
            continue;
        };
        if let Some(diagnostic) = found.iter_mut().find(|d| crowded(d)) {
            let fix = Fix::tried(
                format!("Set {path} to {value}"),
                edits,
                outcome.errors,
                outcome.canvas,
            );
            diagnostic.fixes.push(fix);
        }
        return;
    }
}

/// A bar chart that left values out is tried lying down, then a quarter and a half larger, and
/// the first that writes them all with no error is offered. Nothing to do without a W015.
pub fn offer_left_out(
    source: &str,
    pipeline: &Pipeline<'_>,
    chart: &Chart,
    found: &mut [Diagnostic],
) {
    let Some(left) = found.iter().position(|d| d.code() == Code::W015) else {
        return;
    };
    let mut trial = Trial {
        source,
        pipeline,
        before: errors(found),
        lines: LineIndex::new(source),
        runs: 0,
        limit: MAX_RUNS,
        most: MAX_RUNS,
        work: 0,
        stopped: false,
        uncovering: false,
    };
    let after = chart.name.span.end();
    let mut candidates = Vec::new();
    if chart.kind == ChartKind::Bar && !chart.bars.horizontal {
        let path = format!("chart.{}.horizontal", chart.name.value);
        let edit = trial.add(&path, after, "true".to_owned());
        candidates.push((format!("Set {path} to true"), edit));
    }
    let units = |v: i32| v.checked_div(1024).unwrap_or(0);
    let (width, height) = chart.layout.size.as_ref().map_or_else(
        || {
            let (width, height) = tympan_chart::default_size(chart);
            (units(width), units(height))
        },
        |s| (units(s.value.0), units(s.value.1)),
    );
    let path = format!("chart.{}.size", chart.name.value);
    for quarters in [5, 6] {
        let larger = |v: i32| v.saturating_mul(quarters) >> 2;
        let value = format!("[{}, {}]", larger(width), larger(height));
        let edit = match &chart.layout.size {
            Some(stated) => Some(trial.set(&path, stated.span, value.clone())),
            None => trial.add(&path, after, value.clone()),
        };
        candidates.push((format!("Set {path} to {value}"), edit));
    }
    for (what, edit) in candidates {
        let Some(edit) = edit else { continue };
        let edits = vec![edit];
        let Some((outcome, ran)) = trial.run(&edits) else {
            return;
        };
        if !outcome.clean || ran.found.iter().any(|d| d.code() == Code::W015) {
            continue;
        }
        if let Some(diagnostic) = found.get_mut(left) {
            let fix = Fix::tried(what, edits, outcome.errors, outcome.canvas);
            diagnostic.fixes.push(fix);
        }
        return;
    }
}

/// Numbers that look like Unix time are offered the key that reads them as times. Nothing to do
/// without a W016.
pub fn offer_unix_time(
    source: &str,
    pipeline: &Pipeline<'_>,
    chart: &Chart,
    found: &mut [Diagnostic],
) {
    let Some(warned) = found.iter().position(|d| d.code() == Code::W016) else {
        return;
    };
    let column = &chart.x.column;
    let written = source.get(column.span.start()..column.span.end());
    let (Some(kind), Some(written)) = (tympan_chart::looks_like_unix_time(chart), written) else {
        return;
    };
    let mut trial = Trial {
        source,
        pipeline,
        before: errors(found),
        lines: LineIndex::new(source),
        runs: 0,
        limit: MAX_RUNS,
        most: MAX_RUNS,
        work: 0,
        stopped: false,
        uncovering: false,
    };
    // `x = "t"` becomes a table; `x = { column = "t" }` takes one more key.
    let value = if column.path.ends_with(".column") {
        format!("{written}, time = \"{kind}\"")
    } else {
        format!("{{ column = {written}, time = \"{kind}\" }}")
    };
    let edits = vec![trial.set(&column.path, column.span, value)];
    let Some((outcome, ran)) = trial.run(&edits) else {
        return;
    };
    if outcome.clean
        && !ran.found.iter().any(|d| d.code() == Code::W016)
        && let Some(diagnostic) = found.get_mut(warned)
    {
        let what = format!("Add time = \"{kind}\" to chart.{}.x", chart.name.value);
        let fix = Fix::tried(what, edits, outcome.errors, outcome.canvas);
        diagnostic.fixes.push(fix);
    }
}

/// An end of the axis that leaves zero out of a bar or an area chart is put at zero, and
/// offered if that run has the error gone and nothing new.
pub(super) fn from_zero(
    source: &str,
    pipeline: &Pipeline<'_>,
    chart: &Chart,
    found: &mut [Diagnostic],
) {
    let mut trial = Trial {
        source,
        pipeline,
        before: errors(found),
        lines: LineIndex::new(source),
        runs: 0,
        limit: MAX_RUNS,
        most: MAX_RUNS,
        work: 0,
        stopped: false,
        uncovering: false,
    };
    for diagnostic in found.iter_mut().filter(|d| d.code() == Code::G015) {
        let ends = [&chart.y.from, &chart.y.to].into_iter().flatten();
        let Some(end) = ends.into_iter().find(|end| {
            let mut subjects = diagnostic.subjects.iter();
            subjects.any(|s| s.path.as_deref() == Some(&end.path))
        }) else {
            continue;
        };
        let target = [key(diagnostic)];
        let edits = vec![trial.set(&end.path, end.span, "0".to_owned())];
        if let Some(outcome) = trial.solved(&edits, &target) {
            diagnostic.fixes.push(Fix::tried(
                format!("Set {} to 0", end.path),
                edits,
                outcome.errors,
                outcome.canvas,
            ));
        }
    }
}

/// A label too long for its cloud is offered broken at the space nearest its middle.
pub(super) fn broken(
    figure: &Figure,
    source: &str,
    pipeline: &Pipeline<'_>,
    found: &mut [Diagnostic],
) {
    let mut trial = Trial {
        source,
        pipeline,
        before: errors(found),
        lines: LineIndex::new(source),
        runs: 0,
        limit: budget(figure),
        most: budget(figure),
        work: 0,
        stopped: false,
        uncovering: false,
    };
    for diagnostic in found.iter_mut().filter(|d| d.code() == Code::G010) {
        let Some(decl) = figure.boxes.iter().find(|decl| {
            diagnostic
                .subjects
                .iter()
                .any(|s| s.path.as_deref() == Some(&decl.label.path))
        }) else {
            continue;
        };
        // A default label points at the box header, not a value we can replace.
        if decl.label.span == decl.name.span {
            continue;
        }
        let text = &decl.label.value;
        let middle = text.len() >> 1;
        let Some((at, _)) = text
            .match_indices(' ')
            .min_by_key(|(at, _)| at.abs_diff(middle))
        else {
            continue;
        };
        let (Some(first), Some(rest)) = (text.get(..at), text.get(at.saturating_add(1)..)) else {
            continue;
        };
        let value = format!("{first}\n{rest}")
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', "\\n");
        let target = [key(diagnostic)];
        let edits = vec![trial.set(&decl.label.path, decl.label.span, format!("\"{value}\""))];
        if let Some(outcome) = trial.solved(&edits, &target) {
            let name = title(&edits);
            diagnostic
                .fixes
                .push(Fix::tried(name, edits, outcome.errors, outcome.canvas));
        }
    }
}

/// A box fixed at both sizes, too small for its outline, is offered both sizes at once: neither
/// alone would do.
pub(super) fn both_sizes(
    figure: &Figure,
    source: &str,
    pipeline: &Pipeline<'_>,
    found: &mut [Diagnostic],
) {
    let mut trial = Trial {
        source,
        pipeline,
        before: errors(found),
        lines: LineIndex::new(source),
        runs: 0,
        limit: budget(figure),
        most: budget(figure),
        work: 0,
        stopped: false,
        uncovering: false,
    };
    for diagnostic in found.iter_mut().filter(|d| d.code() == Code::G010) {
        let needed = |key| diagnostic.measurements.get(key).map(|v| ceiling(v.0));
        let (Some(width), Some(height)) = (needed("width_needed"), needed("height_needed")) else {
            continue;
        };
        let Some(fixed) = figure.boxes.iter().find_map(|decl| {
            let fixed = (
                decl.geometry.width.as_ref()?,
                decl.geometry.height.as_ref()?,
            );
            let named = diagnostic
                .subjects
                .iter()
                .any(|s| s.path.as_deref() == Some(&fixed.0.path));
            named.then_some(fixed)
        }) else {
            continue;
        };
        let target = [key(diagnostic)];
        let edits = vec![
            trial.set(&fixed.0.path, fixed.0.span, width.to_string()),
            trial.set(&fixed.1.path, fixed.1.span, height.to_string()),
        ];
        if let Some(outcome) = trial.solved(&edits, &target) {
            let name = title(&edits);
            diagnostic
                .fixes
                .push(Fix::tried(name, edits, outcome.errors, outcome.canvas));
        }
    }
}
