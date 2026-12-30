//! Diagnostics and the report, `tympan.report/v1` ([diagnostics RFC]).
//!
//! These are the only serialisable types of the model. Field order here is key order in the
//! JSON; an absent value is written as `null`, except `geometry`, which is left out unless it
//! was asked for.
//!
//! [diagnostics RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md

use std::collections::BTreeMap;

use serde::{Serialize, Serializer};

use crate::diag_fix::FixOutcome;
pub use crate::diag_fix::{AppliedFix, ArrangedFinalist, ArrangedSummary, NotKeptFix};
use crate::plan::Plan;
use crate::span::Span;
use crate::texts::TextEntry;

mod codes;
mod finding;
mod report;
mod serial;

/// The schema name of the report ([diagnostics RFC, "The report"]).
///
/// [diagnostics RFC, "The report"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#the-report-tympanreportv1
pub const SCHEMA: &str = "tympan.report/v1";

/// An exact number of 1024ths, serialised as the decimal it is ([diagnostics RFC, "Observable
/// behaviour"]): a length in scene units, or any other measured number scaled the same way.
///
/// [diagnostics RFC, "Observable behaviour"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#the-report-tympanreportv1
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub struct Units(pub i32);

/// The classes of codes ([diagnostics RFC, "The report"], the table of classes).
///
/// [diagnostics RFC, "The report"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#the-report-tympanreportv1
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Class {
    /// `A`: declared exceptions.
    Allow,
    /// `G`: geometry.
    Geometry,
    /// `I`: internal.
    Internal,
    /// `K`: kit.
    Kit,
    /// `M`: Markdown embedding.
    Markdown,
    /// `S`: source.
    Source,
    /// `T`: text.
    Text,
    /// `W`: taste.
    Taste,
    /// `X`: export.
    Export,
}

/// A stable code: a class letter and three digits ([diagnostics RFC, "The report"]). A code is
/// never reused or given another meaning. The ones reserved so far are constants here; the
/// catalogue describes them.
///
/// [diagnostics RFC, "The report"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#the-report-tympanreportv1
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Code {
    class: Class,
    number: u16,
}

/// Whether a diagnostic blocks the figure ([diagnostics RFC, "The report"]; decision D4). It
/// follows from the code and cannot be set.
///
/// [diagnostics RFC, "The report"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#the-report-tympanreportv1
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// The figure does not pass.
    Error,
    /// Taste.
    Warning,
}

/// The place of a subject in its file ([diagnostics RFC, "The report"]).
///
/// [diagnostics RFC, "The report"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#the-report-tympanreportv1
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Location {
    line: usize,
    column: usize,
    span: Span,
}

/// What a diagnostic is about and where it was written ([diagnostics RFC, "The report"]). A
/// fault of a whole file, such as TOML syntax, has no id or path.
///
/// [diagnostics RFC, "The report"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#the-report-tympanreportv1
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Subject {
    /// The item: `edge[3]`.
    pub id: Option<String>,
    /// The TOML path: `edge[3].label`.
    pub path: Option<String>,
    /// The file.
    pub file: String,
    /// Line, column and byte span.
    pub location: Option<Location>,
}

