//! Diagnostics and the report, `tympan.report/v1` ([diagnostics RFC]).
//!
//! These are the only serialisable types of the model. Field order here is key order in the
//! JSON; an absent value is written as `null`, except `geometry`, which is left out unless it
//! was asked for.
//!
//! [diagnostics RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md

use std::collections::BTreeMap;
use std::fmt;

use serde::ser::{SerializeMap, SerializeStruct};
use serde::{Serialize, Serializer};
use tympan_kernel::{Rect, Rule, SUBUNITS_PER_UNIT};

use crate::plan::Plan;
use crate::span::{LineIndex, Span};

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

impl Serialize for Units {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // The divisor is a positive constant, so neither operation can fail or saturate.
        if self.0.checked_rem(SUBUNITS_PER_UNIT) == Some(0) {
            serializer.serialize_i32(self.0.saturating_div(SUBUNITS_PER_UNIT))
        } else {
            // Every i32 over 1024 is exact in a double.
            serializer.serialize_f64(f64::from(self.0) / f64::from(SUBUNITS_PER_UNIT))
        }
    }
}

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

impl Class {
    const ALL: [Class; 9] = [
        Class::Allow,
        Class::Geometry,
        Class::Internal,
        Class::Kit,
        Class::Markdown,
        Class::Source,
        Class::Text,
        Class::Taste,
        Class::Export,
    ];

    /// The letter.
    #[must_use]
    pub fn letter(self) -> char {
        match self {
            Class::Allow => 'A',
            Class::Geometry => 'G',
            Class::Internal => 'I',
            Class::Kit => 'K',
            Class::Markdown => 'M',
            Class::Source => 'S',
            Class::Text => 'T',
            Class::Taste => 'W',
            Class::Export => 'X',
        }
    }

    /// Whether findings of this class block the figure: all but taste (decision D4).
    #[must_use]
    pub fn severity(self) -> Severity {
        match self {
            Class::Taste => Severity::Warning,
            Class::Allow
            | Class::Geometry
            | Class::Internal
            | Class::Kit
            | Class::Markdown
            | Class::Source
            | Class::Text
            | Class::Export => Severity::Error,
        }
    }

