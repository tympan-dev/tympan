//! The drawing plan, `tympan.plan/v1-draft` ([plan RFC]): how to draw a checked figure in
//! another app, one step for each thing.
//!
//! Field order here is key order in the JSON, and every key is always there: `null` or empty
//! where there is nothing. The format is a draft; `schema/plan-v1-draft.json` describes it.
//!
//! [plan RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-24-drawing-plan.md

use std::collections::{BTreeMap, BTreeSet};

use serde::{Serialize, Serializer};

use crate::diag::{Bounds, KitInfo, Units};

/// The schema name of a plan.
pub const SCHEMA: &str = "tympan.plan/v1-draft";

/// An exact number of 2048ths of a unit: the middle between two sub-units.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Halves(pub i32);

impl Serialize for Halves {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if self.0.checked_rem(2) == Some(0) {
            return Units(self.0.saturating_div(2)).serialize(serializer);
        }
        // Every i32 over 2048 is exact in a double.
        serializer.serialize_f64(f64::from(self.0) / 2048.0)
    }
}

/// A share of a length, in ten-thousandths: for reading, not exact.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Share(pub i32);

impl Serialize for Share {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.0 {
            0 => serializer.serialize_i32(0),
            10_000 => serializer.serialize_i32(1),
            // The nearest double prints as the four decimals it stands for.
            part => serializer.serialize_f64(f64::from(part) / 10_000.0),
        }
    }
}

/// A point on the canvas, `[x, y]`.
pub type At = [Units; 2];

/// A plan: everything there is to draw of one figure in one theme.
#[tauten::persisted]
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Plan {
    /// [`SCHEMA`].
    pub schema: &'static str,
    /// The version that wrote it.
    pub tympan: String,
    /// The figure's file.
    pub figure: String,
    /// The kit and the theme.
    pub kit: KitInfo,
    /// The figure's title.
    pub title: Option<String>,
    /// What the figure shows, in words.
    pub alt: Option<String>,
    /// The size of the whole and what is behind it.
    pub canvas: Paper,
    /// The words a reader has to know before it draws anything.
    pub must_know: MustKnow,
    /// How each role of text is set, by the name `Text::kind` gives.
    #[serde(rename = "type")]
    pub types: BTreeMap<String, Type>,
    /// What the checker held the figure to, and what it was told to accept.
    pub checked: Checked,
    /// What to draw, back to front.
    pub steps: Vec<Step>,
}

/// The canvas.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Paper {
    /// Its width.
    pub width: Units,
    /// Its height.
    pub height: Units,
    /// Its colour.
    pub paper: String,
}

/// Every word of a plan that a reader may not skip. One it does not know means: stop.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize)]
pub struct MustKnow {
    /// The kinds of step.
    pub draw: BTreeSet<&'static str>,
    /// The shapes of boxes.
    pub shape: BTreeSet<&'static str>,
    /// The kinds of arrowhead.
    pub head: BTreeSet<&'static str>,
}

/// How a role of text is set.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Type {
    /// The font's family; `null` for a font that does not say.
    pub family: Option<String>,
    /// The digest of the font file.
    pub font_sha256: String,
    /// The em size.
    pub size: Units,
    /// The weight.
    pub weight: u16,
    /// The optical size; `null` follows `size`.
    pub optical_size: Option<Units>,
    /// Between baselines.
    pub line_height: Units,
    /// Added after every letter.
    pub tracking: Units,
    /// Whether the text was set in capitals, as `text` already is.
    pub uppercase: bool,
    /// OpenType features that are set.
    pub features: BTreeMap<String, u32>,
}

/// The distances the claims speak of, and what they do not hold for.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Checked {
    /// Between two boxes.
    pub clearance: Units,
    /// Between a line and what it does not join.
    pub line_gap: Units,
    /// The author's exceptions.
    pub allowed: Vec<Allowed>,
    /// Lines that cross.
    pub crossings: Vec<Crossing>,
}

/// One `[[allow]]`.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Allowed {
    /// The rule it excuses.
    pub rule: String,
    /// The one or two things it is about.
    pub ids: Vec<String>,
    /// The author's reason.
    pub reason: String,
}

/// Two lines that cross.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Crossing {
    /// The lines.
    pub ids: [String; 2],
    /// Where.
    pub at: Vec<At>,
}

/// One thing to draw. `draw` names the kind.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
#[serde(tag = "draw", rename_all = "lowercase")]
pub enum Step {
    /// Text on the canvas.
    Text(Words),
    /// A box that holds others.
    Container(Frame),
    /// Any other box.
    Box(Frame),
    /// A box that is a table.
    Table(Box<Table>),
    /// A symbol on a box.
    Symbol(Picture),
    /// A chart embedded in a diagram, placed as a picture.
    Chart(ChartStep),
    /// An edge.
    Line(Box<Line>),
}