/// Named exact numbers, serialised as one object in the order they were added
/// ([diagnostics RFC, "Observable behaviour"]).
///
/// [diagnostics RFC, "Observable behaviour"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#the-report-tympanreportv1
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Measurements(Vec<(&'static str, Units)>);

/// What an edit does to its key ([diagnostics RFC, "The report"]).
///
/// [diagnostics RFC, "The report"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#the-report-tympanreportv1
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum EditOp {
    /// Another value for a key that is there.
    Set,
    /// A key that was not there, on a line of its own.
    Add,
    /// The key goes, so that its default applies.
    Remove,
}

/// One change to the figure's text: replace the bytes of `span` with `text`
/// ([diagnostics RFC, "The report"]).
///
/// [diagnostics RFC, "The report"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#the-report-tympanreportv1
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Edit {
    /// The key: `figure.column_gap`.
    pub path: String,
    /// What happens to it.
    pub op: EditOp,
    /// The value as written, `None` for a key that is added.
    pub old: Option<String>,
    /// The new value as TOML, `None` for a key that is removed.
    pub value: Option<String>,
    /// The 1-based line of the first byte replaced.
    pub line: usize,
    /// The bytes replaced; empty for an insertion.
    pub span: Span,
    /// What takes their place.
    pub text: String,
    /// The file edited, left out for the figure itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
}

/// A canvas size ([diagnostics RFC, "The report"]).
///
/// [diagnostics RFC, "The report"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#the-report-tympanreportv1
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
pub struct Size {
    /// Width.
    pub width: Units,
    /// Height.
    pub height: Units,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
struct FixResult {
    ok: bool,
    errors: usize,
    canvas: Option<Size>,
}

/// A change that **has been applied and re-checked** ([diagnostics RFC, "The report"]; hard
/// rule 8). A fix cannot be made without the canvas of the run that passed.
///
/// [diagnostics RFC, "The report"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#the-report-tympanreportv1
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Fix {
    title: String,
    edits: Vec<Edit>,
    tried: bool,
    result: FixResult,
}

/// One problem ([diagnostics RFC, "The report"]). Its severity follows from its code; its slug
/// is the catalogue's and is filled in by [`Report::new`], so a stage never writes one.
///
/// [diagnostics RFC, "The report"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#the-report-tympanreportv1
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Diagnostic {
    code: Code,
    slug: String,
    /// Whether this finding blocks `ok`: always `true` for errors, and `true` for warnings of a
    /// promoted reading rule.
    pub blocks: bool,
    /// One plain sentence with the exact number.
    pub message: String,
    /// What it is about; the first gives its place in the report's order.
    pub subjects: Vec<Subject>,
    /// The exact numbers.
    pub measurements: Measurements,
    /// The diagnostic this one follows from, as its index in the list: fixing that one removes
    /// this one too. [`Report::new`] takes indices into the list it is given and renumbers them.
    pub cause: Option<usize>,
    /// Changes that were tried and worked.
    pub fixes: Vec<Fix>,
}

/// The kit a run used ([diagnostics RFC, "The report"]).
///
/// [diagnostics RFC, "The report"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#the-report-tympanreportv1
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct KitInfo {
    /// Its name.
    pub name: String,
    /// The theme.
    pub theme: String,
    /// `sha256:...`.
    pub digest: String,
}

/// How many diagnostics of each severity ([diagnostics RFC, "The report"]).
///
/// [diagnostics RFC, "The report"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#the-report-tympanreportv1
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
pub struct Counts {
    /// Errors.
    pub error: usize,
    /// Warnings.
    pub warning: usize,
    /// Findings that an `[[allow]]` excuses, which are counted nowhere else.
    pub excused: usize,
}

/// The `[[allow]]` that excuses a finding.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Excuse {
    /// Its place among the `[[allow]]` tables: `allow[index]`.
    pub index: usize,
    /// The line it starts on.
    pub line: usize,
    /// Why, as the author wrote it.
    pub reason: String,
}

/// A finding that an `[[allow]]` excuses: what the diagnostic would have been, and the exception.
/// It has no fix and no cause.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Excused {
    /// The diagnostic it would have been.
    pub finding: Diagnostic,
    /// The exception.
    pub allow: Excuse,
}

/// The form of a written file ([export RFC, "Observable behaviour"]).
///
/// [export RFC, "Observable behaviour"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md#observable-behaviour
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    /// SVG.
    Svg,
    /// PNG.
    Png,
    /// Animated GIF.
    Gif,
}

/// One file a run wrote ([diagnostics RFC, "The report"]).
///
/// [diagnostics RFC, "The report"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#the-report-tympanreportv1
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Artifact {
    /// As it was named on the command line.
    pub path: String,
    /// Its form.
    pub format: Format,
    /// Scene units for SVG, device pixels (times 1024) for PNG.
    pub width: Units,
    /// As `width`.
    pub height: Units,
    /// For a file whose size is in pixels: what a reader of it gets.
    #[serde(flatten)]
    pub shown: Option<Shown>,
    /// The requested page width in pixels, only when limited to the natural width.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clamped_from: Option<u32>,
    /// For a file drawn without its paper.
    #[serde(flatten)]
    pub left_out: Option<LeftOut>,
}

