//! What a figure says of a box: `[box.<id>]`, its container and its slots.

use crate::geom::Point;
use crate::id::Name;
use crate::outline::BoxShape;
use crate::span::{Located, Span};
use crate::table::Table;

use super::{Grid, Side};

/// The corner or edge of a container that carries its label ([source and kit RFC,
/// "Overrides"]).
///
/// [source and kit RFC, "Overrides"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#overrides
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Heading {
    /// Top left.
    #[default]
    Nw,
    /// Top centre.
    N,
    /// Top right.
    Ne,
    /// Bottom left.
    Sw,
    /// Bottom centre.
    S,
    /// Bottom right.
    Se,
}

/// What makes a box a container: its own grid, and where its label sits ([source and kit RFC,
/// "Rules of the format"]).
///
/// [source and kit RFC, "Rules of the format"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#rules-of-the-format
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Container {
    /// The children.
    pub grid: Grid,
    /// The heading's place; `nw` when absent.
    pub heading: Option<Located<Heading>>,
}

/// Where a box sits along one axis of a larger cell ([source and kit RFC, "Overrides"]).
///
/// [source and kit RFC, "Overrides"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#overrides
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Align {
    /// In the middle.
    #[default]
    Center,
    /// Left or top.
    Start,
    /// Right or bottom.
    End,
    /// Filling the cell.
    Stretch,
}

/// The `align` of a box, per axis ([source and kit RFC, "Overrides"]). Absent, a box is
/// placed by layout's default.
///
/// [source and kit RFC, "Overrides"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#overrides
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Alignment {
    /// Horizontally.
    pub x: Align,
    /// Vertically.
    pub y: Align,
}

/// Visual fill surface of a box, slot, zone or legend card ([Surface v2 RFC]).
///
/// [Surface v2 RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-29-surface-v2-and-composable-primitives.md
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Surface {
    /// Crisp elevated box fill (default for leaf cards).
    Card,
    /// Deeper chromatic tint (highlighted slots, emphasized cards).
    Tint,
    /// High-contrast solid chromatic fill with light ink.
    Solid,
    /// Ultra-low-chroma background wash (subsystems and soft `[zone.*]` backdrops).
    Wash,
    /// Transparent and borderless (borderless layout subgrids).
    None,
}

/// Container heading presentation mode ([Surface v2 RFC]).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum HeadingMode {
    /// Quiet tracked uppercase inset heading (default).
    #[default]
    Inset,
    /// Prominent mixed-case semibold subsystem banner header.
    Banner,
    /// Compact framed corner badge.
    Badge,
}

/// Special content kind of a box ([Surface v2 RFC]).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum BoxContentKind {
    /// Ordinary box, container, table or slots card.
    #[default]
    Normal,
    /// Compact multiplicity ellipsis (`⋯` or `⋮`, auto-oriented along sibling axis).
    Ellipsis,
}

/// One row inside a unified `slots = '''...'''` card ([Surface v2 RFC], #88).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum SlotRow {
    /// A content slot row with optional id (for `box.slot` ports), label, meta tag, and highlight.
    Item {
        /// Optional slot id (`[a-z][a-z0-9_-]*`) addressable by edges as `box.slot`.
        id: Option<String>,
        /// Primary text (supports inline `**bold**`, `*italic*`, `` `code` ``) with inner value span.
        label: Located<String>,
        /// Optional right-aligned secondary metadata / badge text with inner value span.
        meta: Option<Located<String>>,
        /// Optional highlight colour role.
        color: Option<Name>,
        /// Optional highlight surface (`tint`, `solid`, `wash`).
        surface: Option<Surface>,
    },
    /// Horizontal section divider (`---`).
    Divider,
    /// Omission row (`... N more`) with inner line span.
    Ellipsis(Located<String>),
}

/// A parsed `slots = '''...'''` compartment card on a box.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct SlotsCard {
    /// Source span of the `slots` string.
    pub span: Span,
    /// Ordered slot rows.
    pub rows: Vec<Located<SlotRow>>,
}

impl SlotsCard {
    /// Whether any slot item carries the given `id`.
    #[must_use]
    pub fn has_slot(&self, id: &str) -> bool {
        self.rows.iter().any(|r| {
            matches!(
                &r.value,
                SlotRow::Item { id: Some(name), .. } if name == id
            )
        })
    }
}

/// Visual emphasis of a box ([the look RFC]).
///
/// [the look RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-the-look.md
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BoxRole {
    /// Focal point: heavier border and stronger tint.
    Primary,
    /// Supporting or background box: fainter border and muted text.
    Quiet,
}

/// Symmetric alignment with another box on one or both axes ([alignment-by-relation RFC]).
///
/// [alignment-by-relation RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-alignment-by-relation.md
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct AlignWith {
    /// Span of the `align_with` value itself.
    pub span: Span,
    /// Box whose horizontal centre equals this box's horizontal centre.
    pub x: Option<Located<Name>>,
    /// Box whose vertical centre equals this box's vertical centre.
    pub y: Option<Located<Name>>,
}

/// Rank hint on a box for `tympan arrange` ([arrange RFC]).
///
/// [arrange RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-arrange.md
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RankHint {
    /// Pin this box to the first layer along `flow`.
    First,
    /// Pin this box to the last layer along `flow`.
    Last,
}

