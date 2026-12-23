//! The pipeline: source to report and artifacts, including trying suggested fixes before offering them.
//!
//! [`run`] is the whole of it: bytes in, a report and perhaps an artifact out. Its parts are the
//! report ([`report`]), the catalogue of codes ([`catalogue`]), the mapping from kernel findings
//! to diagnostics ([`findings`]) and the author's exceptions ([`allows`]). A PNG or a snapped SVG
//! is checked a second time on the pixel grid. No fix is tried yet.

pub mod allows;
pub mod catalogue;
pub mod findings;
mod pipeline;
mod raster;
pub mod report;

pub use pipeline::{Options, Outcome, VERSION, Want, failure, judge, run};
pub use tympan_kit::KitFiles;
pub use tympan_model::diag::{Artifact, Code, Diagnostic, Format, Report, Severity};