    /// The exit status of a run with an error of this class: 2 when the input could not be
    /// used, 1 when a figure has findings.
    #[must_use]
    pub fn exit_status(self) -> u8 {
        match self {
            Class::Source | Class::Kit | Class::Markdown | Class::Text | Class::Internal => 2,
            Class::Allow | Class::Geometry | Class::Export => 1,
            Class::Taste => 0,
        }
    }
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

macro_rules! codes {
    ($($name:ident = $class:ident $number:literal $what:literal;)*) => {
        impl Code {
            $(
                #[doc = $what]
                pub const $name: Code = Code { class: Class::$class, number: $number };
            )*

            /// Every code named above.
            pub const RESERVED: &'static [Code] = &[$(Code::$name),*];
        }
    };
}

codes! {
    S001 = Source 1 "Invalid UTF-8.";
    S002 = Source 2 "TOML syntax.";
    S003 = Source 3 "Unknown key.";
    S004 = Source 4 "Wrong type.";
    S005 = Source 5 "Bad id.";
    S006 = Source 6 "Duplicate id.";
    S007 = Source 7 "Areas rows differ in length.";
    S008 = Source 8 "An area is not a rectangle.";
    S009 = Source 9 "A box named in areas is not declared.";
    S010 = Source 10 "A declared box is never placed.";
    S011 = Source 11 "A box is placed twice.";
    S012 = Source 12 "Unknown edge endpoint.";
    S013 = Source 13 "Value out of range or with more than three decimal places.";
    S014 = Source 14 "Bad port or lane.";
    S015 = Source 15 "An allow without a reason or with an unknown code.";
    S016 = Source 16 "Input too large.";
    S017 = Source 17 "Waypoints that make a route that is not orthogonal.";
    S018 = Source 18 "A file that cannot be read or written.";
    S019 = Source 19 "A command line that cannot be used.";
    S020 = Source 20 "A data file that cannot be read.";
    S021 = Source 21 "A value of the data that cannot be used.";
    S022 = Source 22 "A column that the data does not have.";
    S023 = Source 23 "An earlier version that cannot be compared with.";
    S024 = Source 24 "A colour name the kit already has.";
    S025 = Source 25 "A line of a sequence's steps that cannot be read.";
    S026 = Source 26 "Groups or bars of a sequence that do not balance.";
    S027 = Source 27 "A line of a table that cannot be read.";
    S028 = Source 28 "Unknown row.";
    S029 = Source 29 "An exception that names an edge by its place in the file.";
    S030 = Source 30 "A `reveal` that cannot hold, or a frame in which nothing new appears.";
    S031 = Source 31 "An item of a timeline whose dates deny that it comes after what it is said to.";
    S032 = Source 32 "An import path reaches outside the workspace root or uses a disallowed scheme.";
    S033 = Source 33 "Imports form a cycle or exceed the maximum depth or size budget.";
    S034 = Source 34 "An imported pack does not match its pinned SHA-256 digest.";
    S035 = Source 35 "A box declares holds without areas; run tympan arrange.";
    K001 = Kit 1 "Missing file.";
    K002 = Kit 2 "Font digest mismatch.";
    K003 = Kit 3 "Unknown role.";
    K004 = Kit 4 "Bad colour.";
    K005 = Kit 5 "Unsupported kit version.";
    K006 = Kit 6 "Unknown theme.";
    K007 = Kit 7 "Unsafe symbol.";
    K008 = Kit 8 "Math in a kit without a math font.";
    K009 = Kit 9 "A round corner reaches into a box's padding.";
    K010 = Kit 10 "A box style named text that states no shape.";
    K011 = Kit 11 "A parametric shape template's content slot reaches outside its interior or onto its boundary.";
    K012 = Kit 12 "A parametric shape template declares a port span that does not lie on its boundary.";
    T001 = Text 1 "Missing glyph.";
    T002 = Text 2 "Unknown math command.";
    T003 = Text 3 "Math outside what is supported.";
    T004 = Text 4 "Math that cannot be read.";
    T005 = Text 5 "A dollar sign that does not open or close math.";
    T006 = Text 6 "A control character in math.";
    T007 = Text 7 "A backtick with no closing partner on the same line.";
    T008 = Text 8 "Inline italic markup in a text role whose kit style names no italic font.";
    G001 = Geometry 1 "Outside the canvas.";
    G002 = Geometry 2 "Outside the enclosing box.";
    G003 = Geometry 3 "Boxes closer than the clearance.";
    G004 = Geometry 4 "A label does not fit its slot.";
    G005 = Geometry 5 "A label meets another label or a foreign box.";
    G006 = Geometry 6 "An edge goes through a box, or runs along the border of its container.";
    G007 = Geometry 7 "Two edges run along each other.";
    G008 = Geometry 8 "An edge meets a label.";
    G009 = Geometry 9 "A route is broken.";
    G010 = Geometry 10 "A fixed track is smaller than its content.";
    G011 = Geometry 11 "The declared type size is not met.";
    G012 = Geometry 12 "No route without a lane.";
    G013 = Geometry 13 "A label touches a line or a point of a chart.";
    G014 = Geometry 14 "A value outside the stated range of an axis.";
    G015 = Geometry 15 "Bars that do not start at zero.";
    G016 = Geometry 16 "A leader of a chart runs over a point or another leader.";
    G017 = Geometry 17 "A line ends where the outline of its box is not.";
    G018 = Geometry 18 "An arrow of a timeline that has no way to its item.";
    G019 = Geometry 19 "An anchored exterior caption sits farther than the allowed gap from its anchor box.";
    A001 = Allow 1 "An exception that matches nothing.";
    A002 = Allow 2 "A key entry that matches nothing drawn.";
    W001 = Taste 1 "Edges cross.";
    W002 = Taste 2 "Low contrast.";
    W003 = Taste 3 "Uneven gaps.";
    W004 = Taste 4 "A long detour.";
    W005 = Taste 5 "Type too small on a page.";
    W006 = Taste 6 "A bend that a move removes.";
    W007 = Taste 7 "Two reference levels of a chart too close to tell apart.";
    W008 = Taste 8 "Two series given colours that look alike.";
    W009 = Taste 9 "More data points than pixels to show them.";
    W010 = Taste 10 "A series of a chart hidden under another.";
    W011 = Taste 11 "A stated colour drawn other than written.";
    W012 = Taste 12 "Letters of a word set as math.";
    W013 = Taste 13 "Math in a figure that does not say it has math.";
    W014 = Taste 14 "Type too small at the size shown.";
    W015 = Taste 15 "A value of a bar chart left out.";
    W016 = Taste 16 "Numbers along x that look like Unix time.";
    W017 = Taste 17 "A straight line off the middle of a box.";
    W018 = Taste 18 "A line crowds words that are not its own.";
    W019 = Taste 19 "A total stacked on its own parts.";
    W020 = Taste 20 "A range inside another, or round one, without a name.";
    W021 = Taste 21 "An arrow of a timeline with too many corners to follow.";
    W022 = Taste 22 "An edge says again what another edge says.";
    W023 = Taste 23 "Two boxes carry the same words.";
    W024 = Taste 24 "A leaf box has no edge joining it or any container around it.";
    W025 = Taste 25 "A side of a box is crowded by its line ends.";
    W026 = Taste 26 "Faint line.";
    W027 = Taste 27 "A hand offset is redundant or replaceable by align_with.";
    W028 = Taste 28 "An edge has more bends than the least for the two sides it joins.";
    W029 = Taste 29 "An edge runs a long way round.";
    W030 = Taste 30 "An edge leaves or enters a side that faces away from its other box.";
    W031 = Taste 31 "An edge passes through a container that holds neither of its ends.";
    W032 = Taste 32 "A reciprocal pair of edges meets its boxes on different sides.";
    W033 = Taste 33 "Sibling boxes in one row or column are slightly misaligned.";
    W034 = Taste 34 "A leaf box is mostly empty, or a diamond is wider than 2.2 to 1.";
    W035 = Taste 35 "A fork parent is off the middle of its children.";
    W036 = Taste 36 "Labels of level lines in one row sit on different sides of their lines.";
    W037 = Taste 37 "A gap between tracks is nearly filled by labels or routes.";
    W038 = Taste 38 "A quarter of the diagram holds no boxes.";
    W039 = Taste 39 "Sibling boxes in one column differ in width by over 2 to 1.";
    W040 = Taste 40 "The diagram uses over 4 chromatic hues, or a hue not explained by the key.";
    W041 = Taste 41 "Edges run against the dominant flow of the diagram.";
    X001 = Export 1 "Output too large.";
    X002 = Export 2 "Snapping made a finding at this size.";
    X003 = Export 3 "An embedded image or its markup is missing or out of date.";
    X004 = Export 4 "A figure that has no drawing plan.";
    M001 = Markdown 1 "A Markdown marker that cannot be used.";
    M002 = Markdown 2 "A figure path that cannot be used.";
    M003 = Markdown 3 "Writing would overwrite what Tympan did not write.";
    I001 = Internal 1 "Tympan could not finish.";
}

impl Code {
    /// The code written `text`, or `None` when it is not a class letter and three digits, or
    /// the digits are `000`.
    #[must_use]
    pub fn parse(text: &str) -> Option<Code> {
        let mut chars = text.chars();
        let letter = chars.next()?;
        let class = Class::ALL.into_iter().find(|c| c.letter() == letter)?;
        let digits = chars.as_str();
        if digits.len() != 3 || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let number = digits.parse().ok()?;
        (number > 0).then_some(Code { class, number })
    }

