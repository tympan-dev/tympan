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
pub mod arrange;
pub mod catalogue;
mod changes;
mod chart_embed;
mod colors;
mod contrast;
mod contrast_bg;
mod corners;
mod crossing;
mod crowding;
mod curve_check;
mod detour;
mod drawing;
pub mod embed;
pub mod findings;
pub mod fixes;
mod frames;
mod gaps;
mod keys;
pub mod kitcheck;
mod kits;
mod legible;
pub mod markdown;
mod markup;
mod math;
pub mod mdreport;
mod meets;
pub mod outlines;
mod pipeline;
mod plan;
mod raster;
mod reading;
pub mod report;
mod route_facts;
pub mod stamp;
mod taste;
mod texts;
mod words;
mod wrap;

pub use arrange::{ArrangeConfig, Arranged, arrange};
pub use chart_embed::place_diagram;
pub use drawing::{CheckedDrawing, run_drawing};
pub use pipeline::{
    Bare, Before, FixOptions, Fixed, Options, Outcome, VERSION, Want, failure, fix, judge,
    judge_excusing, run, run_against, run_against_with, run_frames, run_with,
};
pub use tympan_kit::KitFiles;
pub use tympan_model::chart::DataFiles;
pub use tympan_model::diag::{
    AppliedFix, ArrangedFinalist, ArrangedSummary, Artifact, AxisChange, AxisEnds, ChangeOp,
    ChangedRoute, Changes, ChartChanges, ChartReading, Class, Code, Comparison, CompassSide,
    Contrast, Diagnostic, DiagramReading, Edit, EditOp, Excuse, Excused, Fix, FlowDirection,
    Format, JudgedSize, MarkChange, Moved, Nearest, NotKeptFix, Ratio, Reading, ReadingFlow,
    ReadingGroup, ReadingLine, Report, Resized, RouteChange, RouteWay, SequenceReading,
    SeriesChange, Severity, SourceChange, TimelineChanges, TimelineDateChange, TimelineItemChange,
    TimelineReading, Units, ValueChange, ValuePoint,
};
pub use tympan_model::scale::Scale;
pub use tympan_model::span::{LineIndex, Span};
pub use tympan_model::texts::{
    BoxTextRole, CalloutTextRole, ChartTextRole, EdgeTextRole, FigureTextRole, KeyTextRole,
    SequenceTextRole, SlotTextRole, TableTextRole, TextEntry, TextRole, TimelineTextRole,
    ZoneTextRole,
};
