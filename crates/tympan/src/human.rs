//! `--format text`: the report for a person.

use tympan_engine::{Diagnostic, Report, Severity};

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
    let found = report.diagnostics().iter().map(described);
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
    format!(
        "\n{severity} {} {}{place}\n  {}\n",
        diagnostic.code(),
        diagnostic.slug(),
        diagnostic.message
    )
}
