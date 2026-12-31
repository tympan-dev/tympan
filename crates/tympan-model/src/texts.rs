//! Every text a figure draws (and `figure.alt`), with its source span, carried in
//! `tympan.report/v1` ([texts in the report RFC]).
//!
//! [texts in the report RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-30-texts-in-the-report.md

use serde::{Serialize, Serializer};

use crate::span::Span;

/// One text drawn by a figure (or `figure.alt`, tagged [`FigureTextRole::Alt`]).
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct TextEntry {
    /// The string as written in the source (or synthesized by Tympan's fallback naming rule),
    /// before line wrapping, inline markup stripping, uppercase transforms, or template
    /// substitution.
    pub text: String,
    /// Which text slot on `subject` this string fills.
    pub role: TextRole,
    /// Logical item id matching `Figure::report_id` / diagnostic subject ids.
    pub subject: String,
    /// TOML path of the field or block holding this text.
    pub path: String,
    /// 1-based line number of `span.start()`.
    pub line: usize,
    /// 1-based character column of `span.start()`.
    pub column: usize,
    /// UTF-8 byte span `[start, end]` in the figure source.
    pub span: Span,
    /// `true` when Tympan synthesized a visible label from an identifier or column key because
    /// no explicit `label` was written; omitted from JSON when `false`.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub fallback: bool,
}

/// Top-level classification of a [`TextEntry`], grouped so every persisted enum stays small.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TextRole {
    /// Figure-level title, subtitle, or alt text.
    Figure(FigureTextRole),
    /// Box / participant label, note, or footer.
    Box(BoxTextRole),
    /// Unified `slots = '''...'''` compartment card row.
    Slot(SlotTextRole),
    /// Structured `table = '''...'''` row.
    Table(TableTextRole),
    /// Edge label or endpoint label.
    Edge(EdgeTextRole),
    /// Non-hierarchical `[zone.<id>]` backdrop text.
    Zone(ZoneTextRole),
    /// Anchored exterior `[callout.<id>]` text.
    Callout(CalloutTextRole),
    /// `[key]` / `[[key]]` legend text.
    Key(KeyTextRole),
    /// `[sequence]` step text.
    Sequence(SequenceTextRole),
    /// Timeline lane, item, reference line, or band text.
    Timeline(TimelineTextRole),
    /// Chart subtitle, axes, units, series, categories, annotations, and marks.
    Chart(ChartTextRole),
}

/// Text slots on `[figure]`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FigureTextRole {
    /// `[figure] title`.
    Title,
    /// `[figure] subtitle`.
    Subtitle,
    /// `[figure] alt` (SVG `<desc>` / Markdown `alt`; not painted on canvas).
    Alt,
}

/// Text slots on `[box.<id>]` or a sequence participant.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BoxTextRole {
    /// Primary label (or synthesized fallback identifier).
    Label,
    /// Secondary note.
    Note,
    /// Quiet bottom footer.
    Footer,
}

/// Text slots inside a `slots = '''...'''` card.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SlotTextRole {
    /// Slot item label.
    Label,
    /// Slot item right-aligned metadata / badge.
    Meta,
    /// Ellipsis row with trailing words (`... N more`).
    Ellipsis,
}

/// Text slots inside a `table = '''...'''` card.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TableTextRole {
    /// Row name.
    Row,
    /// Row type.
    Type,
    /// Ellipsis row with trailing words (`... N more`).
    Ellipsis,
}

/// Text slots on an edge (`[[edge]]` or `edges = '''...'''`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EdgeTextRole {
    /// Mid-route label.
    Label,
    /// Label beside the `from` end.
    FromLabel,
    /// Label beside the `to` end.
    ToLabel,
}

/// Text slots on `[zone.<id>]`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ZoneTextRole {
    /// Zone heading label.
    Label,
    /// Zone heading note.
    Note,
    /// Zone bottom footer.
    Footer,
}

/// Text slots on `[callout.<id>]`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CalloutTextRole {
    /// Callout caption label.
    Label,
    /// Callout secondary note.
    Note,
}

/// Text slots on `[key]` / `[[key]]`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeyTextRole {
    /// Framed `[key]` card title.
    Title,
    /// Legend entry label.
    Label,
}

/// Text slots on `[sequence] steps`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SequenceTextRole {
    /// Message or reply text.
    Message,
    /// Group guard text (`loop`, `opt`, `alt`, `else`).
    Group,
    /// Note text.
    Note,
    /// Gap text.
    Gap,
}

