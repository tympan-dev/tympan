//! Building and encoding `tympan.report/v1` ([diagnostics RFC, "The report"]).
//!
//! [diagnostics RFC, "The report"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#the-report-tympanreportv1

use tympan_model::diag::{Diagnostic, Report, RunInfo, Severity};
use tympan_model::plan::Plan;

use crate::catalogue;

/// What is written should a report ever fail to encode: a failed run, never an empty output.
pub(crate) const UNENCODABLE: &str = r#"{
  "schema": "tympan.report/v1",
  "tympan": "unknown",
  "ok": false,
  "sound": false,
  "clean": false,
  "figure": "unknown",
  "kit": null,
  "canvas": null,
  "counts": {
    "error": 1,
    "warning": 0,
    "excused": 0
  },
  "diagnostics": [
    {
      "code": "I001",
      "slug": "internal",
      "severity": "error",
      "blocks": true,
      "message": "Tympan could not encode its report; this is a bug in Tympan, and the figure did not pass.",
      "subjects": [],
      "measurements": {},
      "cause": null,
      "fixes": []
    }
  ],
  "excused": [],
  "artifacts": [],
  "reading": null
}
"#;

/// The report of a run: every diagnostic, named from the catalogue, sorted and counted. Files
/// the run wrote are added afterwards with [`Report::add_artifact`], which refuses them unless
/// the report is `ok`.
#[must_use]
pub fn build(run: RunInfo, mut diagnostics: Vec<Diagnostic>) -> Report {
    for diagnostic in &mut diagnostics {
        diagnostic.blocks = diagnostic.severity() == Severity::Error
            || catalogue::promoted(diagnostic.code()).is_some();
    }
    Report::new(run, diagnostics, |code| catalogue::slug(code).to_owned())
}

/// The bytes of a report: JSON with two-space indents, keys in the order of the RFC, and a
/// trailing newline. A drawing plan is written without white space, one step to a line, since
/// it is long and its reader pays for every byte. Equal reports give equal bytes.
#[must_use]
pub fn encode(report: &Report) -> Vec<u8> {
    let text = match report.plan() {
        Some(Some(plan)) => with_plan(report, plan),
        Some(None) | None => serde_json::to_string_pretty(report).ok(),
    };
    text.map_or_else(
        || UNENCODABLE.as_bytes().to_vec(),
        |text| format!("{text}\n").into_bytes(),
    )
}

/// The report with its plan, which is its last key.
fn with_plan(report: &Report, plan: &Plan) -> Option<String> {
    const LAST: &str = "null\n}";
    const EMPTY: &str = "[]}";
    let mut without = report.clone();
    without.set_plan(None);
    let around = serde_json::to_string_pretty(&without).ok()?;
    let around = around.strip_suffix(LAST)?;
    let head = serde_json::to_string(&Plan {
        steps: Vec::new(),
        ..plan.clone()
    });
    let head = head.ok()?;
    let head = head.strip_suffix(EMPTY)?;
    let steps: Vec<String> = plan
        .steps
        .iter()
        .map(serde_json::to_string)
        .collect::<Result<_, _>>()
        .ok()?;
    Some(format!("{around}{head}[\n{}\n]}}\n}}", steps.join(",\n")))
}