impl Step {
    /// The word `draw` has.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        match self {
            Step::Text(_) => "text",
            Step::Container(_) => "container",
            Step::Box(_) => "box",
            Step::Table(_) => "table",
            Step::Symbol(_) => "symbol",
            Step::Chart(_) => "chart",
            Step::Line(_) => "line",
        }
    }

    /// Says in which frame the step is first drawn.
    pub fn set_reveal(&mut self, frame: u8) {
        match self {
            Step::Text(words) => words.reveal = Some(frame),
            Step::Container(of) | Step::Box(of) => of.reveal = Some(frame),
            Step::Table(table) => table.reveal = Some(frame),
            Step::Symbol(picture) => picture.reveal = Some(frame),
            Step::Chart(chart) => chart.reveal = Some(frame),
            Step::Line(line) => line.reveal = Some(frame),
        }
    }

    /// Its texts; of a table, that of its head.
    #[must_use]
    pub fn texts(&self) -> &[Text] {
        match self {
            Step::Text(words) => &words.text,
            Step::Container(frame) | Step::Box(frame) => &frame.text,
            Step::Table(table) => &table.text,
            Step::Symbol(_) | Step::Chart(_) => &[],
            Step::Line(line) => &line.text,
        }
    }
}

/// The title, or words without a box.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Words {
    /// Its place in the order, from 1.
    pub step: usize,
    /// The first frame it is in, in a figure that states a `reveal`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reveal: Option<u8>,
    /// Its id.
    pub id: String,
    /// The one text of the title; a label and a note.
    pub text: Vec<Text>,
}

/// A box or container.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Frame {
    /// Its place in the order, from 1.
    pub step: usize,
    /// The first frame it is in, in a figure that states a `reveal`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reveal: Option<u8>,
    /// Its id.
    pub id: String,
    /// The container it is in.
    pub parent: Option<String>,
    /// The name of its outline.
    pub shape: &'static str,
    /// Where it is.
    #[serde(flatten)]
    pub place: Place,
    /// The radius of a rectangle's corners.
    pub radius: Option<Units>,
    /// The kit's name of its colour.
    pub color: Option<String>,
    /// The colour inside.
    pub fill: Option<String>,
    /// The border, painted inside `rect`.
    pub border: Option<Border>,
    /// Where a container's text sits; `null` for any other box.
    pub heading: Option<&'static str>,
    /// The outline drawn, where it is no rectangle.
    pub svg: Option<String>,
    /// Its label and its note.
    pub text: Vec<Text>,
}

/// A box that is a table: a rounded rectangle, a head across its top, and rows of words under
/// that. Nothing is painted between the rows, and the border runs round the head too.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Table {
    /// Its place in the order, from 1.
    pub step: usize,
    /// The first frame it is in, in a figure that states a `reveal`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reveal: Option<u8>,
    /// Its id.
    pub id: String,
    /// The container it is in.
    pub parent: Option<String>,
    /// Where it is.
    #[serde(flatten)]
    pub place: Place,
    /// The radius of its corners.
    pub radius: Units,
    /// The kit's name of its colour.
    pub color: Option<String>,
    /// The colour behind the rows.
    pub fill: String,
    /// The border, painted inside `rect` and over the head.
    pub border: Option<Border>,
    /// The head.
    pub head: TableHead,
    /// The words of the head.
    pub text: Vec<Text>,
    /// The rows, from the top.
    pub rows: Vec<TableRow>,
}

/// The coloured strip across the top of a table.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct TableHead {
    /// Where it is.
    pub rect: Bounds,
    /// The radius of its two upper corners; the lower ones are square.
    pub radius: Units,
    /// Its colour.
    pub fill: String,
}

/// One row of a table.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct TableRow {
    /// Its id.
    pub id: String,
    /// Its name, which the end of a line gives; `null` for words that say what is left out.
    pub row: Option<String>,
    /// Its strip of the table, as wide as the table is.
    pub rect: Bounds,
    /// `PK`, `FK` and `UQ`, those it has.
    pub keys: Vec<&'static str>,
    /// Its name, its type and its keys as they are written; or the words.
    pub text: Vec<Text>,
}

/// Where a box or symbol is, in the four ways apps ask for it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
pub struct Place {
    /// Corner and size on the canvas.
    pub rect: Bounds,
    /// The middle on the canvas.
    pub center: [Halves; 2],
    /// Both again, from the corner of the parent.
    pub in_parent: Option<Within>,
}

/// A place from the corner of another.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
pub struct Within {
    /// The corner's x.
    pub x: Units,
    /// The corner's y.
    pub y: Units,
    /// The middle.
    pub center: [Halves; 2],
}

/// A border.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Border {
    /// Its colour.
    pub color: String,
    /// Its width.
    pub width: Units,
    /// Dash and gap, before they are fitted to the sides; absent where it is solid.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dash: Option<[Units; 2]>,
    /// The height on the canvas down to which a dashed one is solid: the foot of a table's head.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub solid_to: Option<Units>,
}

