//! The report of `md check` and `md render` in words.

use tympan_engine::mdreport::MdReport;

use super::{clamping, described, excused_count, excused_entry};

/// The report as text.
pub fn markdown(report: &MdReport) -> String {
    let verdict = if report.ok { "ok" } else { "failed" };
    let mut out = format!(
        "{verdict}, {} error(s), {} warning(s){}\n",
        report.counts.error,
        report.counts.warning,
        excused_count(report.counts.excused)
    );
    for file in &report.files {
        out.push_str(&format!(
            "\n{}: {} figure(s)\n",
            file.file,
            file.figures.len()
        ));
        out.extend(file.diagnostics.iter().map(described));
        for figure in &file.figures {
            let states: Vec<String> = figure
                .images
                .iter()
                .map(|i| format!("{} {:?}", i.theme, i.state).to_lowercase())
                .collect();
            out.push_str(&format!(
                "\n{}:{}: {} (markup {}, {})\n",
                file.file,
                figure.line,
                figure.source,
                format!("{:?}", figure.markup).to_lowercase(),
                states.join(", ")
            ));
            if let Some(report) = &figure.report {
                out.extend(report.findings().diagnostics.iter().map(described));
                out.extend(report.findings().excused.iter().map(excused_entry));
                out.extend(clamping(report, "set upscale=true in the marker"));
            }
        }
    }
    out
}
