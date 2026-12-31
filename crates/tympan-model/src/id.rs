//! Identifiers: names from the source, references to drawn things, and the table that leads
//! from a kernel item index back to the figure.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::figure::EdgeDecl;
use crate::refined::NonEmptyId;

/// A name matching `[a-z][a-z0-9_-]*` ([source and kit RFC, "Rules of the format"]): a box id,
/// an edge id, a trunk, or a kit role.
///
/// [source and kit RFC, "Rules of the format"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#rules-of-the-format
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Name(String);

impl Name {
    /// The name, or `None` when the text does not match the pattern.
    #[must_use]
    pub fn new(text: &str) -> Option<Name> {
        let mut bytes = text.bytes();
        let first = bytes.next()?;
        let rest = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-';
        (first.is_ascii_lowercase() && bytes.all(rest)).then(|| Name(text.to_owned()))
    }

    /// The text of the name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// This name as a [`NonEmptyId`] refinement when within the bounded length.
    #[must_use]
    pub fn as_refined_id(&self) -> Option<NonEmptyId> {
        NonEmptyId::try_new(self.0.clone())
    }
}

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// What an edge is called, in reports, plans and `[[allow]]`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct EdgeId {
    /// The id.
    pub text: String,
    /// Whether another edge with the same ends, written above this one, would rename it.
    pub positional: bool,
}

/// The ids of a figure's edges, in their order ([edge ids RFC]). This is the only place an edge's
/// id is made: its own `id`; `loan.member_id.line` for the line a row states; and otherwise its
/// ends as written, `desk>shelf`, with `~2`, `~3` for those that follow another with the same
/// ends in the same direction. No two are the same, and none that is made can be a stated one,
/// which holds no `>`.
///
/// [edge ids RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-25-edge-ids.md
#[must_use]
pub fn edge_ids<'a>(edges: impl IntoIterator<Item = &'a EdgeDecl>) -> Vec<EdgeId> {
    let end = |name: &Name, row: Option<&str>| match row {
        Some(row) => format!("{name}.{row}"),
        None => name.to_string(),
    };
    // How many edges have had each pair of ends, and the made ids in use: the words of a row may
    // hold `>` or `~`.
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    let mut taken = BTreeSet::new();
    edges
        .into_iter()
        .map(|edge| {
            let from = edge.from_end.row.as_ref().map(|r| r.value.as_str());
            if edge.by_row
                && let Some(row) = from
            {
                let line = || format!("{}.{}.line", edge.from.value, row_id(row));
                return EdgeId {
                    text: edge
                        .id
                        .as_ref()
                        .map_or_else(line, |id| id.value.to_string()),
                    positional: false,
                };
            }
            let to = edge.to_end.row.as_ref().map(|r| r.value.as_str());
            let ends = format!(
                "{}>{}",
                end(&edge.from.value, from),
                end(&edge.to.value, to)
            );
            let count = seen.entry(ends.clone()).or_default();
            *count = count.saturating_add(1);
            if let Some(id) = &edge.id {
                return EdgeId {
                    text: id.value.to_string(),
                    positional: false,
                };
            }
            let mut n = *count;
            let numbered = |n: usize| match n {
                1 => ends.clone(),
                n => format!("{ends}~{n}"),
            };
            while !taken.insert(numbered(n)) {
                n = n.saturating_add(1);
            }
            EdgeId {
                text: numbered(n),
                positional: n > 1,
            }
        })
        .collect()
}

/// What a kernel item, or a subject of a diagnostic or exception, stands for
/// ([diagnostics RFC, "The report"]; [source and kit RFC, "Declared exceptions"]).
///
/// Edges are numbered from 0 in source order. `Display` gives the form used in reports and in
/// `[[allow]]`: `badge`, `badge.label`, `badge.note`, `figure.title`, and of a table `loan.due`,
/// `loan.due.type`, `loan.due.keys`. An edge's `Display` form, `edge[3]`, is its place and not its
/// id: a report names it by [`edge_ids`].
///
/// [diagnostics RFC, "The report"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#the-report-tympanreportv1
/// [source and kit RFC, "Declared exceptions"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#declared-exceptions
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ItemRef {
    /// A text of the figure itself, owned by no box, or the card of its key.
    Figure(FigurePart),
    /// A box or container.
    Box(Name),
    /// A box's label; for a container, its heading.
    BoxLabel(Name),
    /// A box's note, the quieter second line.
    BoxNote(Name),
    /// A word of a box's table: the box, the name of the row (or the words of a line that says
    /// what is left out) and which word it is.
    Row(Name, String, RowPart),
    /// An edge's route: every segment and every bend of it.
    Edge(usize),
    /// An edge's label.
    EdgeLabel(usize),
    /// The label next to one end of an edge: true for the one at `to`.
    EndLabel(usize, bool),
    /// An arrowhead or other mark an edge paints.
    EdgeMark(usize),
    /// A label of a chart; the chart's box is [`ItemRef::Box`].
    Chart(Name, ChartPart),
    /// The words of a step of a sequence, by its place in the steps.
    Step(usize),
    /// The area of a sequence: its lifelines and everything on them. It is not drawn.
    Sequence,
    /// An entry of `[[key]]`: its swatch or its label.
    Key(usize, KeyPart),
}