/// What an [`Artifact`] says of the paper that was left out of it ([export RFC, "Without the
/// paper"]).
///
/// [export RFC, "Without the paper"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md#without-the-paper
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct LeftOut {
    /// What is under the figure.
    pub paper: NoPaper,
    /// The paper of its theme, as `#rrggbb`, which its colours and its contrast are for.
    pub theme_paper: String,
}

/// That there is no paper.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
pub enum NoPaper {
    /// The only word for it.
    #[serde(rename = "none")]
    None,
}

/// The sizes drawn in a file of a stated size in pixels, in its device pixels.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Shown {
    /// The smallest type of each kind that is drawn.
    pub type_px: BTreeMap<TypeKind, Units>,
    /// The thinnest box border.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border_px: Option<Units>,
    /// The thinnest route.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub route_px: Option<Units>,
}

/// What a piece of text is.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TypeKind {
    /// The figure's title.
    Title,
    /// A container's heading.
    Heading,
    /// A box's label.
    Label,
    /// A box's note.
    Note,
    /// The label of a route or of one of its ends.
    Edge,
    /// Any text of a chart.
    Chart,
}

/// A rectangle as the report prints it ([diagnostics RFC, "Observable behaviour"],
/// `--geometry`).
///
/// [diagnostics RFC, "Observable behaviour"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#the-report-tympanreportv1
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
pub struct Bounds {
    /// Left.
    pub x: Units,
    /// Top.
    pub y: Units,
    /// Width.
    pub width: Units,
    /// Height.
    pub height: Units,
}

/// One placed item ([diagnostics RFC, "Observable behaviour"], `--geometry`).
///
/// [diagnostics RFC, "Observable behaviour"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#the-report-tympanreportv1
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct PlacedItem {
    /// The item: `badge.label`.
    pub id: String,
    /// `box`, `label`, `segment` or `mark`.
    pub role: &'static str,
    /// What it paints.
    pub rect: Bounds,
    /// The room reserved for a label.
    pub slot: Option<Bounds>,
    /// The border of a box that names one; absent for any other.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border: Option<PlacedBorder>,
}

/// The border a box's `border` gave it ([borders RFC, "`border`"]).
///
/// [borders RFC, "`border`"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-25-borders-and-words.md#border
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct PlacedBorder {
    /// Its width.
    pub stroke: Units,
    /// Dash and gap, before they are fitted to the sides; `null` where it is solid.
    pub dash: Option<[Units; 2]>,
}

/// One route ([diagnostics RFC, "Observable behaviour"], `--geometry`).
///
/// [diagnostics RFC, "Observable behaviour"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#the-report-tympanreportv1
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct PlacedRoute {
    /// The edge.
    pub id: String,
    /// Its corners, ends included, as `[x, y]`.
    pub points: Vec<[Units; 2]>,
    /// Where it leaves or arrives as one line with other edges (a trunk, or a fork), the id of
    /// the first of them; absent where it runs by itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stem: Option<String>,
}

/// One grid's sizes ([diagnostics RFC, "Observable behaviour"], `--geometry`): what `columns`,
/// `rows`, `column_gap` and `row_gap` fix when written back.
///
/// [diagnostics RFC, "Observable behaviour"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#the-report-tympanreportv1
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct PlacedGrid {
    /// The container whose grid it is; `null` is the figure's.
    pub id: Option<String>,
    /// The width of each column, left to right.
    pub columns: Vec<Units>,
    /// The width of each gap between two columns.
    pub column_gaps: Vec<Units>,
    /// The height of each row, top to bottom.
    pub rows: Vec<Units>,
    /// The height of each gap between two rows.
    pub row_gaps: Vec<Units>,
}

