//! The catalogue of codes, and what a code and its class say of themselves.

use std::fmt;

use serde::{Serialize, Serializer};
use tympan_kernel::Rule;

use super::{Class, Code, Severity};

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
            Rule::CurveThroughBox => Code::G006,
            Rule::CurveOverRoute | Rule::CurvesMeet => Code::G007,
            Rule::CurveOverLabel => Code::G008,
            Rule::RouteOffOutline | Rule::CurveBroken => Code::G009,
            Rule::ShapeOverflow => Code::G002,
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
