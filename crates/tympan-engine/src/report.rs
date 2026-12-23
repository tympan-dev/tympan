//! Building and encoding `tympan.report/v1` ([diagnostics RFC, "The report"]).
//!
//! [diagnostics RFC, "The report"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#the-report-tympanreportv1

use tympan_model::diag::{Diagnostic, Report, RunInfo};

use crate::catalogue;

/// What is written should a report ever fail to encode: a failed run, never an empty output.
pub(crate) const UNENCODABLE: &str = r#"{
  "schema": "tympan.report/v1",
  "tympan": "unknown",
  "ok": false,
  "figure": "unknown",
  "kit": null,
  "canvas": null,
  "counts": {
    "error": 1,
    "warning": 0
  },
  "diagnostics": [
    {
      "code": "I001",
      "slug": "internal",
      "severity": "error",
      "message": "Tympan could not encode its report; this is a bug in Tympan, and the figure did not pass.",
      "subjects": [],
      "measurements": {},
      "fixes": []
    }
  ],
  "artifacts": []
}
"#;

/// The report of a run: every diagnostic, named from the catalogue, sorted and counted. Files
/// the run wrote are added afterwards with [`Report::add_artifact`], which refuses them unless
/// the report is `ok`.
#[must_use]
pub fn build(run: RunInfo, diagnostics: Vec<Diagnostic>) -> Report {
    Report::new(run, diagnostics, |code| catalogue::slug(code).to_owned())
}

/// The bytes of a report: JSON with two-space indents, keys in the order of the RFC, and a
/// trailing newline. Equal reports give equal bytes.
#[must_use]
pub fn encode(report: &Report) -> Vec<u8> {
    match serde_json::to_vec_pretty(report) {
        Ok(mut bytes) => {
            bytes.push(b'\n');
            bytes
        }
        Err(_) => UNENCODABLE.as_bytes().to_vec(),
    }
}