/// Which part of the figure itself.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum FigurePart {
    /// Its title.
    Title,
    /// The line under its title.
    Subtitle,
    /// The card that frames its key, where the key has no place in `areas`.
    KeyCard,
    /// The title of that card.
    KeyTitle,
}

impl FigurePart {
    /// How a report names it. The card goes by the ids of a key that has a place in `areas`.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            FigurePart::Title => "figure.title",
            FigurePart::Subtitle => "figure.subtitle",
            FigurePart::KeyCard => "key",
            FigurePart::KeyTitle => "key.label",
        }
    }
}

/// Which part of a `[[key]]` entry.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum KeyPart {
    /// The box swatch or line sample.
    Swatch,
    /// Its label.
    Label,
}

/// Which word of a row of a table.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum RowPart {
    /// Its name, or the whole of a line that says what is left out.
    Name,
    /// Its type.
    Kind,
    /// What the key column says of it.
    Keys,
}

/// How a report names a row after its box: the row's name; in quotation marks where it is the
/// words of a line without one, or would read as the box's own label or note.
pub(crate) fn row_id(row: &str) -> String {
    if row.starts_with("...") || matches!(row, "label" | "note") {
        format!("\"{row}\"")
    } else {
        row.to_owned()
    }
}

/// Which label of a chart.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ChartPart {
    /// The line under the title.
    Subtitle,
    /// The line under the chart that says where the data is from.
    Source,
    /// The title of the y axis.
    YTitle,
    /// The title of the x axis.
    XTitle,
    /// A tick label of the x axis, counted from 0.
    XTick(usize),
    /// The year or day under a tick label of the x axis.
    XPeriod(usize),
    /// A tick label of the y axis.
    YTick(usize),
    /// A tick label of the x axis under one panel: the panel and the tick.
    PanelXTick(usize, usize),
    /// The year or day under such a label.
    PanelXPeriod(usize, usize),
    /// A tick label of the y axis beside one panel: the panel and the tick.
    PanelYTick(usize, usize),
    /// The name at the end of a series.
    SeriesName(usize),
    /// The last value beside that name.
    SeriesValue(usize),
    /// The name of a reference line.
    Line(usize),
    /// The name of a band.
    Band(usize),
    /// The name of a marked point.
    Mark(usize),
    /// The note under that name.
    MarkNote(usize),
    /// The value written at a bar: the series and the row.
    Value(usize, usize),
    /// The total written at the end of a stack: the row.
    Total(usize),
    /// A span or a point of a timeline, by its place among them.
    Item(usize),
    /// The words of one.
    ItemLabel(usize),
    /// The name of a lane of a timeline.
    Lane(usize),
    /// A cell box of a heat map, calendar or waffle chart.
    Cell(usize),
    /// The value written inside a heat map cell.
    CellValue(usize),
    /// A colour swatch in a heat map or waffle key.
    KeySwatch(usize),
    /// A label in a heat map or waffle key.
    KeyLabel(usize),
    /// Something drawn and not written, which an `[[allow]]` may name.
    Drawn(Drawn),
}

/// The lines a chart draws, as the kernel groups their strokes.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Drawn {
    /// The gridlines and the axes.
    Grid,
    /// A series' line and dots.
    Series(usize),
    /// A reference line.
    Line(usize),
    /// A marked point and its leader.
    Mark(usize),
    /// The edges of a band.
    Band(usize),
}