    /// The code of a kernel finding.
    #[must_use]
    pub fn of_rule(rule: Rule) -> Code {
        match rule {
            Rule::OutsideCanvas => Code::G001,
            Rule::OutsideParent => Code::G002,
            Rule::BoxOverlap => Code::G003,
            Rule::LabelOverflow => Code::G004,
            Rule::LabelCollision => Code::G005,
            Rule::EdgeThroughBox => Code::G006,
            Rule::EdgeOverlap => Code::G007,
            Rule::EdgeOverLabel => Code::G008,
            Rule::RouteBroken => Code::G009,
            Rule::StrokeOutsideCanvas => Code::G001,
            Rule::StrokeOutsideParent => Code::G002,
            Rule::LabelOnStroke => Code::G013,
            Rule::StrokeThroughBox => Code::G006,
            Rule::StrokeBroken => Code::G009,
            Rule::UnusedAllow => Code::A001,
        }
    }

    /// How many subjects a warning of this code has, and what they are: what an `[[allow]]` of it
    /// names. `None` for a code that is not a warning's ([accepted warnings RFC]).
    ///
    /// [accepted warnings RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-25-accepted-warnings.md
    #[must_use]
    pub fn warning_items(self) -> Option<(usize, &'static str)> {
        if self.class != Class::Taste {
            return None;
        }
        Some(match self.number {
            1 => (2, "the two edges that cross"),
            2 => (1, "the text that is faint"),
            3 => (3, "the three boxes whose spaces differ"),
            4 => (1, "the edge that goes the long way"),
            5 => (1, "`figure`"),
            6 => (1, "the edge that bends"),
            7 => (
                2,
                "the `y` keys of the two levels, or the `x` keys of a timeline",
            ),
            8 => (2, "the two `color` keys"),
            9 => (1, "the chart"),
            10 => (1, "the column of the hidden series"),
            11 => (1, "the colour"),
            12 | 13 => (1, "the label"),
            14 => (
                1,
                "`figure.target.width_px`, or `figure` for the default page",
            ),
            15 => (1, "the chart"),
            16 => (1, "the x column"),
            17 => (1, "the edge"),
            18 => (2, "the words and the edge whose line crowds them"),
            19 => (1, "the column of the total"),
            20 => (1, "the low column of the range"),
            21 => (1, "the arrow"),
            22 => (1, "the duplicate edge"),
            23 => (1, "the box with repeated words"),
            24 => (1, "the box with no edges"),
            25 => (1, "the box side, such as `hub.s`"),
            26 => (1, "the box, edge or line that is faint"),
            27 => (1, "the box with a replaceable offset"),
            28 => (1, "the edge with excess bends"),
            29 => (1, "the edge that goes the long way round"),
            30 => (1, "the edge that turns away"),
            31 => (1, "the edge passing through a stranger container"),
            32 => (2, "the two reciprocal edges"),
            33 => (2, "the two sibling boxes"),
            34 => (1, "the box"),
            35 => (1, "the fork parent box"),
            36 => (2, "the two level edges whose labels sit on opposite sides"),
            37 => (1, "the crowded gap, such as `column_gap[0]`"),
            38 => (1, "`figure`"),
            39 => (2, "the narrowest and widest sibling boxes in the column"),
            40 => (1, "`figure`"),
            41 => (1, "`figure`"),
            _ => return None,
        })
    }