/// Where everything is, on request ([diagnostics RFC, "Observable behaviour"], `--geometry`).
///
/// [diagnostics RFC, "Observable behaviour"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#the-report-tympanreportv1
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize)]
pub struct Geometry {
    /// Every item, in scene order.
    pub items: Vec<PlacedItem>,
    /// Every route, in edge order.
    pub routes: Vec<PlacedRoute>,
    /// The sizes of every grid, the figure's first.
    pub grids: Vec<PlacedGrid>,
}

/// Cell counts of a heat map, calendar or waffle chart.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct CellSummary {
    /// Grid rows.
    pub rows: usize,
    /// Grid columns.
    pub columns: usize,
    /// Total cells drawn.
    pub total: usize,
    /// Filled cells.
    pub filled: usize,
    /// Empty cells.
    pub empty: usize,
}

/// What a report says of one chart ([charts RFC, "Report and codes"]).
///
/// [charts RFC, "Report and codes"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-charts.md#report-and-codes
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct ChartSummary {
    /// `line`, `bar`, `area`, `scatter`, `heatmap` or `waffle`.
    pub kind: String,
    /// Its id.
    pub id: String,
    /// The rows of its data.
    pub rows: usize,
    /// Its series, in source order.
    pub series: Vec<SeriesSummary>,
    /// The columns of a stack of areas whose layers have no place high enough for their names,
    /// which stand at the right.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub named_at_right: Vec<String>,
    /// Cell counts of a heat map, calendar or waffle chart.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cells: Option<CellSummary>,
    /// Value domain `[min, max]` of a heat map.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub domain: Option<[String; 2]>,
    /// Discrete step thresholds of a heat map.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<String>,
    /// The codes of this chart that no theorem stands behind yet.
    pub tested_only: Vec<Code>,
}

/// What a report says of a sequence ([sequence RFC, "Report, codes and ids"]).
///
/// [sequence RFC, "Report, codes and ids"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-sequence.md#report-codes-and-ids
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct SequenceSummary {
    /// Its lifelines.
    pub participants: usize,
    /// Its lines of `steps`.
    pub steps: usize,
    /// The codes of a sequence that no theorem stands behind.
    pub tested_only: Vec<Code>,
}

/// What first appears in one frame of a figure with `reveal` ([frames RFC]).
///
/// [frames RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-25-frames.md
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct FrameSummary {
    /// Its number, from 1.
    pub frame: u8,
    /// The ids of the boxes and edges first seen in it.
    pub new: Vec<String>,
}

/// The values of one series.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct SeriesSummary {
    /// The column.
    pub column: String,
    /// The values drawn.
    pub drawn: usize,
    /// The values the data does not have.
    pub missing: usize,
    /// Those of them after its last value: the series ends this many rows early.
    pub missing_at_end: usize,
}

/// What a source change does to a value ([diagnostics RFC, "What changed since an earlier
/// version"]).
///
/// [diagnostics RFC, "What changed since an earlier version"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#what-changed-since-an-earlier-version
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ChangeOp {
    /// The value differs.
    Set,
    /// It is new.
    Add,
    /// It is gone.
    Remove,
    /// An edge changed its place among the edges.
    Move,
}

/// One difference between two sources.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct SourceChange {
    /// What kind.
    pub op: ChangeOp,
    /// As the later source names it; a removed thing as the earlier one does.
    pub path: String,
    /// The earlier value, as written.
    pub old: Option<String>,
    /// The later value, as written.
    pub new: Option<String>,
}

/// The canvas in both versions.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
pub struct Resize {
    /// Earlier.
    pub before: Size,
    /// Later.
    pub after: Size,
}

/// The things that moved by one displacement, size and shape unchanged.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Moved {
    /// Rightwards.
    pub dx: Units,
    /// Downwards.
    pub dy: Units,
    /// Whether the source changes speak of them.
    pub named: bool,
    /// Their ids.
    pub ids: Vec<String>,
}

/// A thing whose size changed.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Resized {
    /// The box, label or title.
    pub id: String,
    /// Whether the source changes speak of it.
    pub named: bool,
    /// Where it was.
    pub before: Bounds,
    /// Where it is.
    pub after: Bounds,
}

