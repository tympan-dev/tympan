//! `--format text`: the report for a person.

use tympan_engine::{Diagnostic, Fix, Report, Severity};

pub fn render(report: &Report) -> String {
    let counts = report.counts();
    let verdict = if report.ok() { "ok" } else { "failed" };
    let canvas = report.canvas().map_or_else(String::new, |canvas| {
        let units = |v: i32| f64::from(v) / 1024.0;
        let (width, height) = (units(canvas.width.0), units(canvas.height.0));
        format!(", canvas {width} x {height}")
    });
    let head = format!(
        "{}: {verdict}, {} error(s), {} warning(s){canvas}\n",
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
    std::iter::once(head).chain(found).chain(written).collect()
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