    /// Whether this code is a reading rule ([reading rules RFC]), whose `[[allow]]` requires
    /// `max` and whose findings mark a report as not `clean`.
    ///
    /// [reading rules RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-reading-rules.md
    #[must_use]
    pub fn is_reading_rule(self) -> bool {
        matches!(
            self,
            Code::W022
                | Code::W023
                | Code::W024
                | Code::W025
                | Code::W028
                | Code::W029
                | Code::W030
                | Code::W031
                | Code::W032
                | Code::W033
                | Code::W034
                | Code::W035
                | Code::W036
                | Code::W037
                | Code::W038
                | Code::W039
                | Code::W040
                | Code::W041
        )
    }

    /// The class.
    #[must_use]
    pub fn class(self) -> Class {
        self.class
    }
}

impl fmt::Display for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{:03}", self.class.letter(), self.number)
    }
}

impl Serialize for Code {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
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

impl Location {
    /// The location of a span: the line and column of its start.
    #[must_use]
    pub fn new(lines: &LineIndex, span: Span) -> Location {
        let start = lines.position(span.start());
        Location {
            line: start.line,
            column: start.column,
            span,
        }
    }

    /// The 1-based line.
    #[must_use]
    pub fn line(&self) -> usize {
        self.line
    }

    /// The 1-based column, in characters.
    #[must_use]
    pub fn column(&self) -> usize {
        self.column
    }

    /// The bytes.
    #[must_use]
    pub fn span(&self) -> Span {
        self.span
    }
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

impl Serialize for Subject {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut s = serializer.serialize_struct("Subject", 6)?;
        s.serialize_field("id", &self.id)?;
        s.serialize_field("path", &self.path)?;
        s.serialize_field("file", &self.file)?;
        s.serialize_field("line", &self.location.map(|l| l.line))?;
        s.serialize_field("column", &self.location.map(|l| l.column))?;
        s.serialize_field("span", &self.location.map(|l| l.span))?;
        s.end()
    }
}

/// Named exact numbers, serialised as one object in the order they were added
/// ([diagnostics RFC, "Observable behaviour"]).
///
/// [diagnostics RFC, "Observable behaviour"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#the-report-tympanreportv1
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Measurements(Vec<(&'static str, Units)>);

impl Measurements {
    /// Adds a number, or replaces the one of the same name.
    pub fn set(&mut self, name: &'static str, value: Units) {
        match self.0.iter_mut().find(|(n, _)| *n == name) {
            Some(entry) => entry.1 = value,
            None => self.0.push((name, value)),
        }
    }

    /// The number of this name.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<Units> {
        self.0.iter().find(|(n, _)| *n == name).map(|&(_, v)| v)
    }

    /// Every number with its name, in the order added.
    pub fn iter(&self) -> impl Iterator<Item = (&'static str, Units)> {
        self.0.iter().copied()
    }
}

impl Serialize for Measurements {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (name, value) in &self.0 {
            map.serialize_entry(name, value)?;
        }
        map.end()
    }
}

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

impl Fix {
    /// A fix whose edits the caller has applied and run: the targeted diagnostic was gone and
    /// no new error appeared. `errors` is how many errors the figure then still has (`ok` is
    /// that it has none and a scene), `canvas` its size then, if it had a scene.
    #[must_use]
    pub fn tried(
        title: impl Into<String>,
        edits: Vec<Edit>,
        errors: usize,
        canvas: Option<Size>,
    ) -> Fix {
        Fix {
            title: title.into(),
            edits,
            tried: true,
            result: FixResult {
                ok: errors == 0 && canvas.is_some(),
                errors,
                canvas,
            },
        }
    }

    /// Says that the edits are of `file`, not of the figure, in the edits and the title.
    pub fn edit_file(&mut self, file: &str) {
        for edit in &mut self.edits {
            edit.file = Some(file.to_owned());
        }
        self.title = format!("{} in {file}", self.title);
    }

