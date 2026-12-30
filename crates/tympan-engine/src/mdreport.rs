//! The report of `md check` and `md render`, `tympan.md-report/v1` ([export RFC,
//! "The report"]). Each figure carries its own `tympan.report/v1`.
//!
//! [export RFC, "The report"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md#the-report

use serde::Serialize;
use tympan_model::diag::{Code, Diagnostic, Location, Report, RunInfo, Severity, Subject};
use tympan_model::span::{LineIndex, Span};

use crate::pipeline::VERSION;
use crate::report::build;

/// The schema name.
pub const MD_SCHEMA: &str = "tympan.md-report/v1";

/// What became of an image or of the markup.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// It was already as it should be.
    Current,
    /// This run wrote it.
    Written,
    /// It is out of date, and was left.
    Stale,
    /// It is not there.
    Missing,
    /// Tympan did not write it, so it is never overwritten.
    Foreign,
}

/// One image of a figure.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct MdImage {
    /// Where it is, from the directory the command ran in.
    pub path: String,
    /// Its theme.
    pub theme: String,
    /// Its state.
    pub state: State,
}

/// One figure a Markdown file names.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct MdFigure {
    /// The line of its marker.
    pub line: usize,
    /// The source, as the marker writes it.
    pub source: String,
    /// The state of the markup between the markers.
    pub markup: State,
    /// Its images; empty when the path could not be used.
    pub images: Vec<MdImage>,
    /// The figure's own report; `null` when it was not run.
    pub report: Option<Report>,
}

/// One Markdown file.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct MdFile {
    /// As it was named on the command line.
    pub file: String,
    /// What concerns the file and its markers, not the inside of a figure.
    pub diagnostics: Vec<Diagnostic>,
    /// Its figures, in order.
    pub figures: Vec<MdFigure>,
}

/// How many diagnostics of each severity, figures' included.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize)]
pub struct MdCounts {
    /// Errors.
    pub error: usize,
    /// Warnings.
    pub warning: usize,
    /// Findings of figures that their `[[allow]]` excuse.
    pub excused: usize,
}

/// The report.
#[tauten::persisted]
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct MdReport {
    schema: &'static str,
    tympan: &'static str,
    command: &'static str,
    /// Whether there is no error.
    pub ok: bool,
    /// The totals.
    pub counts: MdCounts,
    /// The files, as given.
    pub files: Vec<MdFile>,
}

impl MdReport {
    /// The report of a run of `command`: diagnostics named from the catalogue, sorted and
    /// counted.
    #[must_use]
    pub fn new(command: &'static str, mut files: Vec<MdFile>) -> MdReport {
        let mut counts = MdCounts::default();
        let mut has_blocking = false;
        for file in &mut files {
            let run = RunInfo {
                tympan: VERSION.to_owned(),
                figure: file.file.clone(),
                kit: None,
                canvas: None,
            };
            // A figure's report names and orders diagnostics; borrow that for the file's.
            let named = build(run, std::mem::take(&mut file.diagnostics));
            file.diagnostics = named.findings().diagnostics.to_vec();
            for figure in &file.figures {
                if figure.report.as_ref().is_some_and(|r| !r.ok()) {
                    has_blocking = true;
                }
            }
            let figures = file
                .figures
                .iter()
                .filter_map(|figure| figure.report.as_ref())
                .flat_map(|report| &report.findings().diagnostics);
            let excused = file
                .figures
                .iter()
                .filter_map(|figure| figure.report.as_ref())
                .map(|report| report.findings().excused.len());
            counts.excused = excused.fold(counts.excused, usize::saturating_add);
            for diagnostic in file.diagnostics.iter().chain(figures) {
                if diagnostic.blocks {
                    has_blocking = true;
                }
                match diagnostic.severity() {
                    Severity::Error => counts.error = counts.error.saturating_add(1),
                    Severity::Warning => counts.warning = counts.warning.saturating_add(1),
                }
            }
        }
        MdReport {
            schema: MD_SCHEMA,
            tympan: VERSION,
            command,
            ok: counts.error == 0 && !has_blocking,
            counts,
            files,
        }
    }

    /// Every diagnostic, the files' and the figures'.
    pub fn diagnostics(&self) -> impl Iterator<Item = &Diagnostic> {
        self.files.iter().flat_map(|file| {
            file.diagnostics.iter().chain(
                file.figures
                    .iter()
                    .filter_map(|figure| figure.report.as_ref())
                    .flat_map(|report| &report.findings().diagnostics),
            )
        })
    }
}

/// A diagnostic about a place in a Markdown file, or about the whole of it.
#[must_use]
pub fn at(
    code: Code,
    message: impl Into<String>,
    file: &str,
    place: Option<(&LineIndex, Span)>,
) -> Diagnostic {
    let mut diagnostic = Diagnostic::new(code, message);
    diagnostic.subjects.push(Subject {
        id: None,
        path: None,
        file: file.to_owned(),
        location: place.map(|(lines, span)| Location::new(lines, span)),
    });
    diagnostic
}

/// The bytes of a report: JSON with two-space indents and a trailing newline.
#[must_use]
pub fn encode_md(report: &MdReport) -> Vec<u8> {
    match serde_json::to_vec_pretty(report) {
        Ok(mut bytes) => {
            bytes.push(b'\n');
            bytes
        }
        Err(_) => crate::report::UNENCODABLE.as_bytes().to_vec(),
    }
}