/// Text slots on a timeline chart.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TimelineTextRole {
    /// Lane heading.
    Lane,
    /// Span or milestone item label.
    Item,
    /// Reference line label.
    Line,
    /// Period band label.
    Band,
}

/// Text slots on a chart (`line`, `area`, `bar`, `scatter`, `heatmap`, `waffle`, or timeline
/// shared slots).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ChartTextRole {
    /// Chart or timeline subtitle.
    Subtitle,
    /// The source line of a chart or timeline.
    Source,
    /// X or Y axis title.
    Axis,
    /// X, Y, or heatmap unit string.
    Unit,
    /// Drawn series label (or fallback column name) or waffle part label.
    Series,
    /// Verbatim categorical tick or scatter `{name}` datum drawn on canvas.
    Category,
    /// Reference level line label.
    Line,
    /// Horizontal band label.
    Band,
    /// Vertical span label.
    Span,
    /// Range envelope label.
    Range,
    /// Point mark label.
    Mark,
    /// Point mark note.
    MarkNote,
}

impl TextRole {
    /// Wire string written to `tympan.report/v1`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            TextRole::Figure(FigureTextRole::Title) => "figure.title",
            TextRole::Figure(FigureTextRole::Subtitle) => "figure.subtitle",
            TextRole::Figure(FigureTextRole::Alt) => "alt",
            TextRole::Box(BoxTextRole::Label) => "box.label",
            TextRole::Box(BoxTextRole::Note) => "box.note",
            TextRole::Box(BoxTextRole::Footer) => "box.footer",
            TextRole::Slot(SlotTextRole::Label) => "slot.label",
            TextRole::Slot(SlotTextRole::Meta) => "slot.meta",
            TextRole::Slot(SlotTextRole::Ellipsis) => "slot.ellipsis",
            TextRole::Table(TableTextRole::Row) => "table.row",
            TextRole::Table(TableTextRole::Type) => "table.type",
            TextRole::Table(TableTextRole::Ellipsis) => "table.ellipsis",
            TextRole::Edge(EdgeTextRole::Label) => "edge.label",
            TextRole::Edge(EdgeTextRole::FromLabel) => "edge.from_label",
            TextRole::Edge(EdgeTextRole::ToLabel) => "edge.to_label",
            TextRole::Zone(ZoneTextRole::Label) => "zone.label",
            TextRole::Zone(ZoneTextRole::Note) => "zone.note",
            TextRole::Zone(ZoneTextRole::Footer) => "zone.footer",
            TextRole::Callout(CalloutTextRole::Label) => "callout.label",
            TextRole::Callout(CalloutTextRole::Note) => "callout.note",
            TextRole::Key(KeyTextRole::Title) => "key.title",
            TextRole::Key(KeyTextRole::Label) => "key.label",
            TextRole::Sequence(SequenceTextRole::Message) => "sequence.message",
            TextRole::Sequence(SequenceTextRole::Group) => "sequence.group",
            TextRole::Sequence(SequenceTextRole::Note) => "sequence.note",
            TextRole::Sequence(SequenceTextRole::Gap) => "sequence.gap",
            TextRole::Timeline(TimelineTextRole::Lane) => "timeline.lane",
            TextRole::Timeline(TimelineTextRole::Item) => "timeline.item",
            TextRole::Timeline(TimelineTextRole::Line) => "timeline.line",
            TextRole::Timeline(TimelineTextRole::Band) => "timeline.band",
            TextRole::Chart(ChartTextRole::Subtitle) => "chart.subtitle",
            TextRole::Chart(ChartTextRole::Source) => "chart.source",
            TextRole::Chart(ChartTextRole::Axis) => "chart.axis",
            TextRole::Chart(ChartTextRole::Unit) => "chart.unit",
            TextRole::Chart(ChartTextRole::Series) => "chart.series",
            TextRole::Chart(ChartTextRole::Category) => "chart.category",
            TextRole::Chart(ChartTextRole::Line) => "chart.line",
            TextRole::Chart(ChartTextRole::Band) => "chart.band",
            TextRole::Chart(ChartTextRole::Span) => "chart.span",
            TextRole::Chart(ChartTextRole::Range) => "chart.range",
            TextRole::Chart(ChartTextRole::Mark) => "chart.mark",
            TextRole::Chart(ChartTextRole::MarkNote) => "chart.mark_note",
        }
    }
}

impl Serialize for TextRole {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}