/// How a route changed, when it did not merely move.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RouteChange {
    /// Other directions, another side of a box, or the other side of a box it passes.
    Rerouted,
    /// The same shape, longer, shorter or shifted in parts.
    Reshaped,
    /// Only what it crosses changed.
    Crossing,
}

/// A route that did not merely move.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct ChangedRoute {
    /// The edge.
    pub id: String,
    /// The box it leaves.
    pub from: String,
    /// The box it enters.
    pub to: String,
    /// Whether the source changes speak of it.
    pub named: bool,
    /// What kind of change.
    pub change: RouteChange,
    /// What is different, in words.
    pub notes: Vec<String>,
    /// Its corners before.
    pub before: Vec<[Units; 2]>,
    /// Its corners now.
    pub after: Vec<[Units; 2]>,
}

/// What differs between two versions of a chart's data, and in what its axes show. Series are
/// matched by their column and rows by their x.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize)]
pub struct ChartChanges {
    /// Rows whose x is new.
    pub rows_added: usize,
    /// Rows whose x is gone.
    pub rows_removed: usize,
    /// The columns of series that are new.
    pub series_added: Vec<String>,
    /// The columns of series that are gone.
    pub series_removed: Vec<String>,
    /// The series of both versions whose values differ.
    pub values: Vec<SeriesChange>,
    /// The columns of the series with the same values at the same x.
    pub series_same: Vec<String>,
    /// The ends of the x axis; absent when they are as they were.
    pub x: Option<AxisChange>,
    /// The ends and ticks of the value axis; absent when they are as they were or either
    /// version draws no axis.
    pub y: Option<AxisChange>,
    /// Marked points that are now at another x or value.
    pub marks: Vec<MarkChange>,
    /// Data files that both versions read, as the later one names them: the earlier data is
    /// not known, only what the file holds now.
    pub shared_files: Vec<String>,
}

impl ChartChanges {
    /// Neither the data, an axis nor a marked point differs.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rows_added == 0
            && self.rows_removed == 0
            && self.series_added.is_empty()
            && self.series_removed.is_empty()
            && self.values.is_empty()
            && self.x.is_none()
            && self.y.is_none()
            && self.marks.is_empty()
    }
}

/// How the values of one series differ, counted, with the largest change.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct SeriesChange {
    /// Its column.
    pub column: String,
    /// Values at an x that had none.
    pub added: usize,
    /// Values gone: their row went, or they are missing now.
    pub removed: usize,
    /// Values that differ.
    pub changed: usize,
    /// The one of `changed` that differs most, the first of equals.
    pub largest: Option<ValueChange>,
}

/// One value before and after.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct ValueChange {
    /// Its x, as a chart writes it.
    pub x: String,
    /// The earlier value.
    pub before: String,
    /// The later value.
    pub after: String,
}

/// What an axis showed and shows.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct AxisChange {
    /// Earlier.
    pub before: AxisEnds,
    /// Later.
    pub after: AxisEnds,
}

/// The ends of an axis, as a chart writes them.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct AxisEnds {
    /// The low or first end.
    pub from: String,
    /// The high or last end.
    pub to: String,
    /// The ticks of a value axis, the points of an x axis.
    pub count: usize,
}

/// A marked point that is now elsewhere in the data.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct MarkChange {
    /// As the later version names it: `visits.mark[0]`.
    pub id: String,
    /// The earlier x and value.
    pub before: ValuePoint,
    /// The later ones.
    pub after: ValuePoint,
}

/// A point of a series.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct ValuePoint {
    /// Its x, as a chart writes it.
    pub x: String,
    /// Its value.
    pub value: String,
}