    /// What the change is, in words.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// The edits.
    #[must_use]
    pub fn edits(&self) -> &[Edit] {
        &self.edits
    }

    /// Whether the figure passes with the fix applied.
    #[must_use]
    pub fn ok(&self) -> bool {
        self.result.ok
    }

    /// How many errors the figure has with the fix applied.
    #[must_use]
    pub fn errors(&self) -> usize {
        self.result.errors
    }

    /// The figure's size with the fix applied, if it then has a scene.
    #[must_use]
    pub fn canvas(&self) -> Option<Size> {
        self.result.canvas
    }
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

impl Diagnostic {
    /// A diagnostic with nothing but its code and sentence.
    #[must_use]
    pub fn new(code: Code, message: impl Into<String>) -> Diagnostic {
        Diagnostic {
            code,
            slug: String::new(),
            blocks: code.class().severity() == Severity::Error,
            message: message.into(),
            subjects: Vec::new(),
            measurements: Measurements::default(),
            cause: None,
            fixes: Vec::new(),
        }
    }

    /// The code.
    #[must_use]
    pub fn code(&self) -> Code {
        self.code
    }

    /// The severity of the code's class.
    #[must_use]
    pub fn severity(&self) -> Severity {
        self.code.class().severity()
    }

    /// The readable name; empty until the diagnostic is in a report.
    #[must_use]
    pub fn slug(&self) -> &str {
        &self.slug
    }

