//! `--format text`: the report for a person.

mod compared;
mod diff;
mod fixed;
mod markdown;
mod reading;

use compared::compared;
pub use diff::unified_diff;
use fixed::{applied_section, arranged_section, not_kept_section};
pub use markdown::markdown;
use reading::reading;

use std::collections::BTreeSet;

use tympan_engine::{
    AppliedFix, ChangeOp, Changes, ChartChanges, ChartReading, Comparison, Contrast, Diagnostic,
    DiagramReading, Edit, Excused, Fix, FlowDirection, NotKeptFix, Ratio, Reading, ReadingLine,
    Report, RouteChange, RouteWay, SequenceReading, Severity, TimelineChanges, TimelineReading,
    Units,
};

pub fn render(report: &Report) -> String {
    let counts = report.findings().counts;
    let verdict = if report.ok() { "ok" } else { "failed" };
    let cleanliness = if report.sound() && !report.clean() {
        ", not clean"
    } else {
        ""
    };
    let canvas = report.run().canvas.map_or_else(String::new, |canvas| {
        let units = |v: i32| f64::from(v) / 1024.0;
        let (width, height) = (units(canvas.width.0), units(canvas.height.0));
        format!(", canvas {width} x {height}")
    });
    let excused = excused_count(counts.excused);
    let frames = report
        .content
        .frames
        .as_deref()
        .map_or_else(String::new, |frames| format!(", {} frame(s)", frames.len()));
    let head = format!(
        "{}: {verdict}{cleanliness}, {} error(s), {} warning(s){excused}{frames}{canvas}\n",
        report.run().figure,
        counts.error,
        counts.warning
    );
    let diagnostics = report.findings().diagnostics.as_slice();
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
    let changed = match &report.edits.changes {
        Comparison::Made(changes) => compared(changes),
        Comparison::Impossible => "\nchanges: nothing was compared\n".to_owned(),
        Comparison::NotAsked => String::new(),
    };
    let moved = report.looks.colors.iter().map(|c| {
        format!(
            "colour {}: {} is drawn {} in the {} theme\n",
            c.name, c.written, c.drawn, c.theme
        )
    });
    std::iter::once(head)
        .chain(report.looks.contrast.iter().filter_map(contrast))
        .chain(report.content.reading.as_ref().and_then(reading))
        .chain(found)
        .chain(report.findings().excused.iter().map(excused_entry))
        .chain(moved)
        .chain(applied_section(report))
        .chain(not_kept_section(report))
        .chain(arranged_section(report))
        .chain(std::iter::once(changed))
        .chain(clamping(report, "add --upscale"))
        .chain(written)
        .collect()
}

/// One note per figure, even when writing several frames or themes.
pub fn clamping(report: &Report, advice: &str) -> Option<String> {
    let asked = report.artifacts().iter().find_map(|a| a.clamped_from)?;
    let width = report.content.judged.first()?.width_px;
    Some(format!(
        "the figure is {width} wide; it was not enlarged to {asked}: {advice}\n"
    ))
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