/// What differs between two versions of a timeline: items matched by `id` (or by lane, label
/// and order when no `id` is stated), their dates, lanes and rows, added and removed items, and
/// the time axis ([timelines RFC]).
///
/// [timelines RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-25-timelines.md
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize)]
pub struct TimelineChanges {
    /// Items that are new, by id.
    pub items_added: Vec<String>,
    /// Items that are gone, by id.
    pub items_removed: Vec<String>,
    /// Matched items whose dates, lane or row changed.
    pub items: Vec<TimelineItemChange>,
    /// Items matched without a stated `id`, by lane, label and order.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub matched_by_label: Vec<String>,
    /// The ends of the time axis; absent when they are as they were.
    pub x: Option<AxisChange>,
}

impl TimelineChanges {
    /// Neither items nor the time axis differ.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items_added.is_empty()
            && self.items_removed.is_empty()
            && self.items.is_empty()
            && self.x.is_none()
    }
}

/// How one matched timeline item changed in time, lane or row.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct TimelineItemChange {
    /// Its id in the later timeline.
    pub id: String,
    /// Whether it was matched without an `id`, by lane, label and order.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub by_label: bool,
    /// Date changes (`from`, `to` or `at`).
    pub dates: Vec<TimelineDateChange>,
    /// Lane change (`[before, after]`) when moved to another lane.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lane: Option<[String; 2]>,
    /// Row change within its lane (1-based, `[before, after]`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub row: Option<[usize; 2]>,
}

/// One date field of a timeline item before and after.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct TimelineDateChange {
    /// `"from"`, `"to"` or `"at"`.
    pub field: String,
    /// The earlier date as written.
    pub before: String,
    /// The later date as written.
    pub after: String,
}

/// What differs from an earlier version of the figure, for `check --before`.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Changes {
    /// The earlier version's file.
    pub before: String,
    /// Neither the source nor the drawing differs.
    pub same: bool,
    /// The values of the source that differ.
    pub source: Vec<SourceChange>,
    /// Absent when the canvas kept its size.
    pub canvas: Option<Resize>,
    /// Things that are new.
    pub added: Vec<String>,
    /// Things that are gone.
    pub removed: Vec<String>,
    /// Things that moved, by displacement.
    pub moved: Vec<Moved>,
    /// Things whose size changed.
    pub resized: Vec<Resized>,
    /// Routes whose shape or crossings changed.
    pub routes: Vec<ChangedRoute>,
    /// What differs in a chart's data and axes; absent for a figure of boxes.
    pub chart: Option<ChartChanges>,
    /// What differs in embedded charts' data and axes, keyed by chart id; absent when none.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub charts: BTreeMap<String, ChartChanges>,
    /// What differs in a timeline's items and axis; absent for other figures.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timeline: Option<TimelineChanges>,
    /// How many things are exactly where and as they were.
    pub unmoved: usize,
}

/// A compass side of a box (`n`, `e`, `s`, `w`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CompassSide {
    /// Top.
    N,
    /// Right.
    E,
    /// Bottom.
    S,
    /// Left.
    W,
}

/// How a placed route runs between its ends ([figure in words RFC]).
///
/// [figure in words RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-the-figure-in-words.md
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RouteWay {
    /// One straight leg.
    Straight,
    /// Two legs, one bend.
    OneBend,
    /// Runs round above its ends.
    Above,
    /// Runs round below its ends.
    Below,
    /// Runs round to the left of its ends.
    Left,
    /// Runs round to the right of its ends.
    Right,
    /// A self-loop.
    Loop,
    /// A multi-leg route named by its count of legs.
    Legs,
}

/// Dominant direction of a line or diagram flow ([figure in words RFC]).
///
/// [figure in words RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-the-figure-in-words.md
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FlowDirection {
    /// Left to right.
    Right,
    /// Top to bottom.
    Down,
    /// Right to left.
    Left,
    /// Bottom to top.
    Up,
}

/// A container and its direct children from the placed scene.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct ReadingGroup {
    /// The container's id.
    pub id: String,
    /// Direct child box ids, in placed reading order.
    pub children: Vec<String>,
}