    fn order(&self) -> (bool, Severity, Option<(&str, Span)>, Code) {
        let place = self
            .subjects
            .first()
            .and_then(|s| Some((s.file.as_str(), s.location?.span)));
        (!self.blocks, self.severity(), place, self.code)
    }
}

impl Serialize for Diagnostic {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut s = serializer.serialize_struct("Diagnostic", 9)?;
        s.serialize_field("code", &self.code)?;
        s.serialize_field("slug", &self.slug)?;
        s.serialize_field("severity", &self.severity())?;
        s.serialize_field("blocks", &self.blocks)?;
        s.serialize_field("message", &self.message)?;
        s.serialize_field("subjects", &self.subjects)?;
        s.serialize_field("measurements", &self.measurements)?;
        s.serialize_field("cause", &self.cause)?;
        s.serialize_field("fixes", &self.fixes)?;
        s.end()
    }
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

impl Serialize for Excused {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let finding = &self.finding;
        let mut s = serializer.serialize_struct("Excused", 7)?;
        s.serialize_field("code", &finding.code)?;
        s.serialize_field("slug", &finding.slug)?;
        s.serialize_field("severity", &finding.severity())?;
        s.serialize_field("message", &finding.message)?;
        s.serialize_field("subjects", &finding.subjects)?;
        s.serialize_field("measurements", &finding.measurements)?;
        s.serialize_field("allow", &self.allow)?;
        s.end()
    }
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

impl From<Rect> for Bounds {
    fn from(r: Rect) -> Bounds {
        Bounds {
            x: Units(r.x0),
            y: Units(r.y0),
            width: Units(r.x1.saturating_sub(r.x0)),
            height: Units(r.y1.saturating_sub(r.y0)),
        }
    }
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

/// By severity, source position and code, each diagnostic followed by those it causes.
fn sort(diagnostics: &mut Vec<Diagnostic>) {
    let root = |i: usize| {
        diagnostics
            .get(i)
            .and_then(|d| d.cause)
            .filter(|&c| c != i && diagnostics.get(c).is_some_and(|c| c.cause.is_none()))
    };
    let key = |i: usize| {
        let at = root(i).unwrap_or(i);
        (
            diagnostics.get(at).map(Diagnostic::order),
            at,
            root(i).is_some(),
            diagnostics.get(i).map(Diagnostic::order),
        )
    };
    let mut order: Vec<usize> = (0..diagnostics.len()).collect();
    order.sort_by(|&a, &b| key(a).cmp(&key(b)));
    let causes: Vec<Option<usize>> = order
        .iter()
        .map(|&old| root(old).and_then(|c| order.iter().position(|&o| o == c)))
        .collect();
    let mut left: Vec<Option<Diagnostic>> = diagnostics.drain(..).map(Some).collect();
    for (old, cause) in order.into_iter().zip(causes) {
        if let Some(mut diagnostic) = left.get_mut(old).and_then(Option::take) {
            diagnostic.cause = cause;
            diagnostics.push(diagnostic);
        }
    }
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
    #[serde(skip_serializing_if = "Option::is_none")]
    applied: Option<Vec<AppliedFix>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    not_kept: Option<Vec<NotKeptFix>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    fixed_source: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    arranged: Option<ArrangedSummary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    plan: Option<Option<Box<Plan>>>,
}

/// One finalist grid evaluated during Stage 2 of `tympan arrange` ([arrange RFC]).
///
/// [arrange RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-arrange.md
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct ArrangedFinalist {
    /// 1-based candidate rank from Stage 1.
    pub rank: usize,
    /// Whether the finalist passed the checker with zero errors.
    pub sound: bool,
    /// Number of errors found by Stage 2 check.
    pub errors: usize,
    /// Number of warnings found by Stage 2 check.
    pub warnings: usize,
    /// Number of edge crossings reported in Stage 2.
    pub crossings: usize,
    /// Canvas area (`width * height` in scene units) when laid out.
    pub canvas_area: Option<u64>,
}

/// Summary of a `tympan arrange` run ([arrange RFC]).
///
/// [arrange RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-arrange.md
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct ArrangedSummary {
    /// Number of candidate grids scored in Stage 1.
    pub scored: usize,
    /// Number of distinct finalists evaluated through the full pipeline in Stage 2.
    pub checked: usize,
    /// Grid paths written (e.g. `figure.areas`, `box.group.areas`); empty if nothing was written.
    pub written: Vec<String>,
    /// Stage 2 finalists with their measured outcomes.
    pub finalists: Vec<ArrangedFinalist>,
}

/// A fix that `tympan fix` applied and kept ([fix command RFC]).
///
/// [fix command RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-fix-command.md
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct AppliedFix {
    /// The diagnostic's code.
    pub code: Code,
    /// What the change is, in words.
    pub title: String,
    /// The edits that were applied.
    pub edits: Vec<Edit>,
}

/// A fix that `tympan fix` tried and did not keep because the figure was not improved
/// ([fix command RFC]).
///
/// [fix command RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-fix-command.md
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct NotKeptFix {
    /// The diagnostic's code.
    pub code: Code,
    /// What the change would have done, in words.
    pub title: String,
    /// The edits that were tried.
    pub edits: Vec<Edit>,
    /// Errors in the figure after applying the fix.
    pub errors: usize,
    /// Warnings in the figure after applying the fix.
    pub warnings: usize,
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

impl Serialize for Ratio {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // The divisor is a positive constant, so neither operation can fail or saturate.
        if self.0.checked_rem(10) == Some(0) {
            serializer.serialize_u32(self.0.saturating_div(10))
        } else {
            serializer.serialize_f64(f64::from(self.0) / 10.0)
        }
    }
}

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

impl Report {
    /// Builds a report: names each diagnostic from the catalogue, sorts them by severity,
    /// source position and code, counts them, and decides `ok`.
    ///
    /// `ok` is true only when there is no error **and** a scene was computed with a kit. A run
    /// that computed a scene must have put every finding of `check` into `diagnostics`.
    pub fn new(
        run: RunInfo,
        mut diagnostics: Vec<Diagnostic>,
        slug: impl Fn(Code) -> String,
    ) -> Report {
        for diagnostic in &mut diagnostics {
            diagnostic.slug = slug(diagnostic.code);
            if diagnostic.severity() == Severity::Error {
                diagnostic.blocks = true;
            }
        }
        sort(&mut diagnostics);
        let error = diagnostics
            .iter()
            .filter(|d| d.severity() == Severity::Error)
            .count();
        let counts = Counts {
            error,
            warning: diagnostics.len().saturating_sub(error),
            excused: 0,
        };
        let mut report = Report {
            schema: SCHEMA,
            tympan: run.tympan,
            ok: false,
            sound: false,
            clean: false,
            figure: run.figure,
            kit: run.kit,
            canvas: run.canvas,
            counts,
            diagnostics,
            excused: Vec::new(),
            artifacts: Vec::new(),
            reading: None,
            judged: Vec::new(),
            geometry: None,
            charts: None,
            sequence: None,
            frames: None,
            colors: Vec::new(),
            contrast: Vec::new(),
            changes: Comparison::NotAsked,
            applied: None,
            not_kept: None,
            fixed_source: None,
            arranged: None,
            plan: None,
        };
        report.refresh();
        report
    }

    fn refresh(&mut self) {
        self.sound = self.counts.error == 0 && self.canvas.is_some() && self.kit.is_some();
        let has_blocking = self.diagnostics.iter().any(|d| d.blocks);
        self.ok = self.sound && !has_blocking;
        let has_reading = self.diagnostics.iter().any(|d| d.code.is_reading_rule())
            || self
                .excused
                .iter()
                .any(|e| e.finding.code.is_reading_rule());
        self.clean = self.sound && !has_reading;
    }

    /// Whether the figure passed: `sound`, with no unexcused finding of a promoted rule.
    #[must_use]
    pub fn ok(&self) -> bool {
        self.ok
    }