/// A symbol.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Picture {
    /// Its place in the order, from 1.
    pub step: usize,
    /// The first frame it is in, in a figure that states a `reveal`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reveal: Option<u8>,
    /// The id of its box and `.symbol`.
    pub id: String,
    /// Its box.
    pub parent: String,
    /// The kit's name for it.
    pub name: String,
    /// Where it is.
    #[serde(flatten)]
    pub place: Place,
    /// The artwork.
    pub svg: String,
}

/// A chart embedded in a diagram, placed as a picture.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct ChartStep {
    /// Its place in the order, from 1.
    pub step: usize,
    /// The first frame it is in, in a figure that states a `reveal`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reveal: Option<u8>,
    /// Its id.
    pub id: String,
    /// The container it is in.
    pub parent: Option<String>,
    /// The chart's kind (`line`, `bar`, `area`, `scatter`, `heatmap`, `waffle`).
    pub kind: &'static str,
    /// Where it is.
    #[serde(flatten)]
    pub place: Place,
    /// The command that renders this chart picture.
    pub command: String,
    /// The chart drawn as an SVG picture at `rect`.
    pub svg: String,
}

/// An edge.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Line {
    /// Its place in the order, from 1.
    pub step: usize,
    /// The first frame it is in, in a figure that states a `reveal`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reveal: Option<u8>,
    /// Its id.
    pub id: String,
    /// Whether another edge with the same ends could change the id.
    pub positional: bool,
    /// Where it leaves; `None` for a key line sample.
    pub from: Option<End>,
    /// Where it arrives; `None` for a key line sample.
    pub to: Option<End>,
    /// Its corners, from border to border.
    pub points: Vec<At>,
    /// The way each leg runs: `n`, `e`, `s` or `w`.
    pub legs: String,
    /// The radius of a bend, at most half of either leg beside it.
    pub corner: Units,
    /// The kit's name of its colour.
    pub color: Option<String>,
    /// How it is painted.
    pub stroke: Pen,
    /// Where it may run as one with others.
    pub shared: Vec<Shared>,
    /// Its label and those of its ends.
    pub text: Vec<Text>,
}

/// One end of an edge.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct End {
    /// The box.
    pub id: String,
    /// The row of a table it is at, by its name.
    pub row: Option<String>,
    /// The side.
    pub side: &'static str,
    /// The share of the side before it, from its left or top end.
    pub at: Share,
    /// The simplest fraction of the side within a sub-unit of `point`.
    pub fraction: [u32; 2],
    /// Where it meets the border.
    pub point: At,
    /// What it ends in.
    pub head: Option<Head>,
}

/// An arrowhead.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Head {
    /// Its name.
    pub kind: &'static str,
    /// Its colour.
    pub color: String,
    /// The box it lies in.
    #[serde(rename = "box")]
    pub bounds: Bounds,
    /// Its filled outline as path data on the canvas, by the nonzero rule.
    pub path: String,
    /// Where the line stops, so as not to show through.
    pub line_to: At,
}

/// How a line is painted.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Pen {
    /// Its colour.
    pub color: String,
    /// Its width.
    pub width: Units,
    /// The dash and the gap of a line that is not solid.
    pub dash: Option<[Units; 2]>,
}

/// Where a line may run as one with others that share its box at that end.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Shared {
    /// `from` or `to`.
    pub end: &'static str,
    /// The others.
    pub with: Vec<String>,
    /// How far from that end it is painted in `color`; `null` where it keeps its own.
    pub until: Option<At>,
    /// The colour of that stretch.
    pub color: Option<String>,
}

/// A text of one or more lines.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Text {
    /// Its id.
    pub id: String,
    /// `title`, `heading`, `label`, `note`, `from_label` or `to_label`; in a row of a table
    /// `name`, `type`, `keys` or `rest`.
    pub role: &'static str,
    /// Its entry in [`Plan::types`].
    #[serde(rename = "type")]
    pub kind: String,
    /// What is painted; with a formula, the source.
    pub text: String,
    /// The source, where that is something else.
    pub written: Option<String>,
    /// Its colour.
    pub color: String,
    /// `start`, `center` or `end`.
    pub align: &'static str,
    /// The space kept clear for it, rounded inward.
    pub room: Bounds,
    /// Where its letters lie, rounded outward.
    pub ink: Bounds,
    /// Each line that is not blank.
    pub lines: Vec<TextLine>,
    /// The whole text drawn, where it has a formula.
    pub svg: Option<String>,
    /// Where it is on its line.
    pub on: Option<OnLine>,
}

/// One line of text.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct TextLine {
    /// What it says.
    pub text: String,
    /// Where it starts.
    pub x: Units,
    /// The baseline.
    pub baseline: Units,
}

/// Where the middle of a text's room is from the line it is on.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
pub struct OnLine {
    /// The leg, from 1.
    pub leg: usize,
    /// The share of the line's length up to `point`.
    pub share: Share,
    /// The point of that leg nearest the middle.
    pub point: [Halves; 2],
    /// From there to the middle.
    pub offset: [Halves; 2],
}