/// One placed edge in the figure's reading.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct ReadingLine {
    /// Edge id.
    pub id: String,
    /// Source box id.
    pub from: String,
    /// Target box id.
    pub to: String,
    /// Plain label text without markup, when present.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Side of `from` its first segment touches.
    pub leaves: CompassSide,
    /// Side of `to` its last segment touches.
    pub enters: CompassSide,
    /// Number of orthogonal legs.
    pub legs: usize,
    /// Shape of the route.
    pub way: RouteWay,
    /// Direction between ends; absent for a self-loop.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub direction: Option<FlowDirection>,
    /// Heads drawn at `[from, to]`, `"none"` when absent.
    pub heads: [String; 2],
    /// First edge id of a shared stem, when part of one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stem: Option<String>,
}

/// Dominant flow of a diagram's lines.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
pub struct ReadingFlow {
    /// Most common direction.
    pub most: FlowDirection,
    /// Lines running with the dominant axis (`right`/`down` or `left`/`up`).
    pub with: usize,
    /// Lines running against it.
    pub against: usize,
}

/// The reading of a diagram of boxes and edges ([figure in words RFC]).
///
/// [figure in words RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-the-figure-in-words.md
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct DiagramReading {
    /// Top-level box ids by placed row, top to bottom, left to right.
    pub rows: Vec<Vec<String>>,
    /// Containers and their direct children in the placed scene.
    pub groups: Vec<ReadingGroup>,
    /// Every placed edge.
    pub lines: Vec<ReadingLine>,
    /// Dominant direction of non-loop edges; absent when there are none.
    pub flow: Option<ReadingFlow>,
    /// Count of edge crossings.
    pub crossings: usize,
    /// Leaf boxes with no incident edge.
    pub alone: Vec<String>,
    /// Display name for each box id (plain label, disambiguated with id when equal).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub labels: BTreeMap<String, String>,
    /// Boxes spanning more than one row, mapped to their spanned row count.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub spans: BTreeMap<String, usize>,
    /// Single-box rows after the first: box id mapped to the box above it.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub under: BTreeMap<String, String>,
    /// Embedded charts inside this diagram, keyed by chart id.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub charts: BTreeMap<String, ChartReading>,
}

/// The reading of a sequence diagram ([figure in words RFC]).
///
/// [figure in words RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-the-figure-in-words.md
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct SequenceReading {
    /// Participant ids left to right as placed.
    pub lifelines: Vec<String>,
    /// Display name for each lifeline id.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub labels: BTreeMap<String, String>,
    /// Number of messages and replies.
    pub messages: usize,
    /// Distinct frame kinds present (`loop`, `opt`, `alt`), in order of appearance.
    pub frames: Vec<String>,
}

/// The reading of a chart ([figure in words RFC]).
///
/// [figure in words RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-the-figure-in-words.md
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct ChartReading {
    /// Chart kind (`line`, `bar`, `area`, `scatter`).
    pub kind: String,
    /// Series names in order.
    pub series: Vec<String>,
    /// Range of the x axis (`[from, to]`), when available.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x: Option<[String; 2]>,
    /// Range of the y axis (`[from, to]`), when available.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y: Option<[String; 2]>,
}

/// The reading of a timeline ([figure in words RFC]).
///
/// [figure in words RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-the-figure-in-words.md
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct TimelineReading {
    /// Always `"timeline"`.
    pub kind: String,
    /// Lane names top to bottom.
    pub lanes: Vec<String>,
    /// Number of spans and milestones.
    pub items: usize,
    /// Number of `after` arrows.
    pub arrows: usize,
    /// Range of the time axis (`[from, to]`), when available.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x: Option<[String; 2]>,
}

/// The placed figure in words ([figure in words RFC]).
///
/// [figure in words RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-the-figure-in-words.md
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
#[serde(untagged)]
pub enum Reading {
    /// A diagram of boxes and edges.
    Diagram(DiagramReading),
    /// A sequence diagram.
    Sequence(SequenceReading),
    /// A data chart.
    Chart(ChartReading),
    /// A timeline.
    Timeline(TimelineReading),
}