    /// Whether the figure has no error and a scene was computed with a kit.
    #[must_use]
    pub fn sound(&self) -> bool {
        self.sound
    }

    /// Whether the figure is `sound` and has no finding of a reading rule, excused or not.
    #[must_use]
    pub fn clean(&self) -> bool {
        self.clean
    }

    /// The counts by severity.
    #[must_use]
    pub fn counts(&self) -> Counts {
        self.counts
    }

    /// The diagnostics, in report order.
    #[must_use]
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    /// What the figure's exceptions excuse, in the order of the diagnostics.
    #[must_use]
    pub fn excused(&self) -> &[Excused] {
        &self.excused
    }

    /// Says what the figure's exceptions excuse: names each from the catalogue, sorts them and
    /// counts them. Updates `clean`, while changing neither `sound` nor `ok`.
    pub fn set_excused(&mut self, mut excused: Vec<Excused>, slug: impl Fn(Code) -> String) {
        for entry in &mut excused {
            entry.finding.slug = slug(entry.finding.code);
        }
        excused.sort_by(|a, b| a.finding.order().cmp(&b.finding.order()));
        self.counts.excused = excused.len();
        self.excused = excused;
        self.refresh();
    }

    /// The figure's file.
    #[must_use]
    pub fn figure(&self) -> &str {
        &self.figure
    }

    /// Tympan's version.
    #[must_use]
    pub fn tympan(&self) -> &str {
        &self.tympan
    }

    /// The kit, when one was resolved.
    #[must_use]
    pub fn kit(&self) -> Option<&KitInfo> {
        self.kit.as_ref()
    }

    /// The canvas, when a scene was computed.
    #[must_use]
    pub fn canvas(&self) -> Option<Size> {
        self.canvas
    }

    /// The files written.
    #[must_use]
    pub fn artifacts(&self) -> &[Artifact] {
        &self.artifacts
    }

    /// Records a written file. A report that is not `ok` takes none and returns `false`: a
    /// failed run writes nothing (hard rule 1).
    #[must_use]
    pub fn add_artifact(&mut self, artifact: Artifact) -> bool {
        if self.ok {
            self.artifacts.push(artifact);
        }
        self.ok
    }

    /// Says what the figure's charts hold.
    pub fn set_charts(&mut self, charts: Vec<ChartSummary>) {
        self.charts = Some(charts);
    }

    /// Says what the figure's sequence holds.
    pub fn set_sequence(&mut self, sequence: SequenceSummary) {
        self.sequence = Some(sequence);
    }

    /// Says what each frame of the figure adds.
    pub fn set_frames(&mut self, frames: Vec<FrameSummary>) {
        self.frames = Some(frames);
    }

    /// What each frame adds, for a figure with `reveal`.
    #[must_use]
    pub fn frames(&self) -> Option<&[FrameSummary]> {
        self.frames.as_deref()
    }

    /// Drops the warnings that `keep` does not; errors stay.
    pub fn retain_warnings(&mut self, keep: impl Fn(&Diagnostic) -> bool) {
        self.diagnostics
            .retain(|d| d.severity() == Severity::Error || keep(d));
        self.counts.warning = self.diagnostics.len().saturating_sub(self.counts.error);
        self.refresh();
    }

    /// Adds the warnings of the same figure in another theme, each one that no diagnostic here
    /// is about already: by its code and subjects. `theme` is named in a message that names none.
    /// Errors are left to the report of their own theme.
    pub fn add_warnings(&mut self, more: &[Diagnostic], theme: &str) {
        for diagnostic in more {
            let known = self
                .diagnostics
                .iter()
                .any(|d| d.code == diagnostic.code && d.subjects == diagnostic.subjects);
            if diagnostic.severity() != Severity::Warning || known {
                continue;
            }
            let mut diagnostic = diagnostic.clone();
            diagnostic.cause = None;
            if !diagnostic.message.contains(" theme") {
                diagnostic.message = format!("In the {theme} theme: {}", diagnostic.message);
            }
            self.diagnostics.push(diagnostic);
            self.counts.warning = self.counts.warning.saturating_add(1);
        }
        sort(&mut self.diagnostics);
        self.refresh();
    }

    /// Adds what the exceptions excuse in another theme, each entry that none here is about
    /// already, as [`Report::add_warnings`] does with warnings.
    pub fn add_excused(&mut self, more: &[Excused], theme: &str) {
        for entry in more {
            let (finding, had) = (&entry.finding, &self.excused);
            let known = had
                .iter()
                .any(|d| d.finding.code == finding.code && d.finding.subjects == finding.subjects);
            if finding.severity() != Severity::Warning || known {
                continue;
            }
            let mut entry = entry.clone();
            if !entry.finding.message.contains(" theme") {
                let message = &entry.finding.message;
                entry.finding.message = format!("In the {theme} theme: {message}");
            }
            self.excused.push(entry);
        }
        self.excused
            .sort_by(|a, b| a.finding.order().cmp(&b.finding.order()));
        self.counts.excused = self.excused.len();
        self.refresh();
    }

