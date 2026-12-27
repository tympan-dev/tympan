//! The pipeline: source to report and artifacts, including trying suggested fixes before offering them.
//!
//! [`run`] is the whole of it: bytes in, a report and perhaps an artifact out. Its parts are the
//! report ([`report`]), the catalogue of codes ([`catalogue`]), the mapping from kernel findings
//! to diagnostics ([`findings`]) and the author's exceptions ([`allows`]). A check or a size-bound export
//! judges the scene again on the pixel grid. For embedding in Markdown: the markers
//! ([`markdown`]), themed and stamped images ([`embed`], [`stamp`]) and their report
//! ([`mdreport`]). Fixes are tried and errors grouped by their cause in [`fixes`].

pub mod allows;
mod apply;
pub mod catalogue;
mod changes;
mod colors;
mod contrast;
mod corners;
mod crossing;
mod crowding;
mod detour;
pub mod embed;
pub mod findings;
pub mod fixes;
mod frames;
mod gaps;
pub mod kitcheck;
mod kits;
mod legible;
pub mod markdown;
mod math;
pub mod mdreport;
mod meets;
pub mod outlines;
mod pipeline;
mod plan;
mod raster;
pub mod report;
pub mod stamp;
mod taste;
mod wrap;

pub use pipeline::{
    Bare, Before, FixOptions, Fixed, Options, Outcome, VERSION, Want, failure, fix, judge,
    judge_excusing, run, run_against, run_against_with, run_frames, run_with,
};
pub use tympan_kit::KitFiles;
pub use tympan_model::chart::DataFiles;
pub use tympan_model::diag::{
    AppliedFix, Artifact, AxisChange, AxisEnds, ChangeOp, ChangedRoute, Changes, ChartChanges,
    Code, Comparison, Contrast, Diagnostic, Edit, EditOp, Excuse, Excused, Fix, Format, JudgedSize,
    MarkChange, Moved, Nearest, NotKeptFix, Ratio, Report, Resized, RouteChange, SeriesChange,
    Severity, SourceChange, Units, ValueChange, ValuePoint,
};
pub use tympan_model::span::{LineIndex, Span};