/// What a run knows apart from its findings ([diagnostics RFC, "The report"]).
///
/// [diagnostics RFC, "The report"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#the-report-tympanreportv1
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RunInfo {
    /// Tympan's version.
    pub tympan: String,
    /// The figure's file.
    pub figure: String,
    /// Absent when the run failed before a kit was resolved.
    pub kit: Option<KitInfo>,
    /// Absent when no scene was computed.
    pub canvas: Option<Size>,
}

/// The report of one run ([diagnostics RFC, "The report"]).
///
/// [diagnostics RFC, "The report"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#the-report-tympanreportv1
#[tauten::persisted]
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Report {
    schema: &'static str,
    tympan: String,
    ok: bool,
    sound: bool,
    clean: bool,
    figure: String,
    kit: Option<KitInfo>,
    canvas: Option<Size>,
    counts: Counts,
    diagnostics: Vec<Diagnostic>,
    excused: Vec<Excused>,
    artifacts: Vec<Artifact>,
    reading: Option<Reading>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    judged: Vec<JudgedSize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    geometry: Option<Geometry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    charts: Option<Vec<ChartSummary>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sequence: Option<SequenceSummary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    frames: Option<Vec<FrameSummary>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    colors: Vec<ColorMove>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    contrast: Vec<Contrast>,
    #[serde(skip_serializing_if = "Comparison::not_asked")]
    changes: Comparison,
    #[serde(flatten)]
    fix: FixOutcome,
    #[serde(skip_serializing_if = "Option::is_none")]
    arranged: Option<ArrangedSummary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    texts: Option<Vec<TextEntry>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    plan: Option<Option<Box<Plan>>>,
}

/// One check on the pixel grid, whether or not an artifact was requested.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct JudgedSize {
    /// The width before device scaling.
    pub width_px: u32,
    /// Device pixels to a pixel of the width.
    pub scale: u32,
    /// The theme of the drawing checked.
    pub theme: String,
    /// Whether the snapped drawing passed at this size.
    pub ok: bool,
}

/// A colour of `[colors]` whose line is drawn other than written, because it would not be seen
/// as written ([kit format, "[colors]"]). The colours are `#RRGGBB`.
///
/// [kit format, "[colors]"]: https://github.com/tympan-dev/tympan/blob/main/docs/spec/kit.md#colors
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct ColorMove {
    /// The name in `[colors]`.
    pub name: String,
    /// The value.
    pub written: String,
    /// The line as drawn.
    pub drawn: String,
    /// The theme it is drawn in.
    pub theme: String,
}

/// Perceptual contrast `|L^c|` (APCA-W3), in tenths.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Ratio(pub u32);

/// The text or line of one measure that is nearest to being too faint.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Nearest {
    /// Its perceptual contrast `|L^c|`, truncated toward zero.
    pub ratio: Ratio,
    /// What text of its size and weight, or a line, needs.
    pub needs: Ratio,
    /// The item it is.
    pub id: String,
}

/// The contrast measured on a figure's text and lines in one theme, by the measures W002 and
/// W026 decide. A measure the figure has nothing for is left out.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize)]
pub struct Contrast {
    /// The theme.
    pub theme: String,
    /// Text on a fill.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_on_fill: Option<Nearest>,
    /// Text on the paper.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_on_paper: Option<Nearest>,
    /// Text of the paper's colour on a solid.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paper_on_solid: Option<Nearest>,
    /// Borders, routes and chart lines against what is painted behind them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lines: Option<Nearest>,
}

/// The `changes` of a report: left out unless a comparison was asked for, and `null` when the
/// figure could not be laid out to be compared.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub enum Comparison {
    /// No earlier version was given.
    #[default]
    NotAsked,
    /// There is nothing to compare.
    Impossible,
    /// The differences.
    Made(Box<Changes>),
}

impl Comparison {
    fn not_asked(&self) -> bool {
        matches!(self, Comparison::NotAsked)
    }
}

impl Serialize for Comparison {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Comparison::NotAsked | Comparison::Impossible => serializer.serialize_none(),
            Comparison::Made(changes) => changes.serialize(serializer),
        }
    }
}