impl fmt::Display for ItemRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ItemRef::Figure(part) => f.write_str(part.id()),
            ItemRef::Step(n) => write!(f, "step[{n}]"),
            ItemRef::Sequence => f.write_str("sequence"),
            ItemRef::Key(n, KeyPart::Swatch) => write!(f, "key[{n}]"),
            ItemRef::Key(n, KeyPart::Label) => write!(f, "key[{n}].label"),
            ItemRef::Box(name) => write!(f, "{name}"),
            ItemRef::BoxLabel(name) => write!(f, "{name}.label"),
            ItemRef::BoxNote(name) => write!(f, "{name}.note"),
            ItemRef::Row(name, row, part) => {
                let row = row_id(row);
                match part {
                    RowPart::Name => write!(f, "{name}.{row}"),
                    RowPart::Kind => write!(f, "{name}.{row}.type"),
                    RowPart::Keys => write!(f, "{name}.{row}.keys"),
                }
            }
            ItemRef::Edge(n) => write!(f, "edge[{n}]"),
            ItemRef::EdgeLabel(n) => write!(f, "edge[{n}].label"),
            ItemRef::EndLabel(n, false) => write!(f, "edge[{n}].from_label"),
            ItemRef::EndLabel(n, true) => write!(f, "edge[{n}].to_label"),
            ItemRef::EdgeMark(n) => write!(f, "edge[{n}].mark"),
            ItemRef::Chart(name, part) => match part {
                ChartPart::Item(n) => write!(f, "{name}.item[{n}]"),
                ChartPart::ItemLabel(n) => write!(f, "{name}.item[{n}].label"),
                ChartPart::Lane(n) => write!(f, "{name}.lane[{n}]"),
                ChartPart::Cell(n) => write!(f, "{name}.cell[{n}]"),
                ChartPart::CellValue(n) => write!(f, "{name}.cell[{n}].value"),
                ChartPart::KeySwatch(n) => write!(f, "{name}.key[{n}].swatch"),
                ChartPart::KeyLabel(n) => write!(f, "{name}.key[{n}].label"),
                ChartPart::Subtitle => write!(f, "{name}.subtitle"),
                ChartPart::Source => write!(f, "{name}.source"),
                ChartPart::YTitle => write!(f, "{name}.y.title"),
                ChartPart::XTitle => write!(f, "{name}.x.title"),
                ChartPart::XTick(n) => write!(f, "{name}.x[{n}]"),
                ChartPart::XPeriod(n) => write!(f, "{name}.x[{n}].period"),
                ChartPart::YTick(n) => write!(f, "{name}.y[{n}]"),
                ChartPart::PanelXTick(p, n) => write!(f, "{name}.panel[{p}].x[{n}]"),
                ChartPart::PanelXPeriod(p, n) => write!(f, "{name}.panel[{p}].x[{n}].period"),
                ChartPart::PanelYTick(p, n) => write!(f, "{name}.panel[{p}].y[{n}]"),
                ChartPart::SeriesName(n) => write!(f, "{name}.series[{n}].label"),
                ChartPart::SeriesValue(n) => write!(f, "{name}.series[{n}].value"),
                ChartPart::Line(n) => write!(f, "{name}.line[{n}].label"),
                ChartPart::Band(n) => write!(f, "{name}.band[{n}].label"),
                ChartPart::Mark(n) => write!(f, "{name}.mark[{n}].label"),
                ChartPart::MarkNote(n) => write!(f, "{name}.mark[{n}].note"),
                ChartPart::Value(s, r) => write!(f, "{name}.series[{s}].value[{r}]"),
                ChartPart::Total(r) => write!(f, "{name}.x[{r}].total"),
                ChartPart::Drawn(Drawn::Grid) => write!(f, "{name}.y"),
                ChartPart::Drawn(Drawn::Series(n)) => write!(f, "{name}.series[{n}]"),
                ChartPart::Drawn(Drawn::Line(n)) => write!(f, "{name}.line[{n}]"),
                ChartPart::Drawn(Drawn::Mark(n)) => write!(f, "{name}.mark[{n}]"),
                ChartPart::Drawn(Drawn::Band(n)) => write!(f, "{name}.band[{n}]"),
            },
        }
    }
}

/// For each kernel item, by its index in `Scene::items`, what it stands for
/// ([architecture RFC, "Pipeline"]). Several items may stand for one thing: a route has one
/// segment item per leg and one mark item per bend.
///
/// [architecture RFC, "Pipeline"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-architecture.md#pipeline
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct ItemTable {
    refs: Vec<ItemRef>,
}

impl ItemTable {
    /// Records the next item and returns its index.
    pub fn push(&mut self, item: ItemRef) -> usize {
        self.refs.push(item);
        self.refs.len().saturating_sub(1)
    }

    /// What item `index` stands for.
    #[must_use]
    pub fn get(&self, index: usize) -> Option<&ItemRef> {
        self.refs.get(index)
    }

    /// The number of items.
    #[must_use]
    pub fn len(&self) -> usize {
        self.refs.len()
    }

    /// Whether there is no item.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.refs.is_empty()
    }

    /// The references in item order.
    pub fn iter(&self) -> impl Iterator<Item = &ItemRef> {
        self.refs.iter()
    }
}