    /// Takes away each fix that `keep` refuses.
    pub fn retain_fixes(&mut self, mut keep: impl FnMut(&Fix) -> bool) {
        for diagnostic in &mut self.diagnostics {
            diagnostic.fixes.retain(&mut keep);
        }
    }

    /// The stated colours drawn other than written.
    #[must_use]
    pub fn colors(&self) -> &[ColorMove] {
        &self.colors
    }

    /// Says which stated colours are drawn other than written.
    pub fn set_colors(&mut self, colors: Vec<ColorMove>) {
        self.colors = colors;
    }

    /// The sizes and themes checked on the pixel grid.
    #[must_use]
    pub fn judged(&self) -> &[JudgedSize] {
        &self.judged
    }

    /// Records the attempted sizes. A failed attempt also has its error in the diagnostics.
    pub fn set_judged(&mut self, judged: Vec<JudgedSize>) {
        self.judged = judged;
    }

    /// The contrast measured in each kit theme, selected theme first.
    #[must_use]
    pub fn contrast(&self) -> &[Contrast] {
        &self.contrast
    }

    /// Says what contrast was measured.
    pub fn set_contrast(&mut self, contrast: Vec<Contrast>) {
        self.contrast = contrast;
    }

    /// The comparison with an earlier version.
    #[must_use]
    pub fn changes(&self) -> &Comparison {
        &self.changes
    }

    /// Records the comparison an author asked for. It says nothing about the figure: `ok`, the
    /// counts and the diagnostics stay as they are.
    pub fn set_changes(&mut self, changes: Comparison) {
        self.changes = changes;
    }

    /// Fixes applied and kept by `tympan fix`; `None` outside a `fix` run.
    #[must_use]
    pub fn applied(&self) -> Option<&[AppliedFix]> {
        self.applied.as_deref()
    }

    /// Records the fixes applied by `tympan fix`.
    pub fn set_applied(&mut self, applied: Vec<AppliedFix>) {
        self.applied = Some(applied);
    }

    /// Fixes tried by `tympan fix` and not kept; `None` outside a `fix` run.
    #[must_use]
    pub fn not_kept(&self) -> Option<&[NotKeptFix]> {
        self.not_kept.as_deref()
    }

    /// Records the fixes not kept by `tympan fix`.
    pub fn set_not_kept(&mut self, not_kept: Vec<NotKeptFix>) {
        self.not_kept = Some(not_kept);
    }

    /// The rewritten figure source under `tympan fix --dry-run`: `None` outside `--dry-run`,
    /// `Some(None)` when unchanged, `Some(Some(text))` when changed.
    #[must_use]
    pub fn fixed_source(&self) -> Option<Option<&str>> {
        self.fixed_source.as_ref().map(Option::as_deref)
    }

    /// Records the rewritten source for `tympan fix --dry-run` (`None` when unchanged).
    pub fn set_fixed_source(&mut self, source: Option<String>) {
        self.fixed_source = Some(source);
    }

    /// Summary of a `tympan arrange` run; `None` outside `arrange`.
    #[must_use]
    pub fn arranged(&self) -> Option<&ArrangedSummary> {
        self.arranged.as_ref()
    }

    /// Records the summary of a `tympan arrange` run.
    pub fn set_arranged(&mut self, summary: ArrangedSummary) {
        self.arranged = Some(summary);
    }

    /// The drawing plan: `None` when none was asked for, `Some(None)` when there is none.
    #[must_use]
    pub fn plan(&self) -> Option<Option<&Plan>> {
        self.plan.as_ref().map(Option::as_deref)
    }

    /// Records the drawing plan that was asked for ([plan RFC]). A report that is not `ok`
    /// takes none and says `null`.
    ///
    /// [plan RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-24-drawing-plan.md
    pub fn set_plan(&mut self, plan: Option<Plan>) {
        self.plan = Some(plan.filter(|_| self.ok).map(Box::new));
    }

    /// The figure in words, when a scene was placed.
    #[must_use]
    pub fn reading(&self) -> Option<&Reading> {
        self.reading.as_ref()
    }

    /// Records the placed figure in words ([figure in words RFC]).
    ///
    /// [figure in words RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-the-figure-in-words.md
    pub fn set_reading(&mut self, reading: Reading) {
        self.reading = Some(reading);
    }

    /// Adds the geometry an author asked for.
    pub fn set_geometry(&mut self, geometry: Geometry) {
        self.geometry = Some(geometry);
    }
}