/// One `[box.<id>]` table ([source and kit RFC, "Rules of the format" and "Overrides"]).
///
/// [source and kit RFC, "Rules of the format" and "Overrides"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#rules-of-the-format
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BoxDecl {
    /// The id; its span is the table's header, its path `box.<id>`.
    pub name: Located<Name>,
    /// The text; lines are separated by `\n`.
    pub label: Located<String>,
    /// A second, quieter text.
    pub note: Option<Located<String>>,
    /// The kit styles and colours it is drawn with.
    pub look: BoxLook,
    /// Its stated size and place.
    pub geometry: BoxGeometry,
    /// What it asks of `tympan arrange`.
    pub arranging: Arranging,
    /// What it holds besides its label and note.
    pub inside: BoxInside,
    /// The first frame the box is in, as written.
    pub reveal: Option<Located<u8>>,
    /// Whether this box's label and note wrap automatically; overrides `[figure].wrap`.
    pub wrap: Option<Located<bool>>,
    /// True when this box holds an embedded `[chart.<id>]` rather than `[box.<id>]`.
    pub is_chart: bool,
    /// True when this synthetic box marks the `key` legend card placed in `areas`.
    pub is_key: bool,
}

/// What a box chooses of its look.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct BoxLook {
    /// A kit colour role.
    pub color: Option<Located<Name>>,
    /// A kit box style.
    pub style: Option<Located<Name>>,
    /// Whether the style was named by `shape`, and so has to be of that shape.
    pub by_shape: bool,
    /// A border of the kit.
    pub border: Option<Located<Name>>,
    /// Visual emphasis (`primary` or `quiet`), valid on any shape.
    pub role: Option<Located<BoxRole>>,
    /// Orthogonal visual surface (`card`, `tint`, `solid`, `wash`, `none`).
    pub surface: Option<Located<Surface>>,
    /// Optional directional chromatic accent bar (`n`, `e`, `s`, `w`).
    pub accent: Option<Located<Side>>,
    /// Optional custom parametric shape name from a kit or imported pack.
    pub custom_shape: Option<Located<Name>>,
    /// A kit symbol.
    pub symbol: Option<Located<Name>>,
    /// A kit text role for the label.
    pub text: Option<Located<Name>>,
    /// Stacked card multiplicity echoes (`2..=4`).
    pub copies: Option<Located<u8>>,
}

/// The size and place a box states.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct BoxGeometry {
    /// Fixed width.
    pub width: Option<Located<i32>>,
    /// Fixed height.
    pub height: Option<Located<i32>>,
    /// Least width.
    pub min_width: Option<Located<i32>>,
    /// Least height.
    pub min_height: Option<Located<i32>>,
    /// Place within a larger cell.
    pub align: Option<Located<Alignment>>,
    /// Symmetric alignment with another box's centre on x and/or y.
    pub align_with: Option<AlignWith>,
    /// Displacement from the aligned position.
    pub offset: Option<Located<Point>>,
}

/// What a box of an unarranged figure says to `tympan arrange`.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Arranging {
    /// Optional rank hint (`first` or `last`) for `tympan arrange` (`#42`).
    pub rank: Option<Located<RankHint>>,
    /// Optional declared children for an unarranged container (`holds = [...]`, `#42`).
    pub holds: Vec<Located<Name>>,
    /// Source span of the `holds = [...]` entry, when present.
    pub holds_span: Option<Span>,
}

/// What a box holds, and how a container's heading and footer are set.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct BoxInside {
    /// Present exactly when the box has `areas`.
    pub container: Option<Container>,
    /// The rows of a box with `table`, which is no container.
    pub table: Option<Table>,
    /// Unified compartment/slot card (`slots = '''...'''`).
    pub slots: Option<SlotsCard>,
    /// Special content kind (`normal` or `ellipsis`).
    pub kind: BoxContentKind,
    /// Container heading mode (`inset`, `banner`, `badge`).
    pub heading_mode: Option<Located<HeadingMode>>,
    /// Optional bottom footer text inside a container.
    pub footer: Option<Located<String>>,
}

impl BoxDecl {
    /// A box with a label and nothing else.
    #[must_use]
    pub fn new(name: Located<Name>, label: Located<String>) -> BoxDecl {
        BoxDecl {
            name,
            label,
            note: None,
            look: BoxLook::default(),
            geometry: BoxGeometry::default(),
            arranging: Arranging::default(),
            inside: BoxInside::default(),
            reveal: None,
            wrap: None,
            is_chart: false,
            is_key: false,
        }
    }

    /// Whether this box is an invisible borderless layout subgrid (`surface = "none"` on a
    /// container).
    #[must_use]
    pub fn is_borderless_group(&self) -> bool {
        self.inside.container.is_some()
            && self
                .look
                .surface
                .as_ref()
                .is_some_and(|s| s.value == Surface::None)
    }

    /// Whether it says `shape = "text"`: words without a box.
    #[must_use]
    pub fn asks_words(&self) -> bool {
        let name = self.look.style.as_ref().filter(|_| self.look.by_shape);
        name.is_some_and(|name| name.value.as_str() == BoxShape::Text.name())
    }
}
